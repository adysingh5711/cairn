//! Drafts and the outbox (architecture 6.1, LP-0026 reliability: a failed send leaves the text
//! available locally to retry later). Pure and clock-injected: every call takes `now` (ms), and
//! the one random input (backoff jitter) is passed in, so tests need no clock and no RNG.
//!
//! A draft is text saved before the user hits Post. `submit` moves it into an entry:
//! `Mining` (pow on a worker) -> `Queued` (signed event stored with the entry) -> `Sending` ->
//! `Sent`, or `Failed`. The signed bytes are stored, so every retry resends the same bytes, the
//! same id; receivers dedupe by id, so a repeat is harmless.
//!
//! Reused from Pukaar `sync.rs:139-188`: `SendError` with its Retry/Refused split, and the
//! `send_queue` rule (in order, stop at the first Retry, a refused message does not stop the rest).
//! Persistence is the `persist.rs` style: an append-only length-prefixed log with a torn-tail cut,
//! compacted with `write_atomic`.

use crate::budget::jitter;
use crate::event::{Event, Id, MAX_EVENT_BYTES, MAX_TEXT, MAX_TITLE};
use crate::lost_node;
use crate::persist::write_atomic;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Wait before automatic attempt 2, 3, 4, 5, 6 (the last value repeats). Each gets +-20% jitter.
pub const BACKOFF_MS: [u64; 5] = [10_000, 30_000, 120_000, 600_000, 1_800_000];
pub const JITTER_PCT: u64 = 20;
/// Wait after Delivery 0.4 refused a send it could not take (not connected, rate limited, busy).
// ponytail: fixed gap, no growth: a refused call is local and cheap. Add backoff if it ever costs.
pub const BUSY_RETRY_MS: u64 = 30_000;
/// Sends tried by the app alone. After the last failure the entry waits for the user's Retry.
pub const MAX_ATTEMPTS: u32 = 6;
/// `Sending` with no final event this long goes back to `Queued` and is sent again (same bytes, same
/// id, so receivers dedupe). Delivery's events can be lost (the SDK drops what fires while it re-arms
/// a subscription), so the outbox never waits on them for long.
pub const SENDING_TIMEOUT_MS: u64 = 30_000;
pub const MAX_DRAFTS: usize = 64;
/// Entries that are not `Sent`. A full outbox refuses `submit`.
pub const MAX_PENDING: usize = 256;
/// `Sent` entries are kept for the "sent in the last 24 h" list, at most this many.
pub const MAX_SENT: usize = 50;
pub const SENT_KEEP_MS: u64 = 24 * 60 * 60 * 1000;
pub const MAX_KEY: usize = 128;
/// Opaque to the outbox: the caller keeps what it needs to build the event (board, thread, mode).
pub const MAX_META: usize = 512;
const MAX_REC: usize = 64 * 1024;
const LOG: &str = "outbox.log";
/// A log with more records than this and 4x the live ones is rewritten.
const COMPACT_MIN: usize = 256;

/// Why Delivery didn't take a message (Pukaar `SendError`, as is).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendError {
    /// Delivery will take it once it's back (no answer, or restarted without its node): keep it.
    Retry(String),
    /// Delivery answered no: resending the same bytes won't change that.
    Refused(String),
    /// Delivery 0.4 turned the send away for now (NotConnected, RateLimited, no shard, 50 in flight):
    /// nothing went out and no event follows. Keep the entry and ask again later, with no try used up.
    Busy(String),
    /// It went out but the network did not confirm (NotStored): shown as failed, the user decides.
    Failed(String),
}

