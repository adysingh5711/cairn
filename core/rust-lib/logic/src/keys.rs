//! Accounts and persona keys (architecture 5.1 to 5.3). One 32-byte seed per account; every
//! signing key is `HKDF-SHA256(seed, info)` with salt `logos:cairn:hkdf:1`, so two devices with the
//! same seed derive the same keys. Anonymous posts use `one_time_key`: random, never derived, never stored.
//! No IO, no clock: callers pass `now` (unix seconds).

use crate::event::{new_key, sign, Event, Id, Key, SigningKey, Unsigned, Body, SIG_LEN};
use ed25519_dalek::{Signature, Signer, VerifyingKey};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

const SALT: &[u8] = b"logos:cairn:hkdf:1";
/// The old key signs `DOMAIN_LINK || new_pub` (architecture 5.3).
pub const DOMAIN_LINK: &[u8] = b"logos:cairn:link:1\0";
pub const MAX_NAME: usize = 64;
const DAY: u64 = 86_400;

/// How often a persona key changes. Variant order is part of the backup format: append only.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Policy {
    /// One key per account epoch.
    Never,
    /// One key per board and epoch.
    #[default]
    PerBoard,
    /// One key per thread. A new thread has no id yet: it falls back to the board key.
    PerThread,
    /// A new key every N days since the account was created (N=0 counts as 1).
    TimeBased(u32),
}

/// One account: the secret seed plus the rotation state a backup must carry.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct Account {
    seed: Zeroizing<[u8; 32]>,
    pub name: String,
    pub policy: Policy,
    /// Manual "Rotate identity" counter.
    pub epoch: u32,
    /// Unix seconds. Anchors `TimeBased` periods, so every device agrees.
    pub created: u64,
}

// Never print the seed.
impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Account({:?}, epoch {})", self.name, self.epoch)
    }
}

impl Account {
    /// A new account with a fresh seed from the OS CSPRNG.
    #[must_use]
    pub fn new(name: &str, policy: Policy, now: u64) -> Self {
        let mut seed = Zeroizing::new([0u8; 32]);
        getrandom::getrandom(&mut *seed).expect("os rng");
        Account { seed, name: name.into(), policy, epoch: 0, created: now }
    }

    /// For tests and restore paths that already hold a seed.
    #[must_use]
    pub fn from_seed(seed: [u8; 32], name: &str, policy: Policy, epoch: u32, created: u64) -> Self {
        Account { seed: Zeroizing::new(seed), name: name.into(), policy, epoch, created }
    }

    /// Manual rotation: new posts use new keys, old posts stay.
    pub fn rotate(&mut self) {
        self.epoch += 1;
    }

    pub(crate) fn name_ok(&self) -> bool {
        self.name.len() <= MAX_NAME
    }
}

fn part(info: &mut Vec<u8>, b: &[u8]) {
    info.extend((b.len() as u32).to_le_bytes());
    info.extend(b);
}

fn derive(a: &Account, info: &[u8]) -> SigningKey {
    let mut okm = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(SALT), &*a.seed).expand(info, &mut *okm).expect("32 bytes");
    SigningKey::from_bytes(&okm)
}

/// The scope part of the info string: what the key is unique to. Pure.
fn scope(a: &Account, board: &Id, thread: Option<&Id>, policy: Policy, now: u64) -> Vec<u8> {
    let mut i = vec![];
    match (policy, thread) {
        (Policy::Never, _) => i.extend(b"account"),
        (Policy::PerBoard, _) | (Policy::PerThread, None) => {
            i.extend(b"board");
            part(&mut i, board);
        }
        (Policy::PerThread, Some(t)) => {
            i.extend(b"thread");
            part(&mut i, board);
            part(&mut i, t);
        }
        (Policy::TimeBased(n), _) => {
            let n = u64::from(n.max(1));
            i.extend(b"time");
            i.extend((now.saturating_sub(a.created) / DAY / n).to_le_bytes());
            i.extend(n.to_le_bytes());
        }
    }
    i.extend(a.epoch.to_le_bytes());
    i
}

/// The identified key (also used by Alias with uid) for a post on `board` in `thread`.
/// Pure: same inputs, same key.
#[must_use]
pub fn key_for(a: &Account, board: &Id, thread: Option<&Id>, policy: Policy, now: u64) -> SigningKey {
    let mut info = b"id".to_vec();
    info.extend(scope(a, board, thread, policy, now));
    derive(a, &info)
}

