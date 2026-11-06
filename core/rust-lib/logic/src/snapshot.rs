//! Daily history snapshot (architecture 4.4, 6.2; `docs/decisions.md` D3, D8). Pure: no IO, no clock.
//!
//! A snapshot is the signed wire bytes of one board's events for one UTC day (plus the board's own
//! `BoardCreate`, so a joiner can place the rest), in one postcard bundle of at most 1 MiB, newest
//! first. The same events always give the same bytes, so the same CID. A holder can lie about
//! nothing: `open` only checks the shape and the sha256 of the `SnapshotRef`, and the caller then
//! sends every event through the normal replica insert (signature, proof-of-work, caps).

use crate::event::{sha256, Body, Event, Id, MAX_EVENT_BYTES};
use crate::sync::day;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// The most bytes of a snapshot, built or accepted.
pub const MAX_SNAPSHOT: usize = 1 << 20;
/// An event is at least about 130 bytes, so no honest bundle holds more than this.
pub const MAX_EVENTS: usize = 8192;
const MAX_CID: usize = 128;
const VERSION: u8 = 1;
/// Bundle header (version, board, day, list length) and, per event, the length prefix: both bounded.
const HEADER: usize = 64;
const PER_EVENT: usize = 3;

/// The pointer that travels on the index topic. Unsigned: anyone can announce one, so a receiver
/// treats it as a hint and trusts only what `open` and the replica verify.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SnapshotRef {
    pub board: Id,
    pub day: u32,
    pub cid: String,
    pub sha256: [u8; 32],
    pub count: u32,
    pub bytes: u32,
}

impl SnapshotRef {
    /// Bounds of an untrusted pointer (checked on wire decode).
    #[must_use]
    pub fn sane(&self) -> bool {
        (1..=MAX_EVENTS as u32).contains(&self.count)
            && (1..=MAX_SNAPSHOT as u32).contains(&self.bytes)
            && !self.cid.is_empty()
            && self.cid.len() <= MAX_CID
            && self.cid.bytes().all(|c| c.is_ascii_alphanumeric())
    }
}

#[derive(Serialize, Deserialize)]
struct Bundle {
    v: u8,
    board: Id,
    day: u32,
    events: Vec<Vec<u8>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SnapError {
    /// The pointer itself is out of bounds.
    BadRef,
    TooLarge,
    /// Length or sha256 differs from the pointer.
    Mismatch,
    Malformed,
    /// Same event twice, an oversize event, or a count that differs from the pointer.
    BadList,
}

pub struct Built {
    pub bytes: Vec<u8>,
    pub sha256: [u8; 32],
    pub count: u32,
}

impl Built {
    #[must_use]
    pub fn reference(&self, board: Id, day: u32, cid: String) -> SnapshotRef {
        SnapshotRef { board, day, cid, sha256: self.sha256, count: self.count, bytes: self.bytes.len() as u32 }
    }
}

/// The events of `board` on UTC `day` that `events` holds. None when it holds none of that day.
/// `BoardCreate` comes first, then newest first by `(hlc, id)`, cut at `MAX_SNAPSHOT`.
pub fn build<'a>(events: impl Iterator<Item = &'a Event>, board: Id, day_no: u32) -> Option<Built> {
    let mut head: Option<&Event> = None;
    let mut rest: Vec<&Event> = vec![];
    for e in events {
        match e.u.body {
            Body::BoardCreate { .. } if e.id == board => head = Some(e),
            Body::BoardCreate { .. } => {}
            _ if e.u.board == board && day(e) == day_no => rest.push(e),
            _ => {}
        }
    }
    if rest.is_empty() {
        return None;
    }
    rest.sort_by(|a, b| (b.u.hlc, b.id).cmp(&(a.u.hlc, a.id)));
    let mut used = HEADER;
    let mut list: Vec<Vec<u8>> = vec![];
    for e in head.into_iter().chain(rest) {
        if used + e.bytes.len() + PER_EVENT > MAX_SNAPSHOT || list.len() >= MAX_EVENTS {
            continue; // a smaller, older event may still fit
        }
        used += e.bytes.len() + PER_EVENT;
        list.push(e.bytes.clone());
    }
    let count = list.len() as u32;
    let bytes = postcard::to_allocvec(&Bundle { v: VERSION, board, day: day_no, events: list }).expect("postcard encode");
    debug_assert!(bytes.len() <= MAX_SNAPSHOT);
    Some(Built { sha256: sha256(&bytes), bytes, count })
}