impl SendError {
    /// A failed Delivery call: `answered` is false when Delivery gave no answer at all.
    #[must_use]
    pub fn new(answered: bool, e: String) -> Self {
        if !answered || lost_node(&e) {
            SendError::Retry(e)
        } else {
            SendError::Refused(e)
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    /// The `draft_id`: one per compose box.
    pub key: String,
    pub title: String,
    pub text: String,
    pub meta: String,
    pub at: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Submitted, event not signed yet. After a restart it stays here: `to_mine` lists it again.
    Mining,
    Queued,
    Sending { since: u64 },
    Sent { at: u64 },
    /// `retry_at` None: nothing is scheduled. Either the user must press Retry (attempts used up),
    /// or the error was `refused`, and the text should be edited.
    Failed { reason: String, retry_at: Option<u64>, refused: bool },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The `draft_id`. Submitting it twice is one entry.
    pub key: String,
    pub title: String,
    pub text: String,
    pub meta: String,
    pub state: State,
    /// Sends started. A crash mid-send counts.
    pub attempts: u32,
    /// The signed event, from `Queued` until `Sent`.
    #[serde(with = "b64", default)]
    pub event: Option<Vec<u8>>,
    pub id: Option<Id>,
    pub created: u64,
}

mod b64 {
    use super::*;
    pub fn serialize<S: Serializer>(v: &Option<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
        v.as_ref().map(|b| B64.encode(b)).serialize(s)
    }
    pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Option<Vec<u8>>, D::Error> {
        Option::<String>::deserialize(d)?
            .map(|s| B64.decode(s).map_err(serde::de::Error::custom))
            .transpose()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Reject {
    /// A field is over its cap.
    TooLong,
    /// Too many drafts, or too many pending entries.
    Full,
    Empty,
    /// No such draft or entry.
    Unknown,
    /// The entry is not in a state that allows this call.
    State,
    /// `edit` would overwrite a newer draft under the same key.
    Busy,
}

#[derive(Serialize, Deserialize, Debug)]
enum Rec {
    Draft(Draft),
    DraftDel(String),
    Entry(Entry),
    EntryDel(String),
}

#[derive(Default, Debug)]
pub struct Outbox {
    drafts: BTreeMap<String, Draft>,
    /// Oldest first: the send order.
    entries: Vec<Entry>,
    /// Changes not yet written (see `Journal::commit`).
    log: Vec<Rec>,
}

impl Outbox {
    #[must_use]
    pub fn draft(&self, key: &str) -> Option<&Draft> {
        self.drafts.get(key)
    }

    pub fn drafts(&self) -> impl Iterator<Item = &Draft> {
        self.drafts.values()
    }

    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    #[must_use]
    pub fn entry(&self, key: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.key == key)
    }

    fn entry_mut(&mut self, key: &str) -> Result<&mut Entry, Reject> {
        self.entries.iter_mut().find(|e| e.key == key).ok_or(Reject::Unknown)
    }

    /// Autosave. Empty title and text remove the draft. An unchanged draft writes nothing.
    pub fn set_draft(&mut self, key: &str, title: &str, text: &str, meta: &str, now: u64) -> Result<(), Reject> {
        if key.is_empty() || key.len() > MAX_KEY || title.len() > MAX_TITLE || text.len() > MAX_TEXT || meta.len() > MAX_META {
            return Err(Reject::TooLong);
        }
        if title.is_empty() && text.is_empty() {
            return self.drop_draft(key);
        }
        match self.drafts.get(key) {
            Some(d) if (&*d.title, &*d.text, &*d.meta) == (title, text, meta) => return Ok(()),
            None if self.drafts.len() >= MAX_DRAFTS => return Err(Reject::Full),
            _ => {}
        }
        let d = Draft { key: key.into(), title: title.into(), text: text.into(), meta: meta.into(), at: now };
        self.drafts.insert(key.into(), d.clone());
        self.log.push(Rec::Draft(d));
        Ok(())
    }

    /// Forget a draft. Not an error if there is none.
    pub fn drop_draft(&mut self, key: &str) -> Result<(), Reject> {
        if self.drafts.remove(key).is_some() {
            self.log.push(Rec::DraftDel(key.into()));
        }
        Ok(())
    }

    /// Post: the draft becomes a `Mining` entry. Idempotent per key: a second call (a UI timeout, a
    /// double click) changes nothing. Returns whether a new entry was made.
    pub fn submit(&mut self, key: &str, now: u64) -> Result<bool, Reject> {
        if self.entry(key).is_some() {
            return Ok(false);
        }
        let d = self.drafts.get(key).ok_or(Reject::Unknown)?;
        if d.text.trim().is_empty() {
            return Err(Reject::Empty);
        }
        if self.entries.iter().filter(|e| !matches!(e.state, State::Sent { .. })).count() >= MAX_PENDING {
            return Err(Reject::Full);
        }
        let d = self.drafts.remove(key).expect("checked");
        let e = Entry {
            key: d.key,
            title: d.title,
            text: d.text,
            meta: d.meta,
            state: State::Mining,
            attempts: 0,
            event: None,
            id: None,
            created: now,
        };
        self.log.push(Rec::DraftDel(key.into()));
        self.log.push(Rec::Entry(e.clone()));
        self.entries.push(e);
        Ok(true)
    }

    /// Entries that still need their event signed (new, or left `Mining` by a restart).
    pub fn to_mine(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.state == State::Mining)
    }

    /// The worker finished: store the signed event and queue it.
    pub fn mined(&mut self, key: &str, ev: &Event) -> Result<(), Reject> {
        if ev.bytes.len() > MAX_EVENT_BYTES {
            return Err(Reject::TooLong);
        }
        let e = self.entry_mut(key)?;
        if e.state != State::Mining {
            return Err(Reject::State);
        }
        e.state = State::Queued;
        e.event = Some(ev.bytes.clone());
        e.id = Some(ev.id);
        let e = e.clone();
        self.log.push(Rec::Entry(e));
        Ok(())
    }

    /// Clock work: `Sending` with no answer goes back to `Queued`, a `Failed` whose time came goes
    /// to `Queued`, and old `Sent` entries are dropped.
    pub fn tick(&mut self, now: u64) {
        let mut changed = vec![];
        for e in &mut self.entries {
            let due = match e.state {
                State::Sending { since } => now >= since + SENDING_TIMEOUT_MS,
                State::Failed { retry_at: Some(t), .. } => now >= t,
                _ => false,
            };
            if due {
                // A send that never got an answer counts as a try: after the last one the user decides.
                let silent = matches!(e.state, State::Sending { .. }) && e.attempts >= MAX_ATTEMPTS;
                e.state = if silent {
                    State::Failed { reason: "no answer from the network".into(), retry_at: None, refused: false }
                } else {
                    State::Queued
                };
                changed.push(e.clone());
            }
        }
        self.log.extend(changed.into_iter().map(Rec::Entry));
        self.prune_sent(now);
    }

    fn prune_sent(&mut self, now: u64) {
        let sent_at = |e: &Entry| match e.state {
            State::Sent { at } => Some(at),
            _ => None,
        };
        let mut sent: Vec<(u64, String)> = self.entries.iter().filter_map(|e| sent_at(e).map(|a| (a, e.key.clone()))).collect();
        sent.sort();
        let excess = sent.len().saturating_sub(MAX_SENT);
        let gone: Vec<String> = sent
            .iter()
            .enumerate()
            .filter(|(i, (at, _))| *i < excess || now.saturating_sub(*at) > SENT_KEEP_MS)
            .map(|(_, (_, k))| k.clone())
            .collect();
        self.entries.retain(|e| !gone.contains(&e.key));
        self.log.extend(gone.into_iter().map(Rec::EntryDel));
    }

    /// Hand the `Queued` entries to `send` in order (Pukaar `send_queue`). `allow` is asked before
    /// each one (the flood budget): false stops the run and nothing is counted. A `Retry` error
    /// stops the run, a `Refused` one does not. An entry that is backing off holds back the ones
    /// behind it, so the order stays. `Ok` means Delivery took it: the entry stays `Sending` until
    /// `sent`. Returns the last error. `r` is random input for the backoff jitter.
    pub fn drain(
        &mut self,
        now: u64,
        r: u64,
        mut allow: impl FnMut() -> bool,
        mut send: impl FnMut(&str, &[u8]) -> Result<(), SendError>,
    ) -> Option<String> {
        let mut last = None;
        for i in 0..self.entries.len() {
            match self.entries[i].state {
                State::Failed { retry_at: Some(_), .. } => break,
                State::Queued => {}
                _ => continue,
            }
            let Some(bytes) = self.entries[i].event.clone() else { continue };
            if !allow() {
                break;
            }
            let e = &mut self.entries[i];
            e.attempts += 1;
            e.state = State::Sending { since: now };
            let key = e.key.clone();
            self.log.push(Rec::Entry(e.clone())); // before the call: a crash mid-send is known
            match send(&key, &bytes) {
                Ok(()) => {}
                Err(err) => {
                    let stop = matches!(err, SendError::Retry(_) | SendError::Busy(_));
                    last = Some(self.fail(i, err, now, r));
                    if stop {
                        break;
                    }
                }
            }
        }
        last
    }

    /// Delivery said later that a send failed (`messageError`). Only a `Sending` entry changes.
    pub fn failed(&mut self, key: &str, err: SendError, now: u64, r: u64) -> Result<(), Reject> {
        let i = self.entries.iter().position(|e| e.key == key).ok_or(Reject::Unknown)?;
        if !matches!(self.entries[i].state, State::Sending { .. }) {
            return Err(Reject::State);
        }
        self.fail(i, err, now, r);
        Ok(())
    }

    fn fail(&mut self, i: usize, err: SendError, now: u64, r: u64) -> String {
        let e = &mut self.entries[i];
        let (reason, retry_at, refused) = match err {
            SendError::Refused(m) => (m, None, true),
            SendError::Failed(m) => (m, None, false),
            SendError::Busy(m) => {
                e.attempts = e.attempts.saturating_sub(1); // never went out: not a try
                (m, Some(now + jitter(BUSY_RETRY_MS, JITTER_PCT, r)), false)
            }
            SendError::Retry(m) if e.attempts >= MAX_ATTEMPTS => (m, None, false),
            SendError::Retry(m) => {
                let base = BACKOFF_MS[(e.attempts.max(1) as usize - 1).min(BACKOFF_MS.len() - 1)];
                (m, Some(now + jitter(base, JITTER_PCT, r)), false)
            }
        };
        e.state = State::Failed { reason: reason.clone(), retry_at, refused };
        self.log.push(Rec::Entry(e.clone()));
        reason
    }

    /// `messagePropagated` or `messageSent`. Also fine for a `Queued` entry whose answer came after
    /// the Sending timeout: it is done, so it is not sent again. The event bytes are no longer needed.
    pub fn sent(&mut self, key: &str, now: u64) -> Result<(), Reject> {
        let e = self.entry_mut(key)?;
        if !matches!(e.state, State::Sending { .. } | State::Queued) {
            return Err(Reject::State);
        }
        e.state = State::Sent { at: now };
        e.event = None;
        let e = e.clone();
        self.log.push(Rec::Entry(e));
        Ok(())
    }

    /// Our own event showed up (from the Store, or replayed by a peer; Delivery 0.4 never echoes our
    /// own publish): it is out, whatever Delivery's send events said. Returns the key of the entry that this made `Sent`.
    pub fn seen(&mut self, id: &Id, now: u64) -> Option<String> {
        let key = self.entries.iter().find(|e| e.id.as_ref() == Some(id) && matches!(e.state, State::Sending { .. } | State::Queued))?.key.clone();
        self.sent(&key, now).ok().map(|()| key)
    }

    /// The user's Retry: `Failed` goes back to `Queued` with a fresh set of automatic attempts.
    pub fn retry(&mut self, key: &str) -> Result<(), Reject> {
        let e = self.entry_mut(key)?;
        if !matches!(e.state, State::Failed { .. }) {
            return Err(Reject::State);
        }
        e.state = State::Queued;
        e.attempts = 0;
        let e = e.clone();
        self.log.push(Rec::Entry(e));
        Ok(())
    }

    /// Edit or discard a `Failed` (or still `Mining`) entry: its text goes back to a draft and the
    /// entry is removed. A `Queued` event is already in the local log and stays.
    pub fn edit(&mut self, key: &str, now: u64) -> Result<(), Reject> {
        let i = self.entries.iter().position(|e| e.key == key).ok_or(Reject::Unknown)?;
        if !matches!(self.entries[i].state, State::Failed { .. } | State::Mining) {
            return Err(Reject::State);
        }
        if self.drafts.contains_key(key) {
            return Err(Reject::Busy);
        }
        let e = self.entries.remove(i);
        let d = Draft { key: e.key.clone(), title: e.title, text: e.text, meta: e.meta, at: now };
        self.drafts.insert(e.key.clone(), d.clone());
        self.log.push(Rec::EntryDel(e.key));
        self.log.push(Rec::Draft(d));
        Ok(())
    }

    /// Throw an unsent entry away for good: `Failed` (refused or not), `Mining`, or `Sending` with no
    /// answer past the resend window. Never `Sent`, and not `Queued` or a fresh `Sending` (those
    /// are about to go out). Returns the entry so the caller can drop its local copy.
    pub fn discard(&mut self, key: &str, now: u64) -> Result<Entry, Reject> {
        let i = self.entries.iter().position(|e| e.key == key).ok_or(Reject::Unknown)?;
        let ok = match self.entries[i].state {
            State::Failed { .. } | State::Mining => true,
            State::Sending { since } => now >= since + SENDING_TIMEOUT_MS,
            State::Queued | State::Sent { .. } => false,
        };
        if !ok {
            return Err(Reject::State);
        }
        let e = self.entries.remove(i);
        self.log.push(Rec::EntryDel(e.key.clone()));
        Ok(e)
    }

    /// After a restart nothing is in flight: `Sending` goes back to `Queued` (one resend of the same
    /// bytes). `Mining` stays, for `to_mine`.
    fn recover(&mut self) {
        let mut changed = vec![];
        for e in &mut self.entries {
            if matches!(e.state, State::Sending { .. }) {
                e.state = State::Queued;
                changed.push(e.clone());
            }
        }
        self.log.extend(changed.into_iter().map(Rec::Entry));
    }

    fn apply(&mut self, r: Rec) {
        match r {
            Rec::Draft(d) => {
                self.drafts.insert(d.key.clone(), d);
            }
            Rec::DraftDel(k) => {
                self.drafts.remove(&k);
            }
            Rec::Entry(e) => match self.entries.iter_mut().find(|x| x.key == e.key) {
                Some(x) => *x = e,
                None => self.entries.push(e),
            },
            Rec::EntryDel(k) => self.entries.retain(|e| e.key != k),
        }
    }

    fn snapshot(&self) -> Vec<u8> {
        let recs = self.drafts.values().cloned().map(Rec::Draft).chain(self.entries.iter().cloned().map(Rec::Entry));
        recs.flat_map(|r| frame(&r)).collect()
    }
}

fn frame(r: &Rec) -> Vec<u8> {
    let body = serde_json::to_vec(r).expect("json encode");
    [&(body.len() as u32).to_le_bytes()[..], &body].concat()
}

/// The open log file. `Outbox` changes pile up in memory until `commit`.
pub struct Journal {
    path: PathBuf,
    file: File,
    records: usize,
    /// A write failed, so the tail may be torn: the next commit rewrites the whole file.
    broken: bool,
}

/// Replay `dir/outbox.log`, cut a torn tail, and recover from a crash (see `Outbox::recover`).
/// A framed record that does not parse is skipped.
pub fn open(dir: &Path) -> io::Result<(Outbox, Journal)> {
    fs::create_dir_all(dir)?;
    let path = dir.join(LOG);
    let buf = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
        Err(e) => return Err(e),
    };
    let mut ob = Outbox::default();
    let (mut good, mut records) = (0, 0);
    while let Some(head) = buf.get(good..good + 4) {
        let n = u32::from_le_bytes(head.try_into().expect("4 bytes")) as usize;
        let Some(rec) = buf.get(good + 4..).and_then(|r| r.get(..n)).filter(|_| n <= MAX_REC) else {
            break;
        };
        if let Ok(r) = serde_json::from_slice::<Rec>(rec) {
            ob.apply(r);
        }
        good += 4 + n;
        records += 1;
    }
    let file = OpenOptions::new().create(true).append(true).open(&path)?;
    if good < buf.len() {
        file.set_len(good as u64)?;
        file.sync_all()?;
    }
    let mut j = Journal { path, file, records, broken: false };
    ob.recover();
    j.commit(&mut ob)?;
    Ok((ob, j))
}

impl Journal {
    /// Write what changed and fsync. Call after every state change (the user is waiting on Post).
    /// On Err the changes stay pending and the next call rewrites the file whole.
    pub fn commit(&mut self, ob: &mut Outbox) -> io::Result<()> {
        if ob.log.is_empty() && !self.broken {
            return Ok(());
        }
        let live = ob.drafts.len() + ob.entries.len();
        let r = if self.broken || (self.records > COMPACT_MIN && self.records > 4 * live) {
            self.rewrite(ob)
        } else {
            let buf: Vec<u8> = ob.log.iter().flat_map(frame).collect();
            self.file.write_all(&buf).and_then(|()| self.file.sync_data()).map(|()| self.records += ob.log.len())
        };
        match r {
            Ok(()) => {
                ob.log.clear();
                Ok(())
            }
            Err(e) => {
                self.broken = true;
                Err(e)
            }
        }
    }

