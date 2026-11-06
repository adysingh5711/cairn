//! Daily history snapshot (architecture 4.4, 6.2; `docs/decisions.md` D3, D8). Pure: no IO, no clock.
//!
//! A snapshot is the signed wire bytes of one board's events for one UTC day (plus the board's own
//! `BoardCreate`, so a joiner can place the rest), in one postcard bundle of at most 128 KiB, newest
//! first. The same events always give the same bytes. A holder can lie about nothing: `open` only
//! checks the shape and the sha256 of the `SnapshotRef`, and the caller then sends every event
//! through the normal replica insert (signature, proof-of-work, caps).
//!
//! Storage stalls on blobs above about 8 KiB (docs/m0-findings.md M0-h), so the bundle travels as
//! parts of `CHUNK` bytes, each its own blob, plus a manifest blob that lists them. The `SnapshotRef`
//! names the manifest; its `sha256` and `bytes` are those of the whole bundle. The manifest needs no
//! hash of its own: whatever it says, the joined bytes must match the pointer.

use crate::event::{sha256, Body, Event, Id, MAX_EVENT_BYTES};
use crate::sync::day;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// The most bytes of a snapshot, built or accepted: 16 parts. A bigger day keeps its newest events.
pub const MAX_SNAPSHOT: usize = 128 << 10;
/// Bytes of one part (Storage moves 8 KiB blobs; 16 KiB and up stalled).
pub const CHUNK: usize = 8192;
pub const MAX_PARTS: usize = MAX_SNAPSHOT / CHUNK;
/// 16 parts of (cid, sha256, size) with the longest cid: far below this, and below `CHUNK`.
pub const MAX_MANIFEST: usize = 4096;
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

/// One part of a snapshot: where it is, and what it must hash to.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub cid: String,
    pub sha256: [u8; 32],
    pub size: u32,
}

/// The list of parts. Its own bytes are deterministic (postcard), so the same bundle and the same
/// part CIDs give the same manifest.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    v: u8,
    pub sha256: [u8; 32],
    pub size: u32,
    pub parts: Vec<Part>,
}

/// The parts of a bundle, in order.
#[must_use]
pub fn split(bytes: &[u8]) -> Vec<&[u8]> {
    bytes.chunks(CHUNK).collect()
}

/// The manifest bytes for `bytes` once each part of `split(bytes)` is stored under `cids[i]`.
pub fn manifest(bytes: &[u8], cids: &[String]) -> Result<Vec<u8>, SnapError> {
    let parts = split(bytes);
    if bytes.is_empty() || bytes.len() > MAX_SNAPSHOT || parts.len() != cids.len() {
        return Err(SnapError::BadList);
    }
    let parts = parts.iter().zip(cids).map(|(p, c)| Part { cid: c.clone(), sha256: sha256(p), size: p.len() as u32 }).collect();
    Ok(postcard::to_allocvec(&Manifest { v: VERSION, sha256: sha256(bytes), size: bytes.len() as u32, parts }).expect("postcard encode"))
}

/// Strict decode of a downloaded manifest against its pointer: right whole size and hash, every
/// part `CHUNK` bytes but the last, sane CIDs, and one CID never standing for two hashes.
pub fn open_manifest(bytes: &[u8], r: &SnapshotRef) -> Result<Manifest, SnapError> {
    if !r.sane() {
        return Err(SnapError::BadRef);
    }
    if bytes.len() > MAX_MANIFEST {
        return Err(SnapError::TooLarge);
    }
    let (m, tail): (Manifest, &[u8]) = postcard::take_from_bytes(bytes).map_err(|_| SnapError::Malformed)?;
    if !tail.is_empty() || m.v != VERSION {
        return Err(SnapError::Malformed);
    }
    if m.size != r.bytes || m.sha256 != r.sha256 {
        return Err(SnapError::Mismatch);
    }
    let n = m.parts.len();
    let mut cids = std::collections::HashMap::new();
    let ok = n == (m.size as usize).div_ceil(CHUNK)
        && n <= MAX_PARTS
        && m.parts.iter().enumerate().all(|(i, p)| {
            let want = if i + 1 < n { CHUNK } else { m.size as usize - CHUNK * (n - 1) };
            p.size as usize == want
                && !p.cid.is_empty()
                && p.cid.len() <= MAX_CID
                && p.cid.bytes().all(|c| c.is_ascii_alphanumeric())
                && *cids.entry(p.cid.as_str()).or_insert(p.sha256) == p.sha256
        });
    if ok { Ok(m) } else { Err(SnapError::BadList) }
}

