//! Signed event envelope (architecture 4.1). Wire form:
//!   bytes   = sig(64) || pubkey(32) || payload
//!   payload = DOMAIN_EVENT || postcard(Unsigned)
//!   id      = sha256(payload)
//! The signature is checked over the received bytes BEFORE the payload is decoded, so no
//! canonical re-encoding is needed. Adapted from Pukaar `pukaar_core/rust-lib/logic/src/event.rs`.
//! `body` is opaque bytes here: each kind's schema (title, text, who, attachments) comes in a later slice.

/// Re-exported so the module glue needs no direct ed25519 dependency.
pub use ed25519_dalek::SigningKey;
use ed25519_dalek::{Signature, Signer, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DOMAIN: &[u8] = b"logos:cairn:event:1\0";
pub const VERSION: u8 = 1;
/// An event is at most 8 KiB (architecture 4.1).
pub const MAX_EVENT_BYTES: usize = 8 * 1024;
/// Body cap. Leaves room for the envelope inside `MAX_EVENT_BYTES`.
pub const MAX_BODY: usize = 6500;
pub const ZERO: [u8; 32] = [0; 32];

pub type Key = [u8; 32];
pub type Id = [u8; 32];

pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

/// What the event does. The variant index is part of the wire format: append only.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    BoardCreate,
    Thread,
    Reply,
    Edit,
    Retract,
    ModHide,
    Link,
}

/// Field order is part of the wire format.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Unsigned {
    pub v: u8,
    pub kind: Kind,
    /// Zero for `BoardCreate`, whose own id becomes the board id.
    pub board: Id,
    /// The thread (a Thread event id). Zero unless the event belongs to a thread.
    pub thread: Id,
    pub parent: Option<Id>,
    /// 48-bit ms | 16-bit counter (see `hlc`).
    pub hlc: u64,
    /// Inside the signed payload, so nobody can reuse a stamp.
    pub pow_nonce: u64,
    pub body: Vec<u8>,
}