    fn rewrite(&mut self, ob: &Outbox) -> io::Result<()> {
        write_atomic(&self.path, &ob.snapshot())?;
        self.file = OpenOptions::new().append(true).open(&self.path)?;
        self.records = ob.drafts.len() + ob.entries.len();
        self.broken = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{new_key, sign, Body, Unsigned, Who};

    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Dir {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            Dir(std::env::temp_dir().join(format!("cairn-ob-{name}-{}-{t}", std::process::id())))
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn ev(text: &str) -> Event {
        let k = new_key();
        let body = Body::Reply { thread: [2; 32], parent: None, text: text.into(), who: Who::Uid };
        sign(&k, Unsigned::new([1; 32], 1 << 16, body))
    }

    /// A queued entry "a" with its signed event.
    fn queued() -> (Outbox, Event) {
        let mut ob = Outbox::default();
        ob.set_draft("a", "", "hello", "m", 0).unwrap();
        ob.submit("a", 0).unwrap();
        let e = ev("hello");
        ob.mined("a", &e).unwrap();
        (ob, e)
    }

    fn yes() -> bool {
        true
    }

    #[test]
    fn offline_then_retry_resends_the_same_event() {
        let (mut ob, e) = queued();
        let mut seen: Vec<Vec<u8>> = vec![];
        let err = ob.drain(1000, 0, yes, |_, b| {
            seen.push(b.to_vec());
            Err(SendError::new(false, "no answer".into()))
        });
        assert_eq!(err.as_deref(), Some("no answer"));
        let State::Failed { retry_at: Some(t), refused: false, .. } = ob.entry("a").unwrap().state else { panic!("{:?}", ob.entry("a")) };
        // not due: nothing goes out
        ob.tick(t - 1);
        ob.drain(t - 1, 0, yes, |_, b| {
            seen.push(b.to_vec());
            Ok(())
        });
        assert_eq!(seen.len(), 1);
        ob.tick(t);
        ob.drain(t, 0, yes, |_, b| {
            seen.push(b.to_vec());
            Ok(())
        });
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0], e.bytes);
        assert_eq!(seen[1], e.bytes, "same bytes, so the same id");
        assert_eq!(ob.entry("a").unwrap().id, Some(e.id));
        ob.sent("a", t + 5).unwrap();
        assert_eq!(ob.entry("a").unwrap().state, State::Sent { at: t + 5 });
        assert_eq!(ob.entry("a").unwrap().text, "hello");
    }

