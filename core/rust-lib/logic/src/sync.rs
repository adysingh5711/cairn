//! Topics and digest sync rules (architecture 4.3 and 6.2). Pure: no IO, no clock.
//!
//! Topic scheme: one topic per board, `/cairn/1/<board id hex>/proto`, plus a directory topic
//! `/cairn/1/dir/proto` that carries the board announcements (`BoardCreate`). So a node learns
//! about a board from the directory, then subscribes to the board's topic.
//! Sync unit is the topic: a `Digest` lists `(day, count, xor of id[0..8])` for the last 45 UTC days;
//! a peer whose digest differs for a day replies `Have{day, ids8}`; the other side then sends
//! the events the Have lacks.

use crate::budget::Digest;
use crate::event::{Body, Event, Id};
use crate::hlc;
use crate::outbox::SendError;
use crate::wire::MAX_DAYS;
use std::collections::{BTreeMap, HashSet};

pub const DIR_TOPIC: &str = "/cairn/1/dir/proto";
/// Index topic: carries `SnapshotRef` only (Storage snapshot pointers). No event travels on it.
pub const IDX_TOPIC: &str = "/cairn/1/idx/proto";
const DAY_MS: u64 = 86_400_000;

#[must_use]
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[must_use]
pub fn board_topic(board: &Id) -> String {
    format!("/cairn/1/{}/proto", hex(board))
}

/// The topic an event is published on: board announcements go to the directory.
#[must_use]
pub fn topic_for(e: &Event) -> String {
    match e.u.body {
        Body::BoardCreate { .. } => DIR_TOPIC.into(),
        _ => board_topic(&e.u.board),
    }
}

/// The board id in a board topic, if `topic` is one.
#[must_use]
pub fn topic_board(topic: &str) -> Option<Id> {
    let h = topic.strip_prefix("/cairn/1/")?.strip_suffix("/proto")?;
    if h.len() != 64 {
        return None;
    }
    let mut o = [0u8; 32];
    for (i, b) in o.iter_mut().enumerate() {
        *b = u8::from_str_radix(h.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(o)
}

/// UTC day of an event's clock.
#[must_use]
pub fn day(e: &Event) -> u32 {
    (hlc::ms(e.u.hlc) / DAY_MS) as u32
}

#[must_use]
pub fn today(now_ms: u64) -> u32 {
    (now_ms / DAY_MS) as u32
}

fn id8(e: &Event) -> [u8; 8] {
    e.id[..8].try_into().expect("8 bytes")
}

/// Our digest: the last 45 days that hold events, oldest first.
pub fn digest<'a>(events: impl Iterator<Item = &'a Event>, now_ms: u64) -> Digest {
    let from = today(now_ms).saturating_sub(MAX_DAYS as u32 - 1);
    let mut days: BTreeMap<u32, (u32, [u8; 8])> = BTreeMap::new();
    for e in events {
        let d = day(e);
        if d < from {
            continue;
        }
        let (n, x) = days.entry(d).or_insert((0, [0; 8]));
        *n += 1;
        x.iter_mut().zip(id8(e)).for_each(|(a, b)| *a ^= b);
    }
    days.into_iter().take(MAX_DAYS).map(|(d, (n, x))| (d, n, x)).collect()
}

/// Days where the peer has events and our entry differs or is missing: we may lack something,
/// so we reply with a `Have` for them.
#[must_use]
pub fn days_to_ask(ours: &Digest, theirs: &Digest) -> Vec<u32> {
    let mine: BTreeMap<u32, (u32, [u8; 8])> = ours.iter().map(|&(d, n, x)| (d, (n, x))).collect();
    theirs.iter().filter(|&&(d, n, x)| n > 0 && mine.get(&d) != Some(&(n, x))).map(|t| t.0).collect()
}

/// The 8-byte ids of our events on `day`, at most `max` (oldest first by id order).
pub fn have_ids<'a>(events: impl Iterator<Item = &'a Event>, day_: u32, max: usize) -> Vec<[u8; 8]> {
    events.filter(|e| day(e) == day_).map(id8).take(max).collect()
}

/// Our events on `day` that `theirs` does not list, parents first (clock order).
pub fn missing_for<'a>(events: impl Iterator<Item = &'a Event>, day_: u32, theirs: &[[u8; 8]]) -> Vec<&'a Event> {
    let theirs: HashSet<[u8; 8]> = theirs.iter().copied().collect();
    let mut v: Vec<&Event> = events.filter(|e| day(e) == day_ && !theirs.contains(&id8(e))).collect();
    v.sort_by_key(|e| (e.u.hlc, e.id));
    v
}

