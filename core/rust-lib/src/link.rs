//! Delivery link glue: moves bytes between `cairn_logic` and Delivery. All rules live in the
//! logic crate. Adapted from Pukaar's `create_and_listen`, `delivered`, `flush` and `advance`.

use cairn_logic::store::{self, STORE_PEERS};
use cairn_logic::{delivery_cfg, err_json, SendState, Stage, State, Step, DEFAULT_TOPIC, TOPIC_PREFIX};
use serde_json::json;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn shared() -> MutexGuard<'static, State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// One Delivery step. Never runs in `on_context_ready`: the host authorises our calls to
/// delivery_module only after that returns. `start` and `poll` call this, so the UI's polling is the clock.
pub(crate) fn tick() {
    let (step, preset) = {
        let s = shared();
        (s.next_step(Instant::now()), s.preset().to_string())
    };
    let Some(step) = step else { return };
    // The lock is not held over the call, so event threads never wait on Delivery.
    let r = match step {
        Step::Create => io::create(&delivery_cfg(&preset)),
        Step::Start => io::start(),
        Step::Subscribe => io::subscribe(DEFAULT_TOPIC),
    };
    shared().done(step, r, Instant::now());
}

pub fn info() -> serde_json::Value {
    shared().info()
}

pub fn start(preset: &str) -> String {
    shared().begin(preset);
    tick();
    shared().poll_json()
}

pub fn poll() -> String {
    tick();
    shared().poll_json()
}

pub fn send_test(topic: &str, text: &str) -> String {
    tick();
    // The lock stays held over send() so a messageSent that beats our return waits for track_send.
    let mut s = shared();
    if let Err(e) = s.check_send(topic, text) {
        return e;
    }
    match io::send(topic, text.as_bytes()) {
        Ok(id) => {
            s.track_send(&id);
            json!({ "ok": true, "request_id": id }).to_string()
        }
        Err(e) => err_json("internal", &e),
    }
}

/// All store queries of one call stop starting new Delivery calls after this long.
const STORE_BUDGET: Duration = Duration::from_secs(40);

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Asks the Store peers (in order, first to answer wins) for messages on `topic` since `since_ms`
/// (at most 71 h back), at most `limit`. `allow` is asked before each page. Err lists why each peer failed.
fn store_fetch(
    topic: &str,
    since_ms: i64,
    limit: i64,
    mut allow: impl FnMut() -> bool,
) -> Result<(&'static str, store::Run), Vec<serde_json::Value>> {
    let since = store::clamp_since(since_ms, now_ms());
    let t0 = Instant::now();
    let mut tried = vec![];
    for peer in STORE_PEERS {
        let r = store::run(topic, since, limit.max(1) as usize, |q| {
            if t0.elapsed() > STORE_BUDGET || !allow() {
                return Err("budget used up".into());
            }
            io::store_query(q, peer)
        });
        match r {
            Ok(run) => return Ok((peer, run)),
            Err(e) => tried.push(json!({ "peer": peer, "error": e })),
        }
    }
    Err(tried)
}

/// Catch-up: asks the Store peers (in order, first to answer wins) for messages on `topic` since
/// `since_ms`, at most `limit`. They land in the `poll` queue as `source: "store"`, deduped by hash.
pub fn store_query(topic: &str, since_ms: i64, limit: i64) -> String {
    tick();
    if !topic.starts_with(TOPIC_PREFIX) {
        return err_json("invalid", &format!("topic must start with {TOPIC_PREFIX}"));
    }
    let stage = shared().stage();
    if stage != Stage::Ready {
        return err_json("offline", &format!("link is {stage:?}"));
    }
    match store_fetch(topic, since_ms, limit, || true) {
        Ok((peer, run)) => {
            let fetched = run.msgs.len();
            let mut s = shared();
            let queued = run.msgs.into_iter().filter(|m| s.receive(m.clone())).count();
            json!({ "ok": true, "peer": peer, "pages": run.pages, "fetched": fetched,
                "queued": queued, "truncated": run.truncated, "tried": [] })
            .to_string()
        }
        Err(tried) => json!({ "ok": false, "error": { "code": "store", "message": "no Store peer answered" }, "tried": tried }).to_string(),
    }
}