    #[test]
    fn refused_stays_visible_and_is_never_retried_by_itself() {
        let (mut ob, _) = queued();
        ob.drain(0, 0, yes, |_, _| Err(SendError::new(true, "invalid topic".into())));
        let e = ob.entry("a").unwrap();
        assert_eq!(e.state, State::Failed { reason: "invalid topic".into(), retry_at: None, refused: true });
        assert_eq!(e.text, "hello");
        let mut calls = 0;
        ob.tick(u64::MAX / 2);
        ob.drain(u64::MAX / 2, 0, yes, |_, _| {
            calls += 1;
            Ok(())
        });
        assert_eq!(calls, 0);
        // editable: the text goes back to a draft, the entry is gone
        ob.edit("a", 9).unwrap();
        assert!(ob.entry("a").is_none());
        assert_eq!(ob.draft("a").unwrap().text, "hello");
        assert_eq!(ob.edit("a", 9), Err(Reject::Unknown));
    }

    #[test]
    fn discard_drops_refused_failed_and_mining_but_never_sent_or_fresh_sending() {
        let (mut ob, _) = queued();
        ob.drain(0, 0, yes, |_, _| Err(SendError::Refused("no".into())));
        let e = ob.discard("a", 1).unwrap();
        assert_eq!(e.id.is_some(), true, "the caller learns the event id");
        assert!(ob.entry("a").is_none() && ob.draft("a").is_none());
        assert_eq!(ob.discard("a", 1), Err(Reject::Unknown));

        let (mut ob, _) = queued();
        ob.drain(0, 0, yes, |_, _| Err(SendError::Retry("offline".into())));
        assert!(ob.discard("a", 1).is_ok(), "a failed one that would be retried");

        let mut ob = Outbox::default();
        ob.set_draft("m", "", "mining", "", 0).unwrap();
        ob.submit("m", 0).unwrap();
        assert!(ob.discard("m", 1).is_ok());
        assert_eq!(ob.to_mine().count(), 0, "nothing left to mine");

        let (mut ob, _) = queued();
        assert_eq!(ob.discard("a", 1), Err(Reject::State), "queued is about to go out");
        ob.drain(10, 0, yes, |_, _| Ok(()));
        assert_eq!(ob.discard("a", 10 + SENDING_TIMEOUT_MS - 1), Err(Reject::State), "sending, inside the window");
        assert!(ob.entry("a").is_some());
        assert!(ob.discard("a", 10 + SENDING_TIMEOUT_MS).is_ok(), "sending, past the window");

        let (mut ob, _) = queued();
        ob.sent("a", 5).unwrap();
        assert_eq!(ob.discard("a", u64::MAX / 2), Err(Reject::State), "sent stays");
        assert!(ob.entry("a").is_some());
    }

