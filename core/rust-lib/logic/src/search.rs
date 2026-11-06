//! Local full-text search over what a reader can see: thread titles and post text, in memory.
//! An inverted index (term -> doc slot -> weight), case-folded, split on anything that is not a
//! letter or digit (Unicode aware, std only). The LAST query token matches by prefix, the others
//! exactly; every token must match. Ranked by weighted matches (a title hit counts 3), then recency.
//! `sync` diffs the index against the current `View`, so an edit, retract, hide or mute replaces or
//! removes exactly the entries it touches. Only author LABELS are stored, never keys, and labels are not searched.
//! ponytail: text that arrives decomposed (NFD) splits at its combining marks. Normalise (the
//! `unicode-normalization` crate is already here) if that shows up; offsets would then need mapping back.

use crate::event::Id;
use crate::reducer::{Author, Post, View};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

pub const MAX_RESULTS: usize = 50;
/// Past this many visible posts the oldest are left out of the index (the newest 20k stay).
pub const MAX_DOCS: usize = 20_000;
/// Bytes of a post's text that are indexed and kept for snippets.
const MAX_INDEXED: usize = 2048;
const MAX_TOKEN: usize = 48;
const MAX_QUERY_TOKENS: usize = 8;
/// A prefix expands to at most this many terms.
const MAX_EXPAND: usize = 64;
/// Snippet window in chars, and how many chars before the first match it starts.
const SNIPPET: usize = 160;
const LEAD: usize = 40;
const MAX_MATCHES: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub id: Id,
    pub thread: Id,
    pub board: Id,
    /// The thread's first post: its title is searched too.
    pub root: bool,
    pub title: String,
    pub text: String,
    /// The label readers see (`uid ab12..`, a name, `Anonymous`). Never a key.
    pub author: String,
    pub hlc: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub id: Id,
    pub thread: Id,
    pub board: Id,
    pub root: bool,
    pub snippet: String,
    /// `[start, end)` in UTF-16 units of `snippet` (what a QML or JS string counts).
    pub matches: Vec<(usize, usize)>,
    pub author: String,
    pub hlc: u64,
}

/// `(start byte, end byte, folded)` of each word of `s`.
#[must_use]
pub fn tokens(s: &str) -> Vec<(usize, usize, String)> {
    let mut out = vec![];
    let mut start = None;
    for (i, c) in s.char_indices().chain(std::iter::once((s.len(), ' '))) {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(i),
            (false, Some(a)) => {
                out.push((a, i, s[a..i].to_lowercase().chars().take(MAX_TOKEN).collect()));
                start = None;
            }
            _ => {}
        }
    }
    out
}

fn clip(s: &str, max: usize) -> &str {
    let mut n = max.min(s.len());
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    &s[..n]
}

#[derive(Default)]
pub struct Index {
    docs: Vec<Option<Doc>>,
    free: Vec<u32>,
    by_id: HashMap<Id, u32>,
    /// term -> doc slot -> weight (text hits + 3 per title hit, capped at 255).
    terms: BTreeMap<String, BTreeMap<u32, u8>>,
}

impl Index {
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// A rough size in bytes: stored text and labels, plus the postings. For the memory cap test and diagnostics.
    #[must_use]
    pub fn bytes(&self) -> usize {
        let docs: usize = self.docs.iter().flatten().map(|d| 96 + d.title.len() + d.text.len() + d.author.len()).sum();
        docs + self.terms.iter().map(|(k, v)| 48 + k.len() + 16 * v.len()).sum::<usize>()
    }

    fn weights(d: &Doc) -> HashMap<String, u32> {
        let mut w: HashMap<String, u32> = HashMap::new();
        for (_, _, t) in tokens(&d.title) {
            *w.entry(t).or_default() += 3;
        }
        for (_, _, t) in tokens(&d.text) {
            *w.entry(t).or_default() += 1;
        }
        w
    }

    /// Adds the doc, or replaces the one with the same id. No work when it is unchanged.
    pub fn upsert(&mut self, mut d: Doc) {
        d.text.truncate(clip(&d.text, MAX_INDEXED).len());
        if let Some(&slot) = self.by_id.get(&d.id) {
            if self.docs[slot as usize].as_ref() == Some(&d) {
                return;
            }
            self.remove(&d.id);
        }
        let slot = self.free.pop().unwrap_or_else(|| {
            self.docs.push(None);
            (self.docs.len() - 1) as u32
        });
        for (t, n) in Self::weights(&d) {
            self.terms.entry(t).or_default().insert(slot, n.min(255) as u8);
        }
        self.by_id.insert(d.id, slot);
        self.docs[slot as usize] = Some(d);
    }

