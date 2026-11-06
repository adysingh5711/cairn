//! Flood control (architecture 5.6 and 6.4). Pure: time is a `now` in milliseconds and randomness
//! is an `r` the caller passes in, so tests drive both. Send side: post, digest and re-serve
//! budgets under one publish ceiling (60 per 10 min). Messages that a peer's unsigned Digest or
//! Have makes us send (Have, answers) use their own `serve` window (40 per 10 min), so forged
//! requests can never use up the room for our own posts. The two windows together stay inside the
//! RLN budget of 100 per 600 s. Intake of Digest and Have messages is rate-limited per topic and
//! globally before any work is done. Receive side: per-key, per-board and global caps (over-cap
//! events are dropped and counted). Digest suppression adapts Pukaar's `should_answer` idea (fewer
//! copies of the same repair), but by what we heard, not by election.

use std::collections::{HashMap, HashSet, VecDeque};

pub type Digest = Vec<(u32, u32, [u8; 8])>;

const SEC: u64 = 1000;
const MIN: u64 = 60 * SEC;
/// Own events: burst 3, then 1 per 5 s, at most 20 per 10 min.
pub const POST_BURST: f64 = 3.0;
pub const POST_EVERY_MS: f64 = 5000.0;
pub const POST_PER_10MIN: u32 = 20;
/// Own posts, scheduled digests and re-serves count here (the RLN budget is 100 per 600 s).
pub const CEILING_PER_10MIN: u32 = 60;
/// Have messages and answers that peers' requests cause. The rest of the 100 per 600 s.
pub const SERVE_PER_10MIN: u32 = 40;
/// Incoming Digest, per topic: burst 8, then 1 per 2 s. Global: burst 40, then 4 per s.
pub const DIGEST_IN_TOPIC: (f64, f64) = (8.0, 0.5);
pub const DIGEST_IN_GLOBAL: (f64, f64) = (40.0, 4.0);
/// Incoming Have, per topic: burst 5, then 1 per 5 s. Global: burst 10, then 1 per 2 s.
pub const HAVE_IN_TOPIC: (f64, f64) = (5.0, 0.2);
pub const HAVE_IN_GLOBAL: (f64, f64) = (10.0, 0.5);
/// A Have answer waits a random 0 to 3 s, and is dropped if a peer sends the events first.
pub const ANSWER_WAIT_MS: u64 = 3 * SEC;
pub const DIGEST_IDLE_MS: u64 = 300 * SEC;
pub const DIGEST_ACTIVE_MS: u64 = 120 * SEC;
/// A bucket is active for this long after its last new event.
pub const ACTIVE_MS: u64 = 10 * MIN;
pub const DIGEST_JITTER_PCT: u64 = 20;
pub const HAVE_EVERY_MS: u64 = MIN;
pub const MAX_ANSWER_EVENTS: usize = 50;
pub const ANSWER_EVERY_MS: f64 = 10_000.0;
pub const ANSWER_BYTES_PER_MIN: f64 = 256.0 * 1024.0;
pub const RESERVE_PER_MIN: u32 = 20;
/// 8 buckets x 5 pages, at most once an hour (start, or after an outage over 5 min).
pub const STORE_QUERIES_PER_HOUR: u32 = 40;
/// Anonymous posts wait a random 0 to 20 s before sending (architecture 5.7).
pub const ANON_JITTER_MS: u64 = 20 * SEC;
/// Receive caps. Per key is architecture 5.6. Per board and global are ours: the architecture
/// names no number, so these are generous guards against a flood of fresh keys.
pub const KEY_PER_10MIN: u32 = 20;
pub const KEY_PER_DAY: u32 = 200;
pub const BOARD_PER_MIN: u32 = 300;
pub const GLOBAL_PER_MIN: u32 = 600;
/// Storage snapshots: one per board per day (`try_snapshot`), and at most this many an hour in all.
pub const SNAPSHOTS_PER_HOUR: u32 = 12;
/// A snapshot waits a random 30 s to 5 min, so that one node of many publishes it (suppression).
pub const SNAPSHOT_WAIT_MS: (u64, u64) = (30 * SEC, 5 * MIN);
/// Incoming `SnapshotRef` messages (unsigned): a burst of 20, then one per 5 s.
pub const REF_IN: (f64, f64) = (20.0, 0.2);
const KEYS_MAX: usize = 10_000;
const BOARDS_MAX: usize = 1_000;

/// `base` plus or minus `pct` percent, picked by `r`.
#[must_use]
pub fn jitter(base: u64, pct: u64, r: u64) -> u64 {
    let spread = base * pct / 100;
    base - spread + r % (2 * spread + 1)
}

/// Delay before sending an anonymous post, 0 to 20 s.
#[must_use]
pub fn anon_delay(r: u64) -> u64 {
    r % (ANON_JITTER_MS + 1)
}

