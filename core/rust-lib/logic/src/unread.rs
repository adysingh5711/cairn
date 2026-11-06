//! What this device has read: the last-read HLC of each thread and board. Per device, never published
//! (the core keeps it in `read.json`). A post is unread when it is visible, newer than both marks of its
//! thread, and not authored here. Marks only move forward and the maps are bounded.

use crate::event::Id;
use crate::reducer::{Post, Thread};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_THREADS: usize = 2048;
pub const MAX_BOARDS: usize = 256;

/// Keys are the 64-hex ids.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadState {
    #[serde(default)]
    threads: BTreeMap<String, u64>,
    #[serde(default)]
    boards: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unread {
    /// Unread replies. A thread never opened also has `new`, which counts one more unread post (its first).
    pub replies: usize,
    /// Never opened, and its first post is unread.
    pub new: bool,
    /// The first unread post in reading order (the first post, then the replies as the tree shows them).
    pub first: Option<Id>,
}

impl Unread {
    /// Unread posts in all.
    #[must_use]
    pub fn total(&self) -> usize {
        self.replies + usize::from(self.new)
    }
}

fn set(m: &mut BTreeMap<String, u64>, k: &str, hlc: u64, max: usize) -> bool {
    if m.get(k).is_some_and(|&h| h >= hlc) {
        return false;
    }
    m.insert(k.into(), hlc);
    while m.len() > max {
        // ponytail: the entry with the oldest mark goes (a linear scan, rare); an LRU if marks ever get hot.
        let Some(old) = m.iter().filter(|(x, _)| *x != k).min_by_key(|(_, h)| **h).map(|(x, _)| x.clone()) else { break };
        m.remove(&old);
    }
    true
}

impl ReadState {
    /// Parses a saved file. Anything unreadable is an empty state (everything unread, nothing lost that matters).
    #[must_use]
    pub fn load(bytes: &[u8]) -> ReadState {
        let mut r: ReadState = serde_json::from_slice(bytes).unwrap_or_default();
        while r.threads.len() > MAX_THREADS {
            let Some(old) = r.threads.iter().min_by_key(|(_, h)| **h).map(|(x, _)| x.clone()) else { break };
            r.threads.remove(&old);
        }
        while r.boards.len() > MAX_BOARDS {
            let Some(old) = r.boards.iter().min_by_key(|(_, h)| **h).map(|(x, _)| x.clone()) else { break };
            r.boards.remove(&old);
        }
        r
    }

    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// `true` when the mark moved (a new thread mark, or a later one).
    pub fn mark_thread(&mut self, thread: &str, hlc: u64) -> bool {
        set(&mut self.threads, thread, hlc, MAX_THREADS)
    }

    /// Everything of the board up to `hlc` counts as read.
    pub fn mark_board(&mut self, board: &str, hlc: u64) -> bool {
        set(&mut self.boards, board, hlc, MAX_BOARDS)
    }

    /// The unread state of `t` (`tid`, `bid`: hex ids). `mine`: ids of posts authored on this device.
    #[must_use]
    pub fn unread(&self, t: &Thread, tid: &str, bid: &str, mine: &BTreeSet<Id>) -> Unread {
        let opened = self.threads.get(tid).copied();
        let cut = opened.unwrap_or(0).max(self.boards.get(bid).copied().unwrap_or(0));
        let counts = |p: &Post| !p.retracted && !p.muted && !p.mod_hidden && p.hlc > cut && !mine.contains(&p.id);
        let new = opened.is_none() && counts(&t.post);
        let mut u = Unread { replies: 0, new, first: new.then_some(t.post.id) };
        for r in t.replies.iter().filter(|r| counts(&r.post)) {
            u.replies += 1;
            u.first.get_or_insert(r.post.id);
        }
        u
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reducer::{Author, Reply};

    fn post(n: u8, hlc: u64) -> Post {
        Post { id: [n; 32], author: Author::Anonymous, hlc, text: "x".into(), edited: false, retracted: false, mod_hidden: false, muted: false }
    }

    fn thread(posts: Vec<Post>) -> Thread {
        let mut it = posts.into_iter();
        let root = it.next().unwrap();
        let replies: Vec<Reply> = it.map(|p| Reply { post: p, parent: None, parent_missing: false, depth: 0 }).collect();
        Thread { id: root.id, board: [9; 32], title: "t".into(), last_hlc: replies.last().map_or(root.hlc, |r| r.post.hlc), post: root, replies }
    }

    #[test]
    fn unread_counts_replies_newer_than_the_mark_and_skips_own_hidden_and_retracted() {
        let mut t = thread(vec![post(1, 10), post(2, 20), post(3, 30), post(4, 40), post(5, 50), post(6, 60)]);
        t.replies[2].post.retracted = true; // 4
        t.replies[3].post.muted = true; // 5
        let mine: BTreeSet<Id> = [[2u8; 32]].into();
        let mut s = ReadState::default();
        let u = s.unread(&t, "t", "b", &mine);
        // never opened: the first post is new; reply 2 is mine, 4 retracted, 5 muted: 3 and 6 count
        assert_eq!((u.new, u.replies, u.total(), u.first), (true, 2, 3, Some([1; 32])));
        s.mark_thread("t", 30);
        let u = s.unread(&t, "t", "b", &mine);
        assert_eq!((u.new, u.replies, u.first), (false, 1, Some([6; 32])));
        s.mark_thread("t", 60);
        assert_eq!(s.unread(&t, "t", "b", &mine), Unread::default());
        // a board mark covers its threads without opening them
        let mut s = ReadState::default();
        s.mark_board("b", 45);
        let u = s.unread(&t, "t", "b", &mine);
        assert_eq!((u.new, u.replies, u.first), (false, 1, Some([6; 32])));
        // own first post is never new
        let u = ReadState::default().unread(&t, "t", "b", &[[1u8; 32]].into());
        assert!(!u.new && u.first == Some([2; 32]));
    }

    #[test]
    fn marks_only_move_forward_and_the_maps_are_bounded() {
        let mut s = ReadState::default();
        assert!(s.mark_thread("a", 5) && !s.mark_thread("a", 5) && !s.mark_thread("a", 3) && s.mark_thread("a", 6));
        for i in 0..(MAX_THREADS as u64 + 50) {
            s.mark_thread(&format!("t{i}"), 100 + i);
        }
        assert_eq!(s.threads.len(), MAX_THREADS);
        assert!(!s.threads.contains_key("a") && s.threads.contains_key(&format!("t{}", MAX_THREADS as u64 + 49)));
        for i in 0..(MAX_BOARDS as u64 + 5) {
            s.mark_board(&format!("b{i}"), 1 + i);
        }
        assert_eq!(s.boards.len(), MAX_BOARDS);
    }

    #[test]
    fn a_saved_file_round_trips_and_garbage_is_empty() {
        let mut s = ReadState::default();
        s.mark_thread("a", 5);
        s.mark_board("b", 7);
        assert_eq!(ReadState::load(&s.to_bytes()), s);
        assert_eq!(ReadState::load(b"not json"), ReadState::default());
        assert_eq!(ReadState::load(b"{}"), ReadState::default());
    }
}
