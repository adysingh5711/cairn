//! Store catch-up rules: query building, page parsing and the bounded paging loop.
//! No IO: the caller passes `fetch`, which runs one Store query. Reuses jzaki/forum-sample-app's
//! `fetchHistory` request shape (`src/delivery_module_transport.cpp`) and adds paging.

use crate::Msg;
use serde_json::{json, Value};

/// The logos.dev preset's entry nodes (logos_delivery `networks_config.nim`, `LogosDevConf.entryNodes`).
/// Tried in order, until one answers. Settings will override them later (architecture 6.2).
pub const STORE_PEERS: [&str; 6] = [
    "/dns4/delivery-01.do-ams3.logos.dev.status.im/tcp/30303/p2p/16Uiu2HAmTUbnxLGT9JvV6mu9oPyDjqHK4Phs1VDJNUgESgNSkuby",
    "/dns4/delivery-02.do-ams3.logos.dev.status.im/tcp/30303/p2p/16Uiu2HAmMK7PYygBtKUQ8EHp7EfaD3bCEsJrkFooK8RQ2PVpJprH",
    "/dns4/delivery-01.gc-us-central1-a.logos.dev.status.im/tcp/30303/p2p/16Uiu2HAm4S1JYkuzDKLKQvwgAhZKs9otxXqt8SCGtB4hoJP1S397",
    "/dns4/delivery-02.gc-us-central1-a.logos.dev.status.im/tcp/30303/p2p/16Uiu2HAm8Y9kgBNtjxvCnf1X6gnZJW5EGE4UwwCL3CCm55TwqBiH",
    "/dns4/delivery-01.ac-cn-hongkong-c.logos.dev.status.im/tcp/30303/p2p/16Uiu2HAm8YokiNun9BkeA1ZRmhLbtNUvcwRr64F69tYj9fkGyuEP",
    "/dns4/delivery-02.ac-cn-hongkong-c.logos.dev.status.im/tcp/30303/p2p/16Uiu2HAkvwhGHKNry6LACrB8TmEFoCJKEX29XR5dDUzk3UT3UNSE",
];
/// Messages per page (`paginationLimit`), and the most pages for one query: at most 500 messages.
pub const PAGE_MAX: usize = 100;
pub const PAGES_MAX: usize = 5;
/// Per-query timeout handed to Delivery.
pub const QUERY_TIMEOUT_MS: i64 = 10_000;
/// A query looks back at most this far (architecture 6.2: capped at 48 h).
pub const SPAN_MAX_MS: i64 = 48 * 3600 * 1000;

/// One `StoreQueryRequest`. `since_ms` is in ms, the wire wants ns. Oldest first.
#[must_use]
pub fn request(topic: &str, since_ms: i64, cursor: Option<&str>, page: usize) -> String {
    let mut q = json!({
        "requestId": "cairn-store",
        "includeData": true,
        "paginationForward": true,
        "contentTopics": [topic],
        "timeStart": since_ms.max(0).saturating_mul(1_000_000),
        "paginationLimit": page,
    });
    if let Some(c) = cursor {
        q["paginationCursor"] = c.into();
    }
    q.to_string()
}

/// `since_ms` raised to `now_ms - SPAN_MAX_MS` when older.
#[must_use]
pub fn clamp_since(since_ms: i64, now_ms: i64) -> i64 {
    since_ms.max(now_ms - SPAN_MAX_MS)
}

#[derive(Debug)]
pub struct Page {
    pub msgs: Vec<Msg>,
    pub cursor: Option<String>,
}

fn b64(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut acc, mut n) = (vec![], 0u32, 0);
    for c in s.bytes().filter(|c| *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        acc = acc << 6 | u32::from(v);
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((acc >> n) as u8);
            acc &= (1 << n) - 1;
        }
    }
    Some(out)
}