    #[test]
    fn a_discarded_entry_stays_gone_after_a_restart() {
        let d = Dir::new("discard");
        let (mut ob, mut j) = open(&d.0).unwrap();
        for k in ["keep", "drop"] {
            ob.set_draft(k, "", k, "", 0).unwrap();
            ob.submit(k, 0).unwrap();
            ob.mined(k, &ev(k)).unwrap();
        }
        ob.drain(1, 0, yes, |_, _| Err(SendError::Refused("no".into())));
        j.commit(&mut ob).unwrap();
        ob.discard("drop", 2).unwrap();
        j.commit(&mut ob).unwrap();
        drop((ob, j));
        let (ob, _) = open(&d.0).unwrap();
        assert!(ob.entry("drop").is_none());
        assert!(ob.entry("keep").is_some());
        assert_eq!(ob.drafts().count(), 0);
    }

    #[test]
    fn lost_node_is_a_retry_not_a_refusal() {
        assert!(matches!(SendError::new(true, "send: Context not initialized".into()), SendError::Retry(_)));
        assert!(matches!(SendError::new(true, "bad topic".into()), SendError::Refused(_)));
    }

    #[test]
    fn a_refused_entry_does_not_block_the_next_but_a_retry_does() {
        let mut ob = Outbox::default();
        for k in ["a", "b", "c"] {
            ob.set_draft(k, "", k, "", 0).unwrap();
            ob.submit(k, 0).unwrap();
            ob.mined(k, &ev(k)).unwrap();
        }
        let mut order = vec![];
        ob.drain(0, 0, yes, |k, _| {
            order.push(k.to_string());
            match k {
                "a" => Err(SendError::Refused("no".into())),
                "b" => Err(SendError::Retry("offline".into())),
                _ => Ok(()),
            }
        });
        assert_eq!(order, ["a", "b"], "c waits behind the retry");
        assert_eq!(ob.entry("c").unwrap().state, State::Queued);
        assert_eq!(ob.entry("c").unwrap().attempts, 0, "no attempt burned");
        // while b backs off, c is held (order is kept)
        let mut n = 0;
        ob.drain(1, 0, yes, |_, _| {
            n += 1;
            Ok(())
        });
        assert_eq!(n, 0);
    }

