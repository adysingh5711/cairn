//! Wire messages (architecture 4.3): postcard, append-only, at most 16 KiB. Strict decode:
//! no trailing bytes, bounded lists. The `Event` payload is verified later by `event::decode`.

use crate::snapshot::SnapshotRef;
use serde::{Deserialize, Serialize};

pub const MAX_WIRE: usize = crate::MAX_PAYLOAD;
pub const MAX_DAYS: usize = 45;
pub const MAX_HAVE: usize = 512;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Wire {
    Event(Vec<u8>),
    Digest { bucket: u8, days: Vec<(u32, u32, [u8; 8])> },
    Have { bucket: u8, day: u32, ids: Vec<[u8; 8]> },
    /// On the index topic only: where one board's day of history can be fetched (`snapshot.rs`).
    SnapshotRef(SnapshotRef),
}

#[derive(Debug, PartialEq, Eq)]
pub enum WireError {
    TooLarge,
    Malformed,
    ListTooLong,
}

impl Wire {
    /// Err(TooLarge) when the encoding passes the cap, so a caller never sends an oversize message.
    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        let b = postcard::to_allocvec(self).expect("postcard encode");
        if b.len() > MAX_WIRE {
            return Err(WireError::TooLarge);
        }
        Ok(b)
    }

    pub fn decode(bytes: &[u8]) -> Result<Wire, WireError> {
        if bytes.len() > MAX_WIRE {
            return Err(WireError::TooLarge);
        }
        let (w, tail): (Wire, &[u8]) = postcard::take_from_bytes(bytes).map_err(|_| WireError::Malformed)?;
        if !tail.is_empty() {
            return Err(WireError::Malformed);
        }
        let ok = match &w {
            Wire::Digest { days, .. } => days.len() <= MAX_DAYS,
            Wire::Have { ids, .. } => ids.len() <= MAX_HAVE,
            Wire::SnapshotRef(r) => r.sane(),
            _ => true,
        };
        if ok { Ok(w) } else { Err(WireError::ListTooLong) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{new_key, sign, Body, Unsigned, Who};

    #[test]
    fn roundtrip_all_variants() {
        let e = sign(&new_key(), Unsigned::new([1; 32], 1, Body::Thread { title: "t".into(), text: "x".into(), who: Who::Uid }));
        for w in [
            Wire::Event(e.bytes),
            Wire::Digest { bucket: 3, days: vec![(19000, 5, [7; 8])] },
            Wire::Have { bucket: 1, day: 19000, ids: vec![[1; 8], [2; 8]] },
            Wire::SnapshotRef(SnapshotRef { board: [2; 32], day: 1, cid: "zQm".into(), sha256: [9; 32], count: 4, bytes: 900 }),
        ] {
            assert_eq!(Wire::decode(&w.encode().unwrap()).unwrap(), w);
        }
    }

    #[test]
    fn oversize_and_trailing_and_long_lists_are_rejected() {
        assert_eq!(Wire::Event(vec![0; MAX_WIRE]).encode(), Err(WireError::TooLarge));
        assert_eq!(Wire::decode(&vec![0; MAX_WIRE + 1]), Err(WireError::TooLarge));
        let mut b = Wire::Event(vec![1]).encode().unwrap();
        b.push(0);
        assert_eq!(Wire::decode(&b), Err(WireError::Malformed));
        let days = vec![(1, 1, [0; 8]); MAX_DAYS + 1];
        let b = Wire::Digest { bucket: 0, days }.encode().unwrap();
        assert_eq!(Wire::decode(&b), Err(WireError::ListTooLong));
        assert_eq!(Wire::decode(&[99, 1, 2]), Err(WireError::Malformed));
        let r = SnapshotRef { board: [0; 32], day: 1, cid: "zQm".into(), sha256: [0; 32], count: 0, bytes: 5 };
        assert_eq!(Wire::decode(&Wire::SnapshotRef(r).encode().unwrap()), Err(WireError::ListTooLong));
    }
}
