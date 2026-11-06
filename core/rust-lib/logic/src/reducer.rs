//! The forum view, derived from the replica by a pure function (architecture 4.5, 4.6).
//! `view(replica, local)` reads only the held events, so any replica holding the same set gives
//! an equal view: that is the convergence property (`tests/convergence.rs`).
//! Rules: edit and retract need the target's key; ModHide needs a key in the target board's `mods`
//! and a target in that same board. Last edit wins by (hlc, id). A retract beats every edit.
//! Mod hide is soft (`mod_hidden`; the UI decides to show it). Nothing is deleted from the replica.

use crate::event::{Body, Event, Id, Key, Who};
use crate::replica::Replica;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Local, private moderation (architecture 4.6). Never published.
/// ponytail: mute by key only; hide one post / raise my pow floor come with the UI milestone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Local {
    pub muted: BTreeSet<Key>,
}

/// How a post shows its author (architecture 5.2). `Anonymous` carries no key at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Author {
    /// The signing key, shown by fingerprint.
    Uid(Key),
    /// `uid` is set only when the post chose `show_uid`.
    Alias { name: String, uid: Option<Key> },
    Anonymous,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Post {
    pub id: Id,
    pub author: Author,
    pub hlc: u64,
    /// Empty when retracted or muted.
    pub text: String,
    pub edited: bool,
    pub retracted: bool,
    /// A board moderator hid it. The text stays: "show moderated" is the reader's choice.
    pub mod_hidden: bool,
    /// The author key is on the local mute list.
    pub muted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub post: Post,
    /// As the author wrote it: a reply id, the thread id, or none.
    pub parent: Option<Id>,
    /// Names a reply that is not here (or is in another thread): shown under the thread.
    pub parent_missing: bool,
    pub depth: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thread {
    pub id: Id,
    pub board: Id,
    /// Empty when retracted or muted.
    pub title: String,
    pub post: Post,
    /// Depth-first, siblings by (hlc, id): reads as a tree.
    pub replies: Vec<Reply>,
    /// Highest hlc of the root and its replies.
    pub last_hlc: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardView {
    pub id: Id,
    pub creator: Key,
    pub name: String,
    pub description: String,
    pub min_pow: u8,
    pub mods: Vec<Key>,
    pub hlc: u64,
    /// By (root hlc, id), oldest first.
    pub threads: Vec<Thread>,
    /// Highest hlc of the board and its threads.
    pub last_hlc: u64,
}

impl BoardView {
    /// "Active" order: newest activity first.
    #[must_use]
    pub fn active(&self) -> Vec<&Thread> {
        let mut t: Vec<&Thread> = self.threads.iter().collect();
        t.sort_by_key(|t| Reverse((t.last_hlc, t.id)));
        t
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// Most active first.
    pub boards: Vec<BoardView>,
    /// Replies whose thread has not arrived (or is in another board): invisible until it does.
    pub unplaced: usize,
}

fn author(e: &Event, who: &Who) -> Author {
    match who {
        Who::Uid => Author::Uid(e.pubkey),
        Who::Alias { name, show_uid } => Author::Alias { name: name.clone(), uid: show_uid.then_some(e.pubkey) },
        Who::Anonymous => Author::Anonymous,
    }
}

#[must_use]
pub fn view(r: &Replica, local: &Local) -> View {
    let mut boards: BTreeMap<Id, &Event> = BTreeMap::new();
    let mut posts: BTreeMap<Id, &Event> = BTreeMap::new();
    let (mut edits, mut retracts, mut hides) = (vec![], vec![], vec![]);
    for e in r.iter() {
        match &e.u.body {
            Body::BoardCreate { .. } => {
                boards.insert(e.id, e);
            }
            Body::Thread { .. } | Body::Reply { .. } => {
                posts.insert(e.id, e);
            }
            Body::Edit { target, text } => edits.push((e, *target, text.as_str())),
            Body::Retract { target } => retracts.push((e, *target)),
            Body::ModHide { target, .. } => hides.push((e, *target)),
            Body::Link { .. } => {}
        }
    }
    let by_author = |e: &Event, target: &Id| posts.get(target).is_some_and(|p| p.pubkey == e.pubkey);

    let retracted: BTreeSet<Id> = retracts.iter().filter(|(e, t)| by_author(e, t)).map(|(_, t)| *t).collect();
    let mut best: BTreeMap<Id, ((u64, Id), &str)> = BTreeMap::new();
    for (e, t, text) in &edits {
        let k = (e.u.hlc, e.id);
        if by_author(e, t) && best.get(t).is_none_or(|b| k > b.0) {
            best.insert(*t, (k, text));
        }
    }
    let hidden: BTreeSet<Id> = hides
        .iter()
        .filter(|(h, t)| {
            let is_mod = match boards.get(&h.u.board).map(|b| &b.u.body) {
                Some(Body::BoardCreate { mods, .. }) => mods.contains(&h.pubkey),
                _ => false,
            };
            is_mod && posts.get(t).is_some_and(|p| p.u.board == h.u.board)
        })
        .map(|(_, t)| *t)
        .collect();

    let post = |e: &Event, who: &Who, text: &str| {
        let (retracted, muted) = (retracted.contains(&e.id), local.muted.contains(&e.pubkey));
        let edit = best.get(&e.id).filter(|_| !retracted);
        Post {
            id: e.id,
            author: author(e, who),
            hlc: e.u.hlc,
            text: if retracted || muted { String::new() } else { edit.map_or(text, |b| b.1).to_string() },
            edited: edit.is_some(),
            retracted,
            mod_hidden: hidden.contains(&e.id),
            muted,
        }
    };

    let mut threads: BTreeMap<Id, Thread> = BTreeMap::new();
    let mut replies: BTreeMap<Id, Vec<Reply>> = BTreeMap::new();
    let mut unplaced = 0;
    for e in posts.values() {
        match &e.u.body {
            Body::Thread { title, text, who } => {
                let p = post(e, who, text);
                let hide = p.retracted || p.muted;
                let title = if hide { String::new() } else { title.clone() };
                threads.insert(e.id, Thread { id: e.id, board: e.u.board, title, last_hlc: p.hlc, post: p, replies: vec![] });
            }
            Body::Reply { thread, parent, text, who } => {
                let placed = posts.get(thread).is_some_and(|t| matches!(t.u.body, Body::Thread { .. }) && t.u.board == e.u.board);
                if placed {
                    let reply = Reply { post: post(e, who, text), parent: *parent, parent_missing: false, depth: 0 };
                    replies.entry(*thread).or_default().push(reply);
                } else {
                    unplaced += 1;
                }
            }
            _ => {}
        }
    }
    for (tid, rs) in replies {
        let t = threads.get_mut(&tid).expect("placed replies have a thread");
        t.last_hlc = t.last_hlc.max(rs.iter().map(|r| r.post.hlc).max().unwrap_or(0));
        t.replies = tree(tid, rs);
    }

    let mut out: BTreeMap<Id, BoardView> = boards
        .values()
        .filter_map(|e| match &e.u.body {
            Body::BoardCreate { name, description, min_pow, mods } => Some((
                e.id,
                BoardView {
                    id: e.id,
                    creator: e.pubkey,
                    name: name.clone(),
                    description: description.clone(),
                    min_pow: *min_pow,
                    mods: mods.clone(),
                    hlc: e.u.hlc,
                    threads: vec![],
                    last_hlc: e.u.hlc,
                },
            )),
            _ => None,
        })
        .collect();
    for t in threads.into_values() {
        if let Some(b) = out.get_mut(&t.board) {
            b.last_hlc = b.last_hlc.max(t.last_hlc);
            b.threads.push(t);
        }
    }
    let mut boards: Vec<BoardView> = out.into_values().collect();
    for b in &mut boards {
        b.threads.sort_by_key(|t| (t.post.hlc, t.id));
    }
    boards.sort_by_key(|b| Reverse((b.last_hlc, b.id)));
    View { boards, unplaced }
}

/// Order `rs` depth-first: siblings by (hlc, id). A parent that is not a reply of this thread
/// puts the reply at the top level (`parent_missing` unless it names the thread itself).
fn tree(thread: Id, mut rs: Vec<Reply>) -> Vec<Reply> {
    rs.sort_by_key(|r| (r.post.hlc, r.post.id));
    let index: BTreeMap<Id, usize> = rs.iter().enumerate().map(|(i, r)| (r.post.id, i)).collect();
    let mut kids: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();
    for (i, r) in rs.iter_mut().enumerate() {
        let up = match r.parent {
            Some(p) if p != thread => {
                let found = index.get(&p).copied();
                r.parent_missing = found.is_none();
                found
            }
            _ => None,
        };
        kids.entry(up).or_default().push(i);
    }
    let mut slots: Vec<Option<Reply>> = rs.into_iter().map(Some).collect();
    let mut out = Vec::with_capacity(slots.len());
    let mut stack: Vec<(usize, usize)> = kids.get(&None).into_iter().flatten().rev().map(|i| (*i, 0)).collect();
    while let Some((i, depth)) = stack.pop() {
        let mut r = slots[i].take().expect("each reply is reached once");
        r.depth = depth;
        out.push(r);
        stack.extend(kids.get(&Some(i)).into_iter().flatten().rev().map(|c| (*c, depth + 1)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{new_key, sign, SigningKey, Unsigned, ZERO};
    use crate::replica::no_pow;

    struct Forum {
        r: Replica,
        board: Id,
        owner: SigningKey,
        moderator: SigningKey,
    }

    fn put(r: &mut Replica, e: &Event) {
        r.insert_bytes(&e.bytes, 1 << 20).unwrap();
    }

    fn forum() -> Forum {
        let (owner, moderator) = (new_key(), new_key());
        let mut r = Replica::with_pow(no_pow);
        let mods = vec![moderator.verifying_key().to_bytes()];
        let b = sign(&owner, Unsigned::new(ZERO, 1 << 16, Body::BoardCreate { name: "b".into(), description: "d".into(), min_pow: 0, mods }));
        put(&mut r, &b);
        Forum { r, board: b.id, owner, moderator }
    }

    impl Forum {
        fn add(&mut self, k: &SigningKey, hlc: u64, body: Body) -> Id {
            let e = sign(k, Unsigned::new(self.board, hlc << 16, body));
            put(&mut self.r, &e);
            e.id
        }

        fn thread(&mut self, k: &SigningKey, hlc: u64, text: &str, who: Who) -> Id {
            self.add(k, hlc, Body::Thread { title: "title".into(), text: text.into(), who })
        }

        fn reply(&mut self, k: &SigningKey, hlc: u64, thread: Id, parent: Option<Id>, text: &str) -> Id {
            self.add(k, hlc, Body::Reply { thread, parent, text: text.into(), who: Who::Uid })
        }

        fn view(&self) -> View {
            view(&self.r, &Local::default())
        }

        fn first_thread(&self) -> Thread {
            self.view().boards.iter().find(|b| b.id == self.board).unwrap().threads[0].clone()
        }
    }

    #[test]
    fn threads_sort_by_hlc_then_id_and_boards_by_activity() {
        let mut f = forum();
        let k = new_key();
        let a = f.thread(&k, 5, "a", Who::Uid);
        let b = f.thread(&k, 3, "b", Who::Uid);
        f.reply(&k, 9, b, None, "late reply");
        let v = f.view();
        let ids: Vec<Id> = v.boards[0].threads.iter().map(|t| t.id).collect();
        assert_eq!(ids, [b, a], "new order: root hlc");
        let active: Vec<Id> = v.boards[0].active().iter().map(|t| t.id).collect();
        assert_eq!(active, [b, a], "b has the newest reply");
        // same hlc: the id breaks the tie
        let (x, y) = (f.thread(&k, 7, "x", Who::Uid), f.thread(&k, 7, "y", Who::Uid));
        let ids: Vec<Id> = f.view().boards[0].threads.iter().filter(|t| t.post.hlc == 7 << 16).map(|t| t.id).collect();
        assert_eq!(ids, [x.min(y), x.max(y)]);
        // a second board with older activity sorts after
        let e = sign(&k, Unsigned::new(ZERO, 2 << 16, Body::BoardCreate { name: "old".into(), description: String::new(), min_pow: 0, mods: vec![] }));
        put(&mut f.r, &e);
        let v = f.view();
        assert_eq!((v.boards.len(), v.boards[1].id), (2, e.id));
    }

    #[test]
    fn replies_form_a_tree_through_parent() {
        let mut f = forum();
        let k = new_key();
        let t = f.thread(&k, 1, "t", Who::Uid);
        let a = f.reply(&k, 2, t, None, "a");
        let b = f.reply(&k, 5, t, Some(t), "b"); // parent = the thread: top level
        let a1 = f.reply(&k, 6, t, Some(a), "a1");
        let a1x = f.reply(&k, 7, t, Some(a1), "a1x");
        let a2 = f.reply(&k, 3, t, Some(a), "a2");
        let lost = f.reply(&k, 4, t, Some([5; 32]), "lost");
        let got: Vec<(Id, usize, bool)> = f.first_thread().replies.iter().map(|r| (r.post.id, r.depth, r.parent_missing)).collect();
        assert_eq!(got, [(a, 0, false), (a2, 1, false), (a1, 1, false), (a1x, 2, false), (lost, 0, true), (b, 0, false)]);
    }

    #[test]
    fn orphan_reply_is_adopted_when_its_thread_arrives() {
        let k = new_key();
        let mut f = forum();
        let t = sign(&k, Unsigned::new(f.board, 2 << 16, Body::Thread { title: "t".into(), text: "root".into(), who: Who::Uid }));
        let r = sign(&k, Unsigned::new(f.board, 3 << 16, Body::Reply { thread: t.id, parent: None, text: "first!".into(), who: Who::Uid }));
        put(&mut f.r, &r);
        let v = f.view();
        assert_eq!((v.unplaced, v.boards[0].threads.len()), (1, 0), "the reply waits, invisible");
        put(&mut f.r, &t);
        let v = f.view();
        assert_eq!(v.unplaced, 0);
        assert_eq!(v.boards[0].threads[0].replies[0].post.text, "first!");
        // the same events in the other order give the same view
        let mut g = Replica::with_pow(no_pow);
        for e in f.r.iter() {
            put(&mut g, e);
        }
        assert_eq!(view(&g, &Local::default()), v);
    }

    #[test]
    fn a_reply_claiming_another_board_than_its_thread_is_not_placed() {
        let mut f = forum();
        let k = new_key();
        let t = f.thread(&k, 1, "t", Who::Uid);
        let e2 = sign(&k, Unsigned::new(ZERO, 2 << 16, Body::BoardCreate { name: "2".into(), description: String::new(), min_pow: 0, mods: vec![] }));
        put(&mut f.r, &e2);
        let r = sign(&k, Unsigned::new(e2.id, 3 << 16, Body::Reply { thread: t, parent: None, text: "x".into(), who: Who::Uid }));
        put(&mut f.r, &r);
        let v = f.view();
        assert_eq!(v.unplaced, 1);
        assert!(v.boards.iter().all(|b| b.threads.iter().all(|t| t.replies.is_empty())));
    }

    #[test]
    fn edit_only_by_the_author_and_last_edit_wins() {
        let mut f = forum();
        let (ada, eve) = (new_key(), new_key());
        let t = f.thread(&ada, 1, "v0", Who::Uid);
        f.add(&eve, 2, Body::Edit { target: t, text: "hacked".into() });
        f.add(&f.owner.clone(), 2, Body::Edit { target: t, text: "owner".into() }); // even a board owner
        assert_eq!(f.first_thread().post.text, "v0");
        assert!(!f.first_thread().post.edited);
        f.add(&ada, 4, Body::Edit { target: t, text: "v2".into() });
        f.add(&ada, 3, Body::Edit { target: t, text: "v1".into() });
        let p = f.first_thread().post;
        assert_eq!((p.text.as_str(), p.edited), ("v2", true));
        // an edit of an edit does nothing
        let e = f.add(&ada, 5, Body::Edit { target: t, text: "v3".into() });
        f.add(&ada, 6, Body::Edit { target: e, text: "x".into() });
        assert_eq!(f.first_thread().post.text, "v3");
    }

    #[test]
    fn retract_only_by_the_author_and_beats_every_edit() {
        let mut f = forum();
        let (ada, eve) = (new_key(), new_key());
        let t = f.thread(&ada, 1, "secret", Who::Uid);
        let r = f.reply(&ada, 2, t, None, "reply");
        f.add(&eve, 3, Body::Retract { target: t });
        assert_eq!(f.first_thread().post.text, "secret");
        f.add(&ada, 9, Body::Retract { target: t });
        f.add(&ada, 10, Body::Edit { target: t, text: "edited after".into() }); // a later edit does not revive it
        let th = f.first_thread();
        assert!(th.post.retracted && th.post.text.is_empty() && th.title.is_empty() && !th.post.edited);
        assert_eq!(th.replies[0].post.id, r, "replies stay");
        assert!(!th.replies[0].post.retracted);
    }

    #[test]
    fn mod_hide_only_by_board_mods_and_only_inside_their_board() {
        let mut f = forum();
        let (ada, eve) = (new_key(), new_key());
        let t = f.thread(&ada, 1, "t", Who::Uid);
        let r = f.reply(&ada, 2, t, None, "r");
        let hide = |target| Body::ModHide { target, reason: "spam".into() };
        f.add(&eve, 3, hide(t)); // not a mod
        f.add(&ada.clone(), 3, hide(t)); // the author is not a mod either
        f.add(&f.owner.clone(), 3, hide(t)); // the owner is a mod only if listed
        assert!(!f.first_thread().post.mod_hidden);
        // a moderator of another board cannot reach in
        let other = sign(&eve, Unsigned::new(ZERO, 5 << 16, Body::BoardCreate { name: "o".into(), description: String::new(), min_pow: 0, mods: vec![eve.verifying_key().to_bytes()] }));
        put(&mut f.r, &other);
        let cross = sign(&eve, Unsigned::new(other.id, 6 << 16, hide(t)));
        put(&mut f.r, &cross);
        assert!(!f.first_thread().post.mod_hidden);
        // a real moderator: soft hide, text stays, replies stay
        f.add(&f.moderator.clone(), 7, hide(t));
        f.add(&f.moderator.clone(), 7, hide(r));
        let th = f.first_thread();
        assert!(th.post.mod_hidden && th.post.text == "t" && !th.post.retracted);
        assert!(th.replies[0].post.mod_hidden);
    }

    #[test]
    fn who_modes_show_the_right_author() {
        let mut f = forum();
        let (uid, alias_key, anon_key) = (new_key(), new_key(), new_key());
        let pk = |k: &SigningKey| k.verifying_key().to_bytes();
        let alias = |name: &str, show_uid| Who::Alias { name: name.into(), show_uid };
        f.thread(&uid, 1, "a", Who::Uid);
        f.thread(&uid, 2, "b", alias("ada", true));
        f.thread(&alias_key, 3, "c", alias("ada", false));
        f.thread(&anon_key, 4, "d", Who::Anonymous);
        let a: Vec<Author> = f.view().boards[0].threads.iter().map(|t| t.post.author.clone()).collect();
        assert_eq!(
            a,
            [
                Author::Uid(pk(&uid)),
                Author::Alias { name: "ada".into(), uid: Some(pk(&uid)) },
                Author::Alias { name: "ada".into(), uid: None },
                Author::Anonymous,
            ]
        );
        // the view of an alias-without-uid or anonymous post holds no key bytes
        let dump = format!("{:?}", f.view());
        let has = |k: &SigningKey| dump.contains(&format!("{:?}", pk(k)));
        assert!(has(&uid) && !has(&alias_key) && !has(&anon_key));
    }

    #[test]
    fn muting_a_key_blanks_its_posts_and_works_for_anonymous_ones() {
        let mut f = forum();
        let (ada, anon) = (new_key(), new_key());
        f.thread(&ada, 1, "ada text", Who::Uid);
        let t = f.thread(&anon, 2, "anon text", Who::Anonymous);
        f.reply(&ada, 3, t, None, "ada reply");
        let mut local = Local::default();
        local.muted.insert(anon.verifying_key().to_bytes());
        let v = view(&f.r, &local);
        let th = &v.boards[0].threads;
        assert!(th[0].post.text == "ada text" && !th[0].post.muted);
        assert!(th[1].post.muted && th[1].post.text.is_empty() && th[1].title.is_empty());
        assert_eq!(th[1].replies[0].post.text, "ada reply", "only the muted key is hidden");
        assert_eq!(view(&f.r, &Local::default()).boards[0].threads[1].post.text, "anon text", "nothing deleted");
    }
}