/// The bundle: `fetch(i, part)` returns the bytes of part `i` (it may cache or retry). Each part is
/// checked for size and sha256, then the whole for size and sha256. An error text with "mismatch"
/// or "bad snapshot" names a holder that sent wrong bytes; any other text is a failed fetch.
pub fn join(m: &Manifest, mut fetch: impl FnMut(usize, &Part) -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(m.size as usize);
    for (i, p) in m.parts.iter().enumerate() {
        let b = fetch(i, p)?;
        if b.len() != p.size as usize || sha256(&b) != p.sha256 {
            return Err(format!("part {} of {}: sha256 mismatch", i + 1, m.parts.len()));
        }
        out.extend_from_slice(&b);
    }
    if out.len() != m.size as usize || sha256(&out) != m.sha256 {
        return Err("bad snapshot: joined bytes differ from the pointer".into());
    }
    Ok(out)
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
        // more than the cap is refused before it is parsed, whatever the pointer says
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
    fn a_big_day_is_cut_at_the_cap_keeping_the_board_and_the_newest() {
        let k = new_key();
        let b = board(&k);
        let id = b.id;
        let text = "x".repeat(2000);
        let mut evs = vec![b];
        evs.extend((0..400).map(|i| thread(&k, id, D, i, &format!("{i}{text}"))));
        let s = build(evs.iter(), id, D).unwrap();
        assert!(s.bytes.len() <= MAX_SNAPSHOT && s.count < 401 && s.count > 40, "{} bytes, {} events", s.bytes.len(), s.count);
        let r = s.reference(id, D, "zBig".into());
        let got = open(&s.bytes, &r).unwrap();
        assert!(matches!(decode(&got[0]).unwrap().u.body, Body::BoardCreate { .. }));
        let newest = evs.iter().max_by_key(|e| e.u.hlc).unwrap();
        assert_eq!(got[1], newest.bytes, "newest first");
    }

    fn cids(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("zPart{i}")).collect()
    }

    /// A pointer for `bytes` as they would travel: whole sha256 and size, the manifest CID.
    fn pointer(id: Id, bytes: &[u8]) -> SnapshotRef {
        SnapshotRef { board: id, day: D, cid: "zManifest".into(), sha256: sha256(bytes), count: 1, bytes: bytes.len() as u32 }
    }

    /// A bundle of about `n` bytes made of real events.
    fn bundle(n: usize) -> (Vec<u8>, Id) {
        let k = new_key();
        let b = board(&k);
        let id = b.id;
        let mut evs = vec![b];
        evs.extend((0..n / 1000).map(|i| thread(&k, id, D, i as u64, &format!("{i}{}", "y".repeat(900)))));
        (build(evs.iter(), id, D).unwrap().bytes, id)
    }

    #[test]
    fn split_manifest_join_round_trip_and_are_deterministic() {
        let (bytes, id) = bundle(65_000);
        let parts = split(&bytes);
        assert_eq!(parts.len(), bytes.len().div_ceil(CHUNK));
        assert!(parts.iter().all(|p| p.len() <= CHUNK) && parts[..parts.len() - 1].iter().all(|p| p.len() == CHUNK));
        let m = manifest(&bytes, &cids(parts.len())).unwrap();
        assert_eq!(m, manifest(&bytes, &cids(parts.len())).unwrap(), "same input, same manifest");
        assert!(m.len() < CHUNK, "the manifest is itself one small blob: {}", m.len());
        let r = pointer(id, &bytes);
        let mf = open_manifest(&m, &r).unwrap();
        let got = join(&mf, |i, p| {
            assert_eq!(p.cid, format!("zPart{i}"));
            Ok(parts[i].to_vec())
        })
        .unwrap();
        assert_eq!(got, bytes);
    }

    #[test]
    fn a_max_size_snapshot_is_16_parts_and_one_byte_more_is_refused() {
        let big = vec![7u8; MAX_SNAPSHOT];
        assert_eq!(split(&big).len(), MAX_PARTS);
        let m = manifest(&big, &cids(MAX_PARTS)).unwrap();
        assert!(m.len() <= MAX_MANIFEST);
        assert!(open_manifest(&m, &pointer([1; 32], &big)).is_ok());
        let over = vec![7u8; MAX_SNAPSHOT + 1];
        assert_eq!(manifest(&over, &cids(MAX_PARTS + 1)), Err(SnapError::BadList));
        assert_eq!(manifest(&big, &cids(3)), Err(SnapError::BadList), "wrong number of cids");
    }

    #[test]
    fn a_tampered_part_or_a_lying_manifest_is_refused() {
        let (bytes, id) = bundle(30_000);
        let parts = split(&bytes);
        let r = pointer(id, &bytes);
        let mf = open_manifest(&manifest(&bytes, &cids(parts.len())).unwrap(), &r).unwrap();
        // a flipped byte in one part, a short part, a missing part
        let bad = |i: usize, f: fn(&mut Vec<u8>)| join(&mf, |j, _| { let mut b = parts[j].to_vec(); if j == i { f(&mut b) } Ok(b) });
        assert!(bad(1, |b| b[0] ^= 1).unwrap_err().contains("mismatch"));
        assert!(bad(0, |b| { b.pop(); }).unwrap_err().contains("mismatch"));
        assert_eq!(join(&mf, |i, _| if i == 2 { Err("timed out".into()) } else { Ok(parts[i].to_vec()) }), Err("timed out".into()));
        // a manifest that matches its parts but not the pointer
        let (other, _) = bundle(30_000);
        let om = manifest(&other, &cids(split(&other).len())).unwrap();
        assert_eq!(open_manifest(&om, &r), Err(SnapError::Mismatch));
        // a manifest whose own hash fields were forged to match the pointer, with parts of other bytes
        let mut forged = mf.clone();
        forged.parts[0].sha256 = sha256(&other[..CHUNK]);
        assert!(join(&forged, |i, _| Ok(if i == 0 { other[..CHUNK].to_vec() } else { parts[i].to_vec() })).unwrap_err().contains("bad snapshot"));
        let mut m2 = mf.clone();
        m2.parts[0].sha256 = [9; 32];
        assert!(join(&m2, |i, _| Ok(parts[i].to_vec())).unwrap_err().contains("mismatch"));
    }

    #[test]
    fn manifest_bombs_oversize_duplicates_and_bad_shapes_are_refused() {
        let (bytes, id) = bundle(40_000);
        let r = pointer(id, &bytes);
        let n = split(&bytes).len();
        let good = manifest(&bytes, &cids(n)).unwrap();
        let mf = open_manifest(&good, &r).unwrap();
        let enc = |m: &Manifest| postcard::to_allocvec(m).unwrap();
        // more than the cap, before any parse
        assert_eq!(open_manifest(&vec![0; MAX_MANIFEST + 1], &r), Err(SnapError::TooLarge));
        // a list length that claims billions of parts ends in Malformed, not in an allocation
        let mut bomb = vec![VERSION];
        bomb.extend_from_slice(&r.sha256);
        bomb.extend_from_slice(&[0xC0, 0x9A, 0x0C]);
        bomb.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
        assert_eq!(open_manifest(&bomb, &r), Err(SnapError::Malformed));
        // trailing bytes and garbage
        let mut t = good.clone();
        t.push(0);
        assert_eq!(open_manifest(&t, &r), Err(SnapError::Malformed));
        assert_eq!(open_manifest(&good[..good.len() - 1], &r), Err(SnapError::Malformed));
        // too many parts for the size, too few, a short middle part, an oversize part
        let mut x = mf.clone();
        x.parts.push(x.parts[0].clone());
        assert_eq!(open_manifest(&enc(&x), &r), Err(SnapError::BadList));
        let mut x = mf.clone();
        x.parts.pop();
        assert_eq!(open_manifest(&enc(&x), &r), Err(SnapError::BadList));
        let mut x = mf.clone();
        x.parts[0].size -= 1;
        assert_eq!(open_manifest(&enc(&x), &r), Err(SnapError::BadList));
        let mut x = mf.clone();
        x.parts[0].size = CHUNK as u32 + 1;
        assert_eq!(open_manifest(&enc(&x), &r), Err(SnapError::BadList));
        // the same cid for two different hashes; the same cid for the same bytes is fine
        let mut x = mf.clone();
        x.parts[1].cid = x.parts[0].cid.clone();
        assert_eq!(open_manifest(&enc(&x), &r), Err(SnapError::BadList));
        // bad cids
        for c in ["", "a b", "x/../y", &"z".repeat(MAX_CID + 1)] {
            let mut x = mf.clone();
            x.parts[0].cid = c.into();
            assert_eq!(open_manifest(&enc(&x), &r), Err(SnapError::BadList), "{c:?}");
        }
        // a pointer out of bounds, or a different size or hash
        assert_eq!(open_manifest(&good, &SnapshotRef { cid: String::new(), ..r.clone() }), Err(SnapError::BadRef));
        assert_eq!(open_manifest(&good, &SnapshotRef { bytes: r.bytes + 1, ..r.clone() }), Err(SnapError::Mismatch));
        assert_eq!(open_manifest(&good, &SnapshotRef { sha256: [3; 32], ..r }), Err(SnapError::Mismatch));
    }

    #[test]
    fn identical_parts_may_share_one_cid() {
        let bytes = vec![5u8; CHUNK * 2 + 10];
        let same: Vec<String> = vec!["zSame".into(), "zSame".into(), "zTail".into()];
        let r = pointer([1; 32], &bytes);
        let mf = open_manifest(&manifest(&bytes, &same).unwrap(), &r).unwrap();
        assert_eq!(join(&mf, |i, _| Ok(split(&bytes)[i].to_vec())).unwrap(), bytes);
    }
}