    pub fn remove(&mut self, id: &Id) {
        let Some(slot) = self.by_id.remove(id) else { return };
        let Some(d) = self.docs[slot as usize].take() else { return };
        for t in Self::weights(&d).into_keys() {
            if let Some(m) = self.terms.get_mut(&t) {
                m.remove(&slot);
                if m.is_empty() {
                    self.terms.remove(&t);
                }
            }
        }
        self.free.push(slot);
    }

    /// Bring the index to the visible posts of `v`: not retracted, not mod-hidden, not muted.
    /// `label` is how readers see an author (no key may be in it).
    pub fn sync(&mut self, v: &View, label: &dyn Fn(&Author) -> String) {
        let visible = |p: &Post| !p.retracted && !p.muted && !p.mod_hidden;
        let mut docs = vec![];
        for b in &v.boards {
            for t in &b.threads {
                let mk = |p: &Post, root: bool| Doc {
                    id: p.id,
                    thread: t.id,
                    board: b.id,
                    root,
                    title: if root { t.title.clone() } else { String::new() },
                    text: p.text.clone(),
                    author: label(&p.author),
                    hlc: p.hlc,
                };
                if visible(&t.post) {
                    docs.push(mk(&t.post, true));
                }
                docs.extend(t.replies.iter().filter(|r| visible(&r.post)).map(|r| mk(&r.post, false)));
            }
        }
        if docs.len() > MAX_DOCS {
            docs.sort_by_key(|d| Reverse(d.hlc));
            docs.truncate(MAX_DOCS);
        }
        let keep: HashSet<Id> = docs.iter().map(|d| d.id).collect();
        let gone: Vec<Id> = self.by_id.keys().filter(|k| !keep.contains(*k)).copied().collect();
        gone.iter().for_each(|g| self.remove(g));
        docs.into_iter().for_each(|d| self.upsert(d));
    }

    /// Up to `MAX_RESULTS` hits for `q`, best first. `board` limits it to one board.
    #[must_use]
    pub fn search(&self, q: &str, board: Option<&Id>) -> Vec<Hit> {
        let mut qt: Vec<String> = vec![];
        for (_, _, t) in tokens(q) {
            if !qt.contains(&t) {
                qt.push(t);
            }
        }
        qt.truncate(MAX_QUERY_TOKENS);
        // The last token as typed is the prefix one; dedup may have moved it, so find it again.
        let Some((_, last)) = tokens(q).last().map(|t| ((), t.2.clone())) else { return vec![] };
        let mut sets: Vec<BTreeMap<u32, u32>> = vec![];
        for t in &qt {
            let mut m: BTreeMap<u32, u32> = BTreeMap::new();
            if *t == last {
                for (_, docs) in self.terms.range(t.clone()..).take_while(|(k, _)| k.starts_with(t.as_str())).take(MAX_EXPAND) {
                    docs.iter().for_each(|(s, w)| *m.entry(*s).or_default() += u32::from(*w));
                }
            } else if let Some(docs) = self.terms.get(t) {
                docs.iter().for_each(|(s, w)| *m.entry(*s).or_default() += u32::from(*w));
            }
            if m.is_empty() {
                return vec![];
            }
            sets.push(m);
        }
        sets.sort_by_key(BTreeMap::len);
        let (first, rest) = sets.split_first().expect("a query has a token");
        let mut found: Vec<(u32, u64, u32)> = vec![];
        for (&slot, &w) in first {
            let Some(d) = self.docs[slot as usize].as_ref() else { continue };
            if board.is_some_and(|b| d.board != *b) {
                continue;
            }
            let mut score = w;
            if rest.iter().all(|m| m.get(&slot).map(|w| score += w).is_some()) {
                found.push((score, d.hlc, slot));
            }
        }
        found.sort_unstable_by_key(|&(s, h, slot)| (Reverse(s), Reverse(h), slot));
        found.truncate(MAX_RESULTS);
        found.into_iter().filter_map(|(_, _, slot)| self.docs[slot as usize].as_ref()).map(|d| hit(d, &qt, &last)).collect()
    }
}

