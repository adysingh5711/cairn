//! Network glue of the forum (architecture 3.3, 4.3, 6.1, 6.2): drains the outbox to Delivery,
//! reads what arrives, runs the layered catch-up and the digest sync. The rules live in
//! `cairn_logic` (`sync`, `budget`, `outbox`, `replica`); this file only decides what to call when.
//!
//! Threading follows Pukaar: Delivery is called only from `tick`, which runs inside module calls
//! (`poll`, `start`, the Network page and the views). Listener threads only fill queues in `link.rs`.
//! Topics: `/cairn/1/<board id hex>/proto` per board, `/cairn/1/dir/proto` for board announcements,
//! `/cairn/1/idx/proto` for `SnapshotRef` (Storage snapshots, `snapshot.rs`). Storage runs on worker
//! threads (`store_blob::submit_*`): a round only starts a transfer and reads finished ones, so
//! Delivery never waits for Storage.

use crate::forum::{self, now_ms, Forum, Shared};
use crate::store_blob::Done;
use cairn_logic::budget::{self, Budget, Digest};
use cairn_logic::event::{self, Body, DecodeError, Id};
use cairn_logic::outbox::{self, SendError, State};
use cairn_logic::persist;
use cairn_logic::replica::{Outcome, Reject};
use cairn_logic::snapshot::{self, SnapshotRef};
use cairn_logic::sync::{self, DIR_TOPIC, IDX_TOPIC};
use cairn_logic::wire::{Wire, MAX_HAVE};
use cairn_logic::{Msg, SendState};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

/// `tick` does real work at most this often.
const THROTTLE_MS: u64 = 400;
/// A node that was online this recently relies on Delivery's own backfill (architecture 6.2).
const CATCHUP_AFTER_MS: u64 = 5 * 60 * 1000;
/// The Store query starts this long before `last_seen`.
const CATCHUP_MARGIN_MS: u64 = 10 * 60 * 1000;
const STORE_RETRY_MS: u64 = 60_000;
const SUBSCRIBE_RETRY_MS: u64 = 10_000;
const SEEN_SAVE_MS: u64 = 30_000;
/// Sends awaiting a final Delivery event.
const ROUTES_MAX: usize = 1024;
const LAST_SEEN: &str = "last_seen.json";
/// The snapshot refs, so a restart keeps the verified ones and their failure counts.
const REFS_FILE: &str = "snapshot_refs.json";

/// At most this many Have answers wait at once (each holds at most `MAX_ANSWER_EVENTS` ids).
const MAX_PENDING: usize = 16;

/// What the glue needs from the Delivery link. `link::Live` is the real one; tests use a fake bus.
pub trait Wirelink {
    fn ready(&mut self) -> bool;
    fn subscribe(&mut self, topic: &str) -> Result<(), String>;
    /// Returns the request id.
    fn send(&mut self, topic: &str, bytes: &[u8]) -> Result<String, String>;
    fn take_in(&mut self) -> Vec<Msg>;
    fn take_outcomes(&mut self) -> Vec<(String, SendState)>;
    /// Store catch-up for one topic. Slow: the caller does not hold the forum lock.
    fn store(&mut self, topic: &str, since_ms: i64) -> Result<Vec<Msg>, String>;
    fn info(&mut self) -> Value;
    /// Start an upload on a worker thread. Returns the ticket that `blob_done` reports.
    fn blob_put(&mut self, bytes: Vec<u8>) -> u64;
    /// Start a download of the snapshot `r` names (manifest CID, whole sha256), checked against it.
    /// Returns the ticket.
    fn blob_get(&mut self, r: &SnapshotRef) -> u64;
    fn blob_done(&mut self) -> Vec<(u64, Done)>;
    /// Parts done and parts in all of the transfer running now; (0, 0) when none.
    fn blob_progress(&mut self) -> (u32, u32) {
        (0, 0)
    }
}

/// Events dropped on receipt, by reason (the flood caps are counted in `Budget`).
#[derive(Default)]
struct Bad {
    sig: u64,
    pow: u64,
    malformed: u64,
    wrong_topic: u64,
    full: u64,
}

/// A Have answer in its random wait: the ids of our events that the peer lacks, in clock order.
/// An event of the list that shows up live from another peer is taken off, so one answerer does the work.
struct Pending {
    topic: String,
    day: u32,
    ids: Vec<Id>,
    due: u64,
}

const MAX_REFS: usize = 64;
/// Refs are unsigned and Delivery names no sender, so the board stands in for the announcer: one
/// board (real or made up) can hold at most this many slots.
const REFS_PER_BOARD: usize = 8;
/// A fresh node fetches at most this many snapshots in a row on its first start.
const GIVE_UP_IMPORT: u32 = 12;
/// A node that only checks a ref before it stays quiet gives up sooner.
const GIVE_UP_CHECK: u32 = 3;
const SNAP_SCAN_MS: u64 = 30_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RefStatus {
    /// Heard, not yet fetched.
    Heard,
    /// Fetched and imported (our own too). Suppresses our publication.
    Done,
    /// Wrong bytes, a lie inside, or no holder after many tries. Suppresses nothing.
    Bad,
}

struct RefState {
    r: SnapshotRef,
    status: RefStatus,
    fails: u32,
    next: u64,
}

type RefKey = (u32, Id, String);

/// Keep order: verified import first, then the newest day, then the fewest failures. Bad refs last.
fn rank(s: &RefState) -> (u8, u32, std::cmp::Reverse<u32>) {
    let v = match s.status {
        RefStatus::Done => 2,
        RefStatus::Heard => 1,
        RefStatus::Bad => 0,
    };
    (v, s.r.day, std::cmp::Reverse(s.fails))
}

/// Insert `s` within `REFS_PER_BOARD` and `MAX_REFS`: when full, the lowest ranked ref goes, or `s`
/// itself if it ranks lowest. So a flood of unchecked refs cannot push out verified ones.
fn admit(refs: &mut BTreeMap<RefKey, RefState>, s: RefState) -> bool {
    let key = (s.r.day, s.r.board, s.r.cid.clone());
    if refs.contains_key(&key) {
        return false;
    }
    let lowest = |refs: &BTreeMap<RefKey, RefState>, board: Option<Id>| {
        refs.iter().filter(|(k, _)| board.is_none_or(|b| k.1 == b)).min_by_key(|(_, s)| rank(s)).map(|(k, s)| (k.clone(), rank(s)))
    };
    let on_board = refs.keys().filter(|k| k.1 == s.r.board).count();
    for (full, board) in [(on_board >= REFS_PER_BOARD, Some(s.r.board)), (refs.len() >= MAX_REFS, None)] {
        if !full {
            continue;
        }
        match lowest(refs, board) {
            Some((k, r)) if r < rank(&s) => {
                refs.remove(&k);
            }
            _ => return false,
        }
    }
    refs.insert(key, s);
    true
}

/// On disk: `[ref, status (2 done, 1 heard, 0 bad), fails, next]` per ref.
type RefRow = (SnapshotRef, u8, u32, u64);

