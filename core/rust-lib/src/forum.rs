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
use cairn_logic::search::Index;
use cairn_logic::unread::ReadState;
use cairn_logic::replica::{PowCheck, Replica};
use cairn_logic::{err_json, pow, Zeroizing};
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

fn locked() -> E {
    ("locked", "the app is locked, enter your passphrase first".into())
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
const ALL: [&str; 8] = ["boards", "board:*", "thread:*", "outbox", "accounts", "network", "drafts", "prefs"];

impl Rev {
    fn bump(&mut self, tag: impl Into<String>) {
        self.n += 1;
        self.ring.push_back((self.n, tag.into()));
        if self.ring.len() > RING {
            self.ring.pop_front();
        }
    }
}

/// Small UI preferences, kept on this device (`prefs.json`). Unknown keys in a file or a patch are ignored.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Prefs {
    /// `dark`, `light` or `system`.
    theme: String,
    reduce_motion: bool,
    /// Board id -> the last `who.mode` used there.
    last_modes: BTreeMap<String, String>,
    rail_collapsed: bool,
    /// Volunteer history node (D8): download and keep every announced snapshot. Off by default.
    history_node: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { theme: "system".into(), reduce_motion: false, last_modes: BTreeMap::new(), rail_collapsed: false, history_node: false }
    }
}

const MAX_LAST_MODES: usize = 64;

impl Prefs {
    fn json(&self) -> Value {
        json!({ "theme": self.theme, "reduce_motion": self.reduce_motion, "last_modes": self.last_modes, "rail_collapsed": self.rail_collapsed, "history_node": self.history_node })
    }

