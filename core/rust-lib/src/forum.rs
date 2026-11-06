//! Forum operations of cairn_core: accounts, boards, threads, replies, drafts, outbox, local only
//! (the network glue is `net.rs`). All rules live in `cairn_logic`; this file composes them, keeps the
//! state behind one lock, and shapes JSON (architecture 3.5). Posting mines proof-of-work on a
//! worker thread: the call answers at once with the outbox entry in `mining`, and the event is
//! signed, inserted into the replica and queued when the worker is done.

use cairn_logic::backup;
use cairn_logic::event::{self, Body, Event, Id, Key, SigningKey, Unsigned, Who, MAX_ALIAS, MAX_BOARD_NAME, MAX_DESCRIPTION, MAX_TEXT, MAX_TITLE, ZERO};
use cairn_logic::hlc::{self, Hlc};
use cairn_logic::keys::{self, Account, Policy, MAX_NAME};
use cairn_logic::outbox::{self, Journal, Outbox, Reject, State};
use cairn_logic::persist::{self, Log};
use cairn_logic::reducer::{view, Author, Local, Post};
use cairn_logic::replica::{PowCheck, Replica};
use cairn_logic::{err_json, pow};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: u64 = 86_400;
const PREVIEW: usize = 160;

/// `(error code, message)`.
type E = (&'static str, String);
type R = Result<Value, E>;

fn invalid<T>(m: impl Into<String>) -> Result<T, E> {
    Err(("invalid", m.into()))
}

fn internal(m: impl std::fmt::Display) -> E {
    ("internal", m.to_string())
}

fn rej(r: Reject) -> E {
    match r {
        Reject::TooLong => ("invalid", "a field is too long".into()),
        Reject::Empty => ("invalid", "the text is empty".into()),
        Reject::Full => ("busy", "too many drafts or unsent posts".into()),
        Reject::Unknown => ("not_found", "no such draft or outbox entry".into()),
        Reject::State => ("invalid", "the entry is not in a state that allows this".into()),
        Reject::Busy => ("busy", "a newer draft exists under that key".into()),
    }
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 {
        return None;
    }
    let mut o = [0u8; 32];
    for (i, b) in o.iter_mut().enumerate() {
        *b = u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(o)
}

fn id_arg(s: &str, what: &str) -> Result<Id, E> {
    unhex(s.trim()).map_or_else(|| invalid(format!("{what} must be 64 hex characters")), Ok)
}

fn fp(k: &Key) -> String {
    hex(&k[..6])
}

/// How the proof-of-work is sized and checked. Production uses the difficulty table; tests use the
/// board floor only, so mining takes no time.
#[derive(Clone, Copy)]
pub struct Pow {
    pub bits: fn(&Body, u8) -> u8,
    pub check: PowCheck,
}

#[cfg_attr(test, allow(dead_code))]
fn table_bits(b: &Body, board_min: u8) -> u8 {
    pow::difficulty(b).max(board_min)
}

#[cfg_attr(test, allow(dead_code))]
pub const PROD: Pow = Pow { bits: table_bits, check: pow::verify };

/// One post waiting for its stamp.
pub struct Job {
    key: String,
    u: Unsigned,
    signer: SigningKey,
    bits: u8,
}

/// Change counter behind `changes`: a revision per change and a bounded ring of what changed.
#[derive(Default)]
struct Rev {
    n: u64,
    ring: VecDeque<(u64, String)>,
    /// Last seen replica size, and fingerprints of the outbox, the drafts and the network facts.
    rlen: usize,
    ob: u64,
    dr: u64,
    net: u64,
}

const RING: usize = 256;
/// Stands for everything: `board:*` and `thread:*` mean every board and thread view.
const ALL: [&str; 7] = ["boards", "board:*", "thread:*", "outbox", "accounts", "network", "drafts"];

impl Rev {
    fn bump(&mut self, tag: impl Into<String>) {
        self.n += 1;
        self.ring.push_back((self.n, tag.into()));
        if self.ring.len() > RING {
            self.ring.pop_front();
        }
    }
}

pub struct Forum {
    pub(crate) dir: PathBuf,
    pow: Pow,
    pub(crate) replica: Replica,
    pub(crate) log: Log,
    local: Local,
    pub(crate) ob: Outbox,
    jr: Journal,
    accts: Vec<Account>,
    /// Ids of events we authored, anonymous ones included (their one-time key is gone). Persisted.
    mine: BTreeSet<Id>,
    pub(crate) hlc: Hlc,
    /// Network glue state (`net.rs`).
    pub(crate) net: crate::net::Net,
    /// Posts to mine, picked up by `call` after the lock-held operation returns.
    jobs: Vec<Job>,
    rev: Rev,
}

pub type Shared = Arc<Mutex<Option<Forum>>>;

pub(crate) fn lock(s: &Shared) -> MutexGuard<'_, Option<Forum>> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

/// Run `op` on the forum and shape the reply. Then start the mining jobs it queued.
pub fn call(s: &Shared, op: impl FnOnce(&mut Forum) -> R) -> String {
    let mut g = lock(s);
    let Some(f) = g.as_mut() else { return err_json("internal", "the forum is not ready") };
    let r = op(f);
    f.sync();
    for job in std::mem::take(&mut f.jobs) {
        let s = Arc::clone(s);
        std::thread::spawn(move || mine(&s, job));
    }
    match r {
        Ok(mut v) => {
            v["ok"] = json!(true);
            v.to_string()
        }
        Err((c, m)) => err_json(c, &m),
    }
}

/// Open the forum under `dir` and resume posts that were still mining when the app stopped.
pub fn install(s: &Shared, dir: &Path, pow: Pow) {
    match Forum::open(dir, pow) {
        Ok(f) => *lock(s) = Some(f),
        Err(e) => return eprintln!("cairn: could not open the forum in {}: {e}", dir.display()),
    }
    call(s, |f| {
        f.resume();
        Ok(json!({}))
    });
}

fn mine(s: &Shared, mut job: Job) {
    pow::stamp(&mut job.u, job.bits);
    let ev = event::sign(&job.signer, job.u);
    if let Some(f) = lock(s).as_mut() {
        f.finish(&job.key, ev);
    }
}

fn state_name(s: &State) -> &'static str {
    match s {
        State::Mining => "mining",
        State::Queued => "queued",
        State::Sending { .. } => "sending",
        State::Sent { .. } => "sent",
        State::Failed { .. } => "failed",
    }
}

fn policy_arg(s: &str) -> Result<Policy, E> {
    match s.trim() {
        "never" => Ok(Policy::Never),
        "" | "per_board" => Ok(Policy::PerBoard),
        "per_thread" => Ok(Policy::PerThread),
        t => match t.strip_prefix("time:").and_then(|d| d.parse::<u32>().ok()) {
            Some(d) if d > 0 => Ok(Policy::TimeBased(d)),
            _ => invalid("policy is never, per_board, per_thread or time:<days>"),
        },
    }
}

fn policy_name(p: Policy) -> String {
    match p {
        Policy::Never => "never".into(),
        Policy::PerBoard => "per_board".into(),
        Policy::PerThread => "per_thread".into(),
        Policy::TimeBased(d) => format!("time:{d}"),
    }
}

/// A stable id: the key of the account at epoch 0 with the `Never` policy, so rotating or backing
/// up and restoring never changes it. Not secret: it is a public key.
fn acct_id(a: &Account) -> String {
    let mut c = a.clone();
    c.epoch = 0;
    hex(&keys::key_for(&c, &ZERO, None, Policy::Never, 0).verifying_key().to_bytes()[..8])
}

fn acct_json(a: &Account) -> Value {
    json!({ "id": acct_id(a), "name": a.name, "policy": policy_name(a.policy), "epoch": a.epoch, "created": a.created })
}

fn who_arg(v: &Value) -> Result<Who, E> {
    match v["mode"].as_str() {
        Some("uid") => Ok(Who::Uid),
        Some("anonymous") => Ok(Who::Anonymous),
        Some("alias") => {
            let name = v["name"].as_str().unwrap_or("").trim();
            if name.is_empty() || name.len() > MAX_ALIAS {
                return invalid(format!("an alias is 1 to {MAX_ALIAS} bytes"));
            }
            Ok(Who::Alias { name: name.into(), show_uid: v["show_uid"].as_bool().unwrap_or(false) })
        }
        _ => invalid("who.mode is uid, alias or anonymous"),
    }
}

fn parse_who(s: &str) -> Result<Value, E> {
    let v: Value = serde_json::from_str(s).or_else(|_| invalid("who is not JSON"))?;
    who_arg(&v)?;
    Ok(v)
}

fn author_json(a: &Author) -> Value {
    match a {
        Author::Uid(k) => json!({ "kind": "uid", "key": hex(k), "fingerprint": fp(k), "label": format!("uid {}", fp(k)) }),
        Author::Alias { name, uid } => json!({
            "kind": "alias", "name": name, "key": uid.map(|k| hex(&k)), "fingerprint": uid.map(|k| fp(&k)),
            "label": uid.map_or_else(|| name.clone(), |k| format!("{name} ({})", fp(&k))),
        }),
        Author::Anonymous => json!({ "kind": "anonymous", "label": "Anonymous" }),
    }
}

fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

impl Forum {
    fn open(dir: &Path, pow: Pow) -> std::io::Result<Forum> {
        let mut replica = Replica::with_pow(pow.check);
        let log = persist::open(dir, now_ms(), &mut replica)?;
        let (ob, jr) = outbox::open(dir)?;
        // A file that exists but does not parse is an error: starting empty would overwrite the seeds.
        let accts = match std::fs::read(dir.join("accounts.json")) {
            Ok(b) => serde_json::from_slice(&b).map_err(std::io::Error::other)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(e),
        };
        let mine = match std::fs::read(dir.join("mine.json")) {
            Ok(b) => serde_json::from_slice(&b).map_err(std::io::Error::other)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeSet::new(),
            Err(e) => return Err(e),
        };
        let mut hlc = Hlc::default();
        replica.iter().for_each(|e| hlc.observe(e.u.hlc));
        let mut f = Forum { dir: dir.into(), pow, replica, log, local: persist::load_local(dir), ob, jr, accts, mine, hlc, net: crate::net::Net::new(dir, now_ms()), jobs: vec![], rev: Rev::default() };
        (f.rev.rlen, f.rev.ob, f.rev.dr) = (f.replica.len(), f.ob_sig(), f.draft_sig());
        Ok(f)
    }

    /// Entries left `Mining` by a restart get their job again. One that cannot be rebuilt goes back to a draft.
    fn resume(&mut self) {
        let now = now_ms();
        for e in self.ob.to_mine().cloned().collect::<Vec<_>>() {
            let job = serde_json::from_str::<Value>(&e.meta)
                .map_err(internal)
                .and_then(|m| self.build_job(&e.key, &e.title, &e.text, &m));
            match job {
                Ok(j) => self.jobs.push(j),
                Err(_) => {
                    let _ = self.ob.edit(&e.key, now);
                }
            }
        }
        let _ = self.commit();
    }

    pub(crate) fn commit(&mut self) -> Result<(), E> {
        self.jr.commit(&mut self.ob).map_err(internal)
    }

    fn save_accounts(&self) -> Result<(), E> {
        // ponytail: plaintext, mode 0600, until the app lock (unlock/lock_set) seals this file (architecture 6.3).
        let b = serde_json::to_vec(&self.accts).map_err(internal)?;
        persist::write_atomic(&self.dir.join("accounts.json"), &b).map_err(internal)
    }

    fn account(&self, id: &str) -> Result<&Account, E> {
        self.accts.iter().find(|a| acct_id(a) == id.trim()).map_or(Err(("not_found", "no such account".into())), Ok)
    }

    // ---- accounts ----

    pub fn accounts_list(&mut self) -> R {
        Ok(json!({ "accounts": self.accts.iter().map(acct_json).collect::<Vec<_>>() }))
    }

    pub fn account_create(&mut self, name: &str, policy: &str) -> R {
        let name = name.trim();
        if name.is_empty() || name.len() > MAX_NAME {
            return invalid(format!("a name is 1 to {MAX_NAME} bytes"));
        }
        if self.accts.len() >= backup::MAX_ACCOUNTS {
            return invalid("too many accounts");
        }
        let a = Account::new(name, policy_arg(policy)?, now_ms() / 1000);
        let j = acct_json(&a);
        self.accts.push(a);
        self.save_accounts()?;
        self.rev.bump("accounts");
        Ok(json!({ "account": j }))
    }

    pub fn account_rotate(&mut self, id: &str) -> R {
        let i = self.accts.iter().position(|a| acct_id(a) == id.trim()).ok_or(("not_found", "no such account".to_string()))?;
        self.accts[i].rotate();
        self.save_accounts()?;
        self.rev.bump("accounts");
        Ok(json!({ "account": acct_json(&self.accts[i]) }))
    }

    pub fn backup_export(&mut self, password: &str) -> R {
        Ok(json!({ "blob": backup::export(&self.accts, password).or_else(invalid)? }))
    }

    /// Merge: an account already here (same id) keeps the higher epoch. Nothing is removed.
    pub fn backup_import(&mut self, blob: &str, password: &str) -> R {
        let list = backup::import(blob, password).or_else(invalid)?;
        let n = list.len();
        for a in list {
            match self.accts.iter().position(|x| acct_id(x) == acct_id(&a)) {
                Some(i) if self.accts[i].epoch >= a.epoch => {}
                Some(i) => self.accts[i] = a,
                None => self.accts.push(a),
            }
        }
        if self.accts.len() > backup::MAX_ACCOUNTS {
            return invalid("too many accounts");
        }
        self.save_accounts()?;
        self.rev.bump("accounts");
        Ok(json!({ "imported": n, "accounts": self.accts.iter().map(acct_json).collect::<Vec<_>>() }))
    }

    // ---- reading ----

    fn states(&self) -> BTreeMap<Id, &'static str> {
        self.ob.entries().iter().filter_map(|e| Some((e.id?, state_name(&e.state)))).collect()
    }

    pub fn boards_list(&mut self) -> R {
        let v = view(&self.replica, &self.local);
        let rows: Vec<Value> = v
            .boards
            .iter()
            .map(|b| json!({
                "id": hex(&b.id), "name": b.name, "description": b.description, "min_pow": b.min_pow,
                "threads": b.threads.len(), "created_ms": hlc::ms(b.hlc), "last_ms": hlc::ms(b.last_hlc),
            }))
            .collect();
        Ok(json!({ "boards": rows }))
    }

    pub fn board_view(&mut self, board: &str) -> R {
        let id = id_arg(board, "board")?;
        let v = view(&self.replica, &self.local);
        let b = v.boards.iter().find(|b| b.id == id).ok_or(("not_found", "no such board".to_string()))?;
        let st = self.states();
        let threads: Vec<Value> = b
            .active()
            .iter()
            .map(|t| json!({
                "id": hex(&t.id), "title": t.title, "author": author_json(&t.post.author),
                "preview": cut(&t.post.text, PREVIEW), "replies": t.replies.len(),
                "created_ms": hlc::ms(t.post.hlc), "last_ms": hlc::ms(t.last_hlc),
                "retracted": t.post.retracted, "muted": t.post.muted, "mod_hidden": t.post.mod_hidden,
                "state": st.get(&t.id), "mine": self.mine.contains(&t.id),
            }))
            .collect();
        Ok(json!({
            "board": {
                "id": hex(&b.id), "name": b.name, "description": b.description, "min_pow": b.min_pow,
                "creator": fp(&b.creator), "mods": b.mods.iter().map(|k| hex(k)).collect::<Vec<_>>(),
                "created_ms": hlc::ms(b.hlc), "last_ms": hlc::ms(b.last_hlc),
            },
            "threads": threads,
        }))
    }

    pub fn thread_view(&mut self, thread: &str) -> R {
        let id = id_arg(thread, "thread")?;
        let v = view(&self.replica, &self.local);
        let found = v.boards.iter().find_map(|b| b.threads.iter().find(|t| t.id == id).map(|t| (b, t)));
        let (b, t) = found.ok_or(("not_found", "no such thread".to_string()))?;
        let st = self.states();
        let post = |p: &Post| json!({
            "id": hex(&p.id), "author": author_json(&p.author), "hlc": p.hlc, "ms": hlc::ms(p.hlc),
            "text": p.text, "edited": p.edited, "retracted": p.retracted, "mod_hidden": p.mod_hidden,
            "muted": p.muted, "state": st.get(&p.id), "mine": self.mine.contains(&p.id),
        });
        let replies: Vec<Value> = t
            .replies
            .iter()
            .map(|r| json!({
                "post": post(&r.post), "parent": r.parent.as_ref().map(|p| hex(p)),
                "parent_missing": r.parent_missing, "depth": r.depth,
            }))
            .collect();
        Ok(json!({
            "board": { "id": hex(&b.id), "name": b.name },
            "thread": { "id": hex(&t.id), "title": t.title, "post": post(&t.post), "last_ms": hlc::ms(t.last_hlc), "reply_count": t.replies.len() },
            "replies": replies,
        }))
    }

    // ---- posting ----

    /// The key that signs a post of `who`.
    fn signer(a: &Account, who: &Who, board: &Id, thread: Option<&Id>) -> SigningKey {
        let now = now_ms() / 1000;
        match who {
            Who::Uid | Who::Alias { show_uid: true, .. } => keys::key_for(a, board, thread, a.policy, now),
            Who::Alias { name, .. } => keys::alias_key(a, name, board, thread, a.policy, now),
            Who::Anonymous => keys::one_time_key(),
        }
    }

    /// The key that signed `target`, if it is one of this account's (any epoch, any period).
    /// Anonymous posts have no key to find.
    fn owner_key(a: &Account, target: &Event) -> Option<SigningKey> {
        let (who, thread) = match &target.u.body {
            Body::Thread { who, .. } => (who, None),
            Body::Reply { who, thread, .. } => (who, Some(thread)),
            _ => return None,
        };
        let now = now_ms() / 1000;
        let times: Vec<u64> = match a.policy {
            Policy::TimeBased(n) => {
                let n = u64::from(n.max(1));
                (0..=now.saturating_sub(a.created) / DAY / n).map(|k| a.created + k * n * DAY).collect()
            }
            _ => vec![now],
        };
        for epoch in 0..=a.epoch {
            let mut c = a.clone();
            c.epoch = epoch;
            for &t in &times {
                let k = match who {
                    Who::Anonymous => return None,
                    Who::Uid | Who::Alias { show_uid: true, .. } => keys::key_for(&c, &target.u.board, thread, c.policy, t),
                    Who::Alias { name, .. } => keys::alias_key(&c, name, &target.u.board, thread, c.policy, t),
                };
                if k.verifying_key().to_bytes() == target.pubkey {
                    return Some(k);
                }
            }
        }
        None
    }

    fn board_min_pow(&self, board: &Id) -> Result<u8, E> {
        match self.replica.get(board).map(|e| &e.u.body) {
            Some(Body::BoardCreate { min_pow, .. }) => Ok(*min_pow),
            _ => Err(("not_found", "no such board".into())),
        }
    }

    fn post_in(&self, id: &Id, board: &Id) -> Result<&Event, E> {
        self.replica
            .get(id)
            .filter(|e| e.u.board == *board && matches!(e.u.body, Body::Thread { .. } | Body::Reply { .. }))
            .ok_or(("not_found", "no such post in this board".into()))
    }

    fn meta_id(m: &Value, k: &str) -> Result<Option<Id>, E> {
        m[k].as_str().map(|s| id_arg(s, k)).transpose()
    }

    /// Validate a request and build its event, ready to mine. `m` is the entry's meta: it holds
    /// everything the title and text do not, so a restart rebuilds the same job.
    fn build_job(&self, key: &str, title: &str, text: &str, m: &Value) -> Result<Job, E> {
        let hlc = m["h"].as_u64().ok_or_else(|| internal("meta has no clock"))?;
        let text_ok = |t: &str| {
            if t.trim().is_empty() || t.len() > MAX_TEXT {
                invalid(format!("the text is 1 to {MAX_TEXT} bytes"))
            } else {
                Ok(())
            }
        };
        let acct = || self.account(m["a"].as_str().unwrap_or(""));
        let id = |k: &str| Self::meta_id(m, k)?.map_or_else(|| invalid(format!("{k} is missing")), Ok);
        let (board, body, signer) = match m["k"].as_str() {
            Some("board") => {
                let (name, desc) = (title.trim(), if m["n"].as_bool() == Some(true) { "" } else { text });
                if name.is_empty() || name.len() > MAX_BOARD_NAME || desc.len() > MAX_DESCRIPTION {
                    return invalid(format!("a board name is 1 to {MAX_BOARD_NAME} bytes, a description up to {MAX_DESCRIPTION}"));
                }
                // The creator moderates. ponytail: min_pow is 0 until the UI offers a choice.
                let signer = Self::signer(acct()?, &Who::Uid, &ZERO, None);
                let me = signer.verifying_key().to_bytes();
                (ZERO, Body::BoardCreate { name: name.into(), description: desc.into(), min_pow: 0, mods: vec![me] }, signer)
            }
            Some("thread") => {
                let board = id("b")?;
                self.board_min_pow(&board)?;
                let (who, t) = (who_arg(&m["w"])?, title.trim());
                if t.is_empty() || t.len() > MAX_TITLE {
                    return invalid(format!("a title is 1 to {MAX_TITLE} bytes"));
                }
                text_ok(text)?;
                let signer = Self::signer(acct()?, &who, &board, None);
                (board, Body::Thread { title: t.into(), text: text.into(), who }, signer)
            }
            Some("reply") => {
                let (board, thread, parent) = (id("b")?, id("t")?, Self::meta_id(m, "p")?);
                self.board_min_pow(&board)?;
                if !matches!(self.post_in(&thread, &board)?.u.body, Body::Thread { .. }) {
                    return invalid("t is not a thread");
                }
                let who = who_arg(&m["w"])?;
                text_ok(text)?;
                let signer = Self::signer(acct()?, &who, &board, Some(&thread));
                (board, Body::Reply { thread, parent, text: text.into(), who }, signer)
            }
            Some(k @ ("edit" | "retract")) => {
                let (target, board) = (id("g")?, id("b")?);
                let ev = self.post_in(&target, &board)?;
                let signer = Self::owner_key(acct()?, ev).ok_or(("invalid", "not your post, or it is anonymous".to_string()))?;
                let body = if k == "edit" {
                    text_ok(text)?;
                    Body::Edit { target, text: text.into() }
                } else {
                    Body::Retract { target }
                };
                (board, body, signer)
            }
            _ => return Err(internal("meta has an unknown kind")),
        };
        let bits = (self.pow.bits)(&body, if board == ZERO { 0 } else { self.board_min_pow(&board)? });
        Ok(Job { key: key.into(), u: Unsigned::new(board, hlc, body), signer, bits })
    }

    /// Validate, put the draft into the outbox as `Mining`, and queue the job.
    /// `draft_id` (may be empty) is the outbox key: the same one twice makes one post, and the
    /// draft under it is cleared by the submit.
    fn compose(&mut self, title: &str, text: &str, mut meta: Value, draft_id: &str) -> R {
        let now = now_ms();
        let draft_id = draft_id.trim();
        if let Some(e) = self.ob.entry(draft_id) {
            return Ok(json!({ "local_id": draft_id, "state": state_name(&e.state) }));
        }
        meta["h"] = json!(self.hlc.tick(now));
        let key = if draft_id.is_empty() { format!("p{}", meta["h"]) } else { draft_id.to_string() };
        let job = self.build_job(&key, title, text, &meta)?;
        let meta = meta.to_string();
        self.ob.set_draft(&key, title, text, &meta, now).map_err(rej)?;
        if let Err(e) = self.ob.submit(&key, now) {
            if draft_id.is_empty() {
                let _ = self.ob.drop_draft(&key);
            }
            return Err(rej(e));
        }
        self.commit()?;
        self.jobs.push(job);
        Ok(json!({ "local_id": key, "state": "mining" }))
    }

    /// The worker is done: insert the event (the author sees it now) and queue it for sending.
    fn finish(&mut self, key: &str, ev: Event) {
        let now = now_ms();
        if self.ob.entry(key).is_none_or(|e| e.state != State::Mining) {
            return; // edited or discarded while mining
        }
        if self.mine.insert(ev.id) {
            let _ = serde_json::to_vec(&self.mine).map(|b| persist::write_atomic(&self.dir.join("mine.json"), &b));
        }
        if self.replica.insert(ev.clone(), now).is_ok() {
            self.touch_event(&ev);
            let _ = self.log.append(&ev.bytes).and_then(|()| self.log.sync());
            let _ = self.ob.mined(key, &ev);
        } else {
            let _ = self.ob.edit(key, now); // refused (a cap): the text comes back as a draft
        }
        let _ = self.commit();
        self.sync();
    }

    pub fn board_create(&mut self, account: &str, name: &str, description: &str) -> R {
        let text = if description.trim().is_empty() { name } else { description };
        self.compose(name, text, json!({ "k": "board", "a": account.trim(), "n": description.trim().is_empty() }), "")
    }

    pub fn thread_create(&mut self, account: &str, board: &str, title: &str, text: &str, who: &str, draft_id: &str) -> R {
        self.compose(title, text, json!({ "k": "thread", "a": account.trim(), "b": board.trim(), "w": parse_who(who)? }), draft_id)
    }

    pub fn reply_create(&mut self, account: &str, board: &str, thread: &str, parent: &str, text: &str, who: &str, draft_id: &str) -> R {
        let mut m = json!({ "k": "reply", "a": account.trim(), "b": board.trim(), "t": thread.trim(), "w": parse_who(who)? });
        if !parent.trim().is_empty() {
            m["p"] = json!(parent.trim());
        }
        self.compose("", text, m, draft_id)
    }

    pub fn edit(&mut self, account: &str, board: &str, target: &str, text: &str) -> R {
        self.compose("", text, json!({ "k": "edit", "a": account.trim(), "b": board.trim(), "g": target.trim() }), "")
    }

    pub fn retract(&mut self, account: &str, board: &str, target: &str) -> R {
        // The outbox wants text; a retract has none.
        self.compose("", "retract", json!({ "k": "retract", "a": account.trim(), "b": board.trim(), "g": target.trim() }), "")
    }

    pub fn mute(&mut self, key: &str) -> R {
        self.local.muted.insert(id_arg(key, "key")?);
        persist::save_local(&self.dir, &self.local).map_err(internal)?;
        self.touch_views();
        Ok(json!({}))
    }

    // ---- changes ----

    /// Every board and thread view may have changed.
    fn touch_views(&mut self) {
        ["boards", "board:*", "thread:*"].iter().for_each(|t| self.rev.bump(*t));
    }

    /// The views an event touches: the board list, its board, and its thread if we can tell.
    pub(crate) fn touch_event(&mut self, ev: &Event) {
        let thread = |f: &Forum, t: &Id| match f.replica.get(t).map(|e| (&e.u.body, e.id)) {
            Some((Body::Thread { .. }, id)) => Some(id),
            Some((Body::Reply { thread, .. }, _)) => Some(*thread),
            _ => None,
        };
        let (board, th) = match &ev.u.body {
            Body::BoardCreate { .. } => (Some(ev.id), None),
            Body::Thread { .. } => (Some(ev.u.board), Some(ev.id)),
            Body::Reply { thread, .. } => (Some(ev.u.board), Some(*thread)),
            Body::Edit { target, .. } | Body::Retract { target } | Body::ModHide { target, .. } => (Some(ev.u.board), thread(self, target)),
            Body::Link { .. } => (None, None),
        };
        match (board, th) {
            (Some(b), Some(t)) => {
                self.rev.bump("boards");
                self.rev.bump(format!("board:{}", hex(&b)));
                self.rev.bump(format!("thread:{}", hex(&t)));
            }
            (Some(b), None) if !matches!(ev.u.body, Body::Edit { .. } | Body::Retract { .. } | Body::ModHide { .. }) => {
                self.rev.bump("boards");
                self.rev.bump(format!("board:{}", hex(&b)));
            }
            _ => self.touch_views(),
        }
        // This event is accounted for; only a bigger jump (parked events released) needs `sync`.
        if self.replica.len() == self.rev.rlen + 1 {
            self.rev.rlen += 1;
        }
    }

    fn ob_sig(&self) -> u64 {
        let mut h = DefaultHasher::new();
        for e in self.ob.entries() {
            (&e.key, format!("{:?}", e.state), e.attempts, e.id, e.text.len()).hash(&mut h);
        }
        h.finish()
    }

    fn draft_sig(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.ob.drafts().for_each(|d| (&d.key, &d.title, &d.text, d.at).hash(&mut h));
        h.finish()
    }

    /// Notice changes nobody tagged: the outbox, the drafts, events that came out of the parked pool.
    pub(crate) fn sync(&mut self) {
        let (ob, dr) = (self.ob_sig(), self.draft_sig());
        if ob != self.rev.ob {
            self.rev.ob = ob;
            self.rev.bump("outbox");
        }
        if dr != self.rev.dr {
            self.rev.dr = dr;
            self.rev.bump("drafts");
        }
        if self.replica.len() != self.rev.rlen {
            self.rev.rlen = self.replica.len();
            self.touch_views();
        }
    }

    /// What changed since `since` (a rev from an earlier answer). An unknown, too old or newer rev
    /// (the ring is short, a restart resets it) lists everything. Cheap: no view is built.
    pub fn changes(&mut self, since: &str, link: &str) -> R {
        let net = self.net_sig(link);
        if net != self.rev.net {
            self.rev.net = net;
            self.rev.bump("network");
        }
        let r = &self.rev;
        let dirty: Vec<&str> = match since.trim().parse::<u64>() {
            Ok(s) if s == r.n => vec![],
            Ok(s) if s < r.n && r.n - s <= r.ring.len() as u64 => {
                let mut seen = BTreeSet::new();
                r.ring.iter().filter(|(n, t)| *n > s && seen.insert(t.as_str())).map(|(_, t)| t.as_str()).collect()
            }
            _ => ALL.to_vec(),
        };
        Ok(json!({ "rev": r.n, "dirty": dirty }))
    }

    // ---- drafts and outbox ----

    pub fn draft_save(&mut self, key: &str, title: &str, text: &str) -> R {
        self.ob.set_draft(key.trim(), title, text, "", now_ms()).map_err(rej)?;
        self.commit()?;
        Ok(json!({}))
    }

    pub fn drafts_list(&mut self) -> R {
        let rows: Vec<Value> = self.ob.drafts().map(|d| json!({ "key": d.key, "title": d.title, "text": d.text, "at": d.at })).collect();
        Ok(json!({ "drafts": rows }))
    }

    pub fn outbox_list(&mut self) -> R {
        self.ob.tick(now_ms());
        self.commit()?;
        let rows: Vec<Value> = self
            .ob
            .entries()
            .iter()
            .map(|e| {
                let meta = serde_json::from_str::<Value>(&e.meta).unwrap_or(Value::Null);
                let kind = meta["k"].as_str().map(String::from);
                let (reason, retry_at, refused) = match &e.state {
                    State::Failed { reason, retry_at, refused } => (Some(reason.clone()), *retry_at, *refused),
                    _ => (None, None, false),
                };
                json!({
                    "key": e.key, "kind": kind, "state": state_name(&e.state), "title": e.title, "text": e.text,
                    "attempts": e.attempts, "error": reason, "retry_at": retry_at, "refused": refused,
                    "board": meta["b"], "thread": meta["t"], "parent": meta["p"],
                    "id": e.id.as_ref().map(|i| hex(i)), "created": e.created,
                })
            })
            .collect();
        Ok(json!({ "entries": rows }))
    }

    pub fn outbox_retry(&mut self, key: &str) -> R {
        self.ob.retry(key.trim()).map_err(rej)?;
        self.commit()?;
        Ok(json!({}))
    }

    /// A failed (or still mining) entry goes back to a draft.
    pub fn outbox_edit(&mut self, key: &str) -> R {
        self.ob.edit(key.trim(), now_ms()).map_err(rej)?;
        self.commit()?;
        Ok(json!({ "draft": key.trim() }))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::CairnCoreModule;
    use cairn_logic::pow::leading_zero_bits;
    use std::time::{Duration, Instant};

    fn floor(e: &Event, min: u8) -> bool {
        leading_zero_bits(&e.id) >= u32::from(min)
    }

    /// Only the board floor counts: mining takes no time.
    pub(crate) const FAST: Pow = Pow { bits: |_, min| min, check: floor };

    pub(crate) struct Dir(pub PathBuf);
    impl Dir {
        pub(crate) fn new(name: &str) -> Dir {
            let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            Dir(std::env::temp_dir().join(format!("cairn-forum-{name}-{}-{t}", std::process::id())))
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    pub(crate) fn open(d: &Dir) -> crate::Cairn {
        let c = crate::Cairn::default();
        install(&c.f, &d.0, FAST);
        c
    }

    pub(crate) fn j(s: String) -> Value {
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["ok"], true, "{s}");
        v
    }

    fn code(s: String) -> String {
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["ok"], false, "{s}");
        v["error"]["code"].as_str().unwrap().into()
    }

    /// Wait until nothing is mining.
    pub(crate) fn settle(c: &mut crate::Cairn) {
        let t = Instant::now();
        while j(c.outbox_list())["entries"].as_array().unwrap().iter().any(|e| e["state"] == "mining") {
            assert!(t.elapsed() < Duration::from_secs(10), "mining did not finish");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub(crate) fn who(mode: &str, name: &str, show_uid: bool) -> String {
        json!({ "mode": mode, "name": name, "show_uid": show_uid }).to_string()
    }

    /// An account, a board, and a thread by `Uid`. Returns (account, board, thread).
    pub(crate) fn setup(c: &mut crate::Cairn) -> (String, String, String) {
        let acct = j(c.account_create("Asha".into(), "per_board".into()))["account"]["id"].as_str().unwrap().to_string();
        j(c.board_create(acct.clone(), "General".into(), "Anything".into()));
        settle(c);
        let board = j(c.boards_list())["boards"][0]["id"].as_str().unwrap().to_string();
        j(c.thread_create(acct.clone(), board.clone(), "Hello".into(), "first post".into(), who("uid", "", false), String::new()));
        settle(c);
        let thread = j(c.board_view(board.clone()))["threads"][0]["id"].as_str().unwrap().to_string();
        (acct, board, thread)
    }

    fn changes(c: &mut crate::Cairn, since: &str) -> (String, Vec<String>) {
        let v = j(c.changes(since.into()));
        (v["rev"].to_string(), v["dirty"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect())
    }

    #[test]
    fn changes_lists_what_moved_since_a_rev_and_nothing_when_idle() {
        let d = Dir::new("changes");
        let mut c = open(&d);
        let (r0, _) = changes(&mut c, "");
        assert_eq!(changes(&mut c, &r0), (r0.clone(), vec![]));
        let (acct, board, thread) = setup(&mut c);
        let (r1, dirty) = changes(&mut c, &r0);
        assert!(r1.parse::<u64>().unwrap() > r0.parse::<u64>().unwrap());
        for t in ["boards", &format!("board:{board}"), &format!("thread:{thread}"), "outbox", "accounts"] {
            assert!(dirty.iter().any(|d| d == t), "{t} in {dirty:?}");
        }
        assert_eq!(changes(&mut c, &r1), (r1.clone(), vec![]));
        // A draft save alone marks only drafts.
        j(c.draft_save("k".into(), "".into(), "typing".into()));
        assert_eq!(changes(&mut c, &r1).1, ["drafts"]);
        let (r2, _) = changes(&mut c, &r1);
        j(c.reply_create(acct, board.clone(), thread.clone(), String::new(), "re".into(), who("uid", "", false), String::new()));
        settle(&mut c);
        let (r3, dirty) = changes(&mut c, &r2);
        assert!(dirty.contains(&"outbox".to_string()) && dirty.contains(&format!("thread:{thread}")), "{dirty:?}");
        assert_eq!(changes(&mut c, &r3).1, Vec::<String>::new());
    }

    #[test]
    fn an_old_or_unknown_rev_lists_everything_and_the_ring_is_bounded() {
        let d = Dir::new("ring");
        let mut c = open(&d);
        let (r0, _) = changes(&mut c, "");
        for i in 0..200u8 {
            j(c.mute(hex(&[i; 32])));
        }
        let (r1, dirty) = changes(&mut c, &r0);
        assert_eq!(dirty, ALL);
        assert_eq!(forum_ring_len(&c), RING);
        // Within the ring it is a precise list; a rev from the future (after a restart) is all.
        j(c.draft_save("k".into(), "".into(), "x".into()));
        assert_eq!(changes(&mut c, &r1).1, ["drafts"]);
        assert_eq!(changes(&mut c, "999999999").1, ALL);
        assert_eq!(changes(&mut c, "junk").1, ALL);
    }

    fn forum_ring_len(c: &crate::Cairn) -> usize {
        lock(&c.f).as_ref().unwrap().rev.ring.len()
    }

    #[test]
    fn posts_in_all_three_modes_show_the_right_author() {
        let d = Dir::new("modes");
        let mut c = open(&d);
        let (acct, board, thread) = setup(&mut c);
        for w in [who("uid", "", false), who("alias", "Moss", true), who("alias", "Fern", false), who("anonymous", "", false)] {
            j(c.reply_create(acct.clone(), board.clone(), thread.clone(), String::new(), "a reply".into(), w, String::new()));
        }
        settle(&mut c);
        let b = j(c.board_view(board.clone()));
        assert_eq!(b["board"]["name"], "General");
        assert_eq!(b["threads"][0]["title"], "Hello");
        assert_eq!(b["threads"][0]["replies"], 4);
        assert_eq!(b["threads"][0]["author"]["kind"], "uid");
        let t = j(c.thread_view(thread));
        assert_eq!(t["thread"]["reply_count"], 4);
        let a = |i: usize| t["replies"][i]["post"]["author"].clone();
        let mut kinds: Vec<(String, String)> = (0..4).map(|i| (a(i)["kind"].as_str().unwrap().into(), a(i)["label"].as_str().unwrap().into())).collect();
        kinds.sort();
        assert!(kinds.contains(&("anonymous".into(), "Anonymous".into())));
        assert!(kinds.contains(&("alias".into(), "Fern".into())));
        let moss = kinds.iter().find(|k| k.1.starts_with("Moss (")).expect("alias with uid shows the fingerprint");
        assert_eq!(moss.1.len(), "Moss (".len() + 12 + 1);
        // The root and the uid reply share one key (per board): the same fingerprint.
        let root = t["thread"]["post"]["author"]["fingerprint"].clone();
        assert!((0..4).any(|i| a(i)["kind"] == "uid" && a(i)["fingerprint"] == root));
        // Each post carries its outbox state.
        assert_eq!(t["thread"]["post"]["state"], "queued");
    }

    #[test]
    fn anonymous_posts_use_different_keys_and_none_is_the_uid_key() {
        let d = Dir::new("anon");
        let mut c = open(&d);
        let (acct, board, thread) = setup(&mut c);
        for _ in 0..3 {
            j(c.reply_create(acct.clone(), board.clone(), thread.clone(), String::new(), "x".into(), who("anonymous", "", false), String::new()));
        }
        j(c.reply_create(acct.clone(), board.clone(), thread.clone(), String::new(), "y".into(), who("uid", "", false), String::new()));
        settle(&mut c);
        let g = lock(&c.f);
        let f = g.as_ref().unwrap();
        let anon: Vec<Key> = f.replica.iter().filter(|e| matches!(e.u.body.who(), Some(Who::Anonymous))).map(|e| e.pubkey).collect();
        let uid: Key = f.replica.iter().find(|e| matches!(e.u.body, Body::Reply { who: Who::Uid, .. })).unwrap().pubkey;
        assert_eq!(anon.len(), 3);
        let mut u = anon.clone();
        u.sort();
        u.dedup();
        assert_eq!(u.len(), 3);
        assert!(!anon.contains(&uid));
    }

    #[test]
    fn restart_reloads_accounts_posts_drafts_and_mutes() {
        let d = Dir::new("restart");
        let (acct, board, thread);
        {
            let mut c = open(&d);
            (acct, board, thread) = setup(&mut c);
            j(c.reply_create(acct.clone(), board.clone(), thread.clone(), String::new(), "kept".into(), who("alias", "Moss", true), String::new()));
            settle(&mut c);
            j(c.draft_save("d1".into(), "A title".into(), "half written".into()));
            j(c.account_rotate(acct.clone()));
        }
        let mut c = open(&d);
        assert_eq!(j(c.accounts_list())["accounts"][0]["epoch"], 1);
        assert_eq!(j(c.boards_list())["boards"][0]["threads"], 1);
        let t = j(c.thread_view(thread.clone()));
        assert_eq!(t["replies"][0]["post"]["text"], "kept");
        assert_eq!(j(c.drafts_list())["drafts"][0]["text"], "half written");
        assert_eq!(j(c.drafts_list())["drafts"][0]["title"], "A title");
        let ob = j(c.outbox_list());
        assert_eq!(ob["entries"].as_array().unwrap().len(), 3);
        assert!(ob["entries"].as_array().unwrap().iter().any(|e| e["kind"] == "reply" && e["thread"] == thread && e["board"] == board));
        // Still able to post (the account and the clock came back).
        j(c.reply_create(acct, board, thread.clone(), String::new(), "again".into(), who("uid", "", false), String::new()));
        settle(&mut c);
        assert_eq!(j(c.thread_view(thread))["thread"]["reply_count"], 2);
    }

    #[test]
    fn mute_hides_text_and_survives_restart() {
        let d = Dir::new("mute");
        let (board, thread);
        {
            let mut c = open(&d);
            let (acct, b, t) = setup(&mut c);
            (board, thread) = (b, t);
            j(c.reply_create(acct, board.clone(), thread.clone(), String::new(), "loud".into(), who("alias", "Moss", true), String::new()));
            settle(&mut c);
            let key = j(c.thread_view(thread.clone()))["replies"][0]["post"]["author"]["key"].as_str().unwrap().to_string();
            j(c.mute(key));
            assert_eq!(j(c.thread_view(thread.clone()))["replies"][0]["post"]["text"], "");
        }
        let mut c = open(&d);
        let t = j(c.thread_view(thread));
        assert_eq!(t["replies"][0]["post"]["muted"], true);
        assert_eq!(t["replies"][0]["post"]["text"], "");
    }

    #[test]
    fn edit_and_retract_own_posts_only() {
        let d = Dir::new("edit");
        let mut c = open(&d);
        let (acct, board, thread) = setup(&mut c);
        let other = j(c.account_create("Bo".into(), "never".into()))["account"]["id"].as_str().unwrap().to_string();
        j(c.reply_create(acct.clone(), board.clone(), thread.clone(), String::new(), "r1".into(), who("alias", "Fern", false), String::new()));
        j(c.reply_create(acct.clone(), board.clone(), thread.clone(), String::new(), "anon".into(), who("anonymous", "", false), String::new()));
        settle(&mut c);
        let t = j(c.thread_view(thread.clone()));
        let id_of = |text: &str| t["replies"].as_array().unwrap().iter().find(|r| r["post"]["text"] == text).unwrap()["post"]["id"].as_str().unwrap().to_string();
        let root = t["thread"]["post"]["id"].as_str().unwrap().to_string();
        assert_eq!(code(c.edit(other.clone(), board.clone(), id_of("r1"), "hijack".into())), "invalid");
        assert_eq!(code(c.edit(acct.clone(), board.clone(), id_of("anon"), "mine?".into())), "invalid");
        j(c.edit(acct.clone(), board.clone(), id_of("r1"), "r1 fixed".into()));
        j(c.edit(acct.clone(), board.clone(), root.clone(), "root fixed".into()));
        assert_eq!(code(c.edit(acct.clone(), "00".repeat(32), root.clone(), "wrong board".into())), "not_found");
        j(c.retract(acct.clone(), board.clone(), id_of("r1")));
        settle(&mut c);
        let t = j(c.thread_view(thread));
        assert_eq!(t["thread"]["post"]["text"], "root fixed");
        assert_eq!(t["thread"]["post"]["edited"], true);
        let r1 = t["replies"].as_array().unwrap().iter().find(|r| r["post"]["id"] == id_of("r1")).unwrap();
        assert_eq!(r1["post"]["retracted"], true);
    }

    #[test]
    fn mine_marks_own_posts_even_anonymous_and_survives_restart() {
        let d = Dir::new("mine");
        let (board, thread);
        {
            let mut c = open(&d);
            let (acct, b, t) = setup(&mut c);
            (board, thread) = (b, t);
            j(c.reply_create(acct, board.clone(), thread.clone(), String::new(), "anon".into(), who("anonymous", "", false), String::new()));
            settle(&mut c);
        }
        let mut c = open(&d);
        let t = j(c.thread_view(thread));
        assert_eq!(t["replies"][0]["post"]["mine"], true);
        assert_eq!(t["thread"]["post"]["mine"], true);
        assert_eq!(j(c.board_view(board.clone()))["threads"][0]["mine"], true);
        // A post of someone else (same replica, not in our set) is not ours.
        let mut g = lock(&c.f);
        g.as_mut().unwrap().mine.clear();
        drop(g);
        assert_eq!(j(c.board_view(board))["threads"][0]["mine"], false);
    }

    #[test]
    fn a_draft_id_makes_one_post_and_clears_the_draft() {
        let d = Dir::new("draftid");
        let mut c = open(&d);
        let (acct, board, thread) = setup(&mut c);
        j(c.draft_save("d1".into(), "".into(), "typed".into()));
        let uid = who("uid", "", false);
        let a = j(c.reply_create(acct.clone(), board.clone(), thread.clone(), String::new(), "typed".into(), uid.clone(), "d1".into()));
        let b = j(c.reply_create(acct, board, thread.clone(), String::new(), "typed".into(), uid, "d1".into()));
        assert_eq!(a["local_id"], "d1");
        assert_eq!(b["local_id"], "d1");
        settle(&mut c);
        assert_eq!(j(c.thread_view(thread))["thread"]["reply_count"], 1);
        assert!(j(c.drafts_list())["drafts"].as_array().unwrap().is_empty());
    }

    #[test]
    fn the_board_creator_is_a_moderator() {
        let d = Dir::new("mods");
        let mut c = open(&d);
        let (_, board, _) = setup(&mut c);
        let b = j(c.board_view(board));
        assert_eq!(b["board"]["mods"].as_array().unwrap().len(), 1);
        assert_eq!(b["board"]["mods"][0].as_str().unwrap()[..12], *b["board"]["creator"].as_str().unwrap());
    }

    #[test]
    fn backup_roundtrip_into_a_fresh_data_dir() {
        let (a, b) = (Dir::new("bk-a"), Dir::new("bk-b"));
        let mut one = open(&a);
        let acct = j(one.account_create("Asha".into(), "time:7".into()))["account"]["id"].as_str().unwrap().to_string();
        j(one.account_rotate(acct.clone()));
        assert_eq!(code(one.backup_export("short".into())), "invalid");
        let blob = j(one.backup_export("correct horse".into()))["blob"].as_str().unwrap().to_string();
        let mut two = open(&b);
        assert_eq!(code(two.backup_export("correct horse".into())), "invalid"); // nothing to back up
        assert_eq!(code(two.backup_import(blob.clone(), "wrong password".into())), "invalid");
        assert_eq!(code(two.backup_import("nonsense".into(), "correct horse".into())), "invalid");
        assert_eq!(j(two.backup_import(blob, "correct horse".into()))["imported"], 1);
        let a2 = &j(two.accounts_list())["accounts"][0];
        assert_eq!((a2["id"].clone(), a2["epoch"].clone(), a2["policy"].clone()), (json!(acct), json!(1), json!("time:7")));
    }

    #[test]
    fn invalid_input_is_an_invalid_error() {
        let d = Dir::new("bad");
        let mut c = open(&d);
        let (acct, board, thread) = setup(&mut c);
        let uid = who("uid", "", false);
        assert_eq!(code(c.account_create("  ".into(), "never".into())), "invalid");
        assert_eq!(code(c.account_create("x".into(), "sometimes".into())), "invalid");
        assert_eq!(code(c.board_create(acct.clone(), "".into(), "d".into())), "invalid");
        assert_eq!(code(c.board_view("zz".into())), "invalid");
        assert_eq!(code(c.board_view("00".repeat(32))), "not_found");
        assert_eq!(code(c.thread_view("00".repeat(32))), "not_found");
        assert_eq!(code(c.thread_create(acct.clone(), board.clone(), " ".into(), "t".into(), uid.clone(), String::new())), "invalid");
        assert_eq!(code(c.thread_create(acct.clone(), board.clone(), "t".into(), " ".into(), uid.clone(), String::new())), "invalid");
        assert_eq!(code(c.thread_create(acct.clone(), board.clone(), "t".into(), "x".repeat(MAX_TEXT + 1), uid.clone(), String::new())), "invalid");
        assert_eq!(code(c.thread_create(acct.clone(), board.clone(), "t".into(), "x".into(), "not json".into(), String::new())), "invalid");
        assert_eq!(code(c.thread_create(acct.clone(), board.clone(), "t".into(), "x".into(), who("robot", "", false), String::new())), "invalid");
        assert_eq!(code(c.thread_create(acct.clone(), board.clone(), "t".into(), "x".into(), who("alias", "", false), String::new())), "invalid");
        assert_eq!(code(c.thread_create("nobody".into(), board.clone(), "t".into(), "x".into(), uid.clone(), String::new())), "not_found");
        assert_eq!(code(c.thread_create(acct.clone(), "00".repeat(32), "t".into(), "x".into(), uid.clone(), String::new())), "not_found");
        assert_eq!(code(c.reply_create(acct.clone(), board.clone(), board.clone(), String::new(), "x".into(), uid.clone(), String::new())), "not_found");
        assert_eq!(code(c.reply_create(acct, board, thread, "xyz".into(), "x".into(), uid, String::new())), "invalid");
        assert_eq!(code(c.outbox_retry("nope".into())), "not_found");
        assert_eq!(code(c.mute("short".into())), "invalid");
        // Nothing invalid reached the outbox: the board and the first thread only.
        assert_eq!(j(c.outbox_list())["entries"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_stopped_mining_entry_is_mined_again_after_restart() {
        let d = Dir::new("resume");
        let (acct, board);
        {
            let mut c = open(&d);
            let (a, b, _) = setup(&mut c);
            (acct, board) = (a, b);
        }
        // Simulate a stop mid-mining: submit through the outbox only, with no worker.
        {
            let mut fo = Forum::open(&d.0, FAST).unwrap();
            let m = json!({ "k": "thread", "a": acct, "b": board, "w": { "mode": "anonymous" }, "h": (now_ms() + 1) << 16 });
            fo.ob.set_draft("p1", "Late", "mined after restart", &m.to_string(), 0).unwrap();
            fo.ob.submit("p1", 0).unwrap();
            fo.commit().unwrap();
        }
        let mut c = open(&d);
        settle(&mut c);
        let v = j(c.board_view(board));
        assert_eq!(v["threads"].as_array().unwrap().len(), 2);
    }
}