/// Token bucket: holds up to `cap`, refills `per_sec`.
#[derive(Clone, Debug)]
pub struct Bucket {
    cap: f64,
    per_ms: f64,
    tokens: f64,
    at: u64,
}

impl Bucket {
    #[must_use]
    pub fn new(cap: f64, per_sec: f64, now: u64) -> Self {
        Bucket { cap, per_ms: per_sec / 1000.0, tokens: cap, at: now }
    }

    fn refill(&mut self, now: u64) {
        self.tokens = (self.tokens + now.saturating_sub(self.at) as f64 * self.per_ms).min(self.cap);
        self.at = self.at.max(now);
    }

    pub fn available(&mut self, now: u64) -> f64 {
        self.refill(now);
        self.tokens
    }

    pub fn take(&mut self, n: f64, now: u64) -> bool {
        if self.available(now) < n {
            return false;
        }
        self.tokens -= n;
        true
    }
}

/// At most `limit` units in any `span` ms.
#[derive(Clone, Debug)]
pub struct Window {
    limit: u32,
    span: u64,
    hits: VecDeque<(u64, u32)>,
    sum: u32,
}

impl Window {
    #[must_use]
    pub fn new(limit: u32, span: u64) -> Self {
        Window { limit, span, hits: VecDeque::new(), sum: 0 }
    }

    fn trim(&mut self, now: u64) {
        while let Some(&(t, n)) = self.hits.front() {
            if now.saturating_sub(t) < self.span {
                break;
            }
            self.sum -= n;
            self.hits.pop_front();
        }
    }

    pub fn used(&mut self, now: u64) -> u32 {
        self.trim(now);
        self.sum
    }

    pub fn room(&mut self, now: u64) -> u32 {
        self.limit.saturating_sub(self.used(now))
    }

    pub fn add(&mut self, now: u64, n: u32) {
        self.hits.push_back((now, n));
        self.sum += n;
    }
}

/// Why a received event was dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    Key,
    Board,
    Global,
}

/// What the Network page shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    /// Messages we published.
    pub sent: u64,
    /// Sends held back by our own budget (they stay queued, or the next round tries again).
    pub deferred: u64,
    /// Events accepted past the receive caps.
    pub received: u64,
    pub dropped_key: u64,
    pub dropped_board: u64,
    pub dropped_global: u64,
    /// Digests we skipped because a peer's matching digest was fresh.
    pub suppressed: u64,
    /// Incoming Digest or Have messages ignored by the intake limits.
    pub dropped_intake: u64,
    /// Snapshots we uploaded and announced.
    pub snapshots: u64,
}

/// Intake limit of one kind of unsigned message: a bucket per topic and one for all topics.
struct Intake {
    topic: (f64, f64),
    per: HashMap<u8, Bucket>,
    global: Bucket,
}

impl Intake {
    fn new(topic: (f64, f64), global: (f64, f64), now: u64) -> Self {
        Intake { topic, per: HashMap::new(), global: Bucket::new(global.0, global.1, now) }
    }

    /// The global bucket is charged only when the topic's bucket lets the message through.
    fn take(&mut self, bucket: u8, now: u64) -> bool {
        let (cap, rate) = self.topic;
        let t = self.per.entry(bucket).or_insert_with(|| Bucket::new(cap, rate, now));
        t.available(now) >= 1.0 && self.global.available(now) >= 1.0 && t.take(1.0, now) && self.global.take(1.0, now)
    }
}

/// Random wait before we publish a snapshot nobody has announced (30 s to 5 min).
#[must_use]
pub fn snapshot_wait(r: u64) -> u64 {
    SNAPSHOT_WAIT_MS.0 + r % (SNAPSHOT_WAIT_MS.1 - SNAPSHOT_WAIT_MS.0 + 1)
}

/// Random wait before a Have answer (0 to `ANSWER_WAIT_MS`), so peers do not all answer at once.
#[must_use]
pub fn answer_wait(r: u64) -> u64 {
    r % (ANSWER_WAIT_MS + 1)
}

#[derive(Default)]
struct Sched {
    next: u64,
    last_event: Option<u64>,
    /// When a peer's digest last matched ours.
    matched: Option<u64>,
}

pub struct Budget {
    post: Bucket,
    post_win: Window,
    ceiling: Window,
    answer: Bucket,
    answer_bytes: Bucket,
    serve: Window,
    digest_in: Intake,
    have_in: Intake,
    reserve: Window,
    store: Window,
    snap: Window,
    snap_done: HashSet<([u8; 32], u32)>,
    ref_in: Bucket,
    have: HashMap<(u8, u32), u64>,
    sched: HashMap<u8, Sched>,
    keys: HashMap<[u8; 32], (Window, Window)>,
    boards: HashMap<[u8; 32], Window>,
    global: Window,
    pub counters: Counters,
}

