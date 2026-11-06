//! Logos glue for Cairn. The trait below IS the module's API: the builder
//! derives the .lidl from it. Rules live in `./logic` (cairn_logic, testable without Nix);
//! `link.rs` only moves bytes between that crate and Delivery.

mod link;

pub trait CairnCoreModule: Send + 'static {
    /// Returns `pong`.
    fn ping(&mut self) -> String;
    /// Returns the crate version, which equals `metadata.json`.
    fn version(&mut self) -> String;
    /// Wants the Delivery link up and takes one bring-up step. `preset` is a network name, or empty
    /// for the default. Answers the `poll` shape at once. Later steps run in `poll`.
    fn start(&mut self, preset: String) -> String;
    /// Sends `text` on `topic` (it must start with `/cairn/1/`). Returns `{"ok":true,"request_id":R}`,
    /// or an error with code `invalid`, `offline` or `internal`. The send states show in `poll`.
    fn send_test(&mut self, topic: String, text: String) -> String;
    /// Catch-up from the Store peers: messages on `topic` sent since `since_ms` (Unix ms, looks back at
    /// most 48 h), at most `limit` (at most 500, paged by 100). They arrive in `poll` as `source: "store"`.
    /// Returns `{"ok":true,"peer","pages","fetched","queued","truncated","tried":[]}`, or an error with
    /// code `invalid`, `offline` or `store` (no peer answered; `tried` says why).
    fn store_query(&mut self, topic: String, since_ms: i64, limit: i64) -> String;
    /// Link state, our send states and the messages received since the last poll (the queue is drained).
    /// `{"ok":true,"link","connection","preset","topic","link_error","send_error","sends":[],"messages":[]}`.
    fn poll(&mut self) -> String;

    // RustModuleContext comes from the generated scaffold, so unit tests skip it.
    #[cfg(not(test))]
    fn on_context_ready(&mut self, _ctx: &RustModuleContext) {}
}

// The builder writes the scaffold here: install, RustModuleContext, modules(), emitters.
// It does not exist in a plain `cargo test`, which tests the impl below.
#[cfg(not(test))]
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/generated/provider_gen.rs"));

#[derive(Default)]
struct Cairn;

impl CairnCoreModule for Cairn {
    fn ping(&mut self) -> String {
        "pong".into()
    }

    fn version(&mut self) -> String {
        env!("CARGO_PKG_VERSION").into()
    }

    fn start(&mut self, preset: String) -> String {
        link::start(&preset)
    }

    fn send_test(&mut self, topic: String, text: String) -> String {
        link::send_test(&topic, &text)
    }

    fn poll(&mut self) -> String {
        link::poll()
    }

    fn store_query(&mut self, topic: String, since_ms: i64, limit: i64) -> String {
        link::store_query(&topic, since_ms, limit)
    }
}

#[cfg(not(test))]
#[no_mangle]
pub extern "Rust" fn logos_module_install() {
    logos_install!(Cairn);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_and_version() {
        let mut c = Cairn;
        assert_eq!(c.ping(), "pong");
        assert_eq!(c.version(), "0.0.1");
    }

    // One test: the link state is a process-wide static.
    #[test]
    fn glue_reports_link_down_and_refuses_sends_without_delivery() {
        let mut c = Cairn;
        let v: serde_json::Value = serde_json::from_str(&c.poll()).unwrap();
        assert_eq!(v["link"], "Down");
        let v: serde_json::Value = serde_json::from_str(&c.start(String::new())).unwrap();
        assert_eq!(v["preset"], "logos.dev");
        assert!(v["link_error"].as_str().unwrap().contains("no Delivery"));
        let r = c.send_test("/cairn/1/b0/proto".into(), "hi".into());
        assert!(r.contains("offline"), "{r}");
        assert!(c.send_test("/x/1/y".into(), "hi".into()).contains("invalid"));
    }
}
