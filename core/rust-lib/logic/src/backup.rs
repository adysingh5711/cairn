//! Password-sealed backup of all accounts (architecture 5.4): one copy-pasteable line,
//! `cairn-acct-1:<base64url(salt16 ‖ nonce24 ‖ ciphertext)>`. The plaintext is postcard of every
//! account (seed, name, policy, epoch, created). Argon2id (m=64 MiB, t=3, p=1) derives the key and
//! XChaCha20-Poly1305 seals it, with the version prefix as associated data. Adapted from Pukaar
//! `identity.rs` (same AEAD and layout; Pukaar used Argon2 default params, hex and one key).

use crate::keys::Account;
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

const PREFIX: &str = "cairn-acct-";
const VERSION: &str = "cairn-acct-1:";
const SALT: usize = 16;
const NONCE: usize = 24;
pub const MIN_PASSWORD: usize = 8;
pub const MAX_ACCOUNTS: usize = 64;
const NOT_BACKUP: &str = "not a Cairn account backup";

fn cipher(password: &str, salt: &[u8]) -> Result<XChaCha20Poly1305, String> {
    let params = Params::new(64 * 1024, 3, 1, Some(32)).map_err(|e| e.to_string())?;
    let mut k = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut *k)
        .map_err(|e| format!("key derivation failed: {e}"))?;
    Ok(XChaCha20Poly1305::new((&*k).into()))
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).expect("os rng");
    b
}

/// Seal accounts as `version` + base64url(salt, nonce, ciphertext). No count or name checks here.
fn seal(accounts: &[Account], password: &str, version: &str) -> Result<String, String> {
    let plain = Zeroizing::new(postcard::to_allocvec(accounts).map_err(|e| e.to_string())?);
    let (salt, nonce) = (random::<SALT>(), random::<NONCE>());
    let sealed = cipher(password, &salt)?
        .encrypt(&XNonce::from(nonce), Payload { msg: &plain, aad: version.as_bytes() })
        .map_err(|_| "could not seal the backup".to_string())?;
    let raw = [&salt[..], &nonce, &sealed].concat();
    Ok(format!("{version}{}", URL_SAFE_NO_PAD.encode(raw)))
}

/// Open what `seal` made. Strict: wrong prefix, bad base64, wrong password, trailing bytes, an
/// over-cap count or name all fail. An empty list passes only when `allow_empty`.
fn open_sealed(blob: &str, password: &str, version: &str, allow_empty: bool) -> Result<Vec<Account>, String> {
    let blob = blob.trim();
    let body = blob.strip_prefix(version).ok_or_else(|| {
        if blob.starts_with(PREFIX) { "unsupported backup version" } else { NOT_BACKUP }.to_string()
    })?;
    let raw = URL_SAFE_NO_PAD.decode(body).map_err(|_| NOT_BACKUP)?;
    if raw.len() < SALT + NONCE {
        return Err(NOT_BACKUP.into());
    }
    let (salt, rest) = raw.split_at(SALT);
    let (nonce, sealed) = rest.split_at(NONCE);
    let plain = Zeroizing::new(
        cipher(password, salt)?
            .decrypt(&XNonce::try_from(nonce).map_err(|_| NOT_BACKUP)?, Payload { msg: sealed, aad: version.as_bytes() })
            .map_err(|_| "wrong password or damaged backup".to_string())?,
    );
    let (accounts, rest): (Vec<Account>, _) =
        postcard::take_from_bytes(&plain).map_err(|_| "damaged backup".to_string())?;
    if !rest.is_empty() || (accounts.is_empty() && !allow_empty) || accounts.len() > MAX_ACCOUNTS || !accounts.iter().all(Account::name_ok) {
        return Err("damaged backup".into());
    }
    Ok(accounts)
}

/// Seal every account (and its rotation state) under `password`.
pub fn export(accounts: &[Account], password: &str) -> Result<String, String> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(format!("password must be at least {MIN_PASSWORD} characters"));
    }
    if accounts.is_empty() || accounts.len() > MAX_ACCOUNTS || !accounts.iter().all(Account::name_ok) {
        return Err("nothing to back up, or too many accounts, or a name is too long".into());
    }
    seal(accounts, password, VERSION)
}