impl Budget {
    #[must_use]
    pub fn new(now: u64) -> Self {
        Budget {
            post: Bucket::new(POST_BURST, 1000.0 / POST_EVERY_MS, now),
            post_win: Window::new(POST_PER_10MIN, 10 * MIN),
            ceiling: Window::new(CEILING_PER_10MIN, 10 * MIN),
            answer: Bucket::new(1.0, 1000.0 / ANSWER_EVERY_MS, now),
            answer_bytes: Bucket::new(ANSWER_BYTES_PER_MIN, ANSWER_BYTES_PER_MIN / 60.0, now),
            serve: Window::new(SERVE_PER_10MIN, 10 * MIN),
            digest_in: Intake::new(DIGEST_IN_TOPIC, DIGEST_IN_GLOBAL, now),
            have_in: Intake::new(HAVE_IN_TOPIC, HAVE_IN_GLOBAL, now),
            reserve: Window::new(RESERVE_PER_MIN, MIN),
            store: Window::new(STORE_QUERIES_PER_HOUR, 60 * MIN),
            snap: Window::new(SNAPSHOTS_PER_HOUR, 60 * MIN),
            snap_done: HashSet::new(),
            ref_in: Bucket::new(REF_IN.0, REF_IN.1, now),
            have: HashMap::new(),
            sched: HashMap::new(),
            keys: HashMap::new(),
            boards: HashMap::new(),
            global: Window::new(GLOBAL_PER_MIN, MIN),
            counters: Counters::default(),
        }
    }

    /// Messages published in the last 10 min, against `CEILING_PER_10MIN`.
    pub fn published_recent(&mut self, now: u64) -> u32 {
        self.ceiling.used(now)
    }

    fn publish(&mut self, now: u64, n: u32) {
        self.ceiling.add(now, n);
        self.counters.sent += u64::from(n);
    }

    /// Own new event or retry: the queue drains at this rate. True means send it now.
    pub fn try_post(&mut self, now: u64) -> bool {
        let ok = self.post_win.room(now) > 0 && self.ceiling.room(now) > 0 && self.post.take(1.0, now);
        if ok {
            self.post_win.add(now, 1);
            self.publish(now, 1);
        } else {
            self.counters.deferred += 1;
        }
        ok
    }

    /// A new event touched `bucket` (ours or accepted from a peer): digests speed up.
    pub fn note_event(&mut self, bucket: u8, now: u64) {
        self.sched.entry(bucket).or_default().last_event = Some(now);
    }

    /// A peer's digest for `bucket` arrived. If it equals ours, a peer already covers this
    /// round and we stay quiet until the period ends.
    pub fn heard(&mut self, bucket: u8, theirs: &Digest, ours: &Digest, now: u64) {
        if theirs == ours {
            self.sched.entry(bucket).or_default().matched = Some(now);
        }
    }

    /// Send our digest for `bucket` now? Due at Open, then every 300 s (120 s while active), each
    /// time moved by up to 20% from `r`. A due digest is skipped when a matching peer digest was
    /// heard within the period.
    // ponytail: a digest the publish ceiling refuses waits a whole period, not a retry.
    pub fn try_digest(&mut self, bucket: u8, now: u64, r: u64) -> bool {
        let s = self.sched.entry(bucket).or_default();
        if now < s.next {
            return false;
        }
        let every = if s.last_event.is_some_and(|t| now.saturating_sub(t) < ACTIVE_MS) {
            DIGEST_ACTIVE_MS
        } else {
            DIGEST_IDLE_MS
        };
        s.next = now + jitter(every, DIGEST_JITTER_PCT, r);
        if s.matched.is_some_and(|t| now.saturating_sub(t) < every) {
            self.counters.suppressed += 1;
            return false;
        }
        if self.ceiling.room(now) == 0 {
            self.counters.deferred += 1;
            return false;
        }
        self.publish(now, 1);
        true
    }

    /// A peer's Digest arrived on `bucket`: process it? Call this before any work on it.
    pub fn allow_digest_in(&mut self, bucket: u8, now: u64) -> bool {
        let ok = self.digest_in.take(bucket, now);
        self.counters.dropped_intake += u64::from(!ok);
        ok
    }

    /// A peer's Have arrived on `bucket`: look at it? Call this before any work on it. When our
    /// answer budget is empty anyway, the answer is not worth computing, so this says no too.
    pub fn allow_have_in(&mut self, bucket: u8, now: u64) -> bool {
        if self.serve.room(now) == 0 || self.answer.available(now) < 1.0 || self.answer_bytes.available(now) < 1.0 {
            self.counters.deferred += 1;
            return false;
        }
        let ok = self.have_in.take(bucket, now);
        self.counters.dropped_intake += u64::from(!ok);
        ok
    }