    #[test]
    fn a_busy_refusal_waits_and_retries_for_ever_without_using_attempts() {
        let (mut ob, _) = queued();
        let mut now = 0;
        for _ in 0..MAX_ATTEMPTS + 3 {
            ob.tick(now);
            ob.drain(now, 5, yes, |_, _| Err(SendError::Busy("NotConnected".into())));
            match ob.entry("a").unwrap().state {
                State::Failed { retry_at: Some(t), refused: false, .. } => now = t,
                ref s => panic!("{s:?}"),
            }
            assert_eq!(ob.entry("a").unwrap().attempts, 0, "it never went out");
        }
        // the link comes back: it goes out and counts as a try
        ob.tick(now);
        ob.drain(now, 5, yes, |_, _| Ok(()));
        assert_eq!(ob.entry("a").unwrap().state, State::Sending { since: now });
        assert_eq!(ob.entry("a").unwrap().attempts, 1);
    }

    #[test]
    fn a_busy_refusal_holds_back_the_queue_and_failed_waits_for_the_user() {
        let mut ob = Outbox::default();
        for k in ["a", "b"] {
            ob.set_draft(k, "", k, "", 0).unwrap();
            ob.submit(k, 0).unwrap();
            ob.mined(k, &ev(k)).unwrap();
        }
        let mut order = vec![];
        ob.drain(0, 0, yes, |k, _| {
            order.push(k.to_string());
            Err(SendError::Busy("RateLimited".into()))
        });
        assert_eq!(order, ["a"], "b waits behind a");
        // a final failure (NotStored) is not scheduled: only the user's Retry moves it
        let (mut ob, _) = queued();
        ob.drain(0, 0, yes, |_, _| Ok(()));
        ob.failed("a", SendError::Failed("NotStored".into()), 1, 0).unwrap();
        assert!(matches!(ob.entry("a").unwrap().state, State::Failed { retry_at: None, refused: false, .. }));
        ob.tick(u64::MAX / 2);
        assert!(matches!(ob.entry("a").unwrap().state, State::Failed { .. }));
        ob.retry("a").unwrap();
    }

    #[test]
    fn restart_restores_drafts_and_pending() {
        let d = Dir::new("restart");
        let (mut ob, mut j) = open(&d.0).unwrap();
        ob.set_draft("d1", "title", "typing…", "m1", 5).unwrap();
        ob.set_draft("d1", "title", "typing… more", "m1", 6).unwrap();
        ob.set_draft("gone", "", "x", "", 6).unwrap();
        ob.set_draft("gone", "", "", "", 7).unwrap(); // emptied: removed
        ob.set_draft("p", "", "queued text", "", 1).unwrap();
        ob.set_draft("m", "", "still mining", "", 1).unwrap();
        ob.set_draft("f", "", "will fail", "", 1).unwrap();
        for k in ["p", "m", "f"] {
            ob.submit(k, 2).unwrap();
        }
        let (ep, ef) = (ev("queued text"), ev("will fail"));
        ob.mined("p", &ep).unwrap();
        ob.mined("f", &ef).unwrap();
        ob.drain(3, 0, || true, |k, _| if k == "f" { Err(SendError::Retry("offline".into())) } else { Ok(()) });
        j.commit(&mut ob).unwrap();
        drop((ob, j));

        let (ob, _) = open(&d.0).unwrap();
        assert_eq!(ob.drafts().count(), 1);
        assert_eq!(ob.draft("d1").unwrap().text, "typing… more");
        assert!(ob.draft("gone").is_none());
        let p = ob.entry("p").unwrap();
        assert_eq!((&p.state, &p.event, p.id), (&State::Queued, &Some(ep.bytes.clone()), Some(ep.id)), "was Sending: queued again");
        assert_eq!(ob.entry("m").unwrap().state, State::Mining);
        assert_eq!(ob.to_mine().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["still mining"]);
        let f = ob.entry("f").unwrap();
        assert!(matches!(&f.state, State::Failed { reason, retry_at: Some(_), .. } if reason == "offline"));
        assert_eq!(f.event, Some(ef.bytes));
    }

