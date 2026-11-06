//! Network glue of the forum (architecture 3.3, 4.3, 6.1, 6.2): drains the outbox to Delivery,
//! reads what arrives, runs the layered catch-up and the digest sync. The rules live in
//! `cairn_logic` (`sync`, `budget`, `outbox`, `replica`); this file only decides what to call when.
//!
//! Threading follows Pukaar: Delivery is called only from `tick`, which runs inside module calls
//! (`poll`, `start`, the Network page and the views). Listener threads only fill queues in `link.rs`.
//! Topics: `/cairn/1/<board id hex>/proto` per board, `/cairn/1/dir/proto` for board announcements.

use crate::forum::{self, now_ms, Forum, Shared};
use cairn_logic::budget::{self, Budget, Digest};
use cairn_logic::event::{self, Body, DecodeError, Id};
use cairn_logic::outbox::{self, SendError, State};
use cairn_logic::persist;
use cairn_logic::replica::{Outcome, Reject};
use cairn_logic::sync::{self, DIR_TOPIC};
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
const LAST_SEEN: &str = "last_seen.json";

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

pub struct Net {
    budget: Budget,
    pending: Vec<Pending>,
    subscribed: HashSet<String>,
    sub_retry: u64,
    boards: BTreeSet<Id>,
    scanned: usize,
    /// Delivery request id -> outbox key.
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
        Net {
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

    /// Directory first, then every known board.
    fn net_topics(&self) -> Vec<String> {
        std::iter::once(DIR_TOPIC.to_string()).chain(self.net.boards.iter().map(sync::board_topic)).collect()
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
        // 3. send results
        for (id, st) in link.take_outcomes() {
            let Some(key) = self.net.routes.remove(&id) else { continue };
            let _ = match st {
                SendState::Propagated | SendState::Sent => self.ob.sent(&key, now),
                SendState::Error(e) => self.ob.failed(&key, sync::classify_send_error(&e), now, rand()),
                SendState::Queued => Ok(()),
            };
            self.net.anon_at.remove(&key);
        }
        // 4. drain the outbox
        self.net_drain(link, now);
        // 5. digests
        for t in self.net.subscribed.clone() {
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
                routes.insert(id, key.into());
                Ok(())
            },
        );
        if last.is_some() {
            self.net.send_err = last;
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
        match Wire::decode(payload) {
            Err(_) => self.net.bad.malformed += 1,
            Ok(Wire::Event(b)) => self.net_event(topic, &b, store, now),
            Ok(Wire::Digest { days, .. }) => self.net_digest(link, topic, &days, now),
            Ok(Wire::Have { day, ids, .. }) => self.net_have(topic, day, &ids, now),
            Ok(Wire::SnapshotRef { .. }) => {} // Storage snapshots: M4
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
            // Our own post came back from the network: it is out, even if Delivery's send events were lost.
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
        let (hlc, bytes) = (ev.u.hlc, ev.bytes.clone());
        match self.replica.insert(ev.clone(), now) {
            Ok(Outcome::Duplicate) => {}
            Ok(_) => {
                self.touch_event(&ev);
                let _ = self.log.append(&bytes);
                self.hlc.observe(hlc);
                let b = self.net.bucket(topic);
                self.net.budget.note_event(b, now);
                self.net.received_store += u64::from(store);
                self.net.dirty = true;
            }
            Err(Reject::Pow) => self.net.bad.pow += 1,
            Err(Reject::Decode(_)) => self.net.bad.malformed += 1,
            Err(Reject::Full) => self.net.bad.full += 1,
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

    /// A fingerprint of what the Network page shows, minus the clock (`last_seen`).
    pub(crate) fn net_sig(&self, link: &str) -> u64 {
        use std::hash::{Hash, Hasher};
        let n = &self.net;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (link, format!("{:?}", n.budget.counters), n.subscribed.len(), n.boards.len(), n.received_store).hash(&mut h);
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

    /// An in-memory Delivery: every node subscribed to a topic gets what is sent on it (the sender too).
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
        /// The Store keeps these.
        log: Vec<(String, Vec<u8>)>,
        next: u64,
        sent: Vec<(usize, String, Wire)>,
    }

    struct Fake(usize, Arc<Mutex<Bus>>);

    fn join(bus: &Arc<Mutex<Bus>>) -> Fake {
        let mut b = bus.lock().unwrap();
        b.inbox.push(vec![]);
        b.outc.push(vec![]);
        b.subs.push(HashSet::new());
        b.up.push(true);
        b.deaf.push(false);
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
            b.next += 1;
            let id = format!("r{}", b.next);
            b.log.push((topic.into(), bytes.to_vec()));
            if let Ok(w) = Wire::decode(bytes) {
                b.sent.push((self.0, topic.into(), w));
            }
            for n in 0..b.inbox.len() {
                if b.subs[n].contains(topic) && b.up[n] && !b.deaf[n] {
                    let m = Msg { hash: format!("{id}-{n}"), topic: topic.into(), payload: bytes.to_vec(), source: "live".into(), ts: 0 };
                    b.inbox[n].push(m);
                }
            }
            if !b.mute {
                b.outc[self.0].push((id.clone(), SendState::Sent));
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

    /// The real-run bug: Delivery's send events are lost, the post is out all the same.
    #[test]
    fn a_post_whose_send_events_are_lost_turns_sent_when_it_comes_back() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        let (mut a, mut b) = (node(&bus, "mute-a"), node(&bus, "mute-b"));
        let mut t = start_time();
        bus.lock().unwrap().mute = true;
        let (acct, board) = account_board(&mut a);
        run(&mut [&mut a, &mut b], &mut t, 3);
        // the board came back on our own directory subscription: sent, no resend
        assert!(a.outbox().iter().all(|e| e["state"] == "sent"), "{:?}", a.outbox());
        // deaf too: nothing confirms the thread, so it is sent again with the same id, then Failed
        bus.lock().unwrap().deaf[0] = true;
        j(a.c.thread_create(acct, board.clone(), "Quiet".into(), "no answer".into(), who("uid", "", false), String::new()));
        settle(&mut a.c);
        run(&mut [&mut a, &mut b], &mut t, 2);
        assert_eq!(a.outbox().last().unwrap()["state"], "sending");
        run(&mut [&mut a, &mut b], &mut t, 6 * 31);
        assert_eq!(events_sent(&bus, 0), 1 + outbox::MAX_ATTEMPTS as usize);
        assert_eq!(a.outbox().last().unwrap()["state"], "failed");
        assert_eq!(b.threads(&board), 1, "B has it once");
        // Retry, and this time it comes back: sent
        bus.lock().unwrap().deaf[0] = false;
        let key = a.outbox().last().unwrap()["key"].as_str().unwrap().to_string();
        j(a.c.outbox_retry(key));
        run(&mut [&mut a, &mut b], &mut t, 2);
        assert_eq!(a.outbox().last().unwrap()["state"], "sent");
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
}