fn load_refs(dir: &Path) -> BTreeMap<RefKey, RefState> {
    let list: Vec<RefRow> = std::fs::read(dir.join(REFS_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut refs = BTreeMap::new();
    for (r, v, fails, next) in list.into_iter().filter(|row| row.0.sane()) {
        let status = [RefStatus::Bad, RefStatus::Heard, RefStatus::Done][usize::from(v.min(2))];
        admit(&mut refs, RefState { r, status, fails, next });
    }
    refs
}

fn save_refs(dir: &Path, refs: &BTreeMap<RefKey, RefState>) {
    let list: Vec<RefRow> = refs.values().map(|s| (s.r.clone(), rank(s).0, s.fails, s.next)).collect();
    if let Ok(b) = serde_json::to_vec(&list) {
        let _ = persist::write_atomic(&dir.join(REFS_FILE), &b);
    }
}

/// Retry wait: 15 s, doubling, at most 10 min.
fn backoff(fails: u32) -> u64 {
    (15_000u64 << fails.min(6)).min(600_000)
}

/// The Storage snapshot layer (D3, D8). The refs persist in `REFS_FILE`.
#[derive(Default)]
struct Snap {
    /// (day, board, cid): the newest day sorts last. Bounded by `admit`.
    refs: BTreeMap<RefKey, RefState>,
    refs_dirty: bool,
    /// (board, day) -> when to publish (u64::MAX while the upload runs), and failures so far.
    due: BTreeMap<(Id, u32), (u64, u32)>,
    scan_at: u64,
    /// The upload in flight: ticket and the pointer (cid empty until done).
    put: Option<(u64, SnapshotRef)>,
    get: Option<(u64, (u32, Id, String))>,
    /// The replica was empty at start: fetch every announced snapshot.
    fresh: bool,
    /// Test flag `CAIRN_SNAPSHOT_ONLY`: follow the index topic only, so history can come only from snapshots.
    only_idx: bool,
    /// Test flag `CAIRN_SNAPSHOT_DELAY_MS`: the wait before we publish.
    delay: Option<u64>,
    imported_refs: u64,
    imported_events: u64,
    rejected: u64,
    err: Option<String>,
    /// Parts done and in all of the transfer running now, as the Network page shows them.
    parts: (u32, u32),
}

pub struct Net {
    snap: Snap,
    budget: Budget,
    pending: Vec<Pending>,
    subscribed: HashSet<String>,
    sub_retry: u64,
    boards: BTreeSet<Id>,
    scanned: usize,
    /// Delivery message hash -> outbox key.
    routes: HashMap<String, String>,
    /// Anonymous posts wait (jitter) until this time.
    anon_at: HashMap<String, u64>,
    caught: HashSet<String>,
    known_at_ready: HashSet<String>,
    store_retry: HashMap<String, u64>,
    store_err: Option<String>,
    send_err: Option<String>,
    /// Sync buckets on the wire are local numbers, one per topic (the receiver goes by topic).
    buckets: HashMap<String, u8>,
    since: u64,
    last_seen: u64,
    saved_seen: u64,
    was_ready: bool,
    last_tick: u64,
    dirty: bool,
    bad: Bad,
    received_store: u64,
}

impl Net {
    pub fn new(dir: &Path, now: u64) -> Net {
        let last_seen = std::fs::read(dir.join(LAST_SEEN)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(0);
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let snap = Snap {
            only_idx: env("CAIRN_SNAPSHOT_ONLY").is_some(),
            delay: env("CAIRN_SNAPSHOT_DELAY_MS").and_then(|v| v.parse().ok()),
            refs: load_refs(dir),
            ..Snap::default()
        };
        Net {
            snap,
            budget: Budget::new(now),
            pending: vec![],
            subscribed: HashSet::new(),
            sub_retry: 0,
            boards: BTreeSet::new(),
            scanned: usize::MAX,
            routes: HashMap::new(),
            anon_at: HashMap::new(),
            caught: HashSet::new(),
            known_at_ready: HashSet::new(),
            store_retry: HashMap::new(),
            store_err: None,
            send_err: None,
            buckets: HashMap::new(),
            since: last_seen,
            last_seen,
            saved_seen: last_seen,
            was_ready: false,
            last_tick: 0,
            dirty: false,
            bad: Bad::default(),
            received_store: 0,
        }
    }

    /// The replica was empty at start: this node fetches every announced snapshot.
    pub(crate) fn set_fresh(&mut self, fresh: bool) {
        self.snap.fresh = fresh;
    }

    fn bucket(&mut self, topic: &str) -> u8 {
        let n = self.buckets.len() as u8;
        *self.buckets.entry(topic.into()).or_insert(n)
    }
}

fn rand() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}

fn is_anon(meta: &str) -> bool {
    serde_json::from_str::<Value>(meta).is_ok_and(|m| m["w"]["mode"] == "anonymous")
}

/// Run by every module call that wants fresh state: one Delivery bring-up step, then the forum's turn.
pub fn tick(s: &Shared) {
    crate::link::tick();
    pump(s, &mut crate::link::Live, now_ms());
}

/// One round: everything quick under the forum lock, then at most one slow Store query without it.
pub fn pump(s: &Shared, link: &mut dyn Wirelink, now: u64) {
    let plan = match forum::lock(s).as_mut() {
        Some(f) => f.net_step(link, now),
        None => return,
    };
    let Some((topic, since)) = plan else { return };
    let r = link.store(&topic, since as i64);
    if let Some(f) = forum::lock(s).as_mut() {
        f.net_store_done(&topic, r, link, now);
    }
}

impl Forum {
    fn net_scan_boards(&mut self) {
        if self.net.scanned == self.replica.len() {
            return;
        }
        self.net.scanned = self.replica.len();
        let found: Vec<Id> = self.replica.iter().filter(|e| matches!(e.u.body, Body::BoardCreate { .. })).map(|e| e.id).collect();
        self.net.boards.extend(found);
    }

    /// Directory first, then the index, then every known board.
    fn net_topics(&self) -> Vec<String> {
        if self.net.snap.only_idx {
            return vec![IDX_TOPIC.to_string()];
        }
        [DIR_TOPIC.to_string(), IDX_TOPIC.to_string()].into_iter().chain(self.net.boards.iter().map(sync::board_topic)).collect()
    }

    /// Our events on `topic`.
    fn on_topic<'a>(&'a self, topic: &str) -> impl Iterator<Item = &'a event::Event> {
        let dir = topic == DIR_TOPIC;
        let board = sync::topic_board(topic);
        self.replica.iter().filter(move |e| {
            if matches!(e.u.body, Body::BoardCreate { .. }) { dir } else { board == Some(e.u.board) }
        })
    }

    fn net_publish(&mut self, link: &mut dyn Wirelink, topic: &str, w: &Wire) {
        let Ok(b) = w.encode() else { return };
        if let Err(e) = link.send(topic, &b) {
            self.net.send_err = Some(e);
        }
    }

    /// The quick part of a round. Returns the one Store query to run next, as (topic, since ms).
    pub(crate) fn net_step(&mut self, link: &mut dyn Wirelink, now: u64) -> Option<(String, u64)> {
        if now.saturating_sub(self.net.last_tick) < THROTTLE_MS {
            return None;
        }
        self.net.last_tick = now;
        self.replica.tick(now);
        self.ob.tick(now);
        if !link.ready() {
            self.net.subscribed.clear();
            self.net.was_ready = false;
            let _ = self.commit();
            return None;
        }
        self.net_scan_boards();
        if !self.net.was_ready {
            // Link just opened. Backfill covers short gaps; a longer one (or a first run) gets the Store.
            self.net.was_ready = true;
            self.net.since = self.net.last_seen;
            self.net.caught.clear();
            self.net.known_at_ready = self.net_topics().into_iter().collect();
            if self.net.last_seen > 0 && now.saturating_sub(self.net.last_seen) < CATCHUP_AFTER_MS {
                self.net.caught = self.net.known_at_ready.clone();
            }
        }
        // 1. subscribe
        if now >= self.net.sub_retry {
            for t in self.net_topics() {
                if self.net.subscribed.contains(&t) {
                    continue;
                }
                match link.subscribe(&t) {
                    Ok(()) => {
                        self.net.subscribed.insert(t);
                    }
                    Err(e) => {
                        self.net.send_err = Some(e);
                        self.net.sub_retry = now + SUBSCRIBE_RETRY_MS;
                        break;
                    }
                }
            }
        }
        // 2. inbound
        for m in link.take_in() {
            self.net_receive(link, &m.topic, &m.payload, false, now);
        }
        self.net_scan_boards();
        self.net_answer(link, now);
        self.net_snapshots(link, now);
        // 3. send results
        for (id, st) in link.take_outcomes() {
            // Delivery 0.4 keys its events by message hash. Propagated is as good as sent (relay-only
            // networks never get messageSent), but the route stays: a NotStored may still follow.
            let Some(key) = self.net.routes.get(&id).cloned() else { continue };
            match st {
                SendState::Propagated => drop(self.ob.sent(&key, now)),
                SendState::Sent => {
                    self.net.routes.remove(&id);
                    let _ = self.ob.sent(&key, now);
                }
                SendState::Error(e) => {
                    self.net.routes.remove(&id);
                    // An entry already Sent did reach peers: it stays Sent, and the Network page says why.
                    if self.ob.failed(&key, sync::classify_send_error(&e), now, rand()).is_err() {
                        self.net.send_err = Some(e);
                    }
                }
                SendState::Queued => {}
            }
            self.net.anon_at.remove(&key);
        }
        // 4. drain the outbox
        self.net_drain(link, now);
        // 5. digests
        for t in self.net.subscribed.clone() {
            if t == IDX_TOPIC {
                continue;
            }
            let b = self.net.bucket(&t);
            if self.net.budget.try_digest(b, now, rand()) {
                let days = sync::digest(self.on_topic(&t), now);
                self.net_publish(link, &t, &Wire::Digest { bucket: b, days });
            }
        }
        if std::mem::take(&mut self.net.dirty) {
            let _ = self.log.sync();
        }
        let _ = self.commit();
        // 6. last_seen: we are online and listening
        self.net.last_seen = now;
        if now.saturating_sub(self.net.saved_seen) >= SEEN_SAVE_MS {
            self.net.saved_seen = now;
            let _ = persist::write_atomic(&self.dir.join(LAST_SEEN), now.to_string().as_bytes());
        }
        if std::mem::take(&mut self.net.snap.refs_dirty) {
            save_refs(&self.dir, &self.net.snap.refs);
        }
        // 7. catch-up: one Store query per topic and round
        for t in self.net_topics() {
            if self.net.caught.contains(&t) || !self.net.subscribed.contains(&t) || now < self.net.store_retry.get(&t).copied().unwrap_or(0) {
                continue;
            }
            if !self.net.budget.try_store_query(now) {
                return None;
            }
            let since = if self.net.known_at_ready.contains(&t) { self.net.since.saturating_sub(CATCHUP_MARGIN_MS) } else { 0 };
            return Some((t, since));
        }
        None
    }

    /// The Store answered (or not): feed the replica with `source: store`.
    pub(crate) fn net_store_done(&mut self, topic: &str, r: Result<Vec<Msg>, String>, link: &mut dyn Wirelink, now: u64) {
        match r {
            Ok(msgs) => {
                self.net.caught.insert(topic.into());
                self.net.store_err = None;
                for m in msgs {
                    self.net_receive(link, &m.topic, &m.payload, true, now);
                }
                self.net_scan_boards();
            }
            Err(e) => {
                self.net.store_err = Some(e);
                self.net.store_retry.insert(topic.into(), now + STORE_RETRY_MS);
            }
        }
        if std::mem::take(&mut self.net.dirty) {
            let _ = self.log.sync();
        }
    }

    fn net_drain(&mut self, link: &mut dyn Wirelink, now: u64) {
        // The queue in the order `drain` will walk it, so `allow` knows which entry it is asked about.
        let mut queued: Vec<(String, bool)> = vec![];
        for e in self.ob.entries() {
            match &e.state {
                State::Failed { retry_at: Some(_), .. } => break,
                State::Queued if e.event.is_some() => queued.push((e.key.clone(), is_anon(&e.meta))),
                _ => {}
            }
        }
        if queued.is_empty() {
            return;
        }
        let r = rand();
        let mut i = 0;
        let mut topics: Vec<String> = vec![];
        let Net { budget, anon_at, routes, .. } = &mut self.net;
        // ponytail: the forum lock is held over these Delivery calls (10 to 50 ms each, the budget
        // allows a burst of 3). Move sends to a worker if the UI ever stalls on them.
        let last = self.ob.drain(
            now,
            r,
            || {
                let (key, anon) = &queued[i];
                i += 1;
                if *anon && now < *anon_at.entry(key.clone()).or_insert(now + budget::anon_delay(rand())) {
                    return false;
                }
                budget.try_post(now)
            },
            |key, bytes| {
                let ev = event::decode(bytes).map_err(|_| SendError::Refused("the stored event does not decode".into()))?;
                let w = Wire::Event(bytes.to_vec()).encode().map_err(|_| SendError::Refused("the event is too large to send".into()))?;
                let topic = sync::topic_for(&ev);
                let id = link.send(&topic, &w).map_err(|e| sync::classify_send_error(&e))?;
                topics.push(topic);
                // ponytail: a Propagated with no Sent or Error after it leaves its route here (relay-only
                // networks: every post). The cap clears them all; an entry then times out and is sent again.
                if routes.len() >= ROUTES_MAX {
                    routes.clear();
                }
                routes.insert(id, key.into());
                Ok(())
            },
        );
        if last.is_some() {
            self.net.send_err = last;
        } else if !topics.is_empty() {
            self.net.send_err = None; // Delivery took a send: an earlier refusal is over
        }
        for t in topics {
            let b = self.net.bucket(&t);
            self.net.budget.note_event(b, now); // our own post: digests speed up
        }
    }

    /// One message from Delivery or the Store.
    fn net_receive(&mut self, link: &mut dyn Wirelink, topic: &str, payload: &[u8], store: bool, now: u64) {
        if !self.net.subscribed.contains(topic) {
            return; // the link's own test topic, or one we do not follow
        }
        let idx = topic == IDX_TOPIC;
        match Wire::decode(payload) {
            Err(_) => self.net.bad.malformed += 1,
            Ok(Wire::SnapshotRef(r)) if idx => self.net_ref(r, now),
            Ok(_) if idx => self.net.bad.wrong_topic += 1,
            Ok(Wire::SnapshotRef(_)) => self.net.bad.wrong_topic += 1,
            Ok(Wire::Event(b)) => self.net_event(topic, &b, store, now),
            Ok(Wire::Digest { days, .. }) => self.net_digest(link, topic, &days, now),
            Ok(Wire::Have { day, ids, .. }) => self.net_have(topic, day, &ids, now),
        }
    }

    fn net_event(&mut self, topic: &str, bytes: &[u8], store: bool, now: u64) {
        let ev = match event::decode(bytes) {
            Ok(e) => e,
            Err(DecodeError::BadSig | DecodeError::BadKey) => return self.net.bad.sig += 1,
            Err(_) => return self.net.bad.malformed += 1,
        };
        if sync::topic_for(&ev) != topic {
            return self.net.bad.wrong_topic += 1;
        }
        if self.replica.get(&ev.id).is_some() {
            // Our own post showed up (Store, or a peer replaying it; Delivery 0.4 never echoes our own publish): it is out.
            if let Some(key) = self.ob.seen(&ev.id, now) {
                self.net.anon_at.remove(&key);
            }
            if !store {
                // A peer sent it live: whoever asked for it has it. Our answer for it is not needed.
                self.net.pending.iter_mut().filter(|p| p.topic == topic).for_each(|p| p.ids.retain(|i| *i != ev.id));
            }
            return;
        }
        if self.net.budget.admit(&ev.pubkey, &ev.u.board, now).is_err() {
            return; // counted by the budget, and never re-served
        }
        self.net_add(ev, topic, store, now);
    }

    /// The one way an event enters the replica from the network: signature already checked by
    /// `decode`, proof-of-work and caps checked by the replica. Some(true) is new, Some(false) held
    /// already, None refused (counted in `bad`).
    fn net_add(&mut self, ev: event::Event, topic: &str, store: bool, now: u64) -> Option<bool> {
        let (hlc, bytes) = (ev.u.hlc, ev.bytes.clone());
        match self.replica.insert(ev.clone(), now) {
            Ok(Outcome::Duplicate) => Some(false),
            Ok(_) => {
                self.touch_event(&ev);
                let _ = self.log.append(&bytes);
                self.hlc.observe(hlc);
                let b = self.net.bucket(topic);
                self.net.budget.note_event(b, now);
                self.net.received_store += u64::from(store);
                self.net.dirty = true;
                Some(true)
            }
            Err(Reject::Pow) => {
                self.net.bad.pow += 1;
                None
            }
            Err(Reject::Decode(_)) => {
                self.net.bad.malformed += 1;
                None
            }
            Err(Reject::Full) => {
                self.net.bad.full += 1;
                None
            }
        }
    }

    /// A peer's digest: note a match (we stay quiet), and ask for the days where it has more or other.
    /// Unsigned, so the intake limit comes before any work on it.
    // ponytail: the digest scans the whole replica; the intake limit (about 0.5 per s per topic) bounds it.
    // A cached digest per topic is the upgrade if boards get very large.
    fn net_digest(&mut self, link: &mut dyn Wirelink, topic: &str, theirs: &Digest, now: u64) {
        let b = self.net.bucket(topic);
        if !self.net.budget.allow_digest_in(b, now) {
            return;
        }
        let ours = sync::digest(self.on_topic(topic), now);
        self.net.budget.heard(b, theirs, &ours, now);
        for d in sync::days_to_ask(&ours, theirs) {
            if self.net.budget.try_have(b, d, now) {
                let ids = sync::have_ids(self.on_topic(topic), d, MAX_HAVE);
                self.net_publish(link, topic, &Wire::Have { bucket: b, day: d, ids });
            }
        }
    }

    /// A peer lists what it has for a day (unsigned). Cheap checks first: the intake limit and the
    /// answer budget, before any scan. Then the ids of what it lacks (at most 50) wait a random
    /// 0 to 3 s in `pending`, so that peers do not all answer the same Have.
    fn net_have(&mut self, topic: &str, day: u32, ids: &[[u8; 8]], now: u64) {
        let b = self.net.bucket(topic);
        if !self.net.budget.allow_have_in(b, now) {
            return;
        }
        if self.net.pending.len() >= MAX_PENDING || self.net.pending.iter().any(|p| p.topic == topic && p.day == day) {
            return;
        }
        let missing: Vec<Id> = sync::missing_for(self.on_topic(topic), day, ids).iter().take(budget::MAX_ANSWER_EVENTS).map(|e| e.id).collect();
        if !missing.is_empty() {
            self.net.pending.push(Pending { topic: topic.into(), day, ids: missing, due: now + budget::answer_wait(rand()) });
        }
    }

    /// Answers whose wait is over: send the events nobody else sent, within the answer budget.
    fn net_answer(&mut self, link: &mut dyn Wirelink, now: u64) {
        if self.net.pending.iter().all(|p| p.due > now) {
            return;
        }
        let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.net.pending).into_iter().partition(|p| p.due <= now);
        self.net.pending = wait;
        for p in due {
            let list: Vec<Vec<u8>> = p.ids.iter().filter_map(|id| self.replica.get(id)).map(|e| e.bytes.clone()).collect();
            let bytes = list.iter().map(Vec::len).sum();
            let k = self.net.budget.try_answer(list.len(), bytes, now);
            for b in list.into_iter().take(k) {
                self.net_publish(link, &p.topic, &Wire::Event(b));
            }
        }
    }

    // ---- Storage snapshots (D3, D8) ----

    /// A pointer arrived on the index topic. Unsigned, so it is only a hint: bounded, deduped, and
    /// trusted for nothing until its bytes pass `snapshot::open` and the replica.
    fn net_ref(&mut self, r: SnapshotRef, now: u64) {
        let today = sync::today(now);
        if !self.net.budget.allow_ref_in(now) || r.day > today || r.day + 60 < today {
            return;
        }
        self.net.snap.refs_dirty |= admit(&mut self.net.snap.refs, RefState { r, status: RefStatus::Heard, fails: 0, next: 0 });
    }

    /// The refs for `(board, day)` that are not known bad: (one is fetched or ours, one is not checked yet).
    fn snap_heard(&self, board: &Id, day: u32) -> (bool, bool) {
        let mut r = (false, false);
        for (_, s) in self.net.snap.refs.range((day, *board, String::new())..).take_while(|(k, _)| k.0 == day && k.1 == *board) {
            r.0 |= s.status == RefStatus::Done;
            r.1 |= s.status == RefStatus::Heard;
        }
        r
    }

    fn snap_import_all(&self) -> bool {
        self.net.snap.fresh || self.history_node()
    }

    /// One round of the snapshot layer: read finished transfers, find what to publish, start at most
    /// one upload and one download. Nothing here waits for Storage.
    fn net_snapshots(&mut self, link: &mut dyn Wirelink, now: u64) {
        self.net.snap.parts = link.blob_progress();
        for (t, d) in link.blob_done() {
            match d {
                Done::Put(r) => self.snap_put_done(link, t, r, now),
                Done::Get(r) => self.snap_get_done(t, r, now),
            }
        }
        self.snap_scan(now);
        // publish: the first day whose wait is over, if nobody announced it meanwhile
        let due: Vec<(Id, u32)> = self.net.snap.due.iter().filter(|(_, d)| d.0 <= now).map(|(k, _)| *k).collect();
        for (board, day) in due {
            match self.snap_heard(&board, day) {
                (true, _) => {
                    self.net.snap.due.remove(&(board, day)); // announced and checked: we stay quiet
                    continue;
                }
                (false, true) => continue, // heard, not checked yet: the download below checks it first
                (false, false) => {}
            }
            if self.net.snap.put.is_some() || !self.net.budget.try_snapshot(&board, day, now) {
                break;
            }
            match snapshot::build(self.replica.iter(), board, day) {
                None => {
                    self.net.snap.due.remove(&(board, day));
                }
                Some(b) => {
                    let r = b.reference(board, day, String::new());
                    let t = link.blob_put(b.bytes);
                    self.net.snap.put = Some((t, r));
                    self.net.snap.due.insert((board, day), (u64::MAX, self.net.snap.due.get(&(board, day)).map_or(0, |d| d.1)));
                }
            }
        }
        // download: everything for a fresh node or a history node; otherwise only the refs of days we
        // were about to publish, to check that a holder really has them before we stay quiet.
        if self.net.snap.get.is_none() {
            let all = self.snap_import_all();
            // Fewest failures first, then the newest day: a ref nobody holds cannot starve the others.
            let pick = self
                .net
                .snap
                .refs
                .iter()
                .filter(|(k, s)| {
                    s.status == RefStatus::Heard
                        && s.next <= now
                        && (all || self.net.snap.due.get(&(k.1, k.0)).is_some_and(|d| d.0 <= now))
                })
                .min_by_key(|(k, s)| (s.fails, std::cmp::Reverse(k.0)));
            if let Some((k, s)) = pick {
                let (k, r) = (k.clone(), s.r.clone());
                let t = link.blob_get(&r);
                self.net.snap.get = Some((t, k));
            }
        }
    }

    /// Days with events that this node holds and nobody has announced: queue them with a random wait.
    fn snap_scan(&mut self, now: u64) {
        if now < self.net.snap.scan_at {
            return;
        }
        self.net.snap.scan_at = now + SNAP_SCAN_MS;
        let today = sync::today(now);
        let mut held: BTreeSet<(Id, u32)> = BTreeSet::new();
        for e in self.replica.iter() {
            let d = sync::day(e);
            if d + 1 < today || d > today || matches!(e.u.body, Body::BoardCreate { .. } | Body::Link { .. }) {
                continue;
            }
            held.insert((e.u.board, d));
        }
        for (board, day) in held {
            if self.net.snap.due.contains_key(&(board, day)) {
                continue;
            }
            if self.snap_heard(&board, day).0 {
                continue;
            }
            // A ref we heard but never checked is verified when the wait is over, before we stay quiet.
            let wait = self.net.snap.delay.unwrap_or_else(|| budget::snapshot_wait(rand()));
            self.net.snap.due.insert((board, day), (now + wait, 0));
        }
        while self.net.snap.due.len() > 2000 {
            self.net.snap.due.pop_last();
        }
    }

    fn snap_put_done(&mut self, link: &mut dyn Wirelink, t: u64, r: Result<String, String>, now: u64) {
        if self.net.snap.put.as_ref().map(|p| p.0) != Some(t) {
            return;
        }
        let (_, mut rf) = self.net.snap.put.take().expect("checked");
        let key = (rf.board, rf.day);
        match r {
            Ok(cid) => {
                rf.cid = cid.clone();
                self.net.snap.due.remove(&key);
                self.net.budget.note_snapshot(&rf.board, rf.day, now);
                self.net_publish(link, IDX_TOPIC, &Wire::SnapshotRef(rf.clone()));
                self.net.snap.refs.remove(&(rf.day, rf.board, cid));
                admit(&mut self.net.snap.refs, RefState { r: rf, status: RefStatus::Done, fails: 0, next: 0 });
                self.net.snap.refs_dirty = true;
                self.net.snap.err = None;
            }
            Err(e) => {
                let fails = self.net.snap.due.get(&key).map_or(0, |d| d.1);
                self.net.snap.due.insert(key, (now + backoff(fails), fails + 1));
                self.net.snap.err = Some(e);
            }
        }
    }

    fn snap_get_done(&mut self, t: u64, r: Result<Vec<u8>, String>, now: u64) {
        if self.net.snap.get.as_ref().map(|g| g.0) != Some(t) {
            return;
        }
        let (_, key) = self.net.snap.get.take().expect("checked");
        let Some(rf) = self.net.snap.refs.get(&key).map(|s| s.r.clone()) else { return };
        let all = self.snap_import_all();
        let outcome = r.and_then(|bytes| snapshot::open(&bytes, &rf).map_err(|e| format!("bad snapshot: {e:?}")));
        let status = match outcome {
            Ok(list) => {
                let (mut lies, mut added) = (0u64, 0u64);
                for b in list {
                    match event::decode(&b) {
                        Ok(ev) if snapshot::belongs(&ev, &rf) => {
                            let topic = sync::topic_for(&ev);
                            let (p0, m0) = (self.net.bad.pow, self.net.bad.malformed);
                            match self.net_add(ev, &topic, false, now) {
                                Some(new) => added += u64::from(new),
                                None => lies += u64::from(self.net.bad.pow + self.net.bad.malformed > p0 + m0),
                            }
                        }
                        _ => lies += 1,
                    }
                }
                self.net_scan_boards();
                self.net.snap.imported_events += added;
                self.net.snap.rejected += lies;
                if lies > 0 {
                    self.net.snap.err = Some(format!("{lies} events of a snapshot were refused"));
                    RefStatus::Bad
                } else {
                    self.net.snap.imported_refs += 1;
                    self.net.snap.err = None;
                    RefStatus::Done
                }
            }
            Err(e) => {
                self.net.snap.err = Some(e.clone());
                // A holder that sent wrong bytes is not retried. One that is just offline is.
                let wrong = e.contains("mismatch") || e.contains("bad snapshot");
                let s = self.net.snap.refs.get_mut(&key).expect("checked");
                s.fails += 1;
                s.next = now + backoff(s.fails);
                if wrong || s.fails >= if all { GIVE_UP_IMPORT } else { GIVE_UP_CHECK } {
                    RefStatus::Bad
                } else {
                    RefStatus::Heard
                }
            }
        };
        if let Some(s) = self.net.snap.refs.get_mut(&key) {
            s.status = status;
        }
        self.net.snap.refs_dirty = true;
        self.net.dirty = true;
    }

    /// `idle`, `waiting` (a snapshot is queued to publish), `uploading`, `downloading`, `fetching`
    /// (refs known, waiting for a holder or a retry), `imported`, or `failed` (the last try failed).
    fn snap_state(&self) -> &'static str {
        let sn = &self.net.snap;
        if sn.get.is_some() {
            "downloading"
        } else if sn.put.is_some() {
            "uploading"
        } else if sn.err.is_some() {
            "failed"
        } else if sn.refs.values().any(|s| s.status == RefStatus::Heard) && self.snap_import_all() {
            "fetching"
        } else if sn.imported_refs > 0 {
            "imported"
        } else if !sn.due.is_empty() {
            "waiting"
        } else {
            "idle"
        }
    }

    /// A fingerprint of what the Network page shows, minus the clock (`last_seen`).
    pub(crate) fn net_sig(&self, link: &str) -> u64 {
        use std::hash::{Hash, Hasher};
        let n = &self.net;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (link, format!("{:?}", n.budget.counters), n.subscribed.len(), n.boards.len(), n.received_store).hash(&mut h);
        (self.snap_state(), n.snap.imported_refs, n.snap.imported_events, n.snap.refs.len(), &n.snap.err, n.snap.parts).hash(&mut h);
        (n.bad.sig, n.bad.pow, n.bad.malformed, n.bad.wrong_topic, n.bad.full, &n.store_err, &n.send_err).hash(&mut h);
        h.finish()
    }

    /// Network page: link state, counters, last_seen, pending sends.
    pub fn network_status(&mut self, link_info: Value) -> Result<Value, (&'static str, String)> {
        let c = self.net.budget.counters;
        let pending = self.ob.entries().iter().filter(|e| !matches!(e.state, State::Sent { .. })).count();
        let topics: BTreeMap<_, _> = self.net.subscribed.iter().map(|t| (t.clone(), true)).collect();
        let mut v = link_info;
        v["peers"] = Value::Null; // Delivery's module API does not list peers
        v["topics"] = json!(topics.keys().collect::<Vec<_>>());
        v["boards"] = json!(self.net.boards.len());
        v["last_seen"] = json!(self.net.last_seen);
        v["outbox_pending"] = json!(pending);
        v["counters"] = json!({
            "sent": c.sent, "deferred": c.deferred, "received": c.received, "received_store": self.net.received_store,
            "suppressed": c.suppressed,
            "dropped": {
                "intake": c.dropped_intake,
                "key": c.dropped_key, "board": c.dropped_board, "global": c.dropped_global,
                "bad_sig": self.net.bad.sig, "bad_pow": self.net.bad.pow, "malformed": self.net.bad.malformed,
                "wrong_topic": self.net.bad.wrong_topic, "full": self.net.bad.full,
            },
        });
        let sn = &self.net.snap;
        v["snapshot_state"] = json!(self.snap_state());
        v["snapshot_error"] = json!(sn.err);
        v["snapshots"] = json!({
            "history_node": self.history_node(), "refs": sn.refs.len(), "published": c.snapshots,
            "imported_refs": sn.imported_refs, "imported_events": sn.imported_events, "rejected": sn.rejected,
            "parts_done": sn.parts.0, "parts_total": sn.parts.1,
        });
        v["store_error"] = json!(self.net.store_err);
        v["net_error"] = json!(self.net.send_err);
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forum::tests::{j, open, settle, who, Dir};
    use crate::CairnCoreModule;
    use std::sync::{Arc, Mutex};

    /// An in-memory Delivery 0.4: every node subscribed to a topic gets what is sent on it, except the
    /// sender (a node no longer receives its own publish). `send` refuses with `refuse` while it is set,
    /// and answers with the events in `next_events` (one per send, then `Sent`).
    #[derive(Default)]
    struct Bus {
        inbox: Vec<Vec<Msg>>,
        outc: Vec<Vec<(String, SendState)>>,
        subs: Vec<HashSet<String>>,
        up: Vec<bool>,
        /// Live delivery to this node is lost (the Store still has it).
        deaf: Vec<bool>,
        /// Delivery's send events (messagePropagated, messageSent) are lost, as during a re-arm.
        mute: bool,
        /// `send` fails with this text and emits no event, as a refused send does.
        refuse: Option<String>,
        /// The events of the next sends, in order. With none left a send is answered by `Sent`.
        next_events: Vec<Vec<SendState>>,
        /// The Store keeps these.
        log: Vec<(String, Vec<u8>)>,
        next: u64,
        sent: Vec<(usize, String, Wire)>,
        /// Storage: blobs by CID, while a holder is online. `holders_up` false means nobody can serve.
        blobs: HashMap<String, Vec<u8>>,
        no_holders: bool,
        gets: u64,
        done: Vec<Vec<(u64, Done)>>,
        /// What `blob_progress` answers.
        progress: (u32, u32),
    }

    struct Fake(usize, Arc<Mutex<Bus>>);

    fn join(bus: &Arc<Mutex<Bus>>) -> Fake {
        let mut b = bus.lock().unwrap();
        b.inbox.push(vec![]);
        b.outc.push(vec![]);
        b.subs.push(HashSet::new());
        b.up.push(true);
        b.deaf.push(false);
        b.done.push(vec![]);
        Fake(b.inbox.len() - 1, bus.clone())
    }

    impl Wirelink for Fake {
        fn ready(&mut self) -> bool {
            self.1.lock().unwrap().up[self.0]
        }
        fn subscribe(&mut self, topic: &str) -> Result<(), String> {
            self.1.lock().unwrap().subs[self.0].insert(topic.into());
            Ok(())
        }
        fn send(&mut self, topic: &str, bytes: &[u8]) -> Result<String, String> {
            let mut b = self.1.lock().unwrap();
            if !b.up[self.0] {
                return Err("offline".into());
            }
            if let Some(e) = b.refuse.clone() {
                return Err(e);
            }
            b.next += 1;
            let id = format!("r{}", b.next);
            b.log.push((topic.into(), bytes.to_vec()));
            if let Ok(w) = Wire::decode(bytes) {
                b.sent.push((self.0, topic.into(), w));
            }
            for n in 0..b.inbox.len() {
                if n != self.0 && b.subs[n].contains(topic) && b.up[n] && !b.deaf[n] {
                    let m = Msg { hash: format!("{id}-{n}"), topic: topic.into(), payload: bytes.to_vec(), source: "live".into(), ts: 0 };
                    b.inbox[n].push(m);
                }
            }
            if !b.mute {
                let evs = if b.next_events.is_empty() { vec![SendState::Sent] } else { b.next_events.remove(0) };
                b.outc[self.0].extend(evs.into_iter().map(|e| (id.clone(), e)));
            }
            Ok(id)
        }
        fn take_in(&mut self) -> Vec<Msg> {
            std::mem::take(&mut self.1.lock().unwrap().inbox[self.0])
        }
        fn take_outcomes(&mut self) -> Vec<(String, SendState)> {
            std::mem::take(&mut self.1.lock().unwrap().outc[self.0])
        }
        fn store(&mut self, topic: &str, _: i64) -> Result<Vec<Msg>, String> {
            let b = self.1.lock().unwrap();
            Ok(b.log.iter().filter(|(t, _)| t == topic).map(|(t, p)| Msg { hash: "h".into(), topic: t.clone(), payload: p.clone(), source: "store".into(), ts: 0 }).collect())
        }
        fn info(&mut self) -> Value {
            json!({ "link": "Ready" })
        }
        fn blob_put(&mut self, bytes: Vec<u8>) -> u64 {
            let mut b = self.1.lock().unwrap();
            b.next += 1;
            let t = b.next;
            let cid = format!("zB{}", sync::hex(&cairn_logic::event::sha256(&bytes)[..16]));
            b.blobs.insert(cid.clone(), bytes);
            b.done[self.0].push((t, Done::Put(Ok(cid))));
            t
        }
        fn blob_get(&mut self, r: &SnapshotRef) -> u64 {
            let (cid, sha) = (r.cid.as_str(), r.sha256);
            let mut b = self.1.lock().unwrap();
            b.next += 1;
            let t = b.next;
            b.gets += 1;
            let r = match b.blobs.get(cid) {
                Some(x) if !b.no_holders && cairn_logic::event::sha256(x) == sha => Ok(x.clone()),
                Some(_) if !b.no_holders => Err("download: sha256 mismatch".to_string()),
                _ => Err("Failed to start download".to_string()),
            };
            b.done[self.0].push((t, Done::Get(r)));
            t
        }
        fn blob_done(&mut self) -> Vec<(u64, Done)> {
            std::mem::take(&mut self.1.lock().unwrap().done[self.0])
        }
        fn blob_progress(&mut self) -> (u32, u32) {
            self.1.lock().unwrap().progress
        }
    }

    struct Node {
        c: crate::Cairn,
        link: Fake,
        _d: Dir,
    }

    fn node(bus: &Arc<Mutex<Bus>>, name: &str) -> Node {
        let d = Dir::new(name);
        Node { c: open(&d), link: join(bus), _d: d }
    }

    impl Node {
        fn pump(&mut self, now: u64) {
            pump(&self.c.f, &mut self.link, now);
        }
        fn status(&mut self) -> Value {
            let v = forum::call(&self.c.f, |f| f.network_status(json!({})));
            serde_json::from_str(&v).unwrap()
        }
        fn threads(&mut self, board: &str) -> usize {
            j(self.c.board_view(board.into()))["threads"].as_array().unwrap().len()
        }
        fn outbox(&mut self) -> Vec<Value> {
            j(self.c.outbox_list())["entries"].as_array().unwrap().clone()
        }
    }

    /// Run all nodes for `secs` seconds of fake time, one round per second.
    fn run(nodes: &mut [&mut Node], t: &mut u64, secs: u64) {
        for _ in 0..secs {
            *t += 1000;
            for n in nodes.iter_mut() {
                n.pump(*t);
            }
        }
    }

    fn start_time() -> u64 {
        now_ms() + 10_000
    }

    fn account_board(a: &mut Node) -> (String, String) {
        let acct = j(a.c.account_create("Asha".into(), "per_board".into()))["account"]["id"].as_str().unwrap().to_string();
        j(a.c.board_create(acct.clone(), "General".into(), "Anything".into()));
        settle(&mut a.c);
        let board = j(a.c.boards_list())["boards"][0]["id"].as_str().unwrap().to_string();
        (acct, board)
    }

    #[test]
    fn a_late_node_catches_up_from_the_store_then_follows_live_and_replies_come_back() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let (mut a, mut b) = (node(&bus, "net-a"), node(&bus, "net-b"));
        let mut t = start_time();
        let (acct, board) = account_board(&mut a);
        j(a.c.thread_create(acct.clone(), board.clone(), "Hello".into(), "first post".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a], &mut t, 5);
        assert!(a.outbox().iter().all(|e| e["state"] == "sent"), "{:?}", a.outbox());
        // B starts later: the board comes from the directory's Store query, the thread from the board's.
        bus.lock().unwrap().deaf[1] = true; // nothing live reaches B before it is up to date
        run(&mut [&mut a, &mut b], &mut t, 6);
        assert_eq!(j(b.c.boards_list())["boards"][0]["id"], board.as_str());
        assert_eq!(b.threads(&board), 1);
        assert!(b.status()["counters"]["received_store"].as_u64().unwrap() >= 2);
        // B replies (live from here on); A sees it.
        bus.lock().unwrap().deaf[1] = false;
        let thread = j(b.c.board_view(board.clone()))["threads"][0]["id"].as_str().unwrap().to_string();
        let acct_b = j(b.c.account_create("Bo".into(), "per_board".into()))["account"]["id"].as_str().unwrap().to_string();
        j(b.c.reply_create(acct_b, board.clone(), thread.clone(), String::new(), "hi back".into(), who("uid", "", false), String::new()));
        settle(&mut b.c);
        run(&mut [&mut a, &mut b], &mut t, 5);
        let tv = j(a.c.thread_view(thread));
        assert_eq!(tv["thread"]["reply_count"], 1);
        assert_eq!(tv["replies"][0]["post"]["text"], "hi back");
        assert!(b.outbox().iter().all(|e| e["state"] == "sent"));
    }

    /// Delivery's send events are lost (the SDK drops them while it re-arms). Delivery 0.4 does not echo our
    /// own publish, so nothing confirms the post: it is sent again with the same id, then Failed with Retry.
    #[test]
    fn a_post_whose_send_events_are_lost_is_sent_again_then_waits_for_retry() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let (mut a, mut b) = (node(&bus, "mute-a"), node(&bus, "mute-b"));
        let mut t = start_time();
        let (acct, board) = account_board(&mut a);
        run(&mut [&mut a, &mut b], &mut t, 6); // the Store catch-up of the board is done
        // no events, and nothing replays our events to us either
        bus.lock().unwrap().mute = true;
        bus.lock().unwrap().deaf[0] = true;
        let before = events_sent(&bus, 0);
        j(a.c.thread_create(acct, board.clone(), "Quiet".into(), "no answer".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a, &mut b], &mut t, 2);
        assert_eq!(a.outbox().last().unwrap()["state"], "sending");
        run(&mut [&mut a, &mut b], &mut t, 6 * 31);
        assert_eq!(a.outbox().last().unwrap()["state"], "failed", "{:?}", a.outbox());
        assert_eq!(events_sent(&bus, 0) - before, outbox::MAX_ATTEMPTS as usize);
        assert_eq!(b.threads(&board), 1, "B has it once");
        // Retry, and this time the events arrive: sent
        bus.lock().unwrap().mute = false;
        bus.lock().unwrap().deaf[0] = false;
        let key = a.outbox().last().unwrap()["key"].as_str().unwrap().to_string();
        j(a.c.outbox_retry(key));
        run(&mut [&mut a, &mut b], &mut t, 4);
        assert_eq!(a.outbox().last().unwrap()["state"], "sent");
    }

    /// Delivery 0.4 refuses a send it cannot take: no event, no retry of its own. The entry stays in the
    /// outbox, shown as failed with a timer, tries nothing up, and goes out once the link takes it.
    #[test]
    fn a_refused_send_stays_pending_and_goes_out_when_delivery_takes_it() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let (mut a, mut b) = (node(&bus, "busy-a"), node(&bus, "busy-b"));
        let mut t = start_time();
        let (acct, board) = account_board(&mut a);
        run(&mut [&mut a, &mut b], &mut t, 6);
        bus.lock().unwrap().refuse = Some("send: no peer reachable (NotConnected)".into());
        let before = events_sent(&bus, 0);
        j(a.c.thread_create(acct, board.clone(), "Waits".into(), "not connected yet".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        // far past the 6 tries a Retry would get
        run(&mut [&mut a, &mut b], &mut t, 20 * 31);
        let e = a.outbox();
        let last = e.last().unwrap();
        assert_eq!(last["state"], "failed", "{last:?}");
        assert!(last["retry_at"].as_u64().is_some(), "a timer, not 'press Retry': {last:?}");
        assert!(last["error"].as_str().unwrap().contains("NotConnected"));
        assert_eq!(last["attempts"], 0);
        assert_eq!(events_sent(&bus, 0), before);
        assert_eq!(b.threads(&board), 0);
        assert_eq!(a.status()["outbox_pending"], 1);
        bus.lock().unwrap().refuse = None;
        run(&mut [&mut a, &mut b], &mut t, 40);
        assert_eq!(a.outbox().last().unwrap()["state"], "sent");
        assert_eq!(b.threads(&board), 1);
        assert!(a.status()["net_error"].is_null(), "{:?}", a.status()["net_error"]);
    }

    #[test]
    fn not_propagated_is_retried_and_not_stored_is_a_failure_for_the_user() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let (mut a, mut b) = (node(&bus, "kind-a"), node(&bus, "kind-b"));
        let mut t = start_time();
        let (acct, board) = account_board(&mut a);
        run(&mut [&mut a, &mut b], &mut t, 6);
        let err = |k: &str| SendState::Error(format!("no luck ({k})"));
        // NotPropagated: waits, then goes out again and is sent
        bus.lock().unwrap().next_events = vec![vec![err("NotPropagated")]];
        j(a.c.thread_create(acct.clone(), board.clone(), "One".into(), "retry me".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a, &mut b], &mut t, 3);
        let e = a.outbox().last().unwrap().clone();
        assert_eq!(e["state"], "failed");
        assert!(e["retry_at"].as_u64().is_some() && e["refused"] == false, "{e:?}");
        run(&mut [&mut a, &mut b], &mut t, 20);
        assert_eq!(a.outbox().last().unwrap()["state"], "sent");
        // NotStored before any propagation: failed, nothing scheduled, the user's Retry sends it again
        bus.lock().unwrap().next_events = vec![vec![err("NotStored")]];
        j(a.c.thread_create(acct.clone(), board.clone(), "Two".into(), "not stored".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a, &mut b], &mut t, 200);
        let e = a.outbox().last().unwrap().clone();
        assert_eq!((&e["state"], &e["refused"]), (&json!("failed"), &json!(false)));
        assert!(e["retry_at"].is_null() && e["error"].as_str().unwrap().contains("NotStored"), "{e:?}");
        j(a.c.outbox_retry(e["key"].as_str().unwrap().to_string()));
        run(&mut [&mut a, &mut b], &mut t, 4);
        assert_eq!(a.outbox().last().unwrap()["state"], "sent");
        // NotStored after the message propagated: it stays Sent (it did reach peers), the Network page says why
        bus.lock().unwrap().next_events = vec![vec![SendState::Propagated, err("NotStored")]];
        j(a.c.thread_create(acct, board, "Three".into(), "late".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a, &mut b], &mut t, 4);
        assert_eq!(a.outbox().last().unwrap()["state"], "sent");
        assert!(a.status()["net_error"].as_str().unwrap().contains("NotStored"), "{:?}", a.status()["net_error"]);
    }

    #[test]
    fn a_post_made_offline_waits_in_the_outbox_then_goes_out_with_the_same_id() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let (mut a, mut b) = (node(&bus, "off-a"), node(&bus, "off-b"));
        let mut t = start_time();
        let (acct, board) = account_board(&mut a);
        run(&mut [&mut a, &mut b], &mut t, 6);
        assert_eq!(j(b.c.boards_list())["boards"].as_array().unwrap().len(), 1);
        bus.lock().unwrap().up[0] = false;
        j(a.c.thread_create(acct, board.clone(), "Offline".into(), "typed offline".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a, &mut b], &mut t, 10);
        let e = a.outbox();
        assert_eq!(e.last().unwrap()["state"], "queued");
        let id = e.last().unwrap()["id"].as_str().unwrap().to_string();
        assert_eq!(a.status()["outbox_pending"], 1);
        assert_eq!(b.threads(&board), 0);
        bus.lock().unwrap().up[0] = true;
        run(&mut [&mut a, &mut b], &mut t, 5);
        assert_eq!(a.outbox().last().unwrap()["state"], "sent");
        assert_eq!(a.outbox().last().unwrap()["id"], id.as_str());
        let bv = j(b.c.board_view(board));
        assert_eq!(bv["threads"][0]["id"], id.as_str());
    }

    #[test]
    fn anonymous_posts_wait_a_random_delay_then_go_out_once() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let mut a = node(&bus, "anon-a");
        let mut t = start_time();
        let (acct, board) = account_board(&mut a);
        run(&mut [&mut a], &mut t, 3);
        let sent_before = bus.lock().unwrap().sent.len();
        j(a.c.thread_create(acct, board, "Anon".into(), "who".into(), who("anonymous", "", false), String::new()));
        settle(&mut a.c);
        let t0 = t;
        run(&mut [&mut a], &mut t, 25);
        // sent once, within the 20 s window (the delay is 0 to 20 s)
        assert_eq!(a.outbox().last().unwrap()["state"], "sent");
        assert!(t - t0 >= 25_000);
        assert!(bus.lock().unwrap().sent.iter().skip(sent_before).any(|(_, _, w)| matches!(w, Wire::Event(_))));
    }

    #[test]
    fn digest_sync_repairs_events_that_gossip_lost() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let (mut a, mut b) = (node(&bus, "dg-a"), node(&bus, "dg-b"));
        snap_cfg(&b, |s| s.fresh = false); // B has history; a fresh node would recover through the snapshot instead
        let mut t = start_time();
        let (acct, board) = account_board(&mut a);
        run(&mut [&mut a, &mut b], &mut t, 6);
        // B misses a post: live delivery lost, and the Store is not asked again (already caught up).
        bus.lock().unwrap().deaf[1] = true;
        j(a.c.thread_create(acct, board.clone(), "Lost".into(), "gossip dropped".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a, &mut b], &mut t, 5);
        assert_eq!(b.threads(&board), 0);
        bus.lock().unwrap().deaf[1] = false;
        // Digests go out every 2 to 5 min: B hears A's, asks with a Have, A answers.
        run(&mut [&mut a, &mut b], &mut t, 7 * 60);
        assert_eq!(b.threads(&board), 1);
        let sent = bus.lock().unwrap().sent.iter().filter(|(_, _, w)| matches!(w, Wire::Have { .. })).count();
        assert!(sent >= 1);
    }

    #[test]
    fn bad_input_is_dropped_and_counted_and_never_reaches_the_replica() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let (mut a, mut b) = (node(&bus, "bad-a"), node(&bus, "bad-b"));
        let mut t = start_time();
        let (acct, board) = account_board(&mut a);
        j(a.c.thread_create(acct, board.clone(), "Real".into(), "ok".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a, &mut b], &mut t, 6);
        let ev: Vec<u8> = {
            let g = forum::lock(&a.c.f);
            let x = g.as_ref().unwrap().replica.iter().find(|e| matches!(e.u.body, Body::Thread { .. })).unwrap().bytes.clone();
            x
        };
        let mut forged = ev.clone();
        *forged.last_mut().unwrap() ^= 1;
        let wrong_topic = sync::board_topic(&[9; 32]);
        let push = |topic: &str, payload: Vec<u8>, n: u64| {
            let mut g = bus.lock().unwrap();
            g.inbox[1].push(Msg { hash: format!("x{n}"), topic: topic.into(), payload, source: "live".into(), ts: 0 });
        };
        push(&sync::board_topic(&hex_id(&board)), Wire::Event(forged).encode().unwrap(), 1);
        push(&sync::board_topic(&hex_id(&board)), vec![1, 2, 3, 4, 5], 2);
        push(DIR_TOPIC, Wire::Event(ev).encode().unwrap(), 3); // a thread on the directory
        run(&mut [&mut b], &mut t, 2);
        let s = b.status();
        assert_eq!(s["counters"]["dropped"]["bad_sig"], 1);
        assert_eq!(s["counters"]["dropped"]["malformed"], 1);
        assert_eq!(s["counters"]["dropped"]["wrong_topic"], 1);
        assert_eq!(b.threads(&board), 1);
        let _ = wrong_topic;
    }

    fn hex_id(s: &str) -> Id {
        sync::topic_board(&format!("/cairn/1/{s}/proto")).unwrap()
    }

    fn thread_day(n: &Node) -> u32 {
        let g = forum::lock(&n.c.f);
        let x = g.as_ref().unwrap().replica.iter().find(|e| matches!(e.u.body, Body::Thread { .. })).map(sync::day).unwrap();
        x
    }

    fn events_sent(bus: &Arc<Mutex<Bus>>, from: usize) -> usize {
        bus.lock().unwrap().sent.iter().filter(|(n, _, w)| *n == from && matches!(w, Wire::Event(_))).count()
    }

    #[test]
    fn forged_have_and_digest_floods_are_capped_and_leave_the_own_post_budget_alone() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let mut a = node(&bus, "flood-a");
        let mut t = start_time();
        let (acct, board) = account_board(&mut a);
        j(a.c.thread_create(acct.clone(), board.clone(), "Real".into(), "ok".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a], &mut t, 6);
        let (topic, day) = (sync::board_topic(&hex_id(&board)), thread_day(&a));
        let before = bus.lock().unwrap().sent.len();
        // 5 minutes: every second 20 forged Have (a peer that has nothing) and 20 forged Digest (other contents)
        let have = Wire::Have { bucket: 0, day, ids: vec![] }.encode().unwrap();
        for i in 0..300u32 {
            let digest = Wire::Digest { bucket: 0, days: vec![(sync::today(t) - i % 40, 7, [i as u8; 8])] }.encode().unwrap();
            for k in 0..20 {
                let mut g = bus.lock().unwrap();
                g.inbox[0].push(Msg { hash: format!("h{i}-{k}"), topic: topic.clone(), payload: have.clone(), source: "live".into(), ts: 0 });
                g.inbox[0].push(Msg { hash: format!("d{i}-{k}"), topic: topic.clone(), payload: digest.clone(), source: "live".into(), ts: 0 });
            }
            run(&mut [&mut a], &mut t, 1);
        }
        let s = a.status();
        let (dropped, deferred) = (s["counters"]["dropped"]["intake"].as_u64().unwrap(), s["counters"]["deferred"].as_u64().unwrap());
        assert!(dropped > 5_000 && deferred > 5_000, "{s}"); // 12,000 forged messages, almost all refused before any work
        // what the flood made us publish: events and Have, at most 40 in 10 min
        let served = bus.lock().unwrap().sent.iter().skip(before).filter(|(_, _, w)| matches!(w, Wire::Event(_) | Wire::Have { .. })).count();
        assert!(served <= 40, "served {served}");
        // the own-post ceiling holds only our own digests, and our own posts still go out at once
        let used = forum::lock(&a.c.f).as_mut().unwrap().net.budget.published_recent(t);
        assert!(used < 20, "ceiling used {used}");
        for n in 0..3 {
            j(a.c.thread_create(acct.clone(), board.clone(), format!("Mine {n}"), "still posting".into(), who("uid", "", false), String::new()));
        }
        settle(&mut a.c);
        run(&mut [&mut a], &mut t, 20);
        assert!(a.outbox().iter().all(|e| e["state"] == "sent"), "{:?}", a.outbox());
        assert_eq!(a.threads(&board), 4);
    }

    #[test]
    fn two_peers_that_hold_the_same_events_answer_one_have_only_once() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let (mut a, mut c) = (node(&bus, "one-a"), node(&bus, "one-c"));
        let mut t = start_time();
        let (acct, board) = account_board(&mut a);
        j(a.c.thread_create(acct, board.clone(), "Real".into(), "ok".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a, &mut c], &mut t, 8);
        assert_eq!(c.threads(&board), 1);
        let (topic, day) = (sync::board_topic(&hex_id(&board)), thread_day(&a));
        let before = (events_sent(&bus, 0), events_sent(&bus, 1));
        // a peer that has nothing asks, and both of them hear it
        let have = Wire::Have { bucket: 0, day, ids: vec![] }.encode().unwrap();
        for n in 0..2 {
            let m = Msg { hash: "ask".into(), topic: topic.clone(), payload: have.clone(), source: "live".into(), ts: 0 };
            bus.lock().unwrap().inbox[n].push(m);
        }
        run(&mut [&mut a, &mut c], &mut t, 6);
        let sent = (events_sent(&bus, 0) - before.0) + (events_sent(&bus, 1) - before.1);
        assert_eq!(sent, 1, "both answered");
    }

    #[test]
    fn last_seen_is_saved_and_a_short_gap_skips_the_store() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let mut a = node(&bus, "seen-a");
        let mut t = start_time();
        run(&mut [&mut a], &mut t, 40);
        let saved = std::fs::read_to_string(a._d.0.join(LAST_SEEN)).unwrap().parse::<u64>().unwrap();
        assert!(saved > 0 && saved <= t);
        // Same data dir, new process: last_seen is there and a minute later the Store is skipped.
        let c2 = open(&a._d);
        let mut l2 = join(&bus);
        let mut t2 = t + 60_000;
        pump(&c2.f, &mut l2, t2);
        t2 += 1000;
        pump(&c2.f, &mut l2, t2);
        let s: Value = serde_json::from_str(&forum::call(&c2.f, |f| f.network_status(json!({})))).unwrap();
        assert_eq!(s["last_seen"].as_u64().unwrap(), t2);
        assert_eq!(s["store_error"], Value::Null);
        assert_eq!(s["counters"]["received_store"], 0);
    }

    // ---- Storage snapshots ----

    fn snap_cfg(n: &Node, f: impl FnOnce(&mut Snap)) {
        f(&mut forum::lock(&n.c.f).as_mut().unwrap().net.snap);
    }

    fn refs_sent(bus: &Arc<Mutex<Bus>>) -> Vec<usize> {
        bus.lock().unwrap().sent.iter().filter(|(_, t, w)| t == IDX_TOPIC && matches!(w, Wire::SnapshotRef(_))).map(|s| s.0).collect()
    }

    fn first_board(n: &mut Node) -> String {
        j(n.c.boards_list())["boards"][0]["id"].as_str().unwrap().to_string()
    }

    /// Node 0: a board and a thread, and it publishes a snapshot at once.
    fn publisher(bus: &Arc<Mutex<Bus>>, t: &mut u64) -> Node {
        let mut a = node(bus, "snap-a");
        snap_cfg(&a, |s| s.delay = Some(0));
        let (acct, board) = account_board(&mut a);
        j(a.c.thread_create(acct, board, "Hello".into(), "first post".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a], t, 3);
        a
    }

    #[test]
    fn a_snapshot_is_published_once_and_a_node_with_no_history_recovers_from_it_alone() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let mut t = start_time();
        let mut a = publisher(&bus, &mut t);
        let mut c = node(&bus, "snap-c"); // follows live and holds the same events; waits an hour, so it stays quiet
        snap_cfg(&c, |s| {
            s.delay = Some(3_600_000);
            s.fresh = false;
        });
        let mut b = node(&bus, "snap-b"); // fresh, and sees the index topic only: no Delivery history
        snap_cfg(&b, |s| s.only_idx = true);
        run(&mut [&mut a, &mut b, &mut c], &mut t, 12);
        assert_eq!(refs_sent(&bus), [0], "one announcement, by A");
        assert_eq!(b.status()["snapshot_state"], "imported", "{}", b.status());
        let board = first_board(&mut b);
        assert_eq!(b.threads(&board), 1, "B has the thread, from the snapshot only");
        let s = b.status()["snapshots"].clone();
        assert!(s["imported_events"].as_u64().unwrap() >= 2 && s["imported_refs"] == 1 && s["rejected"] == 0, "{s}");
        assert_eq!(b.status()["counters"]["received"], 0, "nothing came over Delivery");
        assert_eq!(c.status()["snapshots"]["imported_refs"], 0, "C had the events and never downloaded");
        assert_eq!(a.status()["snapshots"]["published"], 1);
        run(&mut [&mut a, &mut b, &mut c], &mut t, 120);
        assert_eq!(refs_sent(&bus), [0], "no second announcement for the same day");
        assert_eq!(b.status()["snapshot_state"], "imported");
    }

    #[test]
    fn the_network_page_gets_the_parts_done_of_the_running_transfer() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let mut t = start_time();
        let mut a = publisher(&bus, &mut t);
        bus.lock().unwrap().progress = (3, 9);
        run(&mut [&mut a], &mut t, 2);
        let s = a.status()["snapshots"].clone();
        assert_eq!((s["parts_done"].as_u64(), s["parts_total"].as_u64()), (Some(3), Some(9)), "{s}");
        bus.lock().unwrap().progress = (0, 0);
        run(&mut [&mut a], &mut t, 2);
        assert_eq!(a.status()["snapshots"]["parts_total"], 0);
    }

    #[test]
    fn a_tampered_blob_imports_nothing_and_is_not_retried() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let mut t = start_time();
        let mut a = publisher(&bus, &mut t);
        for v in bus.lock().unwrap().blobs.values_mut() {
            *v.last_mut().unwrap() ^= 1;
        }
        let mut b = node(&bus, "snap-b");
        snap_cfg(&b, |s| s.only_idx = true);
        // B joined after the announcement: the Store query on the index topic brings it.
        run(&mut [&mut a, &mut b], &mut t, 20);
        let st = b.status();
        assert_eq!(st["snapshot_state"], "failed", "{st}");
        assert!(st["snapshot_error"].as_str().unwrap().contains("mismatch"), "{st}");
        assert_eq!(st["boards"], 0);
        assert_eq!(st["snapshots"]["imported_events"], 0);
        let gets = bus.lock().unwrap().gets;
        run(&mut [&mut a, &mut b], &mut t, 700);
        assert_eq!(bus.lock().unwrap().gets, gets, "a ref with wrong bytes is not fetched again");
    }

    #[test]
    fn a_missing_holder_is_retried_with_backoff_until_one_is_online() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let mut t = start_time();
        let mut a = publisher(&bus, &mut t);
        bus.lock().unwrap().no_holders = true;
        let mut b = node(&bus, "snap-b");
        snap_cfg(&b, |s| s.only_idx = true);
        run(&mut [&mut a, &mut b], &mut t, 100);
        let st = b.status();
        assert_eq!(st["snapshot_state"], "failed", "{st}");
        assert_eq!(st["snapshots"]["imported_refs"], 0);
        bus.lock().unwrap().no_holders = false;
        run(&mut [&mut a, &mut b], &mut t, 300);
        assert_eq!(b.status()["snapshot_state"], "imported", "{}", b.status());
        let board = first_board(&mut b);
        assert_eq!(b.threads(&board), 1);
    }

    #[test]
    fn a_history_node_fetches_every_snapshot_and_announces_nothing_extra() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let mut t = start_time();
        let mut a = publisher(&bus, &mut t);
        let mut h = node(&bus, "snap-h"); // it has history; the pref makes it a holder
        snap_cfg(&h, |s| s.fresh = false);
        j(h.c.prefs_set(json!({ "history_node": true }).to_string()));
        assert_eq!(j(h.c.prefs_get())["prefs"]["history_node"], true);
        run(&mut [&mut a, &mut h], &mut t, 400);
        let st = h.status();
        assert_eq!(st["snapshots"]["imported_refs"], 1, "{st}");
        assert_eq!(st["snapshots"]["history_node"], true);
        assert_eq!(refs_sent(&bus), [0], "the history node announced nothing");
        assert_eq!(st["snapshots"]["published"], 0);
    }

    #[test]
    fn a_bogus_ref_does_not_silence_a_node_that_holds_the_day() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let mut t = start_time();
        let mut c = node(&bus, "snap-c");
        snap_cfg(&c, |s| {
            s.delay = Some(5_000);
            s.fresh = false;
        });
        run(&mut [&mut c], &mut t, 1); // C subscribes to the index topic
        let (acct, board) = account_board(&mut c);
        j(c.c.thread_create(acct, board.clone(), "Hello".into(), "post".into(), who("uid", "", false), String::new()));
        settle(&mut c.c);
        let mut x = node(&bus, "snap-x"); // the attacker: a pointer to nothing, for today, for the real board
        let board_id = sync::topic_board(&format!("/cairn/1/{board}/proto")).unwrap();
        let bogus = SnapshotRef { board: board_id, day: sync::today(t), cid: "zBogus".into(), sha256: [7; 32], count: 3, bytes: 900 };
        x.link.subscribe(IDX_TOPIC).unwrap();
        x.link.send(IDX_TOPIC, &Wire::SnapshotRef(bogus).encode().unwrap()).unwrap();
        run(&mut [&mut c], &mut t, 2);
        assert_eq!(c.status()["snapshots"]["refs"], 1, "the bogus ref was heard");
        assert_eq!(c.status()["snapshots"]["published"], 0, "and it keeps C quiet at first");
        run(&mut [&mut c], &mut t, 300);
        // C checked the pointer, found no holder three times, then published the real one itself.
        assert_eq!(c.status()["snapshots"]["published"], 1, "{}", c.status());
        assert_eq!(refs_sent(&bus).iter().filter(|n| **n == 1).count(), 1);
    }

    fn st(board: u8, day: u32, cid: &str, status: RefStatus, fails: u32) -> RefState {
        let r = SnapshotRef { board: [board; 32], day, cid: cid.into(), sha256: [1; 32], count: 1, bytes: 100 };
        RefState { r, status, fails, next: 0 }
    }

    #[test]
    fn a_flood_of_fake_refs_cannot_push_out_verified_ones_and_one_board_gets_few_slots() {
        let mut refs = BTreeMap::new();
        assert!(admit(&mut refs, st(1, 100, "real-old", RefStatus::Done, 0)));
        assert!(admit(&mut refs, st(2, 101, "real-unchecked", RefStatus::Heard, 0)));
        // One made-up board floods today's day: it gets REFS_PER_BOARD slots, no more.
        for i in 0..50 {
            admit(&mut refs, st(9, 110, &format!("fake{i}"), RefStatus::Heard, 0));
        }
        assert_eq!(refs.keys().filter(|k| k.1 == [9; 32]).count(), REFS_PER_BOARD);
        // Many made-up boards: the map stays bounded, the verified ref stays.
        for i in 0..200u32 {
            let mut s = st(0, 110, &format!("f{i}"), RefStatus::Heard, 0);
            s.r.board[..4].copy_from_slice(&i.to_le_bytes());
            admit(&mut refs, s);
        }
        assert_eq!(refs.len(), MAX_REFS);
        assert!(refs.contains_key(&(100, [1; 32], "real-old".into())), "verified import ranks first");
        // A failed ref ranks below an equal one with no failures, and a bad one below everything.
        assert!(rank(&st(3, 110, "x", RefStatus::Heard, 0)) > rank(&st(3, 110, "y", RefStatus::Heard, 2)));
        assert!(rank(&st(3, 1, "x", RefStatus::Heard, 9)) > rank(&st(3, 110, "y", RefStatus::Bad, 0)));
        // A ref that ranks lowest of a full map is not taken.
        assert!(!admit(&mut refs, st(4, 1, "old-unchecked", RefStatus::Heard, 5)));
    }

    #[test]
    fn refs_survive_a_restart_with_status_and_failures() {
        let d = forum::tests::Dir::new("refs");
        std::fs::create_dir_all(&d.0).unwrap();
        let mut refs = BTreeMap::new();
        admit(&mut refs, st(1, 100, "done", RefStatus::Done, 0));
        admit(&mut refs, st(2, 101, "heard", RefStatus::Heard, 3));
        save_refs(&d.0, &refs);
        let back = load_refs(&d.0);
        assert_eq!(back.len(), 2);
        assert_eq!(back[&(100, [1; 32], "done".into())].status, RefStatus::Done);
        assert_eq!(back[&(101, [2; 32], "heard".into())].fails, 3);
        std::fs::write(d.0.join(REFS_FILE), b"{broken").unwrap();
        assert!(load_refs(&d.0).is_empty());
        // Through the module: a node that heard a ref keeps it after a restart.
        let bus = Arc::new(Mutex::new(Bus::default()));
        let mut t = start_time();
        let mut a = publisher(&bus, &mut t);
        let mut b = node(&bus, "refs-b");
        run(&mut [&mut a, &mut b], &mut t, 12);
        assert_eq!(b.status()["snapshots"]["refs"], 1, "{}", b.status());
        let b2 = open(&b._d);
        assert_eq!(forum::lock(&b2.f).as_ref().unwrap().net.snap.refs.len(), 1);
    }
}