/// Strict decode of a downloaded snapshot against its pointer. Returns the event bytes in bundle order.
pub fn open(bytes: &[u8], r: &SnapshotRef) -> Result<Vec<Vec<u8>>, SnapError> {
    if !r.sane() {
        return Err(SnapError::BadRef);
    }
    if bytes.len() > MAX_SNAPSHOT {
        return Err(SnapError::TooLarge);
    }
    if bytes.len() != r.bytes as usize || sha256(bytes) != r.sha256 {
        return Err(SnapError::Mismatch);
    }
    let (b, tail): (Bundle, &[u8]) = postcard::take_from_bytes(bytes).map_err(|_| SnapError::Malformed)?;
    if !tail.is_empty() || b.v != VERSION || b.board != r.board || b.day != r.day {
        return Err(SnapError::Malformed);
    }
    let mut seen = HashSet::new();
    let ok = b.events.len() == r.count as usize
        && b.events.iter().all(|e| !e.is_empty() && e.len() <= MAX_EVENT_BYTES && seen.insert(e.as_slice()));
    if ok { Ok(b.events) } else { Err(SnapError::BadList) }
}

/// Whether a verified event may come from the snapshot named by `r`: the board's own `BoardCreate`,
/// or an event of that board on that day. Anything else makes a holder's lie visible.
#[must_use]
pub fn belongs(e: &Event, r: &SnapshotRef) -> bool {
    match e.u.body {
        Body::BoardCreate { .. } => e.id == r.board,
        _ => e.u.board == r.board && day(e) == r.day,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{decode, new_key, sign, SigningKey, Unsigned, Who, ZERO};
    use crate::hlc::CTR_BITS;
    use crate::replica::{Outcome, Reject, Replica};

    const DAY_MS: u64 = 86_400_000;
    const D: u32 = 20_000;

    fn board_named(k: &SigningKey, name: &str) -> Event {
        let h = (u64::from(D) * DAY_MS) << CTR_BITS;
        sign(k, Unsigned::new(ZERO, h, Body::BoardCreate { name: name.into(), description: String::new(), min_pow: 0, mods: vec![] }))
    }

    fn board(k: &SigningKey) -> Event {
        board_named(k, "b")
    }

    /// A clock after every test event.
    const NOW: u64 = (D as u64 + 2) * DAY_MS;

    fn thread(k: &SigningKey, b: Id, day_no: u32, n: u64, text: &str) -> Event {
        let h = ((u64::from(day_no) * DAY_MS + n) << CTR_BITS) | 1;
        sign(k, Unsigned::new(b, h, Body::Thread { title: "t".into(), text: text.into(), who: Who::Uid }))
    }

    fn lax() -> Replica {
        Replica::with_pow(|_, _| true)
    }

    fn made(n: usize) -> (Vec<Event>, Id) {
        let k = new_key();
        let b = board(&k);
        let id = b.id;
        let mut v = vec![b];
        v.extend((0..n).map(|i| thread(&k, id, D, i as u64, &format!("post {i}"))));
        v.push(thread(&k, id, D - 1, 5, "yesterday"));
        (v, id)
    }

    #[test]
    fn a_snapshot_is_one_day_of_one_board_newest_first_and_deterministic() {
        let (evs, id) = made(5);
        let a = build(evs.iter(), id, D).unwrap();
        let mut rev = evs.clone();
        rev.reverse();
        let b = build(rev.iter(), id, D).unwrap();
        assert_eq!((&a.bytes, a.sha256), (&b.bytes, b.sha256), "input order must not matter");
        assert_eq!(a.count, 6, "board create and 5 of the day, not yesterday's");
        let r = a.reference(id, D, "zDvZRwzm".into());
        let got = open(&a.bytes, &r).unwrap();
        let hl: Vec<u64> = got[1..].iter().map(|e| decode(e).unwrap().u.hlc).collect();
        assert!(hl.windows(2).all(|w| w[0] > w[1]), "newest first");
        assert!(matches!(decode(&got[0]).unwrap().u.body, Body::BoardCreate { .. }));
        assert!(build(evs.iter(), id, D + 7).is_none(), "no events that day");
    }

    #[test]
    fn import_goes_through_the_replica_and_converges() {
        let (evs, id) = made(4);
        let s = build(evs.iter(), id, D).unwrap();
        let r = s.reference(id, D, "zAbc".into());
        let mut rep = lax();
        for bytes in open(&s.bytes, &r).unwrap() {
            let e = decode(&bytes).unwrap();
            assert!(belongs(&e, &r));
            assert!(matches!(rep.insert(e, NOW), Ok(Outcome::Added | Outcome::Duplicate)));
        }
        assert_eq!(rep.len(), 5);
        // a second import adds nothing
        for bytes in open(&s.bytes, &r).unwrap() {
            assert_eq!(rep.insert_bytes(&bytes, NOW), Ok(Outcome::Duplicate));
        }
    }

    #[test]
    fn a_tampered_snapshot_or_a_wrong_pointer_is_refused() {
        let (evs, id) = made(3);
        let s = build(evs.iter(), id, D).unwrap();
        let r = s.reference(id, D, "zAbc".into());
        let mut bad = s.bytes.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert_eq!(open(&bad, &r), Err(SnapError::Mismatch), "sha256 catches a flipped byte");
        assert_eq!(open(&s.bytes[1..], &r), Err(SnapError::Mismatch));
        assert_eq!(open(&s.bytes, &SnapshotRef { count: 9, ..r.clone() }), Err(SnapError::BadList));
        assert_eq!(open(&s.bytes, &SnapshotRef { day: D + 1, ..r.clone() }), Err(SnapError::Malformed));
        assert_eq!(open(&s.bytes, &SnapshotRef { board: [7; 32], ..r.clone() }), Err(SnapError::Malformed));
        assert_eq!(open(&s.bytes, &SnapshotRef { cid: String::new(), ..r.clone() }), Err(SnapError::BadRef));
        assert_eq!(open(&s.bytes, &SnapshotRef { cid: "a b".into(), ..r }), Err(SnapError::BadRef));
    }

    /// A holder re-signs nothing: a forged event inside a bundle with a good sha256 dies in the replica.
    #[test]
    fn a_forged_event_in_a_consistent_bundle_is_rejected_by_the_replica() {
        let (evs, id) = made(2);
        let mut forged = evs[1].bytes.clone();
        let n = forged.len();
        forged[n - 70] ^= 1; // inside the body, the signature no longer fits
        let b = Bundle { v: VERSION, board: id, day: D, events: vec![evs[0].bytes.clone(), forged] };
        let bytes = postcard::to_allocvec(&b).unwrap();
        let r = SnapshotRef { board: id, day: D, cid: "zX".into(), sha256: sha256(&bytes), count: 2, bytes: bytes.len() as u32 };
        let mut rep = lax();
        let got = open(&bytes, &r).unwrap(); // shape and sha256 are fine
        let res: Vec<bool> = got.iter().map(|e| rep.insert_bytes(e, NOW).is_ok()).collect();
        assert_eq!(res, [true, false]);
        assert!(rep.get(&evs[1].id).is_none() && rep.len() == 1);
        // real proof-of-work also stops unstamped events from a lying holder
        let mut strict = Replica::new();
        assert_eq!(strict.insert_bytes(&evs[0].bytes, NOW), Err(Reject::Pow));
    }

    /// An event of another board or day, signed and valid, still does not belong to this pointer.
    #[test]
    fn events_of_another_board_or_day_do_not_belong() {
        let (evs, id) = made(1);
        let r = build(evs.iter(), id, D).unwrap().reference(id, D, "zA".into());
        let k = new_key();
        assert!(!belongs(&thread(&k, [3; 32], D, 1, "x"), &r));
        assert!(!belongs(&thread(&k, id, D - 1, 1, "x"), &r));
        assert!(!belongs(&board_named(&k, "other"), &r), "another board's create");
        assert!(belongs(&evs[1], &r));
    }

    #[test]
    fn duplicates_and_oversize_and_bombs_are_refused() {
        let (evs, id) = made(2);
        let e = evs[1].bytes.clone();
        let mk = |events: Vec<Vec<u8>>| {
            let bytes = postcard::to_allocvec(&Bundle { v: VERSION, board: id, day: D, events: events.clone() }).unwrap();
            let r = SnapshotRef { board: id, day: D, cid: "zX".into(), sha256: sha256(&bytes), count: events.len() as u32, bytes: bytes.len() as u32 };
            (bytes, r)
        };
        let (b, r) = mk(vec![e.clone(), e.clone()]);
        assert_eq!(open(&b, &r), Err(SnapError::BadList), "duplicate");
        let (b, r) = mk(vec![vec![0; MAX_EVENT_BYTES + 1]]);
        assert_eq!(open(&b, &r), Err(SnapError::BadList), "oversize event");
        let (b, r) = mk(vec![]);
        assert_eq!(open(&b, &r), Err(SnapError::BadRef), "empty");
        // more than a MiB is refused before it is parsed, whatever the pointer says
        let big = vec![0u8; MAX_SNAPSHOT + 1];
        let r = SnapshotRef { board: id, day: D, cid: "zX".into(), sha256: sha256(&big), count: 1, bytes: MAX_SNAPSHOT as u32 };
        assert_eq!(open(&big, &r), Err(SnapError::TooLarge));
        // a list length that claims billions of entries ends in Malformed, not in an allocation
        let mut bomb = vec![VERSION];
        bomb.extend_from_slice(&id);
        bomb.extend_from_slice(&[0x80, 0xB5, 0x01]); // day varint
        bomb.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]); // 4 billion entries
        let r = SnapshotRef { board: id, day: D, cid: "zX".into(), sha256: sha256(&bomb), count: 1, bytes: bomb.len() as u32 };
        assert_eq!(open(&bomb, &r), Err(SnapError::Malformed));
        // trailing bytes
        let (mut b, _) = mk(vec![e]);
        b.push(0);
        let r = SnapshotRef { board: id, day: D, cid: "zX".into(), sha256: sha256(&b), count: 1, bytes: b.len() as u32 };
        assert_eq!(open(&b, &r), Err(SnapError::Malformed));
    }

    #[test]
    fn a_big_day_is_cut_at_one_mib_keeping_the_board_and_the_newest() {
        let k = new_key();
        let b = board(&k);
        let id = b.id;
        let text = "x".repeat(5000);
        let mut evs = vec![b];
        evs.extend((0..400).map(|i| thread(&k, id, D, i, &format!("{i}{text}"))));
        let s = build(evs.iter(), id, D).unwrap();
        assert!(s.bytes.len() <= MAX_SNAPSHOT && s.count < 401 && s.count > 100, "{} bytes, {} events", s.bytes.len(), s.count);
        let r = s.reference(id, D, "zBig".into());
        let got = open(&s.bytes, &r).unwrap();
        assert!(matches!(decode(&got[0]).unwrap().u.body, Body::BoardCreate { .. }));
        let newest = evs.iter().max_by_key(|e| e.u.hlc).unwrap();
        assert_eq!(got[1], newest.bytes, "newest first");
    }
}
