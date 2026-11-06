//! The replica: a grow-only set of verified events keyed by content-hash id (architecture 4.5).
//! Union is commutative, associative and idempotent, so replicas converge by construction.
//! An event is `Added` once its signature and proof-of-work are checked against its board, `Parked`
//! (bounded pool) while its board is unknown or its clock is in the future, or rejected.
//! Authorisation (edit, retract, mod hide) is judged later by `reducer`, because the target may
//! arrive after the event that acts on it. Not Pukaar's per-author chain store: no chains here.

use crate::event::{decode, Body, DecodeError, Event, Id};
use crate::{hlc, pow};
use std::collections::BTreeMap;

/// An event whose clock is further ahead than this waits (architecture 4.5).
pub const FUTURE_MS: u64 = 5 * 60 * 1000;

/// Memory bounds. Past a cap new events are refused, so convergence is only promised below them.
#[derive(Clone, Copy, Debug)]
pub struct Caps {
    pub events: usize,
    /// Sum of encoded event sizes.
    pub bytes: usize,
    /// Orphans and future events together. The lowest (hlc, id) drops first.
    pub pending: usize,
    /// Anyone can pay 23 bits for a board, so boards are bounded on their own.
    pub boards: usize,
}

impl Default for Caps {
    fn default() -> Self {
        Caps { events: 50_000, bytes: 64 << 20, pending: 10_000, boards: 1_000 }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Added,
    /// Already held, in the set or the pool.
    Duplicate,
    /// Waits for its board, or for the clock.
    Parked,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Reject {
    Decode(DecodeError),
    /// Fewer leading zero bits than the kind and the board demand.
    Pow,
    /// A cap is reached.
    Full,
}

/// `(event, the board's min_pow, or 0 for BoardCreate)`. Tests swap it for a cheap check.
pub type PowCheck = fn(&Event, u8) -> bool;

pub struct Replica {
    events: BTreeMap<Id, Event>,
    bytes: usize,
    /// Board id -> its `min_pow`.
    boards: BTreeMap<Id, u8>,
    pending: BTreeMap<(u64, Id), Event>,
    pub caps: Caps,
    pub pow_check: PowCheck,
}

impl Default for Replica {
    fn default() -> Self {
        Replica { events: BTreeMap::new(), bytes: 0, boards: BTreeMap::new(), pending: BTreeMap::new(), caps: Caps::default(), pow_check: pow::verify }
    }
}

enum Verdict {
    Accept,
    Park,
    Reject(Reject),
}

impl Replica {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A replica with its own proof-of-work check (tests use a cheap one).
    #[must_use]
    pub fn with_pow(pow_check: PowCheck) -> Self {
        Replica { pow_check, ..Self::default() }
    }

    /// Decode (signature first) and insert. `now_ms` is the wall clock.
    pub fn insert_bytes(&mut self, bytes: &[u8], now_ms: u64) -> Result<Outcome, Reject> {
        self.insert(decode(bytes).map_err(Reject::Decode)?, now_ms)
    }

    /// `e` must come from `decode` or `sign` (its signature is not checked again).
    pub fn insert(&mut self, e: Event, now_ms: u64) -> Result<Outcome, Reject> {
        if self.events.contains_key(&e.id) || self.pending.contains_key(&(e.u.hlc, e.id)) {
            return Ok(Outcome::Duplicate);
        }
        match self.judge(&e, now_ms) {
            Verdict::Reject(r) => Err(r),
            Verdict::Accept => {
                let board = matches!(e.u.body, Body::BoardCreate { .. });
                self.add(e)?;
                if board {
                    self.adopt(now_ms);
                }
                Ok(Outcome::Added)
            }
            Verdict::Park => {
                let key = (e.u.hlc, e.id);
                self.pending.insert(key, e);
                while self.pending.len() > self.caps.pending {
                    self.pending.pop_first();
                }
                if self.pending.contains_key(&key) { Ok(Outcome::Parked) } else { Err(Reject::Full) }
            }
        }
    }

    /// Retry the pool: call now and then so future events come out once the clock catches up.
    pub fn tick(&mut self, now_ms: u64) {
        self.adopt(now_ms);
    }

    fn judge(&self, e: &Event, now_ms: u64) -> Verdict {
        if hlc::ms(e.u.hlc) > now_ms.saturating_add(FUTURE_MS) {
            return Verdict::Park;
        }
        let min = if matches!(e.u.body, Body::BoardCreate { .. }) {
            0
        } else {
            match self.boards.get(&e.u.board) {
                Some(m) => *m,
                None => return Verdict::Park,
            }
        };
        if (self.pow_check)(e, min) { Verdict::Accept } else { Verdict::Reject(Reject::Pow) }
    }

    fn add(&mut self, e: Event) -> Result<(), Reject> {
        let board = matches!(e.u.body, Body::BoardCreate { .. });
        if self.events.len() >= self.caps.events
            || self.bytes + e.bytes.len() > self.caps.bytes
            || (board && self.boards.len() >= self.caps.boards)
        {
            return Err(Reject::Full);
        }
        if let Body::BoardCreate { min_pow, .. } = e.u.body {
            self.boards.insert(e.id, min_pow);
        }
        self.bytes += e.bytes.len();
        self.events.insert(e.id, e);
        Ok(())
    }

    /// Move every pooled event that can now be judged. Repeats: a board adopted here can free more.
    fn adopt(&mut self, now_ms: u64) {
        loop {
            let mut progress = false;
            for key in self.pending.keys().copied().collect::<Vec<_>>() {
                let Some(e) = self.pending.get(&key) else { continue };
                match self.judge(e, now_ms) {
                    Verdict::Park => {}
                    Verdict::Reject(_) => {
                        self.pending.remove(&key);
                    }
                    Verdict::Accept => {
                        let e = self.pending.remove(&key).expect("just read");
                        progress |= self.add(e).is_ok(); // a full replica drops it
                    }
                }
            }
            if !progress {
                return;
            }
        }
    }

    /// Forget one held or parked event (a post the user discarded before it went out). Returns whether
    /// there was one. Events that hang off it stay and park again after a reload.
    pub fn remove(&mut self, id: &Id) -> bool {
        self.pending.retain(|(_, i), _| i != id);
        let Some(e) = self.events.remove(id) else { return false };
        self.bytes -= e.bytes.len();
        self.boards.remove(id);
        true
    }

    #[must_use]
    pub fn get(&self, id: &Id) -> Option<&Event> {
        self.events.get(id)
    }

    /// Held events in id order.
    pub fn iter(&self) -> impl Iterator<Item = &Event> {
        self.events.values()
    }

    /// Parked events in (hlc, id) order.
    pub fn parked(&self) -> impl Iterator<Item = &Event> {
        self.pending.values()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    #[must_use]
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }
}

/// Unit-test hook: accept any proof-of-work.
#[cfg(test)]
pub(crate) fn no_pow(_: &Event, _: u8) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{new_key, sign, SigningKey, Unsigned, Who, ZERO};
    use crate::pow::{leading_zero_bits, stamp};

    pub fn board(k: &SigningKey, name: &str, min_pow: u8) -> Event {
        sign(k, Unsigned::new(ZERO, 10 << 16, Body::BoardCreate { name: name.into(), description: String::new(), min_pow, mods: vec![] }))
    }

    pub fn thread(k: &SigningKey, board: Id, hlc: u64, text: &str) -> Event {
        sign(k, Unsigned::new(board, hlc, Body::Thread { title: "t".into(), text: text.into(), who: Who::Uid }))
    }

    fn lax() -> Replica {
        Replica::with_pow(no_pow)
    }

    /// Only the board floor counts (BoardCreate gets 0), so tests can mine a few bits.
    fn floor(e: &Event, min: u8) -> bool {
        leading_zero_bits(&e.id) >= u32::from(min)
    }

    fn put(r: &mut Replica, e: &Event) -> Result<Outcome, Reject> {
        r.insert_bytes(&e.bytes, 1 << 20)
    }

    #[test]
    fn dedupes_by_id() {
        let (k, mut r) = (new_key(), lax());
        let b = board(&k, "b", 0);
        assert_eq!(put(&mut r, &b), Ok(Outcome::Added));
        assert_eq!(put(&mut r, &b), Ok(Outcome::Duplicate));
        assert_eq!(r.len(), 1);
        let t = thread(&k, [9; 32], 1, "orphan");
        assert_eq!(put(&mut r, &t), Ok(Outcome::Parked));
        assert_eq!(put(&mut r, &t), Ok(Outcome::Duplicate));
        assert_eq!(r.pending_len(), 1);
    }

    #[test]
    fn bad_signature_and_garbage_are_rejected() {
        let (k, mut r) = (new_key(), lax());
        let mut b = board(&k, "b", 0).bytes;
        let last = b.len() - 1;
        b[last] ^= 1;
        assert_eq!(r.insert_bytes(&b, 0), Err(Reject::Decode(DecodeError::BadSig)));
        assert!(r.insert_bytes(&[1, 2, 3], 0).is_err());
        assert!(r.is_empty() && r.pending_len() == 0);
    }

    #[test]
    fn real_pow_check_rejects_an_unstamped_board() {
        let mut r = Replica::new();
        assert_eq!(put(&mut r, &board(&new_key(), "b", 0)), Err(Reject::Pow));
    }

    #[test]
    fn pow_below_the_boards_min_pow_is_rejected() {
        let (k, mut r) = (new_key(), Replica::with_pow(floor));
        let b = board(&k, "b", 8);
        assert_eq!(put(&mut r, &b), Ok(Outcome::Added));
        let mut weak = Unsigned::new(b.id, 1, Body::Thread { title: "t".into(), text: "w".into(), who: Who::Uid });
        let mut strong = weak.clone();
        stamp(&mut strong, 8);
        // find a nonce that fails the floor
        weak.pow_nonce = (0..).find(|n| { weak.pow_nonce = *n; leading_zero_bits(&crate::event::id_of(&weak)) < 8 }).unwrap();
        assert_eq!(put(&mut r, &sign(&k, weak)), Err(Reject::Pow));
        assert_eq!(put(&mut r, &sign(&k, strong)), Ok(Outcome::Added));
    }

    #[test]
    fn orphan_is_parked_then_adopted_when_its_board_arrives() {
        let (k, mut r) = (new_key(), lax());
        let b = board(&k, "b", 0);
        let t = thread(&k, b.id, 1, "hi");
        assert_eq!(put(&mut r, &t), Ok(Outcome::Parked));
        assert!(r.get(&t.id).is_none());
        assert_eq!(put(&mut r, &b), Ok(Outcome::Added));
        assert!(r.get(&t.id).is_some());
        assert_eq!(r.pending_len(), 0);
    }

    #[test]
    fn adoption_rechecks_pow_against_the_board() {
        let (k, mut r) = (new_key(), Replica::with_pow(floor));
        let b = board(&k, "b", 30); // nobody mined 30 bits
        let t = thread(&k, b.id, 1, "weak");
        assert_eq!(put(&mut r, &t), Ok(Outcome::Parked));
        put(&mut r, &b).unwrap();
        assert!(r.get(&t.id).is_none());
        assert_eq!(r.pending_len(), 0, "dropped, not kept");
    }

    #[test]
    fn future_event_waits_until_the_clock_catches_up() {
        let (k, mut r) = (new_key(), lax());
        let b = board(&k, "b", 0);
        let now = 1u64 << 20;
        put(&mut r, &b).unwrap();
        let t = thread(&k, b.id, (now + FUTURE_MS + 1) << 16, "later");
        assert_eq!(r.insert_bytes(&t.bytes, now), Ok(Outcome::Parked));
        r.tick(now);
        assert_eq!(r.len(), 1);
        r.tick(now + 1);
        assert!(r.get(&t.id).is_some());
        // exactly at the limit is fine
        let ok = thread(&k, b.id, (now + FUTURE_MS) << 16 | 1, "edge");
        assert_eq!(r.insert_bytes(&ok.bytes, now), Ok(Outcome::Added));
    }

    #[test]
    fn caps_are_enforced() {
        let k = new_key();
        let mut r = lax();
        r.caps = Caps { events: 3, bytes: usize::MAX, pending: 2, boards: 2 };
        let (b1, b2, b3) = (board(&k, "1", 0), board(&k, "2", 0), board(&k, "3", 0));
        put(&mut r, &b1).unwrap();
        put(&mut r, &b2).unwrap();
        assert_eq!(put(&mut r, &b3), Err(Reject::Full), "board cap");
        put(&mut r, &thread(&k, b1.id, 1, "a")).unwrap();
        assert_eq!(put(&mut r, &thread(&k, b1.id, 2, "b")), Err(Reject::Full), "event cap");
        // pending cap: lowest (hlc, id) drops first
        let ghost = [8; 32];
        for h in 1..=3 {
            put(&mut r, &thread(&k, ghost, h, "o")).unwrap();
        }
        let hlcs: Vec<u64> = r.parked().map(|e| e.u.hlc).collect();
        assert_eq!(hlcs, [2, 3]);
        assert_eq!(put(&mut r, &thread(&k, ghost, 1, "o")), Err(Reject::Full), "older than everything held: it is the one dropped");
        // byte cap
        let mut r = lax();
        r.caps.bytes = board(&k, "x", 0).bytes.len() * 2 - 1;
        put(&mut r, &board(&k, "x", 0)).unwrap();
        assert_eq!(put(&mut r, &board(&k, "y", 0)), Err(Reject::Full));
    }
}
