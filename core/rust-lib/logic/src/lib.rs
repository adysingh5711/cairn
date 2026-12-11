//! Delivery link rules of cairn_core: state machine, send tracking, receive queue.
//! No IO and no Logos types, so a plain `cargo test` covers it. Adapted from Pukaar
//! (`pukaar_core/rust-lib/src/lib.rs` Link, `advance`, and `sync::lost_node`).

pub use zeroize::Zeroizing;
pub mod backup;
pub mod budget;
pub mod event;
pub mod hlc;
pub mod keys;
pub mod outbox;
pub mod persist;
pub mod pow;
pub mod reducer;
pub mod replica;
pub mod search;
pub mod snapshot;
pub mod store;
pub mod sync;
pub mod unread;
pub mod wire;

use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

/// The network. The only place the preset is named (`docs/decisions.md` D2).
pub const PRESET: &str = "logos.dev";
/// Every Cairn content topic starts with this. Others (for example Chat) are ignored.
pub const TOPIC_PREFIX: &str = "/cairn/1/";
pub const DEFAULT_TOPIC: &str = "/cairn/1/b0/proto";
/// Bound on each Delivery call. A healthy one answers in 10 to 50 ms.
pub const DELIVERY_TIMEOUT: Duration = Duration::from_secs(5);
/// After a failed step, no Delivery call goes out for this long.
pub const RETRY_AFTER: Duration = Duration::from_secs(10);
/// `start` was sent but `nodeStarted` never came: send `start` again after this long.
pub const STARTING_TIMEOUT: Duration = Duration::from_secs(30);
/// A wire message is at most 16 KiB (architecture 4.3).
pub const MAX_PAYLOAD: usize = 16 * 1024;
const INBOX_MAX: usize = 1000;
const SEEN_MAX: usize = 4096;
const SENDS_MAX: usize = 64;
const NET_MAX: usize = 2000;
const OUTCOMES_MAX: usize = 256;

/// The createNode config. Plain Delivery: no Reliable Channels (`entryLayer` messaging),
/// light node, and mix preferred (falls back to the plain path when mix is unusable).
#[must_use]
pub fn delivery_cfg(preset: &str) -> String {
    json!({
        "mode": "Edge",
        "preset": preset,
        "entryLayer": "messaging",
        "messagingOverrides": { "anonymityLevel": "Preferred" }
    })
    .to_string()
}

/// Delivery answered but holds no node: its host restarted, so bring-up starts again.
#[must_use]
pub fn lost_node(e: &str) -> bool {
    e.contains("not initialized")
}

/// The error reply of a method (architecture 3.5).
#[must_use]
pub fn err_json(code: &str, message: &str) -> String {
    json!({ "ok": false, "error": { "code": code, "message": message } }).to_string()
}

/// Bring-up stage. Only moves forward, except back to Down when Delivery lost its node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    #[default]
    Down,
    /// Node created and listeners live: never redone (redoing leaked a thread per poll in Pukaar).
    Created,
    /// `start` sent, `nodeStarted` pending.
    Starting,
    Started,
    /// Subscribed to the default topic: sends and receives work.
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Create,
    Start,
    Subscribe,
}