    /// Merges a patch: only the keys present change, unknown keys are ignored, a wrong type or value is
    /// `invalid`. In `last_modes` an empty mode removes the board's entry.
    fn patched(&self, v: &Value) -> Result<Prefs, E> {
        let Some(o) = v.as_object() else { return invalid("prefs is a JSON object") };
        let mut p = self.clone();
        if let Some(t) = o.get("theme") {
            match t.as_str() {
                Some(t @ ("dark" | "light" | "system")) => p.theme = t.into(),
                _ => return invalid("theme is dark, light or system"),
            }
        }
        for (k, dst) in [("reduce_motion", &mut p.reduce_motion), ("rail_collapsed", &mut p.rail_collapsed), ("history_node", &mut p.history_node)] {
            if let Some(b) = o.get(k) {
                *dst = b.as_bool().map_or_else(|| invalid(format!("{k} is true or false")), Ok)?;
            }
        }
        if let Some(m) = o.get("last_modes") {
            let Some(m) = m.as_object() else { return invalid("last_modes is an object") };
            for (b, mode) in m {
                match mode.as_str() {
                    Some("") => {
                        p.last_modes.remove(b);
                    }
                    Some(mode @ ("uid" | "alias" | "anonymous")) if b.len() <= 64 => {
                        p.last_modes.insert(b.clone(), mode.into());
                    }
                    _ => return invalid("last_modes maps a board id to uid, alias or anonymous"),
                }
            }
            // ponytail: past the cap the smallest board ids go first, an LRU if anyone has that many boards.
            while p.last_modes.len() > MAX_LAST_MODES {
                p.last_modes.pop_first();
            }
        }
        Ok(p)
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
    /// A passphrase lock seals `accounts.json`. `locked`: the file is sealed and not opened, so `accts` is empty.
    /// `pass`: the lock is on and open, kept to reseal on each save (this is the secret in memory while unlocked).
    locked: bool,
    pass: Option<Zeroizing<String>>,
    /// Ids of events we authored, anonymous ones included (their one-time key is gone). Persisted.
    mine: BTreeSet<Id>,
    prefs: Prefs,
    /// Per-device read marks (`read.json`).
    read: ReadState,
    /// Local search index, and the `rev` it was last synced at.
    search: Index,
    search_rev: Option<u64>,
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
            let name = event::clean_alias(v["name"].as_str().unwrap_or(""));
            if name.is_empty() || name.len() > MAX_ALIAS {
                return invalid(format!("an alias is 1 to {MAX_ALIAS} bytes"));
            }
            if let Some(why) = event::alias_problem(&name) {
                return invalid(why);
            }
            Ok(Who::Alias { name, show_uid: v["show_uid"].as_bool().unwrap_or(false) })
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
            "kind": "alias", "name": event::clean_alias(name), "key": uid.map(|k| hex(&k)), "fingerprint": uid.map(|k| fp(&k)),
            "label": uid.map_or_else(|| event::clean_alias(name), |k| format!("{} ({})", event::clean_alias(name), fp(&k))),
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
        let (accts, locked) = match std::fs::read(dir.join("accounts.json")) {
            Ok(b) if backup::is_sealed_store(&b) => (vec![], true),
            Ok(b) => (serde_json::from_slice(&b).map_err(std::io::Error::other)?, false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (vec![], false),
            Err(e) => return Err(e),
        };
        let mine = match std::fs::read(dir.join("mine.json")) {
            Ok(b) => serde_json::from_slice(&b).map_err(std::io::Error::other)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeSet::new(),
            Err(e) => return Err(e),
        };
        let mut hlc = Hlc::default();
        replica.iter().for_each(|e| hlc.observe(e.u.hlc));
        let mut f = Forum { dir: dir.into(), pow, replica, log, local: persist::load_local(dir), ob, jr, accts, locked, pass: None, mine, prefs: std::fs::read(dir.join("prefs.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).and_then(|v| Prefs::default().patched(&v).ok()).unwrap_or_default(), read: std::fs::read(dir.join("read.json")).map(|b| ReadState::load(&b)).unwrap_or_default(), search: Index::default(), search_rev: None, hlc, net: crate::net::Net::new(dir, now_ms()), jobs: vec![], rev: Rev::default() };
        (f.rev.rlen, f.rev.ob, f.rev.dr) = (f.replica.len(), f.ob_sig(), f.draft_sig());
        f.net.set_fresh(f.replica.is_empty());
        Ok(f)
    }

    /// Entries left `Mining` by a restart get their job again. One that cannot be rebuilt goes back to a draft.
    fn resume(&mut self) {
        if self.locked {
            return; // no keys yet: `unlock` calls this again
        }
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

    /// Plain JSON, or one sealed line when a passphrase lock is on. Never writes while locked (`accts` is empty then).
    fn save_accounts(&self) -> Result<(), E> {
        self.need_open()?;
        let b = match &self.pass {
            Some(p) => backup::seal_store(&self.accts, p).or_else(invalid)?.into_bytes(),
            None => serde_json::to_vec(&self.accts).map_err(internal)?,
        };
        persist::write_atomic(&self.dir.join("accounts.json"), &b).map_err(internal)
    }

    fn need_open(&self) -> Result<(), E> {
        if self.locked { Err(locked()) } else { Ok(()) }
    }

    fn account(&self, id: &str) -> Result<&Account, E> {
        self.need_open()?;
        self.accts.iter().find(|a| acct_id(a) == id.trim()).map_or(Err(("not_found", "no such account".into())), Ok)
    }

    // ---- accounts ----

    pub fn accounts_list(&mut self) -> R {
        self.need_open()?;
        Ok(json!({ "accounts": self.accts.iter().map(acct_json).collect::<Vec<_>>() }))
    }

    pub fn account_create(&mut self, name: &str, policy: &str) -> R {
        self.need_open()?;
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
        self.need_open()?;
        let i = self.accts.iter().position(|a| acct_id(a) == id.trim()).ok_or(("not_found", "no such account".to_string()))?;
        self.accts[i].rotate();
        self.save_accounts()?;
        self.rev.bump("accounts");
        Ok(json!({ "account": acct_json(&self.accts[i]) }))
    }

    pub fn backup_export(&mut self, password: &str) -> R {
        self.need_open()?;
        Ok(json!({ "blob": backup::export(&self.accts, password).or_else(invalid)? }))
    }

    /// Merge: an account already here (same id) keeps the higher epoch. Nothing is removed.
    pub fn backup_import(&mut self, blob: &str, password: &str) -> R {
        self.need_open()?;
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

    // ---- passphrase lock (optional, off by default) ----

    fn lock_state(&self) -> Value {
        json!({ "locked": self.locked, "has_lock": self.locked || self.pass.is_some() })
    }

    /// Open the sealed file with `pass`. Only reads, so a wrong passphrase leaves the file as it was.
    fn read_store(&self, pass: &str) -> Result<Vec<Account>, E> {
        let raw = std::fs::read_to_string(self.dir.join("accounts.json")).map_err(internal)?;
        backup::open_store(&raw, pass).map_err(|_| ("wrong_passphrase", "wrong passphrase".into()))
    }

    /// Seal `accounts.json` under `pass`. The app stays open until `lock_now` or a restart.
    pub fn lock_set(&mut self, pass: &str) -> R {
        self.need_open()?;
        if self.pass.is_some() {
            return invalid("a passphrase is already set, clear it first");
        }
        let b = backup::seal_store(&self.accts, pass).or_else(invalid)?;
        persist::write_atomic(&self.dir.join("accounts.json"), b.as_bytes()).map_err(internal)?;
        self.pass = Some(Zeroizing::new(pass.to_string()));
        self.rev.bump("accounts");
        Ok(self.lock_state())
    }

    /// Back to the plain file. Works when locked too (it opens the app).
    pub fn lock_clear(&mut self, pass: &str) -> R {
        if !self.locked && self.pass.is_none() {
            return invalid("no passphrase is set");
        }
        let accts = self.read_store(pass)?;
        let b = serde_json::to_vec(&accts).map_err(internal)?;
        persist::write_atomic(&self.dir.join("accounts.json"), &b).map_err(internal)?;
        self.accts = accts;
        self.pass = None;
        let was_locked = std::mem::replace(&mut self.locked, false);
        self.rev.bump("accounts");
        if was_locked {
            self.resume();
        }
        Ok(self.lock_state())
    }

    pub fn unlock(&mut self, pass: &str) -> R {
        if self.locked {
            self.accts = self.read_store(pass)?;
            self.pass = Some(Zeroizing::new(pass.to_string()));
            self.locked = false;
            self.rev.bump("accounts");
            self.resume(); // posts that were mining when the app stopped
        }
        Ok(self.lock_state())
    }

    /// Drop the seeds and the passphrase from memory (their buffers zero on drop). A post already being
    /// mined keeps its one signing key until it is done.
    pub fn lock_now(&mut self) -> R {
        if self.pass.is_none() {
            return if self.locked { Ok(self.lock_state()) } else { invalid("no passphrase is set") };
        }
        self.accts = Vec::new();
        self.pass = None;
        self.locked = true;
        self.rev.bump("accounts");
        Ok(self.lock_state())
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
                "unread": self.board_unread(b),
            }))
            .collect();
        Ok(json!({ "boards": rows }))
    }

    /// Unread posts in a board, all its threads together.
    fn board_unread(&self, b: &cairn_logic::reducer::BoardView) -> usize {
        let bid = hex(&b.id);
        b.threads.iter().map(|t| self.read.unread(t, &hex(&t.id), &bid, &self.mine).total()).sum()
    }

    pub fn board_view(&mut self, board: &str) -> R {
        let id = id_arg(board, "board")?;
        let v = view(&self.replica, &self.local);
        let b = v.boards.iter().find(|b| b.id == id).ok_or(("not_found", "no such board".to_string()))?;
        let st = self.states();
        let threads: Vec<Value> = b
            .active()
            .iter()
            .map(|t| {
                let u = self.read.unread(t, &hex(&t.id), &hex(&b.id), &self.mine);
                json!({
                    "id": hex(&t.id), "title": t.title, "author": author_json(&t.post.author),
                    "preview": cut(&t.post.text, PREVIEW), "replies": t.replies.len(),
                    "created_ms": hlc::ms(t.post.hlc), "last_ms": hlc::ms(t.last_hlc),
                    "retracted": t.post.retracted, "muted": t.post.muted, "mod_hidden": t.post.mod_hidden,
                    "state": st.get(&t.id), "mine": self.mine.contains(&t.id),
                    "unread": u.replies, "new": u.new,
                })
            })
            .collect();
        Ok(json!({
            "board": {
                "id": hex(&b.id), "name": b.name, "description": b.description, "min_pow": b.min_pow,
                "creator": fp(&b.creator), "mods": b.mods.iter().map(|k| hex(k)).collect::<Vec<_>>(),
                "created_ms": hlc::ms(b.hlc), "last_ms": hlc::ms(b.last_hlc), "unread": self.board_unread(b),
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
        let first = self.read.unread(t, &hex(&t.id), &hex(&b.id), &self.mine).first;
        Ok(json!({
            "board": { "id": hex(&b.id), "name": b.name },
            "thread": { "id": hex(&t.id), "title": t.title, "post": post(&t.post), "last_ms": hlc::ms(t.last_hlc), "reply_count": t.replies.len() },
            "replies": replies,
            "first_unread": first.map(|p| hex(&p)),
        }))
    }

    /// Marks a thread read up to its newest post, or a whole board up to its newest. Own posts never count as unread
    /// anyway. Only a mark that moves is saved and tagged: `boards`, the board, and the thread (every thread of a board).
    pub fn mark_read(&mut self, kind: &str, id: &str) -> R {
        let id = id_arg(id, "id")?;
        let v = view(&self.replica, &self.local);
        let tags = match kind.trim() {
            "thread" => {
                let (b, t) = v.boards.iter().find_map(|b| b.threads.iter().find(|t| t.id == id).map(|t| (b, t))).ok_or(("not_found", "no such thread".to_string()))?;
                self.read.mark_thread(&hex(&id), t.last_hlc).then(|| vec![format!("board:{}", hex(&b.id)), format!("thread:{}", hex(&id))])
            }
            "board" => {
                let b = v.boards.iter().find(|b| b.id == id).ok_or(("not_found", "no such board".to_string()))?;
                self.read.mark_board(&hex(&id), b.last_hlc).then(|| std::iter::once(format!("board:{}", hex(&id))).chain(b.threads.iter().map(|t| format!("thread:{}", hex(&t.id)))).collect())
            }
            _ => return invalid("kind is thread or board"),
        };
        if let Some(tags) = tags {
            persist::write_atomic(&self.dir.join("read.json"), &self.read.to_bytes()).map_err(internal)?;
            self.rev.bump("boards");
            tags.into_iter().for_each(|t| self.rev.bump(t));
        }
        Ok(json!({}))
    }

    /// Local search (`board` may be empty for all). The index follows the views: it is brought up to date here
    /// when anything changed since the last search, so an edit, retract, hide or mute shows at once.
    pub fn search(&mut self, query: &str, board: &str) -> R {
        let board = if board.trim().is_empty() { None } else { Some(id_arg(board, "board")?) };
        self.sync();
        if self.search_rev != Some(self.rev.n) {
            let v = view(&self.replica, &self.local);
            self.search.sync(&v, &|a| author_json(a)["label"].as_str().unwrap_or_default().to_string());
            self.search_rev = Some(self.rev.n);
        }
        let results: Vec<Value> = self
            .search
            .search(query, board.as_ref())
            .into_iter()
            .map(|h| json!({
                "kind": if h.root { "thread" } else { "post" }, "board": hex(&h.board), "thread": hex(&h.thread), "post": hex(&h.id),
                "snippet": { "text": h.snippet, "matches": h.matches }, "author": h.author, "ms": hlc::ms(h.hlc),
            }))
            .collect();
        Ok(json!({ "results": results }))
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

    /// Takes a key off the local mute list. Not an error if it was not there.
    pub fn unmute(&mut self, key: &str) -> R {
        let k = id_arg(key, "key")?;
        if self.local.muted.remove(&k) {
            persist::save_local(&self.dir, &self.local).map_err(internal)?;
            self.touch_views();
        }
        Ok(json!({}))
    }

    /// `{"mutes":[{key,fingerprint,label}]}`: the label is the name the key posted under when we hold a post of it.
    pub fn mutes_list(&mut self) -> R {
        let rows: Vec<Value> = self
            .local
            .muted
            .iter()
            .map(|k| {
                let name = self.replica.iter().filter(|e| e.pubkey == *k).find_map(|e| match &e.u.body {
                    Body::Thread { who: Who::Alias { name, show_uid: true }, .. } | Body::Reply { who: Who::Alias { name, show_uid: true }, .. } => Some(name.clone()),
                    _ => None,
                });
                let label = name.map_or_else(|| format!("uid {}", fp(k)), |n| format!("{n} ({})", fp(k)));
                json!({ "key": hex(k), "fingerprint": fp(k), "label": label })
            })
            .collect();
        Ok(json!({ "mutes": rows }))
    }

    pub(crate) fn history_node(&self) -> bool {
        self.prefs.history_node
    }

    pub fn prefs_get(&mut self) -> R {
        Ok(json!({ "prefs": self.prefs.json() }))
    }

    /// Merges a patch (see `Prefs::patched`) and saves it. The file is capped by its fields: a small object.
    pub fn prefs_set(&mut self, patch: &str) -> R {
        let v: Value = serde_json::from_str(patch).or_else(|_| invalid("prefs is not JSON"))?;
        let p = self.prefs.patched(&v)?;
        if p != self.prefs {
            persist::write_atomic(&self.dir.join("prefs.json"), p.json().to_string().as_bytes()).map_err(internal)?;
            self.prefs = p;
            self.rev.bump("prefs");
        }
        Ok(json!({ "prefs": self.prefs.json() }))
    }

    /// What readers will see for the next post of `account` on `board` (empty board: a new board) as `who`
    /// (a `who` JSON object, or just `uid`, `alias`, `anonymous`). The key comes from the same `signer` that
    /// signs the post, so it is the real one. A thread's first post has no thread id yet, so `per_thread`
    /// shows the board key, as the post will.
    pub fn identity_preview(&mut self, account: &str, board: &str, who_mode: &str) -> R {
        let who = match serde_json::from_str::<Value>(who_mode) {
            Ok(v) if v.is_object() => who_arg(&v)?,
            _ => match who_mode.trim() {
                "uid" => Who::Uid,
                "alias" => Who::Alias { name: String::new(), show_uid: false },
                "anonymous" => Who::Anonymous,
                _ => return invalid("who is uid, alias or anonymous"),
            },
        };
        let a = self.account(account)?;
        let board = if board.trim().is_empty() { ZERO } else { id_arg(board, "board")? };
        let key = match who {
            Who::Anonymous | Who::Alias { show_uid: false, .. } => None,
            _ => Some(Self::signer(a, &who, &board, None).verifying_key().to_bytes()),
        };
        let rotates = key.map(|_| match a.policy {
            Policy::Never => "never",
            Policy::PerBoard => "per_board",
            Policy::PerThread => "per_thread",
            Policy::TimeBased(_) => "time",
        });
        let (kind, label, note) = match (&who, rotates) {
            (Who::Anonymous, _) => ("anonymous", "Anonymous".to_string(), "anonymous".to_string()),
            (Who::Alias { name, .. }, None) => ("alias", name.clone(), "alias".to_string()),
            (Who::Alias { name, .. }, Some(r)) => ("alias", format!("{name} ({})", fp(&key.unwrap_or_default())), format!("alias_uid_{r}")),
            (_, r) => ("uid", format!("uid {}", fp(&key.unwrap_or_default())), format!("uid_{}", r.unwrap_or("never"))),
        };
        Ok(json!({ "kind": kind, "label": label, "fingerprint": key.map(|k| fp(&k)), "rotates": rotates, "note_key": note }))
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
        Ok(json!({ "rev": r.n, "dirty": dirty, "locked": self.locked, "has_lock": self.locked || self.pass.is_some() }))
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

    /// Throws away an unsent entry (failed, refused, mining, or sending past the resend window; never a
    /// sent one). Its local copy goes too, so a refused board or thread leaves the views and the
    /// "mine" mark.
    pub fn outbox_discard(&mut self, key: &str) -> R {
        let e = self.ob.discard(key.trim(), now_ms()).map_err(rej)?;
        if let Some(id) = e.id {
            if self.replica.remove(&id) {
                self.log = persist::rewrite(&self.dir, &self.replica).map_err(internal)?;
            }
            if self.mine.remove(&id) {
                let _ = serde_json::to_vec(&self.mine).map(|b| persist::write_atomic(&self.dir.join("mine.json"), &b));
            }
        }
        self.commit()?;
        let meta = serde_json::from_str::<Value>(&e.meta).unwrap_or(Value::Null);
        let board = match (meta["k"].as_str(), e.id) {
            (Some("board"), Some(id)) => Some(hex(&id)),
            _ => meta["b"].as_str().map(String::from),
        };
        ["boards", "outbox"].iter().for_each(|t| self.rev.bump(*t));
        if let Some(b) = board {
            self.rev.bump(format!("board:{b}"));
        }
        if let Some(t) = meta["t"].as_str().map(String::from).or_else(|| (meta["k"] == "thread").then(|| e.id.map(|i| hex(&i))).flatten()) {
            self.rev.bump(format!("thread:{t}"));
        }
        self.rev.rlen = self.replica.len();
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
    fn alias_with_bidi_or_control_characters_is_stored_clean() {
        let d = Dir::new("alias_clean");
        let mut c = open(&d);
        let (acct, board, _) = setup(&mut c);
        j(c.thread_create(acct, board.clone(), "t".into(), "x".into(), who("alias", "\u{202E}Mo\u{7}ss ", false), String::new()));
        settle(&mut c);
        let threads = j(c.board_view(board))["threads"].clone();
        let t = threads.as_array().unwrap().iter().find(|t| t["title"] == "t").unwrap();
        assert_eq!(t["author"]["name"], "Moss");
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

    /// Pretend a post came from someone else: this device no longer lists it as its own.
    fn as_other(c: &crate::Cairn, id: &str) {
        lock(&c.f).as_mut().unwrap().mine.remove(&unhex(id).unwrap());
    }

    fn first_thread(c: &mut crate::Cairn, board: &str) -> Value {
        j(c.board_view(board.into()))["threads"][0].clone()
    }

    #[test]
    fn unread_counts_others_posts_only_and_marks_are_per_device() {
        let d = Dir::new("unread");
        let (board, thread, reply);
        {
            let mut c = open(&d);
            let (acct, b, t) = setup(&mut c);
            (board, thread) = (b, t);
            let unread = |c: &mut crate::Cairn| (first_thread(c, &board)["unread"].clone(), first_thread(c, &board)["new"].clone(), j(c.boards_list())["boards"][0]["unread"].clone(), j(c.thread_view(thread.clone()))["first_unread"].clone());
            assert_eq!(unread(&mut c), (json!(0), json!(false), json!(0), Value::Null), "own posts never count");
            as_other(&c, &thread); // the first post is someone else's, never opened
            assert_eq!(unread(&mut c), (json!(0), json!(true), json!(1), json!(thread)));
            assert_eq!(j(c.board_view(board.clone()))["board"]["unread"], 1);
            let (r0, _) = changes(&mut c, "");
            j(c.mark_read("thread".into(), thread.clone()));
            let (_, dirty) = changes(&mut c, &r0);
            for t in ["boards", &format!("board:{board}"), &format!("thread:{thread}")] {
                assert!(dirty.iter().any(|d| d == t), "{t} in {dirty:?}");
            }
            assert_eq!(unread(&mut c), (json!(0), json!(false), json!(0), Value::Null));
            let (r1, _) = changes(&mut c, "");
            j(c.mark_read("thread".into(), thread.clone())); // nothing moved: nothing dirty
            assert_eq!(changes(&mut c, &r1).1, Vec::<String>::new());
            // a reply by this device does not count; by someone else it does
            j(c.reply_create(acct, board.clone(), thread.clone(), String::new(), "re".into(), who("uid", "", false), String::new()));
            settle(&mut c);
            assert_eq!(unread(&mut c), (json!(0), json!(false), json!(0), Value::Null));
            reply = j(c.thread_view(thread.clone()))["replies"][0]["post"]["id"].as_str().unwrap().to_string();
            as_other(&c, &reply);
            assert_eq!(unread(&mut c), (json!(1), json!(false), json!(1), json!(reply)));
            // marking the board reads everything in it, and tags every thread
            let (r2, _) = changes(&mut c, "");
            j(c.mark_read("board".into(), board.clone()));
            assert!(changes(&mut c, &r2).1.contains(&format!("thread:{thread}")));
            assert_eq!(unread(&mut c), (json!(0), json!(false), json!(0), Value::Null));
            assert_eq!(code(c.mark_read("shelf".into(), board.clone())), "invalid");
            assert_eq!(code(c.mark_read("thread".into(), "ab".repeat(32))), "not_found");
            assert_eq!(code(c.mark_read("board".into(), "nope".into())), "invalid");
        }
        // The marks survive a restart (and read.json is its own file, 0600 like the others).
        let mut c = open(&d);
        as_other(&c, &reply);
        assert_eq!(j(c.thread_view(thread.clone()))["first_unread"], Value::Null);
        assert_eq!(j(c.boards_list())["boards"][0]["unread"], 0);
        assert!(d.0.join("read.json").exists());
    }

    #[test]
    fn search_follows_edits_retracts_and_mutes_and_hides_anonymous_keys() {
        let d = Dir::new("search");
        let mut c = open(&d);
        let (acct, board, thread) = setup(&mut c);
        let found = |c: &mut crate::Cairn, q: &str, b: &str| j(c.search(q.into(), b.into()))["results"].as_array().unwrap().clone();
        let r = found(&mut c, "hel", "");
        assert_eq!(r.len(), 1); // the thread, by its title
        assert!(r.iter().any(|h| h["kind"] == "thread" && h["post"] == json!(thread) && h["thread"] == json!(thread) && h["board"] == json!(board)));
        assert_eq!(found(&mut c, "first post", &board).len(), 1);
        assert!(found(&mut c, "first", &"cd".repeat(32)).is_empty());
        assert_eq!(code(c.search("x".into(), "nope".into())), "invalid");
        for (w, text) in [(who("alias", "Moss", true), "cairn stones"), (who("anonymous", "", false), "secret cairn")] {
            j(c.reply_create(acct.clone(), board.clone(), thread.clone(), String::new(), text.into(), w, String::new()));
        }
        settle(&mut c);
        let r = found(&mut c, "cairn", "");
        assert_eq!(r.len(), 2);
        let anon = r.iter().find(|h| h["snippet"]["text"] == "secret cairn").unwrap();
        assert_eq!((anon["author"].as_str(), anon["kind"].as_str(), anon["snippet"]["matches"].clone()), (Some("Anonymous"), Some("post"), json!([[7, 12]])));
        let t = j(c.thread_view(thread.clone()));
        let reply = |text: &str| t["replies"].as_array().unwrap().iter().find(|r| r["post"]["text"] == text).unwrap()["post"].clone();
        // an edit replaces, a retract removes
        let moss = reply("cairn stones");
        j(c.edit(acct.clone(), board.clone(), moss["id"].as_str().unwrap().into(), "pebbles".into()));
        settle(&mut c);
        assert_eq!(found(&mut c, "cairn", "").len(), 1);
        assert_eq!(found(&mut c, "peb", "")[0]["author"], moss["author"]["label"]);
        j(c.retract(acct.clone(), board.clone(), moss["id"].as_str().unwrap().into()));
        settle(&mut c);
        assert!(found(&mut c, "pebbles", "").is_empty());
        // a mute removes the author's entries (title and text), an unmute brings them back
        let root_key = t["thread"]["post"]["author"]["key"].as_str().unwrap().to_string();
        j(c.mute(root_key.clone()));
        assert!(found(&mut c, "hello", "").is_empty() && found(&mut c, "first", "").is_empty());
        j(c.unmute(root_key.clone()));
        assert_eq!(found(&mut c, "hello", "").len(), 1);
        // no key is in any result
        let all = j(c.search("hello".into(), String::new())).to_string();
        assert!(!all.contains(&root_key), "{all}");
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

    fn accounts_file(d: &Dir) -> Vec<u8> {
        std::fs::read(d.0.join("accounts.json")).unwrap()
    }

    const PASS: &str = "a long passphrase";

    #[test]
    fn a_store_with_no_lock_opens_as_before() {
        let d = Dir::new("nolock");
        let acct = {
            let mut c = open(&d);
            j(c.account_create("Asha".into(), "per_board".into()))["account"]["id"].as_str().unwrap().to_string()
        };
        assert_eq!(accounts_file(&d)[0], b'[', "plain JSON list");
        let mut c = open(&d);
        let v = j(c.changes(String::new()));
        assert_eq!((v["locked"].clone(), v["has_lock"].clone()), (json!(false), json!(false)));
        assert_eq!(j(c.accounts_list())["accounts"][0]["id"], json!(acct));
        assert_eq!(code(c.lock_now()), "invalid");
        assert_eq!(j(c.unlock(PASS.into()))["locked"], false, "nothing to open");
    }

    #[test]
    fn a_locked_store_refuses_posts_and_keys_but_a_wrong_passphrase_changes_nothing() {
        let d = Dir::new("lock");
        let mut c = open(&d);
        let (acct, board, thread) = setup(&mut c);
        assert_eq!(code(c.lock_set("short".into())), "invalid");
        assert_eq!(accounts_file(&d)[0], b'[', "a refused lock leaves the plain file");
        let v = j(c.lock_set(PASS.into()));
        assert_eq!((v["locked"].clone(), v["has_lock"].clone()), (json!(false), json!(true)));
        assert!(accounts_file(&d).starts_with(b"cairn-lock-1:"));
        assert_eq!(code(c.lock_set(PASS.into())), "invalid", "already set");
        // still open: it posts, and a new account is saved sealed
        j(c.reply_create(acct.clone(), board.clone(), thread.clone(), String::new(), "open".into(), who("uid", "", false), String::new()));
        settle(&mut c);
        j(c.account_rotate(acct.clone()));
        assert!(accounts_file(&d).starts_with(b"cairn-lock-1:"));

        assert_eq!(j(c.lock_now())["locked"], true);
        assert_eq!(j(c.changes(String::new()))["locked"], true);
        for r in [
            c.reply_create(acct.clone(), board.clone(), thread.clone(), String::new(), "no".into(), who("uid", "", false), String::new()),
            c.thread_create(acct.clone(), board.clone(), "t".into(), "no".into(), who("anonymous", "", false), String::new()),
            c.board_create(acct.clone(), "B".into(), String::new()),
            c.identity_preview(acct.clone(), board.clone(), "uid".into()),
            c.accounts_list(),
            c.account_create("X".into(), "never".into()),
            c.account_rotate(acct.clone()),
            c.backup_export("correct horse".into()),
            c.lock_set(PASS.into()),
        ] {
            assert_eq!(code(r), "locked");
        }
        assert_eq!(j(c.outbox_list())["entries"].as_array().unwrap().len(), 3, "a refused post leaves no outbox entry");
        j(c.boards_list()); // public reads still work

        let before = accounts_file(&d);
        assert_eq!(code(c.unlock("wrong passphrase".into())), "wrong_passphrase");
        assert_eq!(code(c.lock_clear("wrong passphrase".into())), "wrong_passphrase");
        assert_eq!(accounts_file(&d), before, "a wrong passphrase does not touch the file");
        assert_eq!(j(c.changes(String::new()))["locked"], true);

        assert_eq!(j(c.unlock(PASS.into()))["locked"], false);
        assert_eq!(j(c.accounts_list())["accounts"][0]["epoch"], 1);
        j(c.reply_create(acct, board, thread.clone(), String::new(), "again".into(), who("uid", "", false), String::new()));
        settle(&mut c);
        assert_eq!(j(c.thread_view(thread))["thread"]["reply_count"], 2);
    }

    #[test]
    fn a_restart_comes_up_locked_then_opens_and_lock_clear_returns_to_plain() {
        let d = Dir::new("lock-restart");
        let (acct, board, thread);
        {
            let mut c = open(&d);
            (acct, board, thread) = setup(&mut c);
            j(c.lock_set(PASS.into()));
        }
        // a post that was mining when the app stopped, no worker
        {
            let mut fo = Forum::open(&d.0, FAST).unwrap();
            assert!(fo.locked);
            let m = json!({ "k": "thread", "a": acct, "b": board, "w": { "mode": "anonymous" }, "h": (now_ms() + 1) << 16 });
            fo.ob.set_draft("p1", "Late", "mined after unlock", &m.to_string(), 0).unwrap();
            fo.ob.submit("p1", 0).unwrap();
            fo.commit().unwrap();
        }
        let mut c = open(&d);
        assert_eq!(j(c.changes(String::new()))["locked"], true);
        assert_eq!(code(c.thread_create(acct.clone(), board.clone(), "t".into(), "no".into(), who("uid", "", false), String::new())), "locked");
        let states: Vec<_> = j(c.outbox_list())["entries"].as_array().unwrap().iter().map(|e| e["state"].clone()).collect();
        assert!(states.contains(&json!("mining")), "the open entry stays mining, not turned into a draft: {states:?}");
        assert_eq!(code(c.unlock("wrong passphrase".into())), "wrong_passphrase");
        j(c.unlock(PASS.into()));
        settle(&mut c);
        assert_eq!(j(c.board_view(board.clone()))["threads"].as_array().unwrap().len(), 2, "the held post was mined");

        // clear: plain again, and a restart opens with no passphrase
        assert_eq!(code(c.lock_clear("wrong passphrase".into())), "wrong_passphrase");
        let v = j(c.lock_clear(PASS.into()));
        assert_eq!((v["locked"].clone(), v["has_lock"].clone()), (json!(false), json!(false)));
        assert_eq!(accounts_file(&d)[0], b'[');
        assert_eq!(code(c.lock_clear(PASS.into())), "invalid", "nothing to clear");
        drop(c);
        let mut c = open(&d);
        assert_eq!(j(c.changes(String::new()))["locked"], false);
        assert_eq!(j(c.accounts_list())["accounts"][0]["id"], json!(acct));
        j(c.reply_create(acct, board, thread, String::new(), "plain".into(), who("uid", "", false), String::new()));

        // a locked app can also be cleared straight away
        j(c.lock_set(PASS.into()));
        j(c.lock_now());
        j(c.lock_clear(PASS.into()));
        assert_eq!(accounts_file(&d)[0], b'[');
        j(c.accounts_list());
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
        for bad in ["ANONYMOUS", "dead beef", "\u{202E}"] {
            assert_eq!(code(c.thread_create(acct.clone(), board.clone(), "t".into(), "x".into(), who("alias", bad, false), String::new())), "invalid", "{bad}");
        }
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

    /// Marks every unsent entry refused by Delivery, as a refusing network would.
    fn refuse_all(c: &crate::Cairn) {
        let mut g = lock(&c.f);
        let f = g.as_mut().unwrap();
        f.ob.drain(1, 0, || true, |_, _| Err(cairn_logic::outbox::SendError::Refused("no".into())));
        f.commit().unwrap();
    }

    #[test]
    fn unmute_restores_the_text_lists_mutes_and_survives_restart() {
        let d = Dir::new("unmute");
        let (key, thread);
        {
            let mut c = open(&d);
            let (acct, board, t) = setup(&mut c);
            thread = t;
            j(c.reply_create(acct, board, thread.clone(), String::new(), "loud".into(), who("alias", "Moss", true), String::new()));
            settle(&mut c);
            key = j(c.thread_view(thread.clone()))["replies"][0]["post"]["author"]["key"].as_str().unwrap().to_string();
            assert_eq!(j(c.mutes_list())["mutes"].as_array().unwrap().len(), 0);
            j(c.mute(key.clone()));
            let m = j(c.mutes_list());
            assert_eq!((m["mutes"][0]["key"].as_str(), m["mutes"][0]["label"].as_str().map(|l| l.starts_with("Moss ("))), (Some(key.as_str()), Some(true)), "{m}");
            let (r, _) = changes(&mut c, "");
            j(c.unmute(key.clone()));
            let (_, dirty) = changes(&mut c, &r);
            assert!(dirty.contains(&"boards".to_string()) && dirty.contains(&"thread:*".to_string()), "{dirty:?}");
            assert_eq!(j(c.thread_view(thread.clone()))["replies"][0]["post"]["text"], "loud");
            j(c.unmute(key.clone())); // idempotent
            assert_eq!(code(c.unmute("short".into())), "invalid");
            j(c.mute(key.clone()));
        }
        let mut c = open(&d);
        assert_eq!(j(c.mutes_list())["mutes"].as_array().unwrap().len(), 1);
        j(c.unmute(key));
        drop(c);
        let mut c = open(&d);
        assert_eq!(j(c.mutes_list())["mutes"].as_array().unwrap().len(), 0, "stays unmuted");
        assert_eq!(j(c.thread_view(thread))["replies"][0]["post"]["muted"], false);
    }

    #[test]
    fn discarding_a_refused_board_and_thread_removes_them_everywhere_for_good() {
        let d = Dir::new("discard");
        let board;
        {
            let mut c = open(&d);
            let acct = j(c.account_create("Asha".into(), "per_board".into()))["account"]["id"].as_str().unwrap().to_string();
            j(c.board_create(acct.clone(), "General".into(), "Anything".into()));
            settle(&mut c);
            board = j(c.boards_list())["boards"][0]["id"].as_str().unwrap().to_string();
            j(c.thread_create(acct.clone(), board.clone(), "T1".into(), "text".into(), who("uid", "", false), String::new()));
            settle(&mut c);
            refuse_all(&c);
            let ob = j(c.outbox_list());
            let key = |kind: &str| ob["entries"].as_array().unwrap().iter().find(|e| e["kind"] == kind).unwrap()["key"].as_str().unwrap().to_string();
            assert_eq!(ob["entries"][0]["refused"], true);
            let (r, _) = changes(&mut c, "");
            j(c.outbox_discard(key("thread")));
            let (_, dirty) = changes(&mut c, &r);
            for t in ["boards", "outbox", &format!("board:{board}")] {
                assert!(dirty.iter().any(|d| d == t), "{t} in {dirty:?}");
            }
            assert_eq!(j(c.board_view(board.clone()))["threads"].as_array().unwrap().len(), 0);
            assert_eq!(j(c.outbox_list())["entries"].as_array().unwrap().len(), 1);
            j(c.outbox_discard(key("board")));
            assert_eq!(j(c.boards_list())["boards"].as_array().unwrap().len(), 0);
            assert_eq!(j(c.outbox_list())["entries"].as_array().unwrap().len(), 0);
            assert_eq!(code(c.outbox_discard("gone".into())), "not_found");
        }
        // restart: the outbox, the replica and the "mine" marks all stay empty
        let mut c = open(&d);
        assert_eq!(j(c.boards_list())["boards"].as_array().unwrap().len(), 0);
        assert_eq!(j(c.outbox_list())["entries"].as_array().unwrap().len(), 0);
        let g = lock(&c.f);
        assert!(g.as_ref().unwrap().mine.is_empty());
        drop(g);
    }

    #[test]
    fn a_sent_entry_cannot_be_discarded_and_keeps_its_post() {
        let d = Dir::new("nodiscard");
        let mut c = open(&d);
        let (_, board, _) = setup(&mut c);
        {
            let mut g = lock(&c.f);
            let f = g.as_mut().unwrap();
            let keys: Vec<String> = f.ob.entries().iter().map(|e| e.key.clone()).collect();
            keys.iter().for_each(|k| f.ob.sent(k, now_ms()).unwrap());
        }
        let ob = j(c.outbox_list());
        let key = ob["entries"][0]["key"].as_str().unwrap().to_string();
        assert_eq!(code(c.outbox_discard(key)), "invalid");
        assert_eq!(j(c.board_view(board))["threads"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn prefs_default_merge_persist_and_reject_bad_values() {
        let d = Dir::new("prefs");
        let b = "ab".repeat(32);
        {
            let mut c = open(&d);
            let p = j(c.prefs_get())["prefs"].clone();
            assert_eq!(p, json!({ "theme": "system", "reduce_motion": false, "last_modes": {}, "rail_collapsed": false, "history_node": false }));
            let (r, _) = changes(&mut c, "");
            let patch = json!({ "theme": "dark", "reduce_motion": true, "last_modes": { b.clone(): "anonymous" }, "bogus": 1 }).to_string();
            let p = j(c.prefs_set(patch))["prefs"].clone();
            assert_eq!((p["theme"].as_str(), p["reduce_motion"].as_bool(), p["rail_collapsed"].as_bool(), p.get("bogus")), (Some("dark"), Some(true), Some(false), None));
            assert_eq!(changes(&mut c, &r).1, ["prefs"]);
            // a patch changes only what it names; the same patch again changes nothing
            let (r, _) = changes(&mut c, &r);
            j(c.prefs_set(json!({ "rail_collapsed": true }).to_string()));
            j(c.prefs_set(json!({ "rail_collapsed": true }).to_string()));
            assert_eq!(j(c.prefs_get())["prefs"]["theme"], "dark");
            assert_eq!(changes(&mut c, &r).1, ["prefs"]);
            for bad in [r#"{"theme":"neon"}"#, r#"{"reduce_motion":"yes"}"#, r#"{"last_modes":{"x":"god"}}"#, r#"{"last_modes":[]}"#, "[1]", "nope"] {
                assert_eq!(code(c.prefs_set(bad.into())), "invalid", "{bad}");
            }
            assert_eq!(j(c.prefs_get())["prefs"]["theme"], "dark", "a rejected patch changes nothing");
            // bounded: many boards never grow the map past the cap, and "" removes one
            let many: serde_json::Map<String, Value> = (0..200u8).map(|i| (hex(&[i; 32]), json!("uid"))).collect();
            let p = j(c.prefs_set(json!({ "last_modes": many }).to_string()))["prefs"].clone();
            assert_eq!(p["last_modes"].as_object().unwrap().len(), MAX_LAST_MODES);
            let first = p["last_modes"].as_object().unwrap().keys().next().unwrap().clone();
            let p = j(c.prefs_set(json!({ "last_modes": { first.clone(): "" } }).to_string()))["prefs"].clone();
            assert!(p["last_modes"].get(&first).is_none());
            j(c.prefs_set(json!({ "last_modes": { b.clone(): "alias" } }).to_string()));
        }
        let mut c = open(&d);
        let p = j(c.prefs_get())["prefs"].clone();
        assert_eq!((p["theme"].as_str(), p["reduce_motion"].as_bool(), p["rail_collapsed"].as_bool(), p["last_modes"][&b].as_str()), (Some("dark"), Some(true), Some(true), Some("alias")));
        // a broken file gives the defaults, not an error
        std::fs::write(d.0.join("prefs.json"), b"{broken").unwrap();
        drop(c);
        let mut c = open(&d);
        assert_eq!(j(c.prefs_get())["prefs"]["theme"], "system");
        assert!(!d.0.join("prefs.tmp").exists());
    }

    #[test]
    fn identity_preview_shows_the_key_the_post_really_gets_for_each_policy() {
        let d = Dir::new("preview");
        let mut c = open(&d);
        let (acct, board, _) = setup(&mut c); // per_board
        let uid = who("uid", "", false);
        let real = |c: &mut crate::Cairn, acct: &str, board: &str, w: &str| -> Value {
            let id = j(c.thread_create(acct.into(), board.into(), "T".into(), "x".into(), w.into(), String::new()))["local_id"].as_str().unwrap().to_string();
            settle(c);
            let ob = j(c.outbox_list());
            let post = ob["entries"].as_array().unwrap().iter().find(|e| e["key"] == id.as_str()).unwrap()["id"].as_str().unwrap().to_string();
            let t = j(c.board_view(board.into()));
            t["threads"].as_array().unwrap().iter().find(|t| t["id"] == post.as_str()).unwrap()["author"].clone()
        };
        for (policy, rotates) in [("never", "never"), ("per_board", "per_board"), ("per_thread", "per_thread"), ("time:7", "time")] {
            let a = j(c.account_create(format!("A-{policy}"), policy.into()))["account"]["id"].as_str().unwrap().to_string();
            let p = j(c.identity_preview(a.clone(), board.clone(), "uid".into()));
            assert_eq!((p["kind"].as_str(), p["rotates"].as_str()), (Some("uid"), Some(rotates)), "{p}");
            assert_eq!(p["note_key"], format!("uid_{rotates}"));
            let author = real(&mut c, &a, &board, &uid);
            assert_eq!(p["fingerprint"], author["fingerprint"], "{policy}: the preview is the real key");
            assert_eq!(p["label"], author["label"]);
            let id = a.get(..12).unwrap_or(&a);
            assert_eq!(p["fingerprint"] == id, policy == "never", "the account id is the public key only under never");
            // an alias with the id shows the same key; a name alone shows none
            let al = j(c.identity_preview(a.clone(), board.clone(), who("alias", "Moss", true)));
            assert_eq!((al["label"].as_str().map(|l| l.starts_with("Moss (")), al["fingerprint"].clone(), al["note_key"].as_str()), (Some(true), p["fingerprint"].clone(), Some(format!("alias_uid_{rotates}").as_str())));
            let nm = j(c.identity_preview(a.clone(), board.clone(), who("alias", "Moss", false)));
            assert_eq!((nm["label"].as_str(), nm["fingerprint"].clone(), nm["rotates"].clone(), nm["note_key"].as_str()), (Some("Moss"), Value::Null, Value::Null, Some("alias")));
        }
        // different boards give different keys under per_board, the same under never
        let b2 = {
            j(c.board_create(acct.clone(), "Second".into(), "More".into()));
            settle(&mut c);
            j(c.boards_list())["boards"].as_array().unwrap().iter().find(|b| b["name"] == "Second").unwrap()["id"].as_str().unwrap().to_string()
        };
        let fp_of = |c: &mut crate::Cairn, a: &str, b: &str| j(c.identity_preview(a.into(), b.into(), "uid".into()))["fingerprint"].clone();
        assert_ne!(fp_of(&mut c, &acct, &board), fp_of(&mut c, &acct, &b2));
        let never = j(c.account_create("N".into(), "never".into()))["account"]["id"].as_str().unwrap().to_string();
        assert_eq!(fp_of(&mut c, &never, &board), fp_of(&mut c, &never, &b2));
        // a new board (empty id) and anonymous
        assert!(j(c.identity_preview(acct.clone(), String::new(), "uid".into()))["fingerprint"].is_string());
        let an = j(c.identity_preview(acct.clone(), board.clone(), "anonymous".into()));
        assert_eq!((an["kind"].as_str(), an["label"].as_str(), an["fingerprint"].clone(), an["rotates"].clone(), an["note_key"].as_str()), (Some("anonymous"), Some("Anonymous"), Value::Null, Value::Null, Some("anonymous")));
        assert_eq!(code(c.identity_preview("00".repeat(8), board.clone(), "uid".into())), "not_found");
        assert_eq!(code(c.identity_preview(acct, board, "god".into())), "invalid");
    }
}