/// The real Delivery link, as the forum's glue (`net.rs`) sees it.
pub struct Live;

impl crate::net::Wirelink for Live {
    fn ready(&mut self) -> bool {
        shared().stage() == Stage::Ready
    }
    fn subscribe(&mut self, topic: &str) -> Result<(), String> {
        io::subscribe(topic)
    }
    fn send(&mut self, topic: &str, bytes: &[u8]) -> Result<String, String> {
        // Held over send() so a messageSent that beats our return waits for track_send.
        let mut s = shared();
        s.check_len(topic, bytes.len())?;
        let id = io::send(topic, bytes)?;
        s.track_send(&id);
        Ok(id)
    }
    fn take_in(&mut self) -> Vec<cairn_logic::Msg> {
        shared().take_net_in()
    }
    fn take_outcomes(&mut self) -> Vec<(String, SendState)> {
        shared().take_outcomes()
    }
    fn store(&mut self, topic: &str, since_ms: i64) -> Result<Vec<cairn_logic::Msg>, String> {
        match store_fetch(topic, since_ms, 500, || true) {
            Ok((_, run)) => Ok(run.msgs),
            Err(tried) => Err(tried.first().and_then(|t| t["error"].as_str()).unwrap_or("no Store peer answered").to_string()),
        }
    }
    fn info(&mut self) -> serde_json::Value {
        shared().info()
    }
    fn blob_put(&mut self, bytes: Vec<u8>) -> u64 {
        crate::store_blob::submit_put(bytes)
    }
    fn blob_get(&mut self, r: &cairn_logic::snapshot::SnapshotRef) -> u64 {
        crate::store_blob::submit_get(r.clone())
    }
    fn blob_done(&mut self) -> Vec<(u64, crate::store_blob::Done)> {
        crate::store_blob::take_done()
    }
    fn blob_progress(&mut self) -> (u32, u32) {
        crate::store_blob::progress()
    }
}

#[cfg(test)]
mod io {
    pub fn store_query(_: &str, _: &str) -> Result<serde_json::Value, String> {
        Err("no Delivery under cargo test".into())
    }
    pub fn create(_: &str) -> Result<(), String> {
        Err("no Delivery under cargo test".into())
    }
    pub fn start() -> Result<(), String> {
        Err("no Delivery under cargo test".into())
    }
    pub fn subscribe(_: &str) -> Result<(), String> {
        Err("no Delivery under cargo test".into())
    }
    pub fn send(_: &str, _: &[u8]) -> Result<String, String> {
        Err("no Delivery under cargo test".into())
    }
}

#[cfg(not(test))]
mod io {
    use super::*;
    use cairn_logic::{Msg, DELIVERY_TIMEOUT};
    use serde_json::Value;
    use crate::delivery_module::DeliveryModuleClient as D;
    use crate::modules;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Delivery methods answer `{"success", "value", "error"}`, so a refusal ("context not
    /// initialized") arrives as `Ok`: fold it into the error it is. Returns `value`.
    fn delivered(method: &str, r: Result<Value, logos_rust_sdk::LogosError>) -> Result<Value, String> {
        let v = r.map_err(|e| format!("{method}: {e}"))?;
        match v.get("success") {
            Some(Value::Bool(false)) => Err(format!(
                "{method}: {}",
                v.get("error").and_then(Value::as_str).unwrap_or("refused")
            )),
            _ => Ok(v.get("value").cloned().unwrap_or(Value::Null)),
        }
    }

    /// For idempotent steps: Delivery is shared and long-lived, so "already initialized"
    /// means the state we wanted holds.
    fn delivered_once(method: &str, r: Result<Value, logos_rust_sdk::LogosError>) -> Result<(), String> {
        delivered(method, r).map(drop).or_else(|e| e.contains("already ").then_some(()).ok_or(e))
    }

    /// Run `handle` on every `decode`d event from `sub`, on a thread of its own.
    fn listen<T: 'static>(
        sub: Result<logos_rust_sdk::EventSubscription, logos_rust_sdk::LogosError>,
        decode: fn(&logos_rust_sdk::EventData) -> Option<T>,
        handle: fn(T),
    ) -> Result<(), String> {
        let sub = sub.map_err(|e| format!("subscribe: {e}"))?;
        std::thread::spawn(move || sub.filter_map(|ev| decode(&ev)).for_each(handle));
        Ok(())
    }