/// Byte ranges of the words of `s` that match the query.
fn spans(s: &str, qt: &[String], last: &str) -> Vec<(usize, usize)> {
    tokens(s).into_iter().filter(|(_, _, t)| qt.iter().any(|q| if q == last { t.starts_with(q.as_str()) } else { t == q })).map(|(a, b, _)| (a, b)).collect()
}

fn hit(d: &Doc, qt: &[String], last: &str) -> Hit {
    let t = spans(&d.title, qt, last);
    let (src, m) = if t.is_empty() { (&d.text, spans(&d.text, qt, last)) } else { (&d.title, t) };
    let chars: Vec<(usize, char)> = src.char_indices().collect();
    let first = m.first().map_or(0, |(a, _)| chars.partition_point(|(i, _)| i < a));
    let (from, to) = (first.saturating_sub(LEAD), (first.saturating_sub(LEAD) + SNIPPET).min(chars.len()));
    let (fb, tb) = (chars.get(from).map_or(src.len(), |c| c.0), chars.get(to).map_or(src.len(), |c| c.0));
    let (pre, post) = (if from > 0 { "…" } else { "" }, if to < chars.len() { "…" } else { "" });
    let body: String = src[fb..tb].chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
    let u16 = |s: &str| s.encode_utf16().count();
    let off = u16(pre);
    let matches = m.iter().filter(|(a, b)| *a >= fb && *b <= tb).take(MAX_MATCHES).map(|(a, b)| (off + u16(&src[fb..*a]), off + u16(&src[fb..*b]))).collect();
    Hit { id: d.id, thread: d.thread, board: d.board, root: d.root, snippet: format!("{pre}{body}{post}"), matches, author: d.author.clone(), hlc: d.hlc }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn id(n: u32) -> Id {
        let mut i = [0u8; 32];
        i[..4].copy_from_slice(&n.to_be_bytes());
        i
    }

    fn doc(n: u32, title: &str, text: &str, hlc: u64) -> Doc {
        Doc { id: id(n), thread: id(1), board: id(900), root: !title.is_empty(), title: title.into(), text: text.into(), author: "uid ab12cd34ef56".into(), hlc }
    }

    fn ids(h: &[Hit]) -> Vec<Id> {
        h.iter().map(|h| h.id).collect()
    }

    #[test]
    fn tokenising_folds_case_and_splits_on_anything_but_letters_and_digits() {
        let t: Vec<String> = tokens("Hello, WORLD! v2.0 naïve-ÉCOLE 日本語 x_y").into_iter().map(|t| t.2).collect();
        assert_eq!(t, ["hello", "world", "v2", "0", "naïve", "école", "日本語", "x", "y"]);
        let s = "ab, çd";
        let t = tokens(s);
        assert_eq!((&s[t[1].0..t[1].1], t[1].2.as_str()), ("çd", "çd"));
        assert!(tokens("  ,.!? ").is_empty());
        assert_eq!(tokens(&"a".repeat(500))[0].2.len(), MAX_TOKEN);
    }

    #[test]
    fn the_last_token_is_a_prefix_and_every_token_must_match() {
        let mut x = Index::default();
        x.upsert(doc(2, "", "rust async runtime tokio", 10));
        x.upsert(doc(3, "", "rustic charm of tokens", 11));
        assert_eq!(ids(&x.search("RUS", None)), [id(3), id(2)]); // prefix, newest first on a tie
        assert_eq!(ids(&x.search("rust async", None)), [id(2)]);
        assert_eq!(ids(&x.search("rus async", None)), Vec::<Id>::new()); // only the last token is a prefix
        assert_eq!(ids(&x.search("rust asy", None)), [id(2)]);
        assert!(x.search("", None).is_empty() && x.search("  ?! ", None).is_empty() && x.search("zzz", None).is_empty());
        assert_eq!(x.search("async async", None).len(), 1); // a repeated word is one word
    }

    #[test]
    fn ranking_is_by_matches_then_recency_and_a_title_counts_more() {
        let mut x = Index::default();
        x.upsert(doc(2, "", "cairn cairn cairn stones", 10)); // three body hits
        x.upsert(doc(3, "Cairn", "", 5)); // a title hit weighs 3, ties with it: newer first
        x.upsert(doc(4, "", "one cairn", 20)); // one hit
        x.upsert(doc(5, "", "cairn", 30)); // one hit, newest
        assert_eq!(ids(&x.search("cairn", None)), [id(2), id(3), id(5), id(4)]);
        // two query words matching beat one
        x.upsert(doc(6, "", "stones cairn", 1));
        assert_eq!(ids(&x.search("cairn stones", None))[0], id(2));
    }

    #[test]
    fn edit_retract_and_hide_replace_or_remove_entries() {
        let mut x = Index::default();
        x.upsert(doc(2, "", "old words here", 10));
        assert_eq!(x.search("old", None).len(), 1);
        x.upsert(doc(2, "", "new words here", 10)); // an edit replaces in place
        assert!(x.search("old", None).is_empty());
        assert_eq!(x.search("new", None).len(), 1);
        assert_eq!(x.len(), 1);
        x.remove(&id(2));
        assert!(x.search("new", None).is_empty() && x.search("words", None).is_empty() && x.is_empty());
        assert!(x.terms.is_empty(), "no postings left behind");
        x.upsert(doc(3, "", "reuse slot", 1)); // a freed slot is reused
        assert_eq!((x.docs.len(), x.search("reuse", None).len()), (1, 1));
    }

    #[test]
    fn a_board_limits_the_results_and_there_are_at_most_fifty() {
        let mut x = Index::default();
        for n in 0..80 {
            let mut d = doc(10 + n, "", "common word", u64::from(n));
            d.board = id(if n % 2 == 0 { 900 } else { 901 });
            x.upsert(d);
        }
        let all = x.search("common", None);
        assert_eq!(all.len(), MAX_RESULTS);
        assert_eq!(all[0].hlc, 79); // best first
        let b = id(901);
        let one = x.search("common", Some(&b));
        assert_eq!(one.len(), 40);
        assert!(one.iter().all(|h| h.board == b));
    }

    #[test]
    fn snippets_cut_a_window_with_utf16_match_offsets() {
        let mut x = Index::default();
        let text = format!("{} 😀 the needle sits here\nand more {}", "filler ".repeat(30), "tail ".repeat(60));
        x.upsert(doc(2, "", &text, 1));
        let h = &x.search("needle", None)[0];
        assert!(h.snippet.starts_with('…') && h.snippet.ends_with('…'));
        assert!(h.snippet.chars().count() <= SNIPPET + 2 && !h.snippet.contains('\n'));
        let u: Vec<u16> = h.snippet.encode_utf16().collect();
        let (a, b) = h.matches[0];
        assert_eq!(String::from_utf16(&u[a..b]).unwrap(), "needle");
        // a thread whose title matches shows the title; the label is carried, not searched
        x.upsert(doc(3, "Needle in a title", "body", 2));
        let h = &x.search("needle", None)[0];
        assert!((h.root, h.snippet.as_str(), h.matches.clone()) == (true, "Needle in a title", vec![(0, 6)]), "{h:?}");
        assert!(x.search("ab12cd34ef56", None).is_empty() && x.search("uid", None).is_empty());
    }

    #[test]
    fn ten_thousand_posts_query_fast_and_stay_small() {
        let mut x = Index::default();
        let word = |n: u32| format!("w{}", (n.wrapping_mul(2_654_435_761)) % 3000);
        let t = Instant::now();
        for n in 0..10_000u32 {
            let text: String = (0..40).map(|k| word(n * 40 + k)).collect::<Vec<_>>().join(" ") + " the quick brown fox";
            x.upsert(doc(100 + n, if n % 10 == 0 { "A thread title" } else { "" }, &text, u64::from(n)));
        }
        eprintln!("indexed 10k in {:?}, about {} KiB", t.elapsed(), x.bytes() / 1024);
        assert_eq!(x.len(), 10_000);
        assert!(x.bytes() < 32 << 20, "{} bytes", x.bytes());
        for q in ["the", "quick brown fox", "w12", "w1", "the w2999", "a thread ti", "nothing"] {
            let t = Instant::now();
            let r = x.search(q, None);
            let e = t.elapsed();
            assert!(e.as_millis() < 50, "{q:?} took {e:?}");
            assert!(r.len() <= MAX_RESULTS);
        }
        assert_eq!(x.search("the quick", None).len(), MAX_RESULTS);
        assert_eq!(x.search("the quick", None)[0].hlc, 9_999); // all tie on matches: newest first
    }
}
