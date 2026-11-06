//! Logos Storage as a blob store, for the late-joiner snapshot layer (architecture 2.3, 6.2).
//! Adapted from Pukaar's `storage.rs` (same raw-SDK path, same call shapes). Storage is an accelerator:
//! nothing in the Delivery path waits for it. Every call here runs on a worker thread (`spawn_*`) and
//! the UI or a script reads the outcome with `storage_status`.
//!
//! Facts it relies on (storage_module 3.0.2, file based):
//! - `uploadUrl` and `downloadToUrl` take file paths and answer through `storageUploadDone` and
//!   `storageDownloadDone`. Each transfer writes or reads one temp file.
//! - The CID covers the file name. The file is named by the sha256 of its bytes, so equal bytes give
//!   an equal CID. The CID is a locator: the caller's sha256 is the integrity check (`download`).
//! - The first call starts the node (`init`, `start`), up to 120 s cold. `init` rewrites
//!   `$HOME/.logos_storage/config.json`, so `keep_file` puts the old content back.
//! - Own data dir per profile and listen port 0: two nodes on one data dir cannot both start.
//!   `CAIRN_STORAGE_CFG` (a JSON object) overrides keys of the node config (tests: `bootstrap-node`, `nat`).
//! - Not built (ponytail): Pukaar's `reseed` (re-upload after the node came up on another data dir).
//!   Add it when snapshots must survive a shared-module restart on a different dir.

use cairn_logic::event::sha256;
use logos_rust_sdk::EventData;
#[cfg(not(test))]
use logos_rust_sdk::PluginProxy;
/// `cargo test` has no module host to link against (as in `link.rs`), and even the drop glue of the
/// SDK proxy needs it, so tests get an empty stand-in.
#[cfg(test)]
struct PluginProxy;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MODULE: &str = "storage_module";
/// A plain call (not `init` or `start`) answers fast or not at all.
const CALL: Duration = Duration::from_secs(10);
/// `init` and `start` on a cold start.
const START: Duration = Duration::from_secs(120);
/// From the call to the `...Done` event, for an upload.
const TRANSFER: Duration = Duration::from_secs(60);
/// The same for a download. Seen on logos.dev: 16 to 78 s. A download cancelled at 60 s left a node with
/// the manifest only (it then announces a blob it cannot serve), so the limit sits well above that.
const DOWNLOAD: Duration = Duration::from_secs(120);
/// A read from the own store (`local=true`) answers fast or not at all.
const LOCAL: Duration = Duration::from_secs(20);
const GRACE: Duration = Duration::from_secs(1);
const CHUNK: u64 = 65536;
const MAX_EVENTS: usize = 64;
/// The biggest blob we upload or accept (a day's snapshot, or an image of at most 2 MiB).
pub const MAX_BLOB: usize = 8 << 20;
/// Finished and running jobs that `storage_status` lists.
const MAX_JOBS: usize = 16;

/// The `storageUploadDone` and `storageDownloadDone` events that arrived, oldest first.
#[derive(Default)]
struct Events {
    queue: Mutex<Vec<(&'static str, Value)>>,
    arrived: Condvar,
}

impl Events {
    fn push(&self, kind: &'static str, payload: Value) {
        let mut q = self.queue.lock().unwrap();
        if q.len() >= MAX_EVENTS {
            q.remove(0);
        }
        q.push((kind, payload));
        self.arrived.notify_all();
    }

    fn clear(&self, kind: &str) {
        self.queue.lock().unwrap().retain(|(k, _)| *k != kind);
    }

