//! Signed event envelope (architecture 4.1). Wire form:
//!   bytes   = sig(64) || pubkey(32) || payload
//!   payload = DOMAIN_EVENT || postcard(Unsigned)
//!   id      = sha256(payload)
//! The signature is checked over the received bytes BEFORE the payload is decoded, so no
//! canonical re-encoding is needed. Adapted from Pukaar `pukaar_core/rust-lib/logic/src/event.rs`.
//! The body is a typed enum: its variant index is the kind (architecture 4.1).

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

/// Field caps in UTF-8 bytes (architecture 4.1). A cap is an inclusive maximum.
pub const MAX_TITLE: usize = 200;
pub const MAX_TEXT: usize = 6000;
pub const MAX_ALIAS: usize = 40;
pub const MAX_BOARD_NAME: usize = 64;
pub const MAX_DESCRIPTION: usize = 500;
pub const MAX_REASON: usize = 140;
pub const MAX_MODS: usize = 8;
pub const SIG_LEN: usize = 64;

/// How a post shows its author (architecture 5.2). A display claim: the signing key does the work.
/// `Uid` signs with the identified key (shown by fingerprint). `Alias{show_uid:true}` does too, so
/// the alias links to that uid. `Alias{show_uid:false}` signs with a separate alias key, so the
/// event holds no uid bytes. `Anonymous` signs with a one-time key and shows nothing.
/// The variant index is part of the wire format: append only.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Who {
    Uid,
    Alias { name: String, show_uid: bool },
    Anonymous,
}

/// What the event does and carries. The variant index is the kind and is part of the wire format:
/// append only. ponytail: no `attach` list yet (M4); adding it later changes the format.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Body {
    BoardCreate { name: String, description: String, min_pow: u8, mods: Vec<Key> },
    Thread { title: String, text: String, who: Who },
    Reply { thread: Id, parent: Option<Id>, text: String, who: Who },
    /// Same author key as `target`.
    Edit { target: Id, text: String },
    /// Same author key as `target`.
    Retract { target: Id },
    /// Author must be in the board's mods.
    ModHide { target: Id, reason: String },
    /// `old` signs `DOMAIN_LINK || new_pub`; `old_sig` is exactly `SIG_LEN` bytes (serde has no
    /// 64-byte arrays, so it is a Vec checked on decode).
    Link { old: Key, old_sig: Vec<u8> },
}

/// Bidi overrides and isolates, which flip how a name reads.
fn is_bidi(c: char) -> bool {
    matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// An alias with control and bidi characters removed and the ends trimmed. Run on create and on
/// display, never on decode: an old event must still decode as it was signed.
#[must_use]
pub fn clean_alias(name: &str) -> String {
    name.chars().filter(|c| !c.is_control() && !is_bidi(*c)).collect::<String>().trim().to_string()
}

/// Why this alias must not be used ("" is fine): it reads as "Anonymous" or as a key fingerprint
/// (8 or more hex digits), once case, spaces and punctuation are ignored. Create and display only.
#[must_use]
pub fn alias_problem(name: &str) -> Option<&'static str> {
    let n: String = name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    if n == "anonymous" {
        Some("That name reads as Anonymous. Pick another.")
    } else if n.len() >= 8 && n.chars().all(|c| c.is_ascii_hexdigit()) {
        Some("That name looks like a key. Pick another.")
    } else {
        None
    }
}

impl Body {
    /// The author mode, for the kinds that carry one.
    #[must_use]
    pub fn who(&self) -> Option<&Who> {
        match self {
            Body::Thread { who, .. } | Body::Reply { who, .. } => Some(who),
            _ => None,
        }
    }

    /// Per-field caps. Runs after the signature check, on an already decoded body.
    fn check(&self) -> Result<(), DecodeError> {
        let who_ok = |w: &Who| !matches!(w, Who::Alias { name, .. } if name.len() > MAX_ALIAS);
        let ok = match self {
            Body::BoardCreate { name, description, mods, .. } => {
                name.len() <= MAX_BOARD_NAME && description.len() <= MAX_DESCRIPTION && mods.len() <= MAX_MODS
            }
            Body::Thread { title, text, who } => title.len() <= MAX_TITLE && text.len() <= MAX_TEXT && who_ok(who),
            Body::Reply { text, who, .. } => text.len() <= MAX_TEXT && who_ok(who),
            Body::Edit { text, .. } => text.len() <= MAX_TEXT,
            Body::ModHide { reason, .. } => reason.len() <= MAX_REASON,
            Body::Retract { .. } => true,
            Body::Link { old_sig, .. } => old_sig.len() == SIG_LEN,
        };
        if ok { Ok(()) } else { Err(DecodeError::FieldTooLong) }
    }
}

