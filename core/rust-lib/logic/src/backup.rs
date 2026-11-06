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

/// Seal every account (and its rotation state) under `password`.
pub fn export(accounts: &[Account], password: &str) -> Result<String, String> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(format!("password must be at least {MIN_PASSWORD} characters"));
    }
    if accounts.is_empty() || accounts.len() > MAX_ACCOUNTS || !accounts.iter().all(Account::name_ok) {
        return Err("nothing to back up, or too many accounts, or a name is too long".into());
    }
    let plain = Zeroizing::new(postcard::to_allocvec(accounts).map_err(|e| e.to_string())?);
    let (salt, nonce) = (random::<SALT>(), random::<NONCE>());
    let sealed = cipher(password, &salt)?
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: &plain, aad: VERSION.as_bytes() })
        .map_err(|_| "could not seal the backup".to_string())?;
    let raw = [&salt[..], &nonce, &sealed].concat();
    Ok(format!("{VERSION}{}", URL_SAFE_NO_PAD.encode(raw)))
}

/// Open a backup line. Strict: wrong prefix, bad base64, wrong password, trailing bytes, an
/// over-cap count or name all fail.
pub fn import(blob: &str, password: &str) -> Result<Vec<Account>, String> {
    let blob = blob.trim();
    let body = blob.strip_prefix(VERSION).ok_or_else(|| {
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
            .decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad: VERSION.as_bytes() })
            .map_err(|_| "wrong password or damaged backup".to_string())?,
    );
    let (accounts, rest): (Vec<Account>, _) =
        postcard::take_from_bytes(&plain).map_err(|_| "damaged backup".to_string())?;
    if !rest.is_empty() || accounts.is_empty() || accounts.len() > MAX_ACCOUNTS || !accounts.iter().all(Account::name_ok) {
        return Err("damaged backup".into());
    }
    Ok(accounts)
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
                .encrypt(XNonce::from_slice(&nonce), Payload { msg: &plain, aad: VERSION.as_bytes() })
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
}