impl Step {
    fn reaches(self) -> Stage {
        match self {
            Step::Create => Stage::Created,
            Step::Start => Stage::Starting,
            Step::Subscribe => Stage::Ready,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendState {
    Queued,
    Propagated,
    Sent,
    Error(String),
}

impl SendState {
    fn rank(&self) -> u8 {
        match self {
            SendState::Queued => 0,
            SendState::Propagated => 1,
            SendState::Sent | SendState::Error(_) => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Msg {
    pub hash: String,
    pub topic: String,
    /// Raw bytes: wire messages are binary.
    pub payload: Vec<u8>,
    pub source: String,
    pub ts: i64,
}

impl Msg {
    /// For the `poll` JSON.
    #[must_use]
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.payload).into_owned()
    }
}

pub struct State {
    wanted: bool,
    preset: String,
    stage: Stage,
    starting_since: Option<Instant>,
    retry_at: Option<Instant>,
    link_error: Option<String>,
    send_error: Option<String>,
    connection: Option<String>,
    /// Our sends by message hash. Events of other modules' sends are ignored.
    sends: Vec<(String, SendState)>,
    inbox: VecDeque<Msg>,
    seen: HashSet<String>,
    seen_order: VecDeque<String>,
    /// The forum's copy of the inbox: `poll` drains `inbox`, the forum drains this one.
    net_in: VecDeque<Msg>,
    /// Final-ish send events (propagated, sent, error) of tracked sends, for the forum's outbox.
    outcomes: VecDeque<(String, SendState)>,
}

impl Default for State {
    fn default() -> Self {
        State {
            wanted: false,
            preset: PRESET.into(),
            stage: Stage::Down,
            starting_since: None,
            retry_at: None,
            link_error: None,
            send_error: None,
            connection: None,
            sends: vec![],
            inbox: VecDeque::new(),
            seen: HashSet::new(),
            seen_order: VecDeque::new(),
            net_in: VecDeque::new(),
            outcomes: VecDeque::new(),
        }
    }
}

impl State {
    /// `start(preset)`: bring-up is wanted from now on. An empty preset means `PRESET`.
    /// The first createNode fixes the preset, so it changes only while Down.
    pub fn begin(&mut self, preset: &str) {
        if self.stage == Stage::Down {
            self.preset = if preset.is_empty() { PRESET } else { preset }.into();
        }
        self.wanted = true;
    }

    #[must_use]
    pub fn preset(&self) -> &str {
        &self.preset
    }

    #[must_use]
    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// The one Delivery call to make now, if any.
    #[must_use]
    pub fn next_step(&self, now: Instant) -> Option<Step> {
        if !self.wanted || self.retry_at.is_some_and(|t| now < t) {
            return None;
        }
        match self.stage {
            Stage::Down => Some(Step::Create),
            Stage::Created => Some(Step::Start),
            Stage::Starting => self
                .starting_since
                .filter(|t| now.duration_since(*t) >= STARTING_TIMEOUT)
                .map(|_| Step::Start),
            Stage::Started => Some(Step::Subscribe),
            Stage::Ready => None,
        }
    }

    /// Record the outcome of `step`. A failure keeps the stage and holds the next call back,
    /// unless Delivery lost its node, which restarts at Down.
    pub fn done(&mut self, step: Step, r: Result<(), String>, now: Instant) {
        match r {
            Ok(()) => {
                // max: a nodeStarted that landed mid-call is never overwritten
                self.stage = self.stage.max(step.reaches());
                if step == Step::Start {
                    self.starting_since = Some(now);
                }
                self.link_error = None;
                self.retry_at = None;
            }
            Err(e) => {
                if lost_node(&e) {
                    self.stage = Stage::Down;
                }
                self.link_error = Some(e);
                self.retry_at = Some(now + RETRY_AFTER);
            }
        }
    }

    /// `nodeStarted`. A failed start (for example the node already runs) still lets us subscribe.
    pub fn node_started(&mut self, success: bool, message: &str) {
        self.stage = self.stage.max(Stage::Started);
        if !success {
            self.link_error = Some(format!("nodeStarted: {message}"));
        }
    }

    pub fn connection_changed(&mut self, status: &str) {
        self.connection = Some(status.into());
    }

    /// Why a send is refused now, as an error reply.
    pub fn check_send(&self, topic: &str, text: &str) -> Result<(), String> {
        self.check_len(topic, text.len())
    }

    pub fn check_len(&self, topic: &str, len: usize) -> Result<(), String> {
        if !topic.starts_with(TOPIC_PREFIX) {
            return Err(err_json("invalid", &format!("topic must start with {TOPIC_PREFIX}")));
        }
        if len == 0 || len > MAX_PAYLOAD {
            return Err(err_json("invalid", "text must be 1 byte to 16 KiB"));
        }
        if self.stage != Stage::Ready {
            return Err(err_json("offline", &format!("link is {:?}", self.stage)));
        }
        Ok(())
    }

    /// Start tracking a send by the message hash Delivery returned. `Queued` means accepted, no event yet.
    pub fn track_send(&mut self, id: &str) {
        if self.sends.len() >= SENDS_MAX {
            self.sends.remove(0);
        }
        self.sends.push((id.into(), SendState::Queued));
    }

    /// Route messagePropagated, messageSent and messageError by message hash.
    /// An id we did not track is ignored. A state never moves back.
    pub fn send_event(&mut self, id: &str, s: SendState) {
        if let SendState::Error(e) = &s {
            self.send_error = Some(format!("messages aren't reaching the network ({e})"));
        } else if s == SendState::Sent {
            self.send_error = None;
        }
        if let Some((_, cur)) = self.sends.iter_mut().find(|(i, _)| i == id) {
            if s.rank() >= cur.rank() && *cur != s {
                *cur = s.clone();
                if s != SendState::Queued {
                    if self.outcomes.len() >= OUTCOMES_MAX {
                        self.outcomes.pop_front();
                    }
                    self.outcomes.push_back((id.into(), s));
                }
            }
        }
    }

    /// A received message. Dropped when it is off our topics or already seen (by hash:
    /// upstream suppresses duplicates only for minutes). Returns whether it was queued.
    pub fn receive(&mut self, m: Msg) -> bool {
        if !m.topic.starts_with(TOPIC_PREFIX) || !self.seen.insert(m.hash.clone()) {
            return false;
        }
        self.seen_order.push_back(m.hash.clone());
        if self.seen_order.len() > SEEN_MAX {
            if let Some(old) = self.seen_order.pop_front() {
                self.seen.remove(&old);
            }
        }
        if self.inbox.len() >= INBOX_MAX {
            self.inbox.pop_front(); // the UI is not polling: keep the newest
        }
        if self.net_in.len() >= NET_MAX {
            self.net_in.pop_front();
        }
        self.net_in.push_back(m.clone());
        self.inbox.push_back(m);
        true
    }

    /// The messages the forum has not read yet.
    pub fn take_net_in(&mut self) -> Vec<Msg> {
        self.net_in.drain(..).collect()
    }

    pub fn take_outcomes(&mut self) -> Vec<(String, SendState)> {
        self.outcomes.drain(..).collect()
    }

    /// Link facts for the Network page.
    #[must_use]
    pub fn info(&self) -> Value {
        json!({ "link": format!("{:?}", self.stage), "connection": self.connection, "preset": self.preset,
                "link_error": self.link_error, "send_error": self.send_error })
    }

    /// The `poll` reply: link state, our send states, and the messages since the last poll.
    /// Sends in a final state are reported once, then forgotten.
    pub fn poll_json(&mut self) -> String {
        let sends: Vec<Value> = self
            .sends
            .iter()
            .map(|(id, s)| match s {
                SendState::Error(e) => json!({ "id": id, "state": "error", "error": e }),
                s => json!({ "id": id, "state": format!("{s:?}").to_lowercase() }),
            })
            .collect();
        self.sends.retain(|(_, s)| s.rank() < 2);
        let messages: Vec<Value> = self
            .inbox
            .drain(..)
            .map(|m| json!({ "hash": m.hash, "topic": m.topic, "text": m.text(), "source": m.source, "ts": m.ts }))
            .collect();
        json!({
            "ok": true,
            "link": format!("{:?}", self.stage),
            "connection": self.connection,
            "preset": self.preset,
            "topic": DEFAULT_TOPIC,
            "link_error": self.link_error,
            "send_error": self.send_error,
            "sends": sends,
            "messages": messages,
        })
        .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(hash: &str, topic: &str) -> Msg {
        Msg { hash: hash.into(), topic: topic.into(), payload: b"hi".to_vec(), source: "live".into(), ts: 1 }
    }

    fn ready(now: Instant) -> State {
        let mut s = State::default();
        s.begin("");
        for step in [Step::Create, Step::Start] {
            assert_eq!(s.next_step(now), Some(step));
            s.done(step, Ok(()), now);
        }
        s.node_started(true, "");
        assert_eq!(s.next_step(now), Some(Step::Subscribe));
        s.done(Step::Subscribe, Ok(()), now);
        s
    }

    #[test]
    fn config_is_plain_delivery_with_mix_preferred() {
        let v: Value = serde_json::from_str(&delivery_cfg(PRESET)).unwrap();
        assert_eq!(v["preset"], "logos.dev");
        assert_eq!(v["entryLayer"], "messaging");
        assert_eq!(v["messagingOverrides"]["anonymityLevel"], "Preferred");
    }

    #[test]
    fn idle_until_begin_then_walks_to_ready() {
        let now = Instant::now();
        let mut s = State::default();
        assert_eq!(s.next_step(now), None);
        let s2 = ready(now);
        assert_eq!(s2.stage(), Stage::Ready);
        assert_eq!(s2.next_step(now), None);
        s.begin("");
        assert_eq!(s.preset(), PRESET);
    }

    #[test]
    fn preset_changes_only_while_down() {
        let now = Instant::now();
        let mut s = State::default();
        s.begin("logos.test");
        assert_eq!(s.preset(), "logos.test");
        s.done(Step::Create, Ok(()), now);
        s.begin("logos.dev");
        assert_eq!(s.preset(), "logos.test");
    }

    #[test]
    fn failure_waits_then_retries_and_lost_node_restarts() {
        let now = Instant::now();
        let mut s = State::default();
        s.begin("");
        s.done(Step::Create, Err("createNode: boom".into()), now);
        assert_eq!(s.next_step(now), None);
        assert_eq!(s.next_step(now + RETRY_AFTER), Some(Step::Create));
        let mut s = ready(now);
        s.done(Step::Subscribe, Err("subscribe: Context not initialized".into()), now);
        assert_eq!(s.stage(), Stage::Down);
    }

    #[test]
    fn node_started_mid_start_is_not_overwritten_and_starting_times_out() {
        let now = Instant::now();
        let mut s = State::default();
        s.begin("");
        s.done(Step::Create, Ok(()), now);
        s.node_started(true, ""); // lands before start() returns
        s.done(Step::Start, Ok(()), now);
        assert_eq!(s.stage(), Stage::Started);
        let mut s = State::default();
        s.begin("");
        s.done(Step::Create, Ok(()), now);
        s.done(Step::Start, Ok(()), now);
        assert_eq!(s.next_step(now), None);
        assert_eq!(s.next_step(now + STARTING_TIMEOUT), Some(Step::Start));
    }

    #[test]
    fn failed_node_started_records_error_and_moves_on() {
        let mut s = State::default();
        s.node_started(false, "already running");
        assert_eq!(s.stage(), Stage::Started);
        assert!(s.poll_json().contains("nodeStarted: already running"));
    }

    #[test]
    fn send_checks() {
        let now = Instant::now();
        let s = ready(now);
        assert!(s.check_send(DEFAULT_TOPIC, "x").is_ok());
        assert!(s.check_send("/other/1/x", "x").unwrap_err().contains("invalid"));
        assert!(s.check_send(DEFAULT_TOPIC, "").unwrap_err().contains("invalid"));
        assert!(State::default().check_send(DEFAULT_TOPIC, "x").unwrap_err().contains("offline"));
    }

    #[test]
    fn send_events_route_by_id_never_go_back_and_report_once() {
        let mut s = State::default();
        s.track_send("a");
        s.send_event("zzz", SendState::Sent); // not ours
        s.send_event("a", SendState::Propagated);
        s.send_event("a", SendState::Queued); // late, ignored
        let v: Value = serde_json::from_str(&s.poll_json()).unwrap();
        assert_eq!(v["sends"][0]["state"], "propagated");
        s.send_event("a", SendState::Error("no peers".into()));
        let v: Value = serde_json::from_str(&s.poll_json()).unwrap();
        assert_eq!(v["sends"][0]["state"], "error");
        assert!(v["send_error"].as_str().unwrap().contains("no peers"));
        let v: Value = serde_json::from_str(&s.poll_json()).unwrap();
        assert_eq!(v["sends"].as_array().unwrap().len(), 0);
        s.track_send("b");
        s.send_event("b", SendState::Sent);
        let v: Value = serde_json::from_str(&s.poll_json()).unwrap();
        assert!(v["send_error"].is_null());
    }

    #[test]
    fn inbox_filters_topic_dedupes_and_drains() {
        let mut s = State::default();
        assert!(s.receive(msg("h1", DEFAULT_TOPIC)));
        assert!(!s.receive(msg("h1", DEFAULT_TOPIC)));
        assert!(!s.receive(msg("h2", "/chat/1/x")));
        assert!(s.receive(msg("h3", "/cairn/1/b7/proto")));
        let v: Value = serde_json::from_str(&s.poll_json()).unwrap();
        assert_eq!(v["messages"].as_array().unwrap().len(), 2);
        let v: Value = serde_json::from_str(&s.poll_json()).unwrap();
        assert_eq!(v["messages"].as_array().unwrap().len(), 0);
        assert!(!s.receive(msg("h1", DEFAULT_TOPIC))); // still remembered after the drain
    }

    #[test]
    fn inbox_keeps_the_newest_when_full() {
        let mut s = State::default();
        for i in 0..INBOX_MAX + 5 {
            s.receive(msg(&format!("h{i}"), DEFAULT_TOPIC));
        }
        let v: Value = serde_json::from_str(&s.poll_json()).unwrap();
        let m = v["messages"].as_array().unwrap();
        assert_eq!(m.len(), INBOX_MAX);
        assert_eq!(m[0]["hash"], "h5");
    }
}