    /// Have for `(bucket, day)`: at most one per 60 s, from the serve window (a peer's Digest asked for it).
    pub fn try_have(&mut self, bucket: u8, day: u32, now: u64) -> bool {
        let fresh = self.have.get(&(bucket, day)).is_none_or(|t| now.saturating_sub(*t) >= HAVE_EVERY_MS);
        if !fresh || self.serve.room(now) == 0 {
            self.counters.deferred += 1;
            return false;
        }
        self.have.insert((bucket, day), now);
        self.serve.add(now, 1);
        self.counters.sent += 1;
        true
    }

    /// An answer of `n` events totalling `bytes`. Returns how many to send now (0 means none):
    /// at most 50, within the byte budget and the serve window (not the publish ceiling, so
    /// answers never take room from our own posts), one answer per 10 s. The caller
    /// sends the first k events and drops the rest (the next Digest asks again).
    pub fn try_answer(&mut self, n: usize, bytes: usize, now: u64) -> usize {
        if n == 0 {
            return 0;
        }
        let per_event = bytes as f64 / n as f64;
        let by_bytes = if per_event > 0.0 { (self.answer_bytes.available(now) / per_event) as usize } else { n };
        let k = n.min(MAX_ANSWER_EVENTS).min(self.serve.room(now) as usize).min(by_bytes);
        if k == 0 || !self.answer.take(1.0, now) {
            self.counters.deferred += 1;
            return 0;
        }
        self.answer_bytes.take(per_event * k as f64, now);
        self.serve.add(now, k as u32);
        self.counters.sent += k as u64;
        k
    }

    /// Re-serve one of our own events: at most 20 per min.
    pub fn try_reserve(&mut self, now: u64) -> bool {
        if self.reserve.room(now) == 0 || self.ceiling.room(now) == 0 {
            self.counters.deferred += 1;
            return false;
        }
        self.reserve.add(now, 1);
        self.publish(now, 1);
        true
    }

    /// May we upload a snapshot of `(board, day)` now? One per board and day for the life of the
    /// process, and `SNAPSHOTS_PER_HOUR` in all. Call `note_snapshot` once it is announced.
    pub fn try_snapshot(&mut self, board: &[u8; 32], day: u32, now: u64) -> bool {
        let ok = !self.snap_done.contains(&(*board, day)) && self.snap.room(now) > 0;
        self.counters.deferred += u64::from(!ok);
        ok
    }

    /// The snapshot of `(board, day)` is announced: this slot is spent. The ref is one published message.
    pub fn note_snapshot(&mut self, board: &[u8; 32], day: u32, now: u64) {
        // ponytail: forgotten at restart, so a restarted node may announce the same day again
        // (same bytes, same CID). Persist the set if that shows up in the logs.
        if self.snap_done.len() >= 4096 {
            self.snap_done.clear();
        }
        self.snap_done.insert((*board, day));
        self.snap.add(now, 1);
        self.counters.snapshots += 1;
        self.publish(now, 1);
    }

    /// A `SnapshotRef` arrived (unsigned): look at it? Call this before any work on it.
    pub fn allow_ref_in(&mut self, now: u64) -> bool {
        let ok = self.ref_in.available(now) >= 1.0 && self.ref_in.take(1.0, now);
        self.counters.dropped_intake += u64::from(!ok);
        ok
    }

    /// A store query page. Does not count against the publish ceiling: it is a request to the
    /// store, not a published message.
    pub fn try_store_query(&mut self, now: u64) -> bool {
        if self.store.room(now) == 0 {
            self.counters.deferred += 1;
            return false;
        }
        self.store.add(now, 1);
        true
    }

    /// A verified event from `author` on `board` arrived. Ok means accept it; Err means drop it
    /// (counted) and never re-serve it. A refused event uses none of the caps.
    pub fn admit(&mut self, author: &[u8; 32], board: &[u8; 32], now: u64) -> Result<(), Drop> {
        let r = self.check(author, board, now);
        match r {
            Ok(()) => self.counters.received += 1,
            Err(Drop::Key) => self.counters.dropped_key += 1,
            Err(Drop::Board) => self.counters.dropped_board += 1,
            Err(Drop::Global) => self.counters.dropped_global += 1,
        }
        r
    }