/// Open a backup line.
pub fn import(blob: &str, password: &str) -> Result<Vec<Account>, String> {
    open_sealed(blob, password, VERSION, false)
}

/// The seed store on disk when a passphrase lock is set (`accounts.json` holds this one line instead
/// of plain JSON). Same sealing as the backup, a different prefix so a backup line cannot pass for it.
const STORE: &str = "cairn-lock-1:";

/// True when `bytes` is a sealed store, not the plain JSON list.
#[must_use]
pub fn is_sealed_store(bytes: &[u8]) -> bool {
    bytes.trim_ascii_start().starts_with(b"cairn-lock-")
}

/// Seal the seed store. An empty list is fine here (a lock set before the first account).
pub fn seal_store(accounts: &[Account], passphrase: &str) -> Result<String, String> {
    if passphrase.chars().count() < MIN_PASSWORD {
        return Err(format!("passphrase must be at least {MIN_PASSWORD} characters"));
    }
    if accounts.len() > MAX_ACCOUNTS {
        return Err("too many accounts".into());
    }
    seal(accounts, passphrase, STORE)
}

/// Open a sealed store. Any failure leaves the file alone: this only reads.
pub fn open_store(blob: &str, passphrase: &str) -> Result<Vec<Account>, String> {
    open_sealed(blob, passphrase, STORE, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{key_for, Policy};

    const PW: &str = "correct horse";

    fn accts() -> Vec<Account> {
        vec![
            Account::from_seed([1; 32], "main", Policy::PerBoard, 3, 1_000),
            Account::from_seed([2; 32], "spare", Policy::TimeBased(30), 0, 2_000),
            Account::from_seed([3; 32], "n\u{e9}", Policy::PerThread, 9, 3_000),
        ]
    }

    #[test]
    fn roundtrip_keeps_seeds_names_and_rotation_state() {
        let a = accts();
        let line = export(&a, PW).unwrap();
        assert!(line.starts_with("cairn-acct-1:"));
        assert!(!line.contains(char::is_whitespace));
        let b = import(&format!("  {line}\n"), PW).unwrap();
        assert_eq!(a, b);
        // restore re-derives the same persona keys
        let (b1, now) = ([5; 32], 99_999);
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(key_for(x, &b1, None, x.policy, now).to_bytes(), key_for(y, &b1, None, y.policy, now).to_bytes());
        }
    }

    #[test]
    fn two_exports_differ_but_both_open() {
        let a = accts();
        let (l1, l2) = (export(&a, PW).unwrap(), export(&a, PW).unwrap());
        assert_ne!(l1, l2); // fresh salt and nonce
        assert_eq!(import(&l2, PW).unwrap(), a);
    }

    #[test]
    fn wrong_password_fails() {
        let line = export(&accts(), PW).unwrap();
        assert_eq!(import(&line, "wrong password").unwrap_err(), "wrong password or damaged backup");
    }

    #[test]
    fn tamper_fails_everywhere() {
        let line = export(&accts(), PW).unwrap();
        let body = line.strip_prefix(VERSION).unwrap();
        let raw = URL_SAFE_NO_PAD.decode(body).unwrap();
        // flip one bit in salt, nonce, ciphertext, and tag
        for i in [0, SALT, SALT + NONCE, raw.len() - 1] {
            let mut r = raw.clone();
            r[i] ^= 1;
            assert!(import(&format!("{VERSION}{}", URL_SAFE_NO_PAD.encode(r)), PW).is_err(), "byte {i}");
        }
        // truncated, extended
        assert!(import(&format!("{VERSION}{}", URL_SAFE_NO_PAD.encode(&raw[..raw.len() - 1])), PW).is_err());
        assert!(import(&format!("{VERSION}{}", URL_SAFE_NO_PAD.encode([&raw[..], &[0]].concat())), PW).is_err());
    }

    #[test]
    fn bad_shapes_are_refused() {
        assert_eq!(import("hello", PW).unwrap_err(), NOT_BACKUP);
        assert_eq!(import("cairn-acct-2:AAAA", PW).unwrap_err(), "unsupported backup version");
        assert_eq!(import("cairn-acct-1:!!!", PW).unwrap_err(), NOT_BACKUP);
        assert_eq!(import("cairn-acct-1:AAAA", PW).unwrap_err(), NOT_BACKUP); // too short
        // prefix is authenticated: a v1 body relabelled cannot open (aad differs)
        assert!(export(&accts(), "short").is_err());
        assert!(export(&[], PW).is_err());
        let long = Account::from_seed([1; 32], &"x".repeat(65), Policy::Never, 0, 0);
        assert!(export(&[long], PW).is_err());
    }

    #[test]
    fn strict_decode_rejects_trailing_bytes_and_over_cap() {
        let seal = |plain: Vec<u8>| {
            let (salt, nonce) = (random::<SALT>(), random::<NONCE>());
            let sealed = cipher(PW, &salt)
                .unwrap()
                .encrypt(&XNonce::from(nonce), Payload { msg: &plain, aad: VERSION.as_bytes() })
                .unwrap();
            format!("{VERSION}{}", URL_SAFE_NO_PAD.encode([&salt[..], &nonce, &sealed].concat()))
        };
        let mut p = postcard::to_allocvec(&accts()).unwrap();
        assert!(import(&seal(p.clone()), PW).is_ok());
        p.push(0);
        assert_eq!(import(&seal(p), PW).unwrap_err(), "damaged backup");
        assert!(import(&seal(postcard::to_allocvec(&Vec::<Account>::new()).unwrap()), PW).is_err());
        let many: Vec<_> = (0..65).map(|i| Account::from_seed([i; 32], "a", Policy::Never, 0, 0)).collect();
        assert!(import(&seal(postcard::to_allocvec(&many).unwrap()), PW).is_err());
        assert!(import(&seal(vec![0xff; 40]), PW).is_err()); // garbage plaintext
    }

    #[test]
    fn store_roundtrips_wrong_passphrase_fails_and_a_backup_line_is_not_a_store() {
        let a = accts();
        let line = seal_store(&a, PW).unwrap();
        assert!(line.starts_with("cairn-lock-1:") && is_sealed_store(line.as_bytes()));
        assert!(!is_sealed_store(b"[{\"seed\":1}]"));
        assert_eq!(open_store(&line, PW).unwrap(), a);
        assert_eq!(open_store(&line, "wrong password").unwrap_err(), "wrong password or damaged backup");
        // an empty store is allowed, a short passphrase is not
        assert!(open_store(&seal_store(&[], PW).unwrap(), PW).unwrap().is_empty());
        assert!(seal_store(&a, "short").is_err());
        // a backup line does not open as a store, and a store line does not import as a backup
        assert!(open_store(&export(&a, PW).unwrap(), PW).is_err());
        assert!(import(&line, PW).is_err());
    }

    /// Golden: argon2id(m=64MiB,t=3,p=1) + XChaCha20-Poly1305 with a fixed salt and nonce give these exact
    /// bytes. A crate bump that changes them breaks every sealed backup and lock file on disk.
    #[test]
    fn golden_fixed_salt_and_nonce_ciphertext() {
        let (salt, nonce) = ([0x11u8; SALT], [0x22u8; NONCE]);
        let sealed = cipher(PW, &salt)
            .unwrap()
            .encrypt(&XNonce::from(nonce), Payload { msg: b"cairn golden plaintext", aad: VERSION.as_bytes() })
            .unwrap();
        let hex: String = sealed.iter().map(|x| format!("{x:02x}")).collect();
        assert_eq!(hex, "5e5ffe6f8488e5ee097cfa2b21de1914c75b2289abdbbbe9e7165248386d3fb51caf7f6de53d");
    }
}