    /// The first `kind` event for session `sid`. An empty `sid`, or an event without one, matches any.
    fn wait(&self, kind: &str, sid: &str, limit: Duration) -> Result<Value, String> {
        let end = Instant::now() + limit;
        let mut q = self.queue.lock().unwrap();
        loop {
            let hit = q.iter().position(|(k, v)| {
                *k == kind && (sid.is_empty() || v["sessionId"].as_str().is_none_or(|s| s == sid))
            });
            if let Some(i) = hit {
                return Ok(q.remove(i).1);
            }
            let left = end
                .checked_duration_since(Instant::now())
                .ok_or("timed out waiting for Storage")?;
            q = self.arrived.wait_timeout(q, left).unwrap().0;
        }
    }
}

/// `Events::wait`; on a timeout cancel the session (a download goes on inside Storage otherwise) and
/// wait a moment for the `...Done` event that the cancel brings, so it cannot answer the next transfer.
fn wait_or_cancel(p: &PluginProxy, ev: &Events, kind: &str, sid: &str, limit: Duration) -> Result<Value, String> {
    ev.wait(kind, sid, limit).inspect_err(|_| {
        if !sid.is_empty() {
            let m = if kind == "upload" { "uploadCancel" } else { "downloadCancel" };
            let _ = call(p, m, json!([sid]), CALL);
            let _ = ev.wait(kind, sid, GRACE);
        }
    })
}

/// The payload of a Storage event: one JSON string (LIDL: `payload: tstr`), or already an object.
fn payload(ev: &EventData) -> Option<Value> {
    let first = ev.data.as_array().and_then(|a| a.first()).unwrap_or(&ev.data);
    match first {
        Value::String(s) => serde_json::from_str(s).ok(),
        Value::Object(_) => Some(first.clone()),
        _ => None,
    }
}

/// `{"success", "value", "error"}` is the answer of a `result` method. Anything else is the value.
fn value_of(v: Value) -> Result<Value, String> {
    match v.get("success") {
        Some(Value::Bool(false)) => Err(v["error"].as_str().unwrap_or("refused").to_string()),
        Some(_) => Ok(v.get("value").cloned().unwrap_or(Value::Null)),
        None => Ok(v),
    }
}

fn truthy(v: &Value) -> bool {
    matches!(v, Value::Bool(true)) || matches!(v.get("value"), Some(Value::Bool(true)))
}

/// The one place that calls the module.
#[cfg(not(test))]
fn raw(p: &PluginProxy, method: &str, args: &Value, limit: Duration) -> Result<Value, String> {
    p.call_json_with_timeout(method, args, limit).map_err(|e| format!("{method}: {e}"))
}
#[cfg(test)]
fn raw(_: &PluginProxy, _: &str, _: &Value, _: Duration) -> Result<Value, String> {
    Err("no Storage under cargo test".into())
}

fn call(p: &PluginProxy, method: &str, args: Value, limit: Duration) -> Result<Value, String> {
    let r = raw(p, method, &args, limit)?;
    value_of(r).map_err(|e| format!("{method}: {e}"))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The config of this node: `base` (what the module loaded) with its own data dir, a free listen port
/// and no REST or metrics server, then the keys of `over` (`CAIRN_STORAGE_CFG`).
fn node_config(mut base: Value, data_dir: &Path, over: Option<&str>) -> Result<Value, String> {
    let o = base.as_object_mut().ok_or("loadConfigOrDefault: not an object")?;
    o.insert("data-dir".into(), json!(data_dir.to_string_lossy()));
    o.insert("listen-port".into(), json!(0));
    o.remove("api-bindaddr");
    o.remove("metrics");
    if let Some(over) = over {
        let over: Value = serde_json::from_str(over).map_err(|e| format!("CAIRN_STORAGE_CFG: {e}"))?;
        for (k, v) in over.as_object().into_iter().flatten() {
            o.insert(k.clone(), v.clone());
        }
    }
    Ok(base)
}

/// Run `f`, then put `path` back as it was before: the old bytes, or no file if there was none.
/// ponytail: no lock, so a write by another process inside `f` is lost. Add a lock if that shows up.
fn keep_file<T>(path: &Path, f: impl FnOnce() -> T) -> T {
    let old = std::fs::read(path).ok();
    let r = f();
    match old {
        Some(b) => {
            let _ = std::fs::write(path, b);
        }
        None => {
            let _ = std::fs::remove_file(path);
        }
    }
    r
}

fn user_config_file() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty())?;
    Some(PathBuf::from(home).join(".logos_storage").join("config.json"))
}

const RETRY_FIRST: Duration = Duration::from_secs(5);
const RETRY_MAX: Duration = Duration::from_secs(60);