    fn check(&mut self, author: &[u8; 32], board: &[u8; 32], now: u64) -> Result<(), Drop> {
        if !self.keys.contains_key(author) && self.keys.len() >= KEYS_MAX {
            self.keys.retain(|_, (_, day)| day.used(now) > 0);
            if self.keys.len() >= KEYS_MAX {
                return Err(Drop::Key); // fail closed: a flood of fresh keys cannot grow memory
            }
        }
        if !self.boards.contains_key(board) && self.boards.len() >= BOARDS_MAX {
            self.boards.retain(|_, w| w.used(now) > 0);
            if self.boards.len() >= BOARDS_MAX {
                return Err(Drop::Board);
            }
        }
        let (k10, kday) = self.keys.entry(*author).or_insert_with(|| {
            (Window::new(KEY_PER_10MIN, 10 * MIN), Window::new(KEY_PER_DAY, 24 * 60 * MIN))
        });
        if k10.room(now) == 0 || kday.room(now) == 0 {
            return Err(Drop::Key);
        }
        let b = self.boards.entry(*board).or_insert_with(|| Window::new(BOARD_PER_MIN, MIN));
        if b.room(now) == 0 {
            return Err(Drop::Board);
        }
        if self.global.room(now) == 0 {
            return Err(Drop::Global);
        }
        k10.add(now, 1);
        kday.add(now, 1);
        b.add(now, 1);
        self.global.add(now, 1);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_refills_with_the_injected_clock() {
        let mut b = Bucket::new(3.0, 0.2, 0);
        assert!(b.take(1.0, 0) && b.take(1.0, 0) && b.take(1.0, 0));
        assert!(!b.take(1.0, 4_999));
        assert!(b.take(1.0, 5_000));
        assert!(!b.take(1.0, 5_001));
        assert!(b.available(1_000_000) <= 3.0); // never past the cap
        assert!(b.take(1.0, 10)); // a clock that steps back neither panics nor refills
    }

    #[test]
    fn window_slides() {
        let mut w = Window::new(2, 1000);
        w.add(0, 1);
        w.add(500, 1);
        assert_eq!(w.room(999), 0);
        assert_eq!(w.room(1000), 1);
        assert_eq!(w.room(1500), 2);
    }

    #[test]
    fn posts_burst_three_then_one_per_five_seconds_then_twenty_per_ten_minutes() {
        let mut b = Budget::new(0);
        assert_eq!((0..5).filter(|_| b.try_post(0)).count(), 3);
        assert!(!b.try_post(4_999));
        assert!(b.try_post(5_000));
        assert_eq!(b.counters.sent, 4);
        assert_eq!(b.counters.deferred, 3);
        // keep posting at the sustained rate: the 10 min window stops it at 20
        let mut t = 5_000;
        let mut sent = 4;
        while t + 5_000 < 10 * MIN {
            t += 5_000;
            sent += u32::from(b.try_post(t));
        }
        assert_eq!(sent, POST_PER_10MIN);
        assert!(b.try_post(10 * MIN + 10_000)); // the window moved on
    }

    #[test]
    fn jitter_stays_in_range_and_anon_delay_is_zero_to_twenty_seconds() {
        for r in [0, 1, 99, u64::MAX] {
            assert!((240_000..=360_000).contains(&jitter(300_000, 20, r)));
            assert!(anon_delay(r) <= 20_000);
        }
        assert_eq!(jitter(300_000, 20, 0), 240_000);
    }

    #[test]
    fn digest_is_due_at_open_then_every_period_and_faster_when_active() {
        let mut b = Budget::new(0);
        assert!(b.try_digest(1, 0, 0)); // at Open
        assert!(!b.try_digest(1, 239_999, 0)); // idle next: 300 s - 20% = 240 s at the earliest
        assert!(b.try_digest(1, 240_000, 0));
        b.note_event(1, 240_001);
        assert!(!b.try_digest(1, 240_001 + 191_999, 0)); // interval was fixed at the last send
        // after the last send the next one is 240 s (idle) away; the one after uses 120 s - 20%
        assert!(b.try_digest(1, 480_000, 0));
        assert!(b.try_digest(1, 480_000 + 96_000, 0));
        assert!(b.try_digest(2, 0, 0)); // buckets are independent
        assert_eq!(b.counters.sent, 5);
    }

    #[test]
    fn matching_peer_digest_suppresses_ours_for_one_period_only() {
        let mut b = Budget::new(0);
        let ours: Digest = vec![(1, 2, [3; 8])];
        assert!(b.try_digest(1, 0, 0));
        b.heard(1, &ours, &ours, 100_000);
        assert!(!b.try_digest(1, 240_000, 0)); // heard 140 s ago, period 300 s: skip
        assert_eq!(b.counters.suppressed, 1);
        assert_eq!(b.counters.sent, 1);
        assert!(b.try_digest(1, 480_000, 0)); // heard 380 s ago: it sends again
        b.heard(1, &vec![(1, 9, [0; 8])], &ours, 500_000); // a peer that differs does not suppress
        assert!(b.try_digest(1, 800_000, 0));
    }

    #[test]
    fn have_once_per_bucket_day_per_minute() {
        let mut b = Budget::new(0);
        assert!(b.try_have(1, 5, 0));
        assert!(!b.try_have(1, 5, 59_999));
        assert!(b.try_have(1, 6, 1)); // another day
        assert!(b.try_have(2, 5, 1)); // another bucket
        assert!(b.try_have(1, 5, 60_000));
    }

    #[test]
    fn answers_are_capped_by_count_rate_and_bytes() {
        let mut b = Budget::new(0);
        assert_eq!(b.try_answer(80, 80 * 1000, 0), 40); // the serve window (40 per 10 min) is under the 50 cap
        assert_eq!(b.try_answer(10, 10_000, 10_000), 0); // the window is used up
        assert_eq!(b.try_answer(10, 10_000, 10 * MIN), 10); // 10 min on
        assert_eq!(b.try_answer(10, 10_000, 10 * MIN + 5_000), 0); // one answer per 10 s
        // 256 KiB per min: 50 events of 8 KiB is 400 KiB, so the byte budget cuts it
        let mut b = Budget::new(0);
        assert_eq!(b.try_answer(50, 50 * 8192, 0), 32);
        assert_eq!(b.try_answer(0, 0, 0), 0);
    }

    #[test]
    fn publish_ceiling_binds_own_traffic_and_store_queries_do_not_count() {
        let mut b = Budget::new(0);
        // 60 per 10 min: three re-serve rounds (20 per min) use it up
        for m in 0..3 {
            assert_eq!((0..25).filter(|_| b.try_reserve(m * MIN)).count(), 20);
        }
        assert!(!b.try_post(2 * MIN + 1) && !b.try_digest(1, 2 * MIN + 1, 0));
        assert_eq!(b.published_recent(2 * MIN + 1), 60);
        assert!(b.try_store_query(1));
        assert_eq!(b.published_recent(12 * MIN), 0); // the window slides
        assert!(b.try_post(12 * MIN));
        for _ in 0..39 {
            assert!(b.try_store_query(2));
        }
        assert!(!b.try_store_query(2)); // 40 per hour
    }

    #[test]
    fn forged_requests_never_take_room_from_own_posts() {
        let mut b = Budget::new(0);
        let (mut have_ok, mut digest_ok, mut served) = (0, 0, 0);
        // 10 minutes of forged Have and Digest, 100 of each per second
        for t in (0..10 * MIN).step_by(10) {
            digest_ok += usize::from(b.allow_digest_in(1, t));
            if b.allow_have_in(1, t) {
                have_ok += 1;
                served += b.try_answer(50, 50, t);
                b.try_have(1, (t / 1000) as u32, t);
            }
        }
        assert!(digest_ok <= 8 + 300 + 1, "digest intake {digest_ok}"); // burst 8, 0.5 per s
        assert!(have_ok <= 5 + 120 + 1, "have intake {have_ok}"); // burst 5, 0.2 per s
        assert!(served <= 40, "served {served}"); // the serve window
        assert!(b.counters.dropped_intake > 50_000);
        assert_eq!(b.published_recent(10 * MIN - 1), 0); // the own-post ceiling is untouched
        assert_eq!((0..3).filter(|_| b.try_post(10 * MIN - 1)).count(), 3); // the full burst of own posts
    }

    #[test]
    fn intake_charges_the_global_bucket_only_for_messages_it_lets_through() {
        let mut b = Budget::new(0);
        for _ in 0..8 {
            assert!(b.allow_digest_in(1, 0));
        }
        for _ in 0..100 {
            assert!(!b.allow_digest_in(1, 0)); // topic 1 is out of burst
        }
        for k in 2..6 {
            for _ in 0..8 {
                assert!(b.allow_digest_in(k, 0)); // 8 x 5 = 40: the global burst, still whole
            }
        }
        assert!(!b.allow_digest_in(6, 0));
        assert!(b.allow_digest_in(6, 250)); // 4 per s global
    }

    #[test]
    fn answer_wait_is_zero_to_three_seconds() {
        for r in [0, 1, 99, u64::MAX] {
            assert!(answer_wait(r) <= 3_000);
        }
    }

    #[test]
    fn receive_caps_drop_and_count_per_key_board_and_global() {
        let (a, a2, board) = ([1; 32], [2; 32], [9; 32]);
        let mut b = Budget::new(0);
        for _ in 0..20 {
            assert!(b.admit(&a, &board, 0).is_ok());
        }
        assert_eq!(b.admit(&a, &board, 1), Err(Drop::Key));
        assert!(b.admit(&a2, &board, 1).is_ok()); // another key is untouched
        assert!(b.admit(&a, &board, 10 * MIN).is_ok()); // 10 min on, the key may post again
        assert_eq!((b.counters.received, b.counters.dropped_key), (22, 1));
        // 200 per day: one event per 10 min window stays under the 10 min cap but not the day cap
        let mut b = Budget::new(0);
        let ok = (0..300).filter(|i| b.admit(&a, &board, i * 40_000).is_ok()).count(); // 15 per 10 min
        assert_eq!(ok, 200);
        // board cap: 300 per min from many keys
        let mut b = Budget::new(0);
        let mut got = 0;
        for i in 0..400u32 {
            let mut k = [0u8; 32];
            k[..4].copy_from_slice(&i.to_be_bytes());
            got += usize::from(b.admit(&k, &board, 0).is_ok());
        }
        assert_eq!((got, b.counters.dropped_board), (300, 100));
        // global cap: 600 per min across boards; the key and board caps are not charged for a drop
        let mut b = Budget::new(0);
        for i in 0..700u32 {
            let (mut k, mut bd) = ([0u8; 32], [0u8; 32]);
            k[..4].copy_from_slice(&i.to_be_bytes());
            bd[..4].copy_from_slice(&(i % 5).to_be_bytes());
            let _ = b.admit(&k, &bd, 0);
        }
        assert_eq!((b.counters.received, b.counters.dropped_global), (600, 100));
        assert!(b.admit(&[7; 32], &[7; 32], MIN).is_ok());
    }

    #[test]
    fn receive_memory_is_bounded() {
        let mut b = Budget::new(0);
        let board = [1; 32];
        for i in 0..(KEYS_MAX as u32 + 50) {
            let mut k = [0u8; 32];
            k[..4].copy_from_slice(&i.to_be_bytes());
            let _ = b.admit(&k, &board, i64::from(i / 400) as u64 * MIN);
        }
        assert!(b.keys.len() <= KEYS_MAX);
    }

    // Simulation: 50 nodes, 1,000 posts (20 per node at random times in the first hour, random
    // among 8 buckets), then an hour with no posts. Delivery is instant and every node already
    // holds every event, so the only open question is control traffic. Asserted, per node and for
    // the network, against architecture 6.4:
    //  - every post goes out, and every node accepts the other 980 with no receive drops
    //  - no node publishes more than 60 messages in any 600 s window (the publish ceiling)
    //  - an own-post count of at most 20 per node
    //  - digests at Open (first 5 min, nodes opening over 60 s): at most 8 per node, 400 in all
    //  - digests, network-wide, while active (minutes 5 to 60): at most 8 buckets x 27.5 periods
    //    x 1.5 = 330 (optimum 220: one sender per bucket per 120 s)
    //  - digests, network-wide, while idle (hour 2 after the 10 min active tail, 50 min):
    //    at most 8 buckets x 10 periods x 1.5 = 120 (the architecture says about 100 per hour)
    //  - no node publishes more than 20 + 8 x 30 x 1.5 messages in the whole run
    // An attacker also sends every node 5 forged Have and 5 forged Digest per second for the whole
    // run (forged requests are unsigned, so any peer can send them). On top of the bounds above:
    //  - what the flood makes a node publish (answers, Have) never counts against the own-post
    //    ceiling, so all 1,000 posts still go out, and stays at 40 per 600 s per node
    //  - own traffic plus served traffic stays under the RLN budget of 100 per 600 s per node
    #[test]
    fn fifty_nodes_and_a_thousand_posts_stay_inside_the_budget() {
        const N: usize = 50;
        const BUCKETS: u8 = 8;
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        let key = |i: usize| {
            let mut k = [0u8; 32];
            k[0] = i as u8;
            k
        };
        let board = |b: u8| [b; 32];
        let mut nodes: Vec<Budget> = (0..N).map(|_| Budget::new(0)).collect();
        let opens: Vec<u64> = (0..N).map(|_| next() % MIN).collect();
        let mut posts: Vec<Vec<(u64, u8)>> = (0..N)
            .map(|_| (0..20).map(|_| (next() % (60 * MIN), (next() % 8) as u8)).collect())
            .collect();
        for p in &mut posts {
            p.sort_unstable_by_key(|x| std::cmp::Reverse(x.0)); // pop() gives the earliest
        }
        let mut sent_at: Vec<Vec<u64>> = vec![vec![]; N];
        let mut served_at: Vec<Vec<u64>> = vec![vec![]; N];
        let mut counts = [0u32; BUCKETS as usize];
        let (mut open_digests, mut active_digests, mut idle_digests, mut own_posts) = (0, 0, 0, vec![0; N]);
        for t in (0..120 * MIN).step_by(1000) {
            for i in 0..N {
                if t < opens[i] {
                    continue;
                }
                while posts[i].last().is_some_and(|p| p.0 <= t) {
                    let bucket = posts[i].last().unwrap().1;
                    if !nodes[i].try_post(t) {
                        break; // the queue drains at the budget rate: retry next tick
                    }
                    posts[i].pop();
                    sent_at[i].push(t);
                    own_posts[i] += 1;
                    counts[bucket as usize] += 1;
                    nodes[i].note_event(bucket, t);
                    for j in (0..N).filter(|&j| j != i) {
                        nodes[j].admit(&key(i), &board(bucket), t).unwrap();
                        nodes[j].note_event(bucket, t);
                    }
                }
            }
            for i in 0..N {
                if t < opens[i] {
                    continue;
                }
                for bucket in 0..BUCKETS {
                    let r = next();
                    if nodes[i].try_digest(bucket, t, r) {
                        sent_at[i].push(t);
                        if t < 5 * MIN {
                            open_digests += 1;
                        } else if t < 60 * MIN {
                            active_digests += 1;
                        } else if t >= 70 * MIN {
                            idle_digests += 1;
                        }
                        let ours = vec![(0, counts[bucket as usize], [0; 8])];
                        for j in (0..N).filter(|&j| j != i && t >= opens[j]) {
                            nodes[j].heard(bucket, &ours, &ours, t);
                        }
                    }
                }
                for _ in 0..5 {
                    let b = (next() % 8) as u8;
                    let _ = nodes[i].allow_digest_in(b, t);
                    if nodes[i].allow_have_in(b, t) {
                        let k = nodes[i].try_answer(50, 50 * 500, t);
                        served_at[i].extend(std::iter::repeat_n(t, k));
                        if nodes[i].try_have(b, (next() % 45) as u32, t) {
                            served_at[i].push(t);
                        }
                    }
                }
            }
        }
        assert_eq!(own_posts.iter().sum::<u32>(), 1000);
        for (i, n) in nodes.iter().enumerate() {
            assert_eq!(n.counters.received, 980, "node {i}");
            assert_eq!(n.counters.dropped_key + n.counters.dropped_board + n.counters.dropped_global, 0);
            assert!(own_posts[i] <= 20);
            let mut lo = 0;
            for hi in 0..sent_at[i].len() {
                while sent_at[i][hi] - sent_at[i][lo] >= 10 * MIN {
                    lo += 1;
                }
                assert!(hi - lo < 60, "node {i} sent more than 60 in 600 s");
            }
            assert!(sent_at[i].len() <= 20 + 8 * 30 * 3 / 2, "node {i}: {}", sent_at[i].len());
            let mut lo = 0;
            for hi in 0..served_at[i].len() {
                while served_at[i][hi] - served_at[i][lo] >= 10 * MIN {
                    lo += 1;
                }
                assert!(hi - lo < SERVE_PER_10MIN as usize, "node {i} served more than 40 in 600 s");
            }
            let mut all: Vec<u64> = sent_at[i].iter().chain(&served_at[i]).copied().collect();
            all.sort_unstable();
            let mut lo = 0;
            for hi in 0..all.len() {
                while all[hi] - all[lo] >= 10 * MIN {
                    lo += 1;
                }
                assert!(hi - lo < 100, "node {i} published more than 100 in 600 s");
            }
            assert!(!served_at[i].is_empty(), "the flood should reach the serve window");
        }
        let suppressed: u64 = nodes.iter().map(|n| n.counters.suppressed).sum();
        eprintln!("open digests {open_digests}, active digests {active_digests}, idle digests {idle_digests}, suppressed {suppressed}");
        assert!(open_digests <= 8 * N, "open digests {open_digests}");
        assert!(active_digests <= 330, "active digests {active_digests}");
        assert!(idle_digests <= 120, "idle digests {idle_digests}");
    }

    #[test]
    fn one_snapshot_per_board_and_day_and_twelve_an_hour() {
        let mut b = Budget::new(0);
        let (x, y) = ([1u8; 32], [2u8; 32]);
        assert!(b.try_snapshot(&x, 5, 0));
        b.note_snapshot(&x, 5, 0);
        assert!(!b.try_snapshot(&x, 5, 1), "same board and day");
        assert!(b.try_snapshot(&x, 6, 1) && b.try_snapshot(&y, 5, 1));
        for d in 10..21 {
            assert!(b.try_snapshot(&y, d, 2));
            b.note_snapshot(&y, d, 2);
        }
        assert_eq!(b.counters.snapshots, 12);
        assert!(!b.try_snapshot(&y, 99, 3), "hourly ceiling");
        assert!(b.try_snapshot(&y, 99, 61 * 60_000), "the window moves on");
        assert!((30_000..=300_000).contains(&snapshot_wait(0)) && snapshot_wait(u64::MAX) <= 300_000);
        let mut b = Budget::new(0);
        let n = (0..100).filter(|_| b.allow_ref_in(0)).count();
        assert_eq!(n, 20, "burst of 20");
    }
}
