//! "Everyone sees the same forum": any delivery order, with duplicates, of the same events gives
//! the same replica, the same pending pool and the same view. Adapted from Pukaar
//! `tests/convergence.rs` (seeded xorshift, random actions on random known ids).
use cairn_logic::event::{new_key, sign, Body, Event, Id, SigningKey, Unsigned, Who, ZERO};
use cairn_logic::pow::{leading_zero_bits, stamp};
use cairn_logic::reducer::{view, Local, View};
use cairn_logic::replica::Replica;

const NOW: u64 = 1 << 30;

/// Only the board's floor counts, so the test can mine a few bits per event.
fn floor(e: &Event, min: u8) -> bool {
    leading_zero_bits(&e.id) >= u32::from(min)
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn mined(k: &SigningKey, board: Id, hlc: u64, bits: u8, body: Body) -> Event {
    let mut u = Unsigned::new(board, hlc, body);
    stamp(&mut u, bits);
    sign(k, u)
}

fn who(r: &mut Rng) -> Who {
    match r.pick(4) {
        0 => Who::Uid,
        1 => Who::Alias { name: "ada".into(), show_uid: true },
        2 => Who::Alias { name: "bob".into(), show_uid: false },
        _ => Who::Anonymous,
    }
}

/// A random forum history: 3 boards (one with a pow floor), 5 keys (key 0 is a mod everywhere),
/// then threads, replies (some to unknown parents), edits, retracts and hides by random keys.
fn history(r: &mut Rng) -> Vec<Event> {
    let keys: Vec<SigningKey> = (0..5).map(|_| new_key()).collect();
    let pk = |i: usize| keys[i].verifying_key().to_bytes();
    let mut out: Vec<Event> = vec![];
    let mut boards: Vec<(Id, u8)> = vec![];
    for i in 0..3u8 {
        let min_pow = if i == 2 { 5 } else { 0 };
        let b = mined(&keys[1], ZERO, 1 << 16 | u64::from(i), 0, Body::BoardCreate { name: format!("b{i}"), description: String::new(), min_pow, mods: vec![pk(0)] });
        boards.push((b.id, min_pow));
        out.push(b);
    }
    let mut posts: Vec<(Id, Id)> = vec![]; // (id, board)
    let mut threads: Vec<(Id, Id)> = vec![];
    for n in 0..60u64 {
        let k = &keys[r.pick(5)];
        let hlc = (2 + r.next() % 50) << 16 | n;
        let (board, min) = boards[r.pick(3)];
        let ev = if threads.is_empty() || r.pick(4) == 0 {
            let e = mined(k, board, hlc, min, Body::Thread { title: "t".into(), text: format!("t{n}"), who: who(r) });
            threads.push((e.id, board));
            posts.push((e.id, board));
            e
        } else {
            let (tid, tb) = threads[r.pick(threads.len())];
            let (target, target_board) = posts[r.pick(posts.len())];
            let (b, min) = boards.iter().find(|x| x.0 == tb).copied().unwrap();
            match r.pick(6) {
                0 | 1 => {
                    let parent = match r.pick(3) {
                        0 => None,
                        1 => Some(posts[r.pick(posts.len())].0),
                        _ => Some([r.pick(255) as u8; 32]),
                    };
                    let e = mined(k, b, hlc, min, Body::Reply { thread: tid, parent, text: format!("r{n}"), who: who(r) });
                    posts.push((e.id, b));
                    e
                }
                2 => mined(k, b, hlc, min, Body::Edit { target, text: format!("e{n}") }),
                3 => mined(k, b, hlc, min, Body::Retract { target }),
                4 => mined(k, target_board, hlc, boards.iter().find(|x| x.0 == target_board).unwrap().1, Body::ModHide { target, reason: "x".into() }),
                // a reply whose claimed board is not its thread's: must never be placed
                _ => mined(k, boards[r.pick(3)].0, hlc, 5, Body::Reply { thread: tid, parent: None, text: "x".into(), who: Who::Uid }),
            }
        };
        out.push(ev);
    }
    // two events for a board that never arrives stay parked
    for n in 0..2 {
        out.push(mined(&keys[2], [0xEE; 32], 60 << 16 | n, 0, Body::Thread { title: "g".into(), text: "ghost".into(), who: Who::Uid }));
    }
    out
}

/// Shuffled, with 0 to 2 extra copies of random events.
fn delivery(r: &mut Rng, all: &[Event]) -> Vec<Vec<u8>> {
    let mut order: Vec<Vec<u8>> = all.iter().map(|e| e.bytes.clone()).collect();
    for _ in 0..r.pick(all.len()) {
        order.push(all[r.pick(all.len())].bytes.clone());
    }
    for i in (1..order.len()).rev() {
        order.swap(i, r.pick(i + 1));
    }
    order
}

fn feed(order: &[Vec<u8>], local: &Local) -> (Vec<Id>, Vec<Id>, View) {
    let mut rep = Replica::with_pow(floor);
    for b in order {
        let _ = rep.insert_bytes(b, NOW);
    }
    (rep.iter().map(|e| e.id).collect(), rep.parked().map(|e| e.id).collect(), view(&rep, local))
}

#[test]
fn any_delivery_order_with_duplicates_gives_the_same_state() {
    for seed in 1..=40u64 {
        let mut r = Rng(seed);
        let all = history(&mut r);
        let mut local = Local::default();
        local.muted.insert(all[3].pubkey);
        let expected = feed(&all.iter().map(|e| e.bytes.clone()).collect::<Vec<_>>(), &local);
        assert_eq!(expected.1.len(), 2, "seed {seed}: only the ghost-board events wait");
        assert_eq!(expected.0.len(), all.len() - 2, "seed {seed}: everything else was accepted");
        let v = &expected.2;
        assert!(v.boards.iter().map(|b| b.threads.len()).sum::<usize>() > 0, "seed {seed}: the history is not empty");
        for _ in 0..15 {
            let got = feed(&delivery(&mut r, &all), &local);
            assert_eq!(got.0, expected.0, "seed {seed}: replica diverged");
            assert_eq!(got.1, expected.1, "seed {seed}: pending diverged");
            assert_eq!(got.2, expected.2, "seed {seed}: view diverged");
        }
    }
}

#[test]
fn a_replica_merged_from_two_halves_equals_one_fed_everything() {
    for seed in 1..=20u64 {
        let mut r = Rng(seed + 1000);
        let all = history(&mut r);
        let (mut a, mut b) = (Replica::with_pow(floor), Replica::with_pow(floor));
        for e in &all {
            let to_a = r.pick(3) != 0;
            let to_b = r.pick(3) != 0 || !to_a;
            if to_a {
                let _ = a.insert_bytes(&e.bytes, NOW);
            }
            if to_b {
                let _ = b.insert_bytes(&e.bytes, NOW);
            }
        }
        // anti-entropy in both directions
        let (ea, eb): (Vec<Vec<u8>>, Vec<Vec<u8>>) = (
            a.iter().chain(a.parked()).map(|e| e.bytes.clone()).collect(),
            b.iter().chain(b.parked()).map(|e| e.bytes.clone()).collect(),
        );
        for x in &eb {
            let _ = a.insert_bytes(x, NOW);
        }
        for x in &ea {
            let _ = b.insert_bytes(x, NOW);
        }
        let l = Local::default();
        assert_eq!(view(&a, &l), view(&b, &l), "seed {seed}");
        assert_eq!(a.iter().map(|e| e.id).collect::<Vec<_>>(), b.iter().map(|e| e.id).collect::<Vec<_>>());
    }
}