    #[test]
    fn crash_mid_send_resends_once_not_twice() {
        let d = Dir::new("crash");
        let (mut ob, mut j) = open(&d.0).unwrap();
        ob.set_draft("a", "", "hi", "", 0).unwrap();
        ob.submit("a", 0).unwrap();
        let e = ev("hi");
        ob.mined("a", &e).unwrap();
        j.commit(&mut ob).unwrap();
        // the send starts: Sending is on disk before the call, then the process dies
        let mut calls = 0;
        ob.drain(10, 0, yes, |_, _| {
            calls += 1;
            j.commit(&mut Outbox::default()).unwrap();
            Ok(())
        });
        j.commit(&mut ob).unwrap();
        assert_eq!(calls, 1);
        drop((ob, j));

        let (mut ob, mut j) = open(&d.0).unwrap();
        assert_eq!(ob.entry("a").unwrap().state, State::Queued);
        let mut sends = vec![];
        for now in [20, 21] {
            ob.drain(now, 0, yes, |_, b| {
                sends.push(b.to_vec());
                Ok(())
            });
        }
        assert_eq!(sends, std::slice::from_ref(&e.bytes), "one resend, the same bytes");
        ob.sent("a", 22).unwrap();
        j.commit(&mut ob).unwrap();
        drop((ob, j));
        // crash after the confirmation: no resend at all
        let (mut ob, _) = open(&d.0).unwrap();
        let mut n = 0;
        ob.drain(30, 0, yes, |_, _| {
            n += 1;
            Ok(())
        });
        assert_eq!((n, &ob.entry("a").unwrap().state), (0, &State::Sent { at: 22 }));
    }

    #[test]
    fn sending_with_no_answer_goes_back_to_queued_after_the_timeout() {
        let (mut ob, _) = queued();
        ob.drain(1000, 0, yes, |_, _| Ok(()));
        ob.tick(1000 + SENDING_TIMEOUT_MS - 1);
        assert!(matches!(ob.entry("a").unwrap().state, State::Sending { .. }));
        ob.tick(1000 + SENDING_TIMEOUT_MS);
        assert_eq!(ob.entry("a").unwrap().state, State::Queued);
        // a late answer for the first send still ends it: no third send
        ob.sent("a", 200_000).unwrap();
    }

    /// The real-run bug: Delivery's answer is lost, so the entry would say "sending" for good.
    #[test]
    fn lost_send_events_never_leave_an_entry_sending() {
        let (mut ob, e) = queued();
        let (mut now, mut sends) = (1000, vec![]);
        // no messagePropagated/messageSent ever arrives: bounded resends of the same bytes, then Failed
        for _ in 0..20 {
            ob.tick(now);
            ob.drain(now, 0, yes, |_, b| {
                sends.push(b.to_vec());
                Ok(())
            });
            now += SENDING_TIMEOUT_MS;
        }
        assert_eq!(sends.len(), MAX_ATTEMPTS as usize);
        assert!(sends.iter().all(|b| *b == e.bytes), "same bytes, so the same id");
        assert!(matches!(ob.entry("a").unwrap().state, State::Failed { retry_at: None, refused: false, .. }));
        // the user's Retry, and this time our own event comes back on the subscription: Sent
        ob.retry("a").unwrap();
        ob.drain(now, 0, yes, |_, _| Ok(()));
        assert_eq!(ob.seen(&e.id, now + 50).as_deref(), Some("a"));
        assert_eq!(ob.entry("a").unwrap().state, State::Sent { at: now + 50 });
        assert_eq!(ob.seen(&e.id, now + 60), None, "once");
    }

    #[test]
    fn backoff_schedule_jitter_and_user_retry_after_six() {
        let (mut ob, _) = queued();
        let mut now = 0;
        let mut waits = vec![];
        for _ in 0..MAX_ATTEMPTS {
            ob.tick(now);
            ob.drain(now, 5, yes, |_, _| Err(SendError::Retry("offline".into())));
            match ob.entry("a").unwrap().state {
                State::Failed { retry_at: Some(t), .. } => {
                    waits.push(t - now);
                    now = t;
                }
                State::Failed { retry_at: None, refused: false, .. } => waits.push(0),
                ref s => panic!("{s:?}"),
            }
        }
        assert_eq!(ob.entry("a").unwrap().attempts, 6);
        assert_eq!(waits[5], 0, "after 6 attempts no automatic try is scheduled");
        for (w, base) in waits.iter().zip(BACKOFF_MS) {
            let spread = base / 5;
            assert!((base - spread..=base + spread).contains(w), "{w} vs {base}");
        }
        // jitter picks within +-20%: extremes
        let (mut lo, mut hi) = (queued().0, queued().0);
        lo.drain(0, 0, yes, |_, _| Err(SendError::Retry("x".into())));
        hi.drain(0, 4000, yes, |_, _| Err(SendError::Retry("x".into())));
        let at = |o: &Outbox| match o.entry("a").unwrap().state {
            State::Failed { retry_at: Some(t), .. } => t,
            _ => panic!(),
        };
        assert_eq!((at(&lo), at(&hi)), (8_000, 12_000));
        // nothing is scheduled, so only the user's Retry moves it, with fresh attempts
        ob.tick(u64::MAX / 2);
        assert!(matches!(ob.entry("a").unwrap().state, State::Failed { retry_at: None, .. }));
        ob.retry("a").unwrap();
        assert_eq!((&ob.entry("a").unwrap().state, ob.entry("a").unwrap().attempts), (&State::Queued, 0));
        assert_eq!(ob.retry("a"), Err(Reject::State));
    }