/// The key of Alias without uid: separate from the identified key, one per NFC-lowercased alias,
/// and rotated by the same policy. ponytail: architecture 5.2 keys it by alias and epoch only;
/// scoping it by policy as well keeps an alias from linking boards. Drop `scope` here to match 5.2.
#[must_use]
pub fn alias_key(a: &Account, alias: &str, board: &Id, thread: Option<&Id>, policy: Policy, now: u64) -> SigningKey {
    let mut info = b"alias".to_vec();
    part(&mut info, alias.nfc().collect::<String>().to_lowercase().as_bytes());
    info.extend(scope(a, board, thread, policy, now));
    derive(a, &info)
}

/// A fresh key for one Anonymous post. Not derived, not stored: the caller drops it after Sent
/// (`SigningKey` wipes itself on drop).
#[must_use]
pub fn one_time_key() -> SigningKey {
    new_key()
}

fn link_msg(new_pub: &Key) -> Vec<u8> {
    [DOMAIN_LINK, new_pub].concat()
}

/// `Link` event: signed by `new` (the envelope), carrying `old`'s signature over `new`'s public key.
/// The caller stamps `pow` as for any event, then passes the stamped `Unsigned` to `sign`; this
/// builds the body so the order is: `link_body`, `Unsigned::new`, `pow::stamp`, `sign(new, ..)`.
#[must_use]
pub fn link_body(old: &SigningKey, new: &SigningKey) -> Body {
    let sig = old.sign(&link_msg(&new.verifying_key().to_bytes()));
    Body::Link { old: old.verifying_key().to_bytes(), old_sig: sig.to_bytes().to_vec() }
}

/// Convenience: unstamped, signed Link event (for tests and boards with no proof-of-work).
#[must_use]
pub fn link_event(old: &SigningKey, new: &SigningKey, board: Id, hlc: u64) -> Event {
    sign(new, Unsigned::new(board, hlc, link_body(old, new)))
}