impl Unsigned {
    #[must_use]
    pub fn new(kind: Kind, board: Id, thread: Id, parent: Option<Id>, hlc: u64, body: Vec<u8>) -> Self {
        Unsigned { v: VERSION, kind, board, thread, parent, hlc, pow_nonce: 0, body }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub u: Unsigned,
    pub pubkey: Key,
    pub id: Id,
    pub bytes: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    TooLarge,
    TooShort,
    BadDomain,
    BadKey,
    BadSig,
    Malformed,
    BadVersion,
    BodyTooLong,
    /// Kind and fields disagree (for example a Reply with no thread).
    BadShape,
}

pub fn new_key() -> SigningKey {
    let mut seed = [0u8; 32];
    getrandom::getrandom(&mut seed).expect("os rng");
    SigningKey::from_bytes(&seed)
}

fn payload(u: &Unsigned) -> Vec<u8> {
    [DOMAIN, &postcard::to_allocvec(u).expect("postcard encode")].concat()
}

/// The content address of `u`. Proof-of-work searches over this (nonce included).
#[must_use]
pub fn id_of(u: &Unsigned) -> Id {
    sha256(&payload(u))
}

/// Sign `u`. Stamp its `pow_nonce` first (`pow::stamp`): signing seals it.
pub fn sign(key: &SigningKey, u: Unsigned) -> Event {
    let payload = payload(&u);
    let pubkey = key.verifying_key().to_bytes();
    let bytes = [&key.sign(&payload).to_bytes()[..], &pubkey, &payload].concat();
    Event { id: sha256(&payload), u, pubkey, bytes }
}

fn shape_ok(u: &Unsigned) -> bool {
    let reply = u.kind == Kind::Reply;
    (u.kind == Kind::BoardCreate) == (u.board == ZERO)
        && (!reply || u.thread != ZERO)
        && (reply || u.parent.is_none())
}

pub fn decode(bytes: &[u8]) -> Result<Event, DecodeError> {
    use DecodeError::*;
    if bytes.len() > MAX_EVENT_BYTES {
        return Err(TooLarge);
    }
    // sig + pubkey + domain + v(1)
    if bytes.len() < 64 + 32 + DOMAIN.len() + 1 {
        return Err(TooShort);
    }
    let (sig, rest) = bytes.split_at(64);
    let (pubkey, payload) = rest.split_at(32);
    let body = payload.strip_prefix(DOMAIN).ok_or(BadDomain)?;
    let pubkey: Key = pubkey.try_into().expect("length checked");
    let vk = VerifyingKey::from_bytes(&pubkey).map_err(|_| BadKey)?;
    let sig = Signature::from_slice(sig).map_err(|_| BadSig)?;
    vk.verify_strict(payload, &sig).map_err(|_| BadSig)?;
    let (u, tail): (Unsigned, &[u8]) = postcard::take_from_bytes(body).map_err(|_| Malformed)?;
    if !tail.is_empty() {
        return Err(Malformed);
    }
    if u.v != VERSION {
        return Err(BadVersion);
    }
    if u.body.len() > MAX_BODY {
        return Err(BodyTooLong);
    }
    if !shape_ok(&u) {
        return Err(BadShape);
    }
    Ok(Event { id: sha256(payload), u, pubkey, bytes: bytes.to_vec() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(body: &[u8]) -> Unsigned {
        Unsigned::new(Kind::Thread, [7; 32], ZERO, None, 42, body.to_vec())
    }

    #[test]
    fn roundtrip() {
        let k = new_key();
        let e = sign(&k, thread(b"hello"));
        let d = decode(&e.bytes).unwrap();
        assert_eq!(d, e);
        assert_eq!(d.pubkey, k.verifying_key().to_bytes());
        assert_eq!(d.id, id_of(&d.u));
    }

    #[test]
    fn any_flipped_byte_is_rejected() {
        let e = sign(&new_key(), thread(b"hello"));
        for i in 0..e.bytes.len() {
            let mut b = e.bytes.clone();
            b[i] ^= 1;
            assert!(decode(&b).is_err(), "byte {i} flip accepted");
        }
    }

    #[test]
    fn truncated_and_trailing_bytes_are_rejected() {
        let e = sign(&new_key(), thread(b"hello"));
        assert!(decode(&e.bytes[..e.bytes.len() - 1]).is_err());
        assert_eq!(decode(&e.bytes[..10]), Err(DecodeError::TooShort));
        // trailing byte after a valid payload: the signature no longer covers it
        let mut b = e.bytes.clone();
        b.push(0);
        assert!(decode(&b).is_err());
    }

    #[test]
    fn oversize_is_rejected() {
        let k = new_key();
        let e = sign(&k, thread(&vec![b'x'; MAX_BODY + 1]));
        assert_eq!(decode(&e.bytes), Err(DecodeError::BodyTooLong));
        assert!(decode(&sign(&k, thread(&vec![b'x'; MAX_BODY])).bytes).is_ok());
        assert_eq!(decode(&vec![0; MAX_EVENT_BYTES + 1]), Err(DecodeError::TooLarge));
    }

    #[test]
    fn wrong_version_and_shape_are_rejected() {
        let k = new_key();
        let mut u = thread(b"x");
        u.v = 2;
        assert_eq!(decode(&sign(&k, u).bytes), Err(DecodeError::BadVersion));
        let reply_no_thread = Unsigned::new(Kind::Reply, [7; 32], ZERO, None, 1, vec![]);
        assert_eq!(decode(&sign(&k, reply_no_thread).bytes), Err(DecodeError::BadShape));
        let board_with_board = Unsigned::new(Kind::BoardCreate, [7; 32], ZERO, None, 1, vec![]);
        assert_eq!(decode(&sign(&k, board_with_board).bytes), Err(DecodeError::BadShape));
        let thread_with_parent = Unsigned::new(Kind::Thread, [7; 32], ZERO, Some([1; 32]), 1, vec![]);
        assert_eq!(decode(&sign(&k, thread_with_parent).bytes), Err(DecodeError::BadShape));
        let ok = Unsigned::new(Kind::Reply, [7; 32], [1; 32], Some([2; 32]), 1, vec![]);
        assert!(decode(&sign(&k, ok).bytes).is_ok());
    }

    #[test]
    fn wrong_domain_is_rejected() {
        let mut b = sign(&new_key(), thread(b"x")).bytes;
        b[96] ^= 1; // first domain byte, signature untouched
        assert_eq!(decode(&b), Err(DecodeError::BadDomain));
    }
}