    /// Set once our listeners exist: the SDK re-arms them when Delivery's host restarts, so a
    /// later bring-up only redoes createNode (a second set would handle every message twice).
    static LISTENING: AtomicBool = AtomicBool::new(false);

    // ponytail: if a later listen fails after an earlier one worked, the retry adds one duplicate
    // listener (harmless: every handler here is idempotent); split the step if that matters.
    pub fn create(cfg: &str) -> Result<(), String> {
        delivered_once(
            "createNode",
            modules().delivery_module.create_node_with_timeout(cfg, DELIVERY_TIMEOUT),
        )?;
        if LISTENING.load(Ordering::Relaxed) {
            return Ok(());
        }
        listen(modules().delivery_module.on_node_started(), D::decode_node_started, |ev| {
            shared().node_started(ev.success, &ev.message)
        })?;
        listen(modules().delivery_module.on_connection_state_changed(), D::decode_connection_state_changed, |ev| {
            shared().connection_changed(&ev.connection_status)
        })?;
        listen(modules().delivery_module.on_message_received(), D::decode_message_received, |m| {
            shared().receive(Msg {
                hash: m.message_hash,
                topic: m.content_topic,
                payload: m.payload.clone(),
                source: m.source,
                ts: m.timestamp,
            });
        })?;
        // Delivery 0.4: events are keyed by message hash, there is no messageQueued, and a refused send()
        // gets no event at all (the outbox retries those itself, see `net.rs`).
        listen(modules().delivery_module.on_message_propagated(), D::decode_message_propagated, |m| {
            shared().send_event(&m.message_hash, SendState::Propagated)
        })?;
        listen(modules().delivery_module.on_message_sent(), D::decode_message_sent, |m| {
            shared().send_event(&m.message_hash, SendState::Sent)
        })?;
        listen(modules().delivery_module.on_message_error(), D::decode_message_error, |m| {
            // The kind (NotPropagated, NotStored) rides in the text, as it does on a refused send:
            // `sync::classify_send_error` reads both.
            let e = if m.error.contains(&m.kind) { m.error } else { format!("{} ({})", m.error, m.kind) };
            shared().send_event(&m.message_hash, SendState::Error(e))
        })?;
        LISTENING.store(true, Ordering::Relaxed);
        Ok(())
    }

    pub fn start() -> Result<(), String> {
        delivered_once("start", modules().delivery_module.start_with_timeout(DELIVERY_TIMEOUT))
    }

    pub fn subscribe(topic: &str) -> Result<(), String> {
        delivered_once(
            "subscribe",
            modules().delivery_module.subscribe_with_timeout(topic, DELIVERY_TIMEOUT),
        )
    }

    /// One Store query against `peer`. Returns the response JSON (`StoreQueryResponseHex`).
    pub fn store_query(query: &str, peer: &str) -> Result<Value, String> {
        let t = cairn_logic::store::QUERY_TIMEOUT_MS;
        let v = delivered(
            "storeQuery",
            modules().delivery_module.store_query_with_timeout(
                query,
                peer,
                t,
                DELIVERY_TIMEOUT + Duration::from_millis(t as u64),
            ),
        )?;
        match v {
            Value::String(s) => serde_json::from_str(&s).map_err(|e| format!("storeQuery: bad reply: {e}")),
            v => Ok(v),
        }
    }

    /// Returns the message hash (Delivery 0.4: `send` answers the hash, and send events carry it).
    pub fn send(topic: &str, payload: &[u8]) -> Result<String, String> {
        let v = delivered("send", modules().delivery_module.send_with_timeout(topic, payload, DELIVERY_TIMEOUT))?;
        match v {
            Value::String(s) => Ok(s),
            Value::Null => Err("send: no message hash".into()),
            other => Ok(other.to_string()),
        }
    }
}