/// Does `e` carry a valid link: the envelope key is `new`, and `old` signed it.
#[must_use]
pub fn verify_link(e: &Event) -> bool {
    let Body::Link { old, old_sig } = &e.u.body else { return false };
    let Ok(sig) = <[u8; SIG_LEN]>::try_from(old_sig.as_slice()) else { return false };
    VerifyingKey::from_bytes(old)
        .and_then(|k| k.verify_strict(&link_msg(&e.pubkey), &Signature::from_bytes(&sig)))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::decode;

    const B1: Id = [1; 32];
    const B2: Id = [2; 32];
    const T1: Id = [7; 32];
    const T2: Id = [8; 32];

    fn acct(seed: u8) -> Account {
        Account::from_seed([seed; 32], "a", Policy::PerBoard, 0, 1_000)
    }
    fn k(a: &Account, b: &Id, t: Option<&Id>, p: Policy, now: u64) -> Key {
        key_for(a, b, t, p, now).verifying_key().to_bytes()
    }

    #[test]
    fn same_inputs_same_key_and_policies_scope_correctly() {
        let a = acct(1);
        let p = Policy::PerBoard;
        assert_eq!(k(&a, &B1, None, p, 5), k(&a, &B1, None, p, 99_999_999)); // time never matters
        assert_eq!(k(&a, &B1, Some(&T1), p, 5), k(&a, &B1, Some(&T2), p, 5)); // nor thread
        assert_ne!(k(&a, &B1, None, p, 5), k(&a, &B2, None, p, 5));
        // Never: one key everywhere
        assert_eq!(k(&a, &B1, None, Policy::Never, 5), k(&a, &B2, Some(&T1), Policy::Never, 5));
        // PerThread: thread splits, None falls back to board
        let t = Policy::PerThread;
        assert_ne!(k(&a, &B1, Some(&T1), t, 5), k(&a, &B1, Some(&T2), t, 5));
        assert_eq!(k(&a, &B1, None, t, 5), k(&a, &B1, None, p, 5));
        // policies never collide
        assert_ne!(k(&a, &B1, Some(&T1), t, 5), k(&a, &B1, None, p, 5));
        assert_ne!(k(&a, &B1, None, p, 5), k(&a, &B1, None, Policy::Never, 5));
    }

    #[test]
    fn manual_rotation_changes_keys() {
        let mut a = acct(1);
        let before = k(&a, &B1, None, Policy::PerBoard, 5);
        a.rotate();
        assert_ne!(before, k(&a, &B1, None, Policy::PerBoard, 5));
    }

    #[test]
    fn time_based_rotates_on_day_boundaries_since_creation() {
        let a = acct(1); // created at 1_000
        let p = Policy::TimeBased(7);
        let at = |days: u64, extra: u64| k(&a, &B1, None, p, 1_000 + days * DAY + extra);
        assert_eq!(at(0, 0), at(6, DAY - 1)); // last second of day 6.99
        assert_ne!(at(6, DAY - 1), at(7, 0)); // boundary
        assert_eq!(at(7, 0), at(13, DAY - 1));
        assert_ne!(at(7, 0), at(14, 0));
        assert_eq!(k(&a, &B1, None, p, 0), at(0, 0)); // clock before creation does not panic
        // different N is a different key stream
        assert_ne!(at(0, 0), k(&a, &B1, None, Policy::TimeBased(8), 1_000));
        // N=0 behaves as 1
        assert_eq!(k(&a, &B1, None, Policy::TimeBased(0), 1_000), k(&a, &B1, None, Policy::TimeBased(1), 1_000));
    }

    #[test]
    fn anonymous_keys_always_differ() {
        let ks: Vec<_> = (0..50).map(|_| one_time_key().to_bytes()).collect();
        let set: std::collections::HashSet<_> = ks.iter().collect();
        assert_eq!(set.len(), 50);
    }

    #[test]
    fn alias_key_is_separate_normalised_and_scoped() {
        let a = acct(1);
        let p = Policy::PerBoard;
        let ak = |n: &str, b: &Id| alias_key(&a, n, b, None, p, 5).verifying_key().to_bytes();
        assert_ne!(ak("Mira", &B1), k(&a, &B1, None, p, 5)); // not the uid key
        assert_eq!(ak("Mira", &B1), ak("mIRA", &B1)); // case
        assert_eq!(ak("caf\u{e9}", &B1), ak("cafe\u{301}", &B1)); // NFC
        assert_ne!(ak("Mira", &B1), ak("Mirb", &B1));
        assert_ne!(ak("Mira", &B1), ak("Mira", &B2));
    }

    #[test]
    fn accounts_are_isolated() {
        let (a, b) = (acct(1), acct(2));
        for p in [Policy::Never, Policy::PerBoard, Policy::PerThread, Policy::TimeBased(3)] {
            assert_ne!(k(&a, &B1, Some(&T1), p, 5), k(&b, &B1, Some(&T1), p, 5));
        }
        assert_ne!(alias_key(&a, "x", &B1, None, Policy::PerBoard, 5).to_bytes(), alias_key(&b, "x", &B1, None, Policy::PerBoard, 5).to_bytes());
        // same seed on a second device gives the same keys (multi-device)
        let a2 = Account::from_seed([1; 32], "other name", Policy::Never, 0, 1_000);
        assert_eq!(k(&a, &B1, None, Policy::PerBoard, 5), k(&a2, &B1, None, Policy::PerBoard, 5));
    }

    #[test]
    fn new_accounts_have_distinct_seeds_and_debug_hides_the_seed() {
        let (a, b) = (Account::new("a", Policy::default(), 1), Account::new("a", Policy::default(), 1));
        assert_ne!(k(&a, &B1, None, Policy::PerBoard, 5), k(&b, &B1, None, Policy::PerBoard, 5));
        assert_eq!(format!("{a:?}"), "Account(\"a\", epoch 0)");
    }

    #[test]
    fn link_verifies_and_survives_the_wire() {
        let a = acct(1);
        let old = key_for(&a, &B1, None, Policy::PerBoard, 5);
        let new = key_for(&a, &B1, None, Policy::PerBoard, 5 + 400 * DAY); // after rotation
        let ev = link_event(&old, &new, B1, 10);
        assert!(verify_link(&ev));
        let ev = decode(&ev.bytes).expect("decodes");
        assert!(verify_link(&ev));
        assert_eq!(ev.pubkey, new.verifying_key().to_bytes());
    }

    #[test]
    fn link_rejects_forgery() {
        let (x, y, z) = (new_key(), new_key(), new_key());
        // y claims x signed z, but the envelope key is y
        let forged = sign(&y, Unsigned::new(B1, 1, link_body(&x, &z)));
        assert!(!verify_link(&forged));
        // old signature stripped to junk
        let junk = sign(&y, Unsigned::new(B1, 1, Body::Link { old: x.verifying_key().to_bytes(), old_sig: vec![0; SIG_LEN] }));
        assert!(!verify_link(&junk));
        // not a link at all
        let t = sign(&y, Unsigned::new(B1, 1, Body::Retract { target: [1; 32] }));
        assert!(!verify_link(&t));
    }
}