/// Field order is part of the wire format.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Unsigned {
    pub v: u8,
    /// Zero for `BoardCreate`, whose own id becomes the board id.
    pub board: Id,
    /// 48-bit ms | 16-bit counter (see `hlc`).
    pub hlc: u64,
    /// Inside the signed payload, so nobody can reuse a stamp.
    pub pow_nonce: u64,
    pub body: Body,
}

impl Unsigned {
    #[must_use]
    pub fn new(board: Id, hlc: u64, body: Body) -> Self {
        Unsigned { v: VERSION, board, hlc, pow_nonce: 0, body }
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
    /// The encoded body is over `MAX_BODY`.
    BodyTooLong,
    /// A field is over its cap (title, text, alias, ...), or a Link signature is not 64 bytes.
    FieldTooLong,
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
    let create = matches!(u.body, Body::BoardCreate { .. });
    let thread_ok = !matches!(u.body, Body::Reply { thread, .. } if thread == ZERO);
    create == (u.board == ZERO) && thread_ok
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
    if postcard::to_allocvec(&u.body).expect("postcard encode").len() > MAX_BODY {
        return Err(BodyTooLong);
    }
    u.body.check()?;
    if !shape_ok(&u) {
        return Err(BadShape);
    }
    Ok(Event { id: sha256(payload), u, pubkey, bytes: bytes.to_vec() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: usize) -> String {
        "x".repeat(n)
    }

    fn thread_with(title: String, text: String, who: Who) -> Unsigned {
        Unsigned::new([7; 32], 42, Body::Thread { title, text, who })
    }

    fn thread(text: &str) -> Unsigned {
        thread_with("t".into(), text.into(), Who::Uid)
    }

    fn reply(who: Who) -> Unsigned {
        Unsigned::new([7; 32], 1, Body::Reply { thread: [1; 32], parent: Some([2; 32]), text: "r".into(), who })
    }

    fn alias(name: &str, show_uid: bool) -> Who {
        Who::Alias { name: name.into(), show_uid }
    }

    #[test]
    fn roundtrip() {
        let k = new_key();
        let e = sign(&k, thread("hello"));
        let d = decode(&e.bytes).unwrap();
        assert_eq!(d, e);
        assert_eq!(d.pubkey, k.verifying_key().to_bytes());
        assert_eq!(d.id, id_of(&d.u));
    }

    #[test]
    fn every_body_kind_roundtrips() {
        let k = new_key();
        let bodies = [
            Body::BoardCreate { name: "b".into(), description: "d".into(), min_pow: 5, mods: vec![[3; 32]; 2] },
            Body::Edit { target: [1; 32], text: "e".into() },
            Body::Retract { target: [1; 32] },
            Body::ModHide { target: [1; 32], reason: "spam".into() },
            Body::Link { old: [4; 32], old_sig: vec![9; SIG_LEN] },
        ];
        for body in bodies {
            let board = if matches!(body, Body::BoardCreate { .. }) { ZERO } else { [7; 32] };
            let e = sign(&k, Unsigned::new(board, 1, body));
            assert_eq!(decode(&e.bytes).unwrap(), e);
        }
    }

    #[test]
    fn every_who_mode_roundtrips_on_thread_and_reply() {
        let k = new_key();
        for who in [Who::Uid, alias("ada", true), alias("ada", false), Who::Anonymous] {
            for u in [thread_with("t".into(), "x".into(), who.clone()), reply(who.clone())] {
                let d = decode(&sign(&k, u).bytes).unwrap();
                assert_eq!(d.u.body.who(), Some(&who));
            }
        }
    }

    #[test]
    fn alias_problem_refuses_anonymous_look_alikes_in_any_case() {
        for n in ["anonymous", "Anonymous", "AnOnYmOuS", " a.n-o n_y m o u s! "] {
            assert!(alias_problem(n).is_some(), "{n}");
        }
        assert!(alias_problem("Moss").is_none());
        assert!(alias_problem("anonymously").is_none());
    }

    #[test]
    fn alias_problem_refuses_eight_or_more_hex_digits() {
        for n in ["deadbeef", "DEAD-BEEF", "ABCD 1234", "0123456789"] {
            assert!(alias_problem(n).is_some(), "{n}");
        }
        assert!(alias_problem("deadbee").is_none()); // 7 digits
        assert!(alias_problem("Moss1234abcd").is_none()); // not all hex
    }

    #[test]
    fn clean_alias_strips_bidi_and_control_characters() {
        assert_eq!(clean_alias("\u{202E}Mo\u{0}ss\n"), "Moss");
        assert_eq!(clean_alias("  \u{2066}Fern\u{2069} "), "Fern");
        assert_eq!(clean_alias("a\u{061C}b\u{200F}c"), "abc");
    }

    #[test]
    fn old_events_with_look_alike_aliases_still_decode() {
        let k = new_key();
        for name in ["Anonymous", "deadbeef0000", "\u{202E}evil"] {
            let e = sign(&k, reply(alias(name, true)));
            assert_eq!(decode(&e.bytes).unwrap().u.body.who(), Some(&alias(name, true)));
        }
    }

    #[test]
    fn alias_without_uid_carries_no_uid_bytes() {
        let uid = new_key(); // the identified key
        let alias_key = new_key(); // a separate key signs the alias post
        let uid_pub = uid.verifying_key().to_bytes();
        let has = |hay: &[u8]| hay.windows(32).any(|w| w == uid_pub);
        let without = sign(&alias_key, reply(alias("ada", false)));
        assert!(!has(&without.bytes));
        assert_eq!(decode(&without.bytes).unwrap().pubkey, alias_key.verifying_key().to_bytes());
        // show_uid is a flag, not 32 more bytes: the uid is the signing key itself
        let with = sign(&uid, reply(alias("ada", true)));
        assert_eq!(with.bytes.len(), without.bytes.len());
        assert_eq!(decode(&with.bytes).unwrap().pubkey, uid_pub);
    }

    #[test]
    fn any_flipped_byte_is_rejected() {
        let e = sign(&new_key(), thread("hello"));
        for i in 0..e.bytes.len() {
            let mut b = e.bytes.clone();
            b[i] ^= 1;
            assert!(decode(&b).is_err(), "byte {i} flip accepted");
        }
    }

    #[test]
    fn truncated_and_trailing_bytes_are_rejected() {
        let e = sign(&new_key(), thread("hello"));
        assert!(decode(&e.bytes[..e.bytes.len() - 1]).is_err());
        assert_eq!(decode(&e.bytes[..10]), Err(DecodeError::TooShort));
        // trailing byte after a valid payload: the signature no longer covers it
        let mut b = e.bytes.clone();
        b.push(0);
        assert!(decode(&b).is_err());
    }

    #[test]
    fn oversize_event_and_body_are_rejected() {
        let k = new_key();
        assert_eq!(decode(&vec![0; MAX_EVENT_BYTES + 1]), Err(DecodeError::TooLarge));
        // a body over MAX_BODY that still fits in an event
        let big = Body::Link { old: [4; 32], old_sig: vec![0; MAX_BODY] };
        assert_eq!(decode(&sign(&k, Unsigned::new([7; 32], 1, big)).bytes), Err(DecodeError::BodyTooLong));
    }

    #[test]
    fn over_length_fields_are_rejected_at_the_cap_plus_one() {
        let k = new_key();
        let cases: Vec<(usize, Box<dyn Fn(usize) -> Body>)> = vec![
            (MAX_TITLE, Box::new(|n| Body::Thread { title: s(n), text: String::new(), who: Who::Uid })),
            (MAX_TEXT, Box::new(|n| Body::Thread { title: String::new(), text: s(n), who: Who::Uid })),
            (MAX_TEXT, Box::new(|n| Body::Reply { thread: [1; 32], parent: None, text: s(n), who: Who::Uid })),
            (MAX_ALIAS, Box::new(|n| Body::Reply { thread: [1; 32], parent: None, text: String::new(), who: alias(&s(n), false) })),
            (MAX_ALIAS, Box::new(|n| Body::Thread { title: String::new(), text: String::new(), who: alias(&s(n), true) })),
            (MAX_TEXT, Box::new(|n| Body::Edit { target: [1; 32], text: s(n) })),
            (MAX_REASON, Box::new(|n| Body::ModHide { target: [1; 32], reason: s(n) })),
            (MAX_MODS, Box::new(|n| Body::BoardCreate { name: String::new(), description: String::new(), min_pow: 0, mods: vec![[0; 32]; n] })),
        ];
        for (cap, body) in cases {
            let board = |b: &Body| if matches!(b, Body::BoardCreate { .. }) { ZERO } else { [7; 32] };
            let (ok, over) = (body(cap), body(cap + 1));
            assert!(decode(&sign(&k, Unsigned::new(board(&ok), 1, ok)).bytes).is_ok());
            let e = sign(&k, Unsigned::new(board(&over), 1, over));
            assert_eq!(decode(&e.bytes), Err(DecodeError::FieldTooLong));
        }
        let name = |n| Body::BoardCreate { name: s(n), description: s(n), min_pow: 0, mods: vec![] };
        assert!(decode(&sign(&k, Unsigned::new(ZERO, 1, name(MAX_BOARD_NAME))).bytes).is_ok());
        assert_eq!(decode(&sign(&k, Unsigned::new(ZERO, 1, name(MAX_BOARD_NAME + 1))).bytes), Err(DecodeError::FieldTooLong));
        let desc = Body::BoardCreate { name: String::new(), description: s(MAX_DESCRIPTION + 1), min_pow: 0, mods: vec![] };
        assert_eq!(decode(&sign(&k, Unsigned::new(ZERO, 1, desc)).bytes), Err(DecodeError::FieldTooLong));
        // a Link signature must be exactly 64 bytes
        let link = |n| Body::Link { old: [4; 32], old_sig: vec![0; n] };
        assert!(decode(&sign(&k, Unsigned::new([7; 32], 1, link(SIG_LEN))).bytes).is_ok());
        assert_eq!(decode(&sign(&k, Unsigned::new([7; 32], 1, link(SIG_LEN - 1))).bytes), Err(DecodeError::FieldTooLong));
    }

    #[test]
    fn wrong_version_and_shape_are_rejected() {
        let k = new_key();
        let mut u = thread("x");
        u.v = 2;
        assert_eq!(decode(&sign(&k, u).bytes), Err(DecodeError::BadVersion));
        let mut reply_no_thread = reply(Who::Uid);
        if let Body::Reply { thread, .. } = &mut reply_no_thread.body {
            *thread = ZERO;
        }
        assert_eq!(decode(&sign(&k, reply_no_thread).bytes), Err(DecodeError::BadShape));
        let board_with_board = Unsigned::new([7; 32], 1, Body::BoardCreate { name: "b".into(), description: String::new(), min_pow: 0, mods: vec![] });
        assert_eq!(decode(&sign(&k, board_with_board).bytes), Err(DecodeError::BadShape));
        let thread_in_zero_board = Unsigned::new(ZERO, 1, Body::Retract { target: [1; 32] });
        assert_eq!(decode(&sign(&k, thread_in_zero_board).bytes), Err(DecodeError::BadShape));
        assert!(decode(&sign(&k, reply(Who::Uid)).bytes).is_ok());
    }

    #[test]
    fn unknown_body_variant_is_malformed() {
        let k = new_key();
        let mut p = DOMAIN.to_vec();
        // v, board, hlc, nonce, then variant index 99
        p.extend([1]);
        p.extend([7; 32]);
        p.extend([1, 0, 99]);
        let pubkey = k.verifying_key().to_bytes();
        let bytes = [&k.sign(&p).to_bytes()[..], &pubkey, &p].concat();
        assert_eq!(decode(&bytes), Err(DecodeError::Malformed));
    }

    #[test]
    fn wrong_domain_is_rejected() {
        let mut b = sign(&new_key(), thread("x")).bytes;
        b[96] ^= 1; // first domain byte, signature untouched
        assert_eq!(decode(&b), Err(DecodeError::BadDomain));
    }
}