/// The wait after a failed start: 5 s, then twice the last one, at most 60 s.
fn next_wait(last: Option<Duration>) -> Duration {
    last.map_or(RETRY_FIRST, |w| (w * 2).min(RETRY_MAX))
}

/// `(ready, error)` of the Storage node. One static: the node is one per module. Never takes the node lock.
static STATUS: Mutex<(bool, Option<String>)> = Mutex::new((false, None));

pub fn status() -> (bool, Option<String>) {
    STATUS.lock().unwrap().clone()
}

fn note_bring_up(r: &Result<(), String>) {
    *STATUS.lock().unwrap() = (r.is_ok(), r.as_ref().err().cloned());
}

/// The proxy and the events. The subscriptions are made once; a failed start is retried without new
/// listener threads, after `hold` (the last error and the time of the next try).
struct Client {
    proxy: PluginProxy,
    events: Arc<Events>,
    ready: bool,
    hold: Option<(Instant, String)>,
    wait: Option<Duration>,
}

#[cfg(test)]
impl Client {
    fn subscribe() -> Result<Client, String> {
        Err("no Storage under cargo test".into())
    }
}

#[cfg(not(test))]
impl Client {
    fn subscribe() -> Result<Client, String> {
        use logos_rust_sdk::LogosModuleSDK;
        let mut proxy = LogosModuleSDK::new().plugin(MODULE);
        let events = Arc::new(Events::default());
        for (name, kind) in [("storageUploadDone", "upload"), ("storageDownloadDone", "download")] {
            let sub = proxy.on(name).map_err(|e| format!("subscribe {name}: {e}"))?;
            let events = events.clone();
            std::thread::spawn(move || {
                for ev in sub {
                    if let Some(v) = payload(&ev) {
                        events.push(kind, v);
                    }
                }
            });
        }
        Ok(Client { proxy, events, ready: false, hold: None, wait: None })
    }
}

