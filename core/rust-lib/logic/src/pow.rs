//! Proof-of-work stamp (architecture 4.2): `leading_zero_bits(id) >= difficulty`. The nonce sits
//! inside the signed payload, so a stamp cannot be reused on other content.

use crate::event::{id_of, Event, Id, Kind, Unsigned};
use std::time::{Duration, Instant};

/// Bits per kind. Starting table, a tuning knob: run `calibrate` on the target device.
/// ponytail: Anonymous (21 bits) needs `Who`, which lives in the body and arrives with its schema;
/// until then every Thread/Reply pays the Identified/Alias price.
pub const POST_BITS: u8 = 18;
pub const BOARD_CREATE_BITS: u8 = 23;
pub const EDIT_BITS: u8 = 14;

#[must_use]
pub fn difficulty(kind: Kind) -> u8 {
    match kind {
        Kind::BoardCreate => BOARD_CREATE_BITS,
        Kind::Thread | Kind::Reply | Kind::Link => POST_BITS,
        Kind::Edit | Kind::Retract => EDIT_BITS,
        Kind::ModHide => 0,
    }
}

#[must_use]
pub fn leading_zero_bits(id: &Id) -> u32 {
    let mut n = 0;
    for b in id {
        n += b.leading_zeros();
        if *b != 0 {
            break;
        }
    }
    n
}

/// Find a nonce so that `u` meets `bits`. Blocks: about 2^bits hashes.
pub fn stamp(u: &mut Unsigned, bits: u8) {
    for nonce in 0.. {
        u.pow_nonce = nonce;
        if leading_zero_bits(&id_of(u)) >= u32::from(bits) {
            return;
        }
    }
}

/// Does `e` meet its kind's difficulty, or the board's `min_pow` floor if that is higher?
#[must_use]
pub fn verify(e: &Event, board_min_pow: u8) -> bool {
    leading_zero_bits(&e.id) >= u32::from(difficulty(e.u.kind).max(board_min_pow))
}

/// Mean time of `samples` stamps at `bits` on this device (tuning helper).
#[must_use]
pub fn calibrate(bits: u8, samples: u32) -> Duration {
    let t = Instant::now();
    for i in 0..samples {
        let mut u = Unsigned::new(Kind::Thread, [1; 32], [0; 32], None, u64::from(i), vec![]);
        stamp(&mut u, bits);
    }
    t.elapsed() / samples.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{decode, new_key, sign, ZERO};

    fn u(kind: Kind) -> Unsigned {
        Unsigned::new(kind, [9; 32], ZERO, None, 1, b"hi".to_vec())
    }

    #[test]
    fn stamp_meets_bits_and_verify_agrees() {
        let k = new_key();
        let mut x = u(Kind::ModHide);
        stamp(&mut x, 12);
        let e = decode(&sign(&k, x).bytes).unwrap();
        assert!(leading_zero_bits(&e.id) >= 12);
        assert!(verify(&e, 0)); // ModHide is free
        assert!(verify(&e, 12));
        assert!(!verify(&e, 255), "board floor above the stamp must fail");
    }

    #[test]
    fn unstamped_post_fails_and_stamp_is_bound_to_content() {
        let k = new_key();
        let unstamped = sign(&k, u(Kind::Thread));
        assert!(!verify(&unstamped, 0), "2^-18 chance of a false pass");
        let mut x = u(Kind::ModHide);
        stamp(&mut x, 12);
        let mut y = x.clone();
        y.body = b"other".to_vec(); // same nonce, other content: a different id, so a different stamp
        assert_ne!(id_of(&x), id_of(&y));
    }

    #[test]
    fn leading_zeros() {
        let mut id = [0u8; 32];
        assert_eq!(leading_zero_bits(&id), 256);
        id[1] = 0b0010_0000;
        assert_eq!(leading_zero_bits(&id), 10);
    }

    #[test]
    fn calibrate_runs() {
        assert!(calibrate(4, 4) < Duration::from_secs(1));
    }
}
