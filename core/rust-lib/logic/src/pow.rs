//! Proof-of-work stamp (architecture 4.2): `leading_zero_bits(id) >= difficulty`. The nonce sits
//! inside the signed payload, so a stamp cannot be reused on other content.

use crate::event::{id_of, Body, Event, Id, Unsigned, Who};
use std::time::{Duration, Instant};

/// Bits per kind. Starting table, a tuning knob: run `calibrate` on the target device.
/// Anonymous posts pay more (architecture 4.2): no identity to rate-limit, so work stands in for it.
pub const POST_BITS: u8 = 18;
pub const ANON_BITS: u8 = 21;
pub const BOARD_CREATE_BITS: u8 = 23;
pub const EDIT_BITS: u8 = 14;

#[must_use]
pub fn difficulty(body: &Body) -> u8 {
    match body {
        Body::BoardCreate { .. } => BOARD_CREATE_BITS,
        Body::Thread { who: Who::Anonymous, .. } | Body::Reply { who: Who::Anonymous, .. } => ANON_BITS,
        Body::Thread { .. } | Body::Reply { .. } | Body::Link { .. } => POST_BITS,
        Body::Edit { .. } | Body::Retract { .. } => EDIT_BITS,
        Body::ModHide { .. } => 0,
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

/// Does `e` meet its body's difficulty, or the board's `min_pow` floor if that is higher?
#[must_use]
pub fn verify(e: &Event, board_min_pow: u8) -> bool {
    leading_zero_bits(&e.id) >= u32::from(difficulty(&e.u.body).max(board_min_pow))
}

fn thread(who: Who) -> Body {
    Body::Thread { title: String::new(), text: String::new(), who }
}

/// Mean time of `samples` stamps at `bits` on this device (tuning helper).
#[must_use]
pub fn calibrate(bits: u8, samples: u32) -> Duration {
    let t = Instant::now();
    for i in 0..samples {
        let mut u = Unsigned::new([1; 32], u64::from(i), thread(Who::Uid));
        stamp(&mut u, bits);
    }
    t.elapsed() / samples.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{decode, new_key, sign};

    fn hide() -> Unsigned {
        Unsigned::new([9; 32], 1, Body::ModHide { target: [1; 32], reason: "hi".into() })
    }

    fn post(who: Who) -> Unsigned {
        Unsigned::new([9; 32], 1, thread(who))
    }

    #[test]
    fn stamp_meets_bits_and_verify_agrees() {
        let k = new_key();
        let mut x = hide();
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
        let unstamped = sign(&k, post(Who::Uid));
        assert!(!verify(&unstamped, 0), "2^-18 chance of a false pass");
        let mut x = hide();
        stamp(&mut x, 12);
        let mut y = x.clone();
        y.body = Body::ModHide { target: [1; 32], reason: "other".into() }; // same nonce, other content
        assert_ne!(id_of(&x), id_of(&y));
    }

    #[test]
    fn anonymous_pays_more_than_identified_and_alias() {
        let d = |who| difficulty(&thread(who));
        assert_eq!(d(Who::Uid), POST_BITS);
        assert_eq!(d(Who::Alias { name: "a".into(), show_uid: false }), POST_BITS);
        assert_eq!(d(Who::Anonymous), ANON_BITS);
        let reply = Body::Reply { thread: [1; 32], parent: None, text: String::new(), who: Who::Anonymous };
        assert_eq!(difficulty(&reply), ANON_BITS);
        assert_eq!(difficulty(&Body::BoardCreate { name: String::new(), description: String::new(), min_pow: 0, mods: vec![] }), BOARD_CREATE_BITS);
    }

    #[test]
    fn anonymous_floor_is_enforced() {
        let k = new_key();
        // enough for a Uid post, not for an anonymous one: bump the nonce until it sits in [18, 21)
        let mut x = post(Who::Anonymous);
        stamp(&mut x, POST_BITS);
        while leading_zero_bits(&id_of(&x)) >= u32::from(ANON_BITS) {
            x.pow_nonce += 1;
            stamp(&mut x, POST_BITS);
        }
        let low = sign(&k, x);
        assert!(!verify(&low, 0), "18..20 bits must not pass the anonymous price");
        let mut y = post(Who::Anonymous);
        stamp(&mut y, ANON_BITS);
        assert!(verify(&sign(&k, y), 0));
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