impl Client {
    /// Load the config, `init`, `start`, and wait until the node runs. `init` refuses a second call and
    /// the module is shared with other modules, so "already" is not a failure.
    fn bring_up(&mut self, data_dir: &Path) -> Result<(), String> {
        let p = &self.proxy;
        let base = match call(p, "loadConfigOrDefault", json!([]), CALL)? {
            Value::String(s) => serde_json::from_str(&s).map_err(|e| format!("loadConfigOrDefault: {e}"))?,
            v => v,
        };
        let data = data_dir.join("storage");
        std::fs::create_dir_all(&data).map_err(|e| format!("{}: {e}", data.display()))?;
        let cfg = node_config(base, &data, std::env::var("CAIRN_STORAGE_CFG").ok().filter(|v| !v.trim().is_empty()).as_deref())?;
        // A refused `init` answers a bare `false` and writes the reason only to its log. The node may
        // also be set up by another module, so go on to `start`, which then reports the failure.
        let run = || call(p, "init", json!([cfg.to_string()]), START);
        let init = match user_config_file() {
            Some(f) => keep_file(&f, run),
            None => run(),
        };
        let note = match init {
            Ok(v) if !matches!(v, Value::Bool(false)) => String::new(),
            Err(e) if e.contains("already") => String::new(),
            Ok(_) => format!("init was refused (see the storage_module log; data dir {})", data.display()),
            Err(e) => e,
        };
        let why = |m: &str| if note.is_empty() { m.to_string() } else { format!("{m}: {note}") };
        if matches!(call(p, "start", json!([]), START)?, Value::Bool(false)) {
            return Err(why("storage start was refused"));
        }
        let end = Instant::now() + START;
        while !truthy(
            &raw(p, "isRunning", &json!([]), CALL)?,
        ) {
            if Instant::now() > end {
                return Err(why("the Storage node did not start"));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        self.ready = true;
        Ok(())
    }
}

pub struct Blobs {
    /// The module data dir of this profile: `storage-tmp` holds the temp files, `storage` the node data.
    dir: PathBuf,
    seq: AtomicU64,
    /// Held for a whole transfer: one at a time, as `uploadUrl` needs.
    node: Mutex<Option<Client>>,
}

impl Blobs {
    pub fn new(dir: PathBuf) -> Blobs {
        Blobs { dir, seq: AtomicU64::new(0), node: Mutex::new(None) }
    }

    fn with_node<T>(&self, f: impl FnOnce(&PluginProxy, &Events) -> Result<T, String>) -> Result<T, String> {
        let mut guard = self.node.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(Client::subscribe()?);
        }
        let node = guard.as_mut().expect("set above");
        if !node.ready {
            if let Some((at, err)) = &node.hold {
                if Instant::now() < *at {
                    return Err(err.clone());
                }
            }
            let up = node.bring_up(&self.dir);
            note_bring_up(&up);
            if let Err(e) = up {
                let wait = next_wait(node.wait);
                node.wait = Some(wait);
                let e = format!("{e} (next try in {} s)", wait.as_secs());
                node.hold = Some((Instant::now() + wait, e.clone()));
                note_bring_up(&Err(e.clone()));
                return Err(e);
            }
            node.wait = None;
        }
        f(&node.proxy, &node.events)
    }

    fn temp_dir(&self) -> Result<PathBuf, String> {
        let dir = self.dir.join("storage-tmp");
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(dir)
    }

    /// Upload `bytes` (at most `MAX_BLOB`) as a file named by their sha256. Returns the CID.
    pub fn upload(&self, bytes: &[u8]) -> Result<String, String> {
        if bytes.is_empty() || bytes.len() > MAX_BLOB {
            return Err(format!("blob of {} bytes: must be 1..={MAX_BLOB}", bytes.len()));
        }
        self.with_node(|p, ev| {
            let path = self.temp_dir()?.join(hex(&sha256(bytes)));
            std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            ev.clear("upload");
            let r = call(p, "uploadUrl", json!([path.to_string_lossy(), CHUNK, true]), CALL).and_then(|sid| {
                let done = wait_or_cancel(p, ev, "upload", sid.as_str().unwrap_or(""), TRANSFER)?;
                match (done["success"].as_bool(), done["cid"].as_str()) {
                    (Some(true), Some(cid)) | (None, Some(cid)) => Ok(cid.to_string()),
                    _ => Err(format!("upload: {}", done["error"].as_str().unwrap_or("no CID in the answer"))),
                }
            });
            let _ = std::fs::remove_file(&path);
            r
        })
    }

    /// One `downloadToUrl` into `path`, answered through `storageDownloadDone`. `local` reads the own
    /// store only. A timeout cancels the session (`wait_or_cancel`).
    fn fetch_to(p: &PluginProxy, ev: &Events, cid: &str, path: &Path, local: bool, limit: Duration) -> Result<(), String> {
        ev.clear("download");
        let sid = call(
            p,
            "downloadToUrl",
            // the call itself can wait for a provider to be found (seen: > 10 s on a fresh node)
            json!([cid, path.to_string_lossy(), local, CHUNK, false, true]),
            limit,
        )?;
        let sid = sid.as_str().unwrap_or("");
        let done = wait_or_cancel(p, ev, "download", if sid.is_empty() { cid } else { sid }, limit)?;
        if done["success"].as_bool() == Some(false) {
            return Err(format!("download {cid}: {}", done["error"].as_str().unwrap_or("failed")));
        }
        Ok(())
    }

    /// Fetch `cid` into memory. With `want`, the sha256 of the bytes must match it (a snapshot pointer
    /// carries it). The size is checked before the bytes are read. A checked download then makes sure
    /// this node holds the data block (`hold`), so that it is a real provider.
    pub fn download(&self, cid: &str, want: Option<[u8; 32]>) -> Result<Vec<u8>, String> {
        let path = self.temp_dir()?.join(format!(
            "down-{}-{}",
            std::process::id(),
            self.seq.fetch_add(1, Ordering::Relaxed)
        ));
        let r = self.with_node(|p, ev| {
            Self::fetch_to(p, ev, cid, &path, false, DOWNLOAD)?;
            let len = std::fs::metadata(&path).map_err(|e| format!("download {cid}: {e}"))?.len();
            if len == 0 || len > MAX_BLOB as u64 {
                return Err(format!("download {cid}: {len} bytes, must be 1..={MAX_BLOB}"));
            }
            std::fs::read(&path).map_err(|e| format!("download {cid}: {e}"))
        });
        let _ = std::fs::remove_file(&path);
        let bytes = r?;
        match want {
            Some(w) if sha256(&bytes) != w => Err(format!("download {cid}: sha256 mismatch")),
            Some(_) => {
                // The bytes are right whatever happens here, so a failure only means "not a provider".
                if let Err(e) = self.hold(cid, &bytes) {
                    eprintln!("store_blob: {cid} downloaded but not held: {e}");
                }
                Ok(bytes)
            }
            None => Ok(bytes),
        }
    }

    /// Prove that this node holds the data block of `cid` (the bytes are checked): read it back with
    /// `local=true`. `exists` and `getAdvertise` are not proof, they answer for the manifest alone. If the
    /// read fails, upload the same bytes again (same file name, so the same CID).
    /// ponytail: this is Storage 3.0.2 behaviour seen in docs/m0-findings.md. If the re-upload also fails,
    /// the node is no provider and only the first uploader serves the blob.
    fn hold(&self, cid: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self.temp_dir()?.join(format!("hold-{}", self.seq.fetch_add(1, Ordering::Relaxed)));
        let r = self.with_node(|p, ev| Self::fetch_to(p, ev, cid, &path, true, LOCAL));
        let _ = std::fs::remove_file(&path);
        if r.is_ok() {
            return Ok(());
        }
        let again = self.upload(bytes)?;
        if again == cid {
            Ok(())
        } else {
            Err(format!("re-upload gave CID {again}, not {cid}"))
        }
    }
}

// ---- jobs: the trait's test methods answer at once and a worker thread does the Storage call ----

static DIR: OnceLock<PathBuf> = OnceLock::new();
static JOBS: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static JOB_SEQ: AtomicU64 = AtomicU64::new(1);

/// The module data dir. Set once from `on_context_ready`. Without it every job fails with a clear error.
pub fn set_dir(d: &Path) {
    let _ = DIR.set(d.to_path_buf());
}

fn blobs() -> Result<&'static Blobs, String> {
    static B: OnceLock<Blobs> = OnceLock::new();
    let d = DIR.get().ok_or("module data dir not known yet")?;
    Ok(B.get_or_init(|| Blobs::new(d.clone())))
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Run `work` on a thread of its own; returns the job id. The job shows in `status_json`.
fn spawn_job(kind: &'static str, work: impl FnOnce(&Blobs) -> Result<Value, String> + Send + 'static) -> u64 {
    let id = JOB_SEQ.fetch_add(1, Ordering::Relaxed);
    {
        let mut j = JOBS.lock().unwrap();
        if j.len() >= MAX_JOBS {
            j.remove(0);
        }
        j.push(json!({ "id": id, "kind": kind, "state": "pending", "started_ms": now_ms() }));
    }
    std::thread::spawn(move || {
        let t0 = Instant::now();
        let r = blobs().and_then(work);
        let mut j = JOBS.lock().unwrap();
        if let Some(e) = j.iter_mut().find(|e| e["id"] == id) {
            e["elapsed_ms"] = json!(t0.elapsed().as_millis() as u64);
            match r {
                Ok(v) => {
                    e["state"] = json!("done");
                    e["result"] = v;
                }
                Err(m) => {
                    e["state"] = json!("error");
                    e["error"] = json!(m);
                }
            }
        }
    });
    id
}

/// The end of a `submit_*` call, read with `take_done`.
pub enum Done {
    /// The CID.
    Put(Result<String, String>),
    /// The bytes, already checked against the sha256 given to `submit_get`.
    Get(Result<Vec<u8>, String>),
}

static DONE: Mutex<Vec<(u64, Done)>> = Mutex::new(Vec::new());
/// Past this many unread results the oldest goes (the caller keeps one transfer of each kind in flight).
const MAX_DONE: usize = 16;

fn submit(work: impl FnOnce(&Blobs) -> Done + Send + 'static, fail: fn(String) -> Done) -> u64 {
    let id = JOB_SEQ.fetch_add(1, Ordering::Relaxed);
    std::thread::spawn(move || {
        let d = match blobs() {
            Ok(b) => work(b),
            Err(e) => fail(e),
        };
        let mut q = DONE.lock().unwrap_or_else(|e| e.into_inner());
        if q.len() >= MAX_DONE {
            q.remove(0);
        }
        q.push((id, d));
    });
    id
}

/// Upload on a worker thread; the CID (or the error) comes back through `take_done`.
pub fn submit_put(bytes: Vec<u8>) -> u64 {
    submit(move |b| Done::Put(b.upload(&bytes)), |e| Done::Put(Err(e)))
}

/// Download `cid` on a worker thread, checked against `want`.
pub fn submit_get(cid: String, want: [u8; 32]) -> u64 {
    submit(move |b| Done::Get(b.download(&cid, Some(want))), |e| Done::Get(Err(e)))
}

pub fn take_done() -> Vec<(u64, Done)> {
    std::mem::take(&mut *DONE.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn put_test(text: &str) -> u64 {
    let text = text.as_bytes().to_vec();
    spawn_job("put", move |b| {
        let cid = b.upload(&text)?;
        Ok(json!({ "cid": cid, "sha256": hex(&sha256(&text)), "bytes": text.len() }))
    })
}

pub fn get_test(cid: &str) -> u64 {
    let cid = cid.to_string();
    spawn_job("get", move |b| {
        let bytes = b.download(&cid, None)?;
        Ok(json!({ "cid": cid, "sha256": hex(&sha256(&bytes)), "bytes": bytes.len(),
            "text": String::from_utf8_lossy(&bytes) }))
    })
}

/// `{"ok":true,"node":{"ready","error"},"max_blob":N,"jobs":[{id,kind,state,result|error,elapsed_ms}]}`.
/// Cheap: it never touches the Storage module, so a missing or slow Storage cannot stall it.
pub fn status_json() -> Value {
    let (ready, error) = status();
    json!({ "ok": true, "node": { "ready": ready, "error": error }, "max_blob": MAX_BLOB,
        "jobs": *JOBS.lock().unwrap() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Value {
        json!({"config-version": 3, "data-dir": "/home/u/.logos_storage/data", "listen-port": 8070, "api-bindaddr": "127.0.0.1", "metrics": true, "nat": "auto"})
    }

    #[test]
    fn config_gets_own_data_dir_and_env_wins() {
        let c = node_config(base(), Path::new("/m/a/storage"), None).unwrap();
        assert_eq!((c["data-dir"].as_str(), c["listen-port"].as_u64()), (Some("/m/a/storage"), Some(0)));
        assert!(c.get("api-bindaddr").is_none() && c.get("metrics").is_none());
        let c = node_config(base(), Path::new("/m/s"), Some(r#"{"nat":"extip:1.2.3.4"}"#)).unwrap();
        assert_eq!(c["nat"], "extip:1.2.3.4");
        assert!(node_config(base(), Path::new("/m/s"), Some("{")).unwrap_err().starts_with("CAIRN_STORAGE_CFG"));
    }

    #[test]
    fn wait_grows_to_one_minute() {
        let w: Vec<u64> = std::iter::successors(Some(next_wait(None)), |w| Some(next_wait(Some(*w))))
            .take(6)
            .map(|d| d.as_secs())
            .collect();
        assert_eq!(w, [5, 10, 20, 40, 60, 60]);
    }

    #[test]
    fn size_is_bounded_before_any_call_and_status_answers_without_storage() {
        let b = Blobs::new(std::env::temp_dir().join("cairn-store-blob-test"));
        assert!(b.upload(&[]).unwrap_err().contains("must be"));
        assert!(b.upload(&vec![0; MAX_BLOB + 1]).unwrap_err().contains("must be"));
        let s = status_json();
        assert_eq!(s["ok"], true);
        assert_eq!(s["node"]["ready"], false);
    }

    #[test]
    fn a_job_without_a_data_dir_ends_in_error_not_a_hang() {
        let id = put_test("x");
        for _ in 0..50 {
            let s = status_json();
            let j = s["jobs"].as_array().unwrap().iter().find(|j| j["id"] == id).unwrap().clone();
            if j["state"] != "pending" {
                assert_eq!(j["state"], "error");
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("job still pending");
    }
}