/// One `StoreQueryResponseHex`. Anything but status 200 is an error. Entries without data are skipped.
pub fn parse_page(v: &Value) -> Result<Page, String> {
    let code = v["statusCode"].as_u64().unwrap_or(0);
    if code != 200 {
        return Err(format!("store status {code}: {}", v["statusDesc"].as_str().unwrap_or("no reply")));
    }
    let msgs = v["messages"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|e| {
                    let m = &e["message"];
                    Some(Msg {
                        hash: e["messageHash"].as_str()?.into(),
                        topic: m["contentTopic"].as_str()?.into(),
                        text: String::from_utf8_lossy(&b64(m["payload"].as_str()?)?).into_owned(),
                        source: "store".into(),
                        ts: m["timestamp"].as_i64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let cursor = v["paginationCursor"].as_str().filter(|c| !c.is_empty()).map(String::from);
    Ok(Page { msgs, cursor })
}

#[derive(Debug)]
pub struct Run {
    pub msgs: Vec<Msg>,
    pub pages: usize,
    /// More was available than `limit` or `PAGES_MAX` allowed.
    pub truncated: bool,
}

/// Pages through one peer's answer: at most `limit` messages (capped at `PAGE_MAX * PAGES_MAX`) and
/// `PAGES_MAX` pages. `fetch` gets the request JSON and returns the response JSON. An error on the
/// first page is the peer's failure. After a first page, an error ends the run with what we have.
pub fn run(
    topic: &str,
    since_ms: i64,
    limit: usize,
    mut fetch: impl FnMut(&str) -> Result<Value, String>,
) -> Result<Run, String> {
    let limit = limit.clamp(1, PAGE_MAX * PAGES_MAX);
    let (mut msgs, mut cursor, mut pages) = (Vec::<Msg>::new(), None::<String>, 0);
    loop {
        let r = fetch(&request(topic, since_ms, cursor.as_deref(), (limit - msgs.len()).min(PAGE_MAX)))
            .and_then(|v| parse_page(&v));
        let page = match r {
            Ok(p) => p,
            Err(e) if pages == 0 => return Err(e),
            Err(_) => return Ok(Run { msgs, pages, truncated: true }),
        };
        pages += 1;
        msgs.extend(page.msgs);
        cursor = page.cursor;
        if msgs.len() >= limit || cursor.is_none() || pages >= PAGES_MAX {
            let truncated = cursor.is_some();
            msgs.truncate(limit);
            return Ok(Run { msgs, pages, truncated });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "/cairn/1/b0/proto";

    // "hi" is "aGk=" in base64.
    fn page(n: usize, cursor: Option<&str>) -> Value {
        let msgs: Vec<Value> = (0..n)
            .map(|i| json!({ "messageHash": format!("0x{i}"), "message": { "payload": "aGk=", "contentTopic": T, "timestamp": 7 } }))
            .collect();
        json!({ "statusCode": 200, "messages": msgs, "paginationCursor": cursor })
    }

    #[test]
    fn request_has_ns_range_topic_and_cursor() {
        let v: Value = serde_json::from_str(&request(T, 1500, Some("0xab"), 100)).unwrap();
        assert_eq!(v["timeStart"], 1_500_000_000i64);
        assert_eq!(v["contentTopics"][0], T);
        assert_eq!(v["paginationCursor"], "0xab");
        assert_eq!(v["paginationLimit"], 100);
        assert!(serde_json::from_str::<Value>(&request(T, 0, None, 1)).unwrap().get("paginationCursor").is_none());
    }

    #[test]
    fn since_is_capped_at_48_hours() {
        assert_eq!(clamp_since(0, SPAN_MAX_MS + 5), 5);
        assert_eq!(clamp_since(100, SPAN_MAX_MS + 5), 100);
    }

    #[test]
    fn page_decodes_payload_and_marks_source() {
        let p = parse_page(&page(2, Some("0xc"))).unwrap();
        assert_eq!((p.msgs.len(), p.cursor.as_deref()), (2, Some("0xc")));
        assert_eq!((p.msgs[0].text.as_str(), p.msgs[0].source.as_str(), p.msgs[0].ts), ("hi", "store", 7));
        assert_eq!(b64("aGVsbG8gd29ybGQ").unwrap(), b"hello world");
        assert!(parse_page(&json!({ "statusCode": 503, "statusDesc": "busy" })).unwrap_err().contains("busy"));
    }

    #[test]
    fn stops_at_the_last_page() {
        let mut pages = vec![page(2, None), page(3, Some("0xc"))]; // popped from the end: 3 then 2
        let r = run(T, 0, 50, |_| Ok(pages.pop().unwrap())).unwrap();
        assert_eq!((r.msgs.len(), r.pages, r.truncated), (5, 2, false));
    }

    #[test]
    fn follows_cursors_and_caps_pages_and_limit() {
        let mut calls = vec![];
        let r = run(T, 0, 10_000, |q| {
            calls.push(q.to_string());
            Ok(page(100, Some("0xc")))
        })
        .unwrap();
        assert_eq!((r.msgs.len(), r.pages, r.truncated), (500, PAGES_MAX, true));
        assert!(!calls[0].contains("paginationCursor") && calls[1].contains("paginationCursor"));
        // limit smaller than a page: one short page request, truncated result
        let r = run(T, 0, 30, |q| {
            assert!(q.contains("\"paginationLimit\":30"));
            Ok(page(30, Some("0xc")))
        })
        .unwrap();
        assert_eq!((r.msgs.len(), r.pages), (30, 1));
    }

    #[test]
    fn first_page_error_fails_later_error_keeps_what_we_have() {
        assert!(run(T, 0, 10, |_| Err("dial".into())).is_err());
        let mut n = 0;
        let r = run(T, 0, 500, |_| {
            n += 1;
            if n == 1 { Ok(page(4, Some("0xc"))) } else { Err("timeout".into()) }
        })
        .unwrap();
        assert_eq!((r.msgs.len(), r.pages, r.truncated), (4, 1, true));
    }
}