/// A failed send. Delivery 0.4 ends its error text with a kind in parentheses. The message itself
/// being bad is `Refused`; a send turned away for now (not connected, rate limited, shard, queue full)
/// is `Busy`; `NotStored` is `Failed` (out, but no store node confirmed it); everything else
/// (`NotPropagated`, timeout, no node, no peers) is `Retry`.
#[must_use]
pub fn classify_send_error(e: &str) -> SendError {
    let l = e.to_lowercase();
    let has = |ks: &[&str]| ks.iter().any(|k| l.contains(k));
    if has(&["invalid", "too large", "too big", "toolarge", "toobig", "malformed"]) {
        SendError::Refused(e.into())
    } else if has(&["notstored"]) {
        SendError::Failed(e.into())
    } else if has(&["notconnected", "not connected", "ratelimit", "rate limit", "noshard", "no shard", "in flight", "inflight", "queue full"]) {
        SendError::Busy(e.into())
    } else {
        SendError::Retry(e.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{new_key, sign, Unsigned, Who, ZERO};

    fn ev(hlc_ms: u64, text: &str) -> Event {
        sign(&new_key(), Unsigned::new([5; 32], hlc_ms << 16, Body::Thread { title: "t".into(), text: text.into(), who: Who::Uid }))
    }

    #[test]
    fn topics_roundtrip_and_board_creates_go_to_the_directory() {
        let b = [0xab; 32];
        let t = board_topic(&b);
        assert!(t.starts_with("/cairn/1/abab") && t.ends_with("/proto"));
        assert_eq!(topic_board(&t), Some(b));
        assert_eq!(topic_board(DIR_TOPIC), None);
        assert_eq!(topic_board("/cairn/1/zz/proto"), None);
        let bc = sign(&new_key(), Unsigned::new(ZERO, 1, Body::BoardCreate { name: "n".into(), description: String::new(), min_pow: 0, mods: vec![] }));
        assert_eq!(topic_for(&bc), DIR_TOPIC);
        assert_eq!(topic_for(&ev(1, "x")), board_topic(&[5; 32]));
    }

    #[test]
    fn digest_counts_per_day_and_ignores_old_days() {
        let now = 100 * DAY_MS;
        let (a, b, old) = (ev(99 * DAY_MS, "a"), ev(99 * DAY_MS + 5, "b"), ev(10 * DAY_MS, "old"));
        let d = digest([&a, &b, &old].into_iter(), now);
        assert_eq!(d.len(), 1);
        assert_eq!((d[0].0, d[0].1), (99, 2));
        let x: Vec<u8> = (0..8).map(|i| a.id[i] ^ b.id[i]).collect();
        assert_eq!(d[0].2.to_vec(), x);
        // order does not matter
        assert_eq!(digest([&b, &a].into_iter(), now), d);
    }

    #[test]
    fn ask_for_days_the_peer_has_and_we_differ_on() {
        let now = 100 * DAY_MS;
        let (a, b) = (ev(99 * DAY_MS, "a"), ev(98 * DAY_MS, "b"));
        let ours = digest([&a].into_iter(), now);
        let theirs = digest([&a, &b].into_iter(), now);
        assert_eq!(days_to_ask(&ours, &theirs), vec![98]);
        assert!(days_to_ask(&theirs, &ours).is_empty()); // they lack a day: nothing to ask
        assert!(days_to_ask(&ours, &ours).is_empty());
    }

    #[test]
    fn missing_is_what_the_have_lacks_in_clock_order() {
        let (a, b, c) = (ev(5 * DAY_MS + 3, "a"), ev(5 * DAY_MS + 1, "b"), ev(5 * DAY_MS + 2, "c"));
        let all = [&a, &b, &c];
        let ids = have_ids(all.iter().copied(), 5, 512);
        assert_eq!(ids.len(), 3);
        assert!(missing_for(all.iter().copied(), 5, &ids).is_empty());
        let m = missing_for(all.iter().copied(), 5, &ids[..0]);
        assert_eq!(m.iter().map(|e| e.id).collect::<Vec<_>>(), vec![b.id, c.id, a.id]);
        assert_eq!(missing_for(all.iter().copied(), 6, &[]).len(), 0);
        assert_eq!(have_ids(all.iter().copied(), 5, 2).len(), 2);
    }

    #[test]
    fn bad_messages_are_refused_and_network_trouble_is_retried() {
        assert!(matches!(classify_send_error("send: invalid payload"), SendError::Refused(_)));
        assert!(matches!(classify_send_error("send: timed out"), SendError::Retry(_)));
        assert!(matches!(classify_send_error("no peers"), SendError::Retry(_)));
        // Delivery 0.4 ends its error text with the kind in parentheses
        assert!(matches!(classify_send_error("send: no peer reachable (NotConnected)"), SendError::Busy(_)));
        assert!(matches!(classify_send_error("send: rln budget spent (RateLimited)"), SendError::Busy(_)));
        assert!(matches!(classify_send_error("send: 50 sends in flight"), SendError::Busy(_)));
        assert!(matches!(classify_send_error("no peer took it (NotPropagated)"), SendError::Retry(_)));
        assert!(matches!(classify_send_error("no store node confirmed it (NotStored)"), SendError::Failed(_)));
        assert!(matches!(classify_send_error("send: message too large (MessageTooLarge)"), SendError::Refused(_)));
    }
}