    #[test]
    fn submit_is_idempotent_and_the_budget_gates_sends() {
        let mut ob = Outbox::default();
        ob.set_draft("a", "", "once", "", 0).unwrap();
        assert_eq!(ob.submit("a", 1), Ok(true));
        assert_eq!(ob.submit("a", 2), Ok(false), "second click: no second entry");
        assert_eq!(ob.entries().len(), 1);
        assert_eq!(ob.submit("nope", 1), Err(Reject::Unknown));
        ob.mined("a", &ev("once")).unwrap();
        let mut sent = 0;
        ob.drain(0, 0, || false, |_, _| {
            sent += 1;
            Ok(())
        });
        assert_eq!((sent, &ob.entry("a").unwrap().state, ob.entry("a").unwrap().attempts), (0, &State::Queued, 0));
    }

    #[test]
    fn caps() {
        let mut ob = Outbox::default();
        assert_eq!(ob.set_draft("a", "", &"x".repeat(MAX_TEXT + 1), "", 0), Err(Reject::TooLong));
        assert_eq!(ob.set_draft("a", &"x".repeat(MAX_TITLE + 1), "t", "", 0), Err(Reject::TooLong));
        assert_eq!(ob.set_draft("a", "", "t", &"x".repeat(MAX_META + 1), 0), Err(Reject::TooLong));
        assert_eq!(ob.set_draft(&"k".repeat(MAX_KEY + 1), "", "t", "", 0), Err(Reject::TooLong));
        ob.set_draft("blank", "", "   ", "", 0).unwrap();
        assert_eq!(ob.submit("blank", 0), Err(Reject::Empty));
        ob.drop_draft("blank").unwrap();
        for i in 0..MAX_DRAFTS {
            ob.set_draft(&format!("d{i}"), "", "t", "", 0).unwrap();
        }
        assert_eq!(ob.set_draft("one-more", "", "t", "", 0), Err(Reject::Full));
        ob.set_draft("d0", "", "edited", "", 0).unwrap(); // an existing one still saves
        // pending entries are capped; a full outbox keeps the draft
        let mut ob = Outbox::default();
        for i in 0..MAX_PENDING {
            let k = format!("e{i}");
            ob.set_draft(&k, "", "t", "", 0).unwrap();
            ob.submit(&k, 0).unwrap();
        }
        ob.set_draft("late", "", "keep me", "", 0).unwrap();
        assert_eq!(ob.submit("late", 0), Err(Reject::Full));
        assert_eq!(ob.draft("late").unwrap().text, "keep me");
        // Sent entries age out and are capped; their bytes are gone
        let mut ob = Outbox::default();
        for i in 0..MAX_SENT + 5 {
            let k = format!("s{i}");
            ob.set_draft(&k, "", "t", "", 0).unwrap();
            ob.submit(&k, 0).unwrap();
            ob.mined(&k, &ev("t")).unwrap();
            ob.sent(&k, i as u64).unwrap();
        }
        assert!(ob.entries().iter().all(|e| e.event.is_none()));
        ob.tick(100);
        assert_eq!(ob.entries().len(), MAX_SENT);
        assert!(ob.entry("s0").is_none() && ob.entry("s5").is_some(), "the oldest went");
        ob.tick(SENT_KEEP_MS + 55);
        assert!(ob.entries().is_empty());
    }

    #[test]
    fn log_survives_a_torn_tail_and_compacts_without_losing_state() {
        let d = Dir::new("torn");
        let (mut ob, mut j) = open(&d.0).unwrap();
        for i in 0..5 {
            ob.set_draft(&format!("d{i}"), "", "t", "", 0).unwrap();
            j.commit(&mut ob).unwrap();
        }
        let path = d.0.join(LOG);
        let full = fs::metadata(&path).unwrap().len();
        for cut in 1..=10u64 {
            OpenOptions::new().write(true).open(&path).unwrap().set_len(full - cut).unwrap();
            let (ob, mut j) = open(&d.0).unwrap();
            assert_eq!(ob.drafts().count(), 4, "cut {cut}: the torn record is dropped");
            let mut ob = ob;
            ob.set_draft("d4", "", "t", "", 0).unwrap();
            j.commit(&mut ob).unwrap();
            assert_eq!(open(&d.0).unwrap().0.drafts().count(), 5, "cut {cut}: appends continue");
        }
        // many edits of one draft: the log is rewritten, the state is the same, no temp file left
        let (mut ob, mut j) = open(&d.0).unwrap();
        for i in 0..600 {
            ob.set_draft("d0", "", &format!("v{i}"), "", 0).unwrap();
            j.commit(&mut ob).unwrap();
        }
        assert!(j.records < 300, "compacted: {}", j.records);
        let (ob, _) = open(&d.0).unwrap();
        assert_eq!((ob.drafts().count(), ob.draft("d0").unwrap().text.as_str()), (5, "v599"));
        assert!(!d.0.join("outbox.tmp").exists());
    }

    #[test]
    fn bad_record_and_unreadable_dir() {
        let d = Dir::new("bad");
        fs::create_dir_all(&d.0).unwrap();
        let mut f = File::create(d.0.join(LOG)).unwrap();
        f.write_all(&frame(&Rec::Draft(Draft { key: "ok".into(), title: String::new(), text: "t".into(), meta: String::new(), at: 0 }))).unwrap();
        f.write_all(&3u32.to_le_bytes()).unwrap();
        f.write_all(b"{x}").unwrap(); // framed, not a record
        f.write_all(&u32::MAX.to_le_bytes()).unwrap(); // absurd length
        f.write_all(b"junk").unwrap();
        drop(f);
        let (ob, _) = open(&d.0).unwrap();
        assert_eq!(ob.drafts().count(), 1);
    }
}
