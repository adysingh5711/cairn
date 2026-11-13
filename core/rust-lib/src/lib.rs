//! Logos glue for Cairn. The trait below IS the module's API: the builder
//! derives the .lidl from it. Rules live in `./logic` (cairn_logic, testable without Nix);
//! `link.rs` only moves bytes between that crate and Delivery.

mod forum;
mod link;
mod net;
mod store_blob;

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

    // ---- forum (local operations; the network glue comes later). Every method returns JSON. ----
    // Errors use the `{"ok":false,"error":{code,message}}` shape: `invalid`, `not_found`, `busy`, `internal`.
    // `who` is `{"mode":"uid"|"alias"|"anonymous","name":"..","show_uid":bool}`. Ids are 64 hex characters.
    // Posting answers at once with `{"local_id","state":"mining"}`; proof-of-work runs on a worker thread
    // and the post shows in the views when it is done (watch `outbox_list`).

    /// `{"ok":true,"accounts":[{id,name,policy,epoch,created}]}`. Never seeds.
    fn accounts_list(&mut self) -> String;
    /// `policy`: `never`, `per_board`, `per_thread` or `time:<days>`. Returns `{"ok":true,"account":{..}}`.
    fn account_create(&mut self, name: String, policy: String) -> String;
    /// A new identity for later posts. Returns `{"ok":true,"account":{..}}`.
    fn account_rotate(&mut self, id: String) -> String;
    /// Returns `{"ok":true,"blob":"cairn-acct-1:..."}`. The password has at least 8 characters.
    fn backup_export(&mut self, password: String) -> String;
    /// Merges the accounts of a backup. Returns `{"ok":true,"imported":N,"accounts":[..]}`.
    fn backup_import(&mut self, blob: String, password: String) -> String;
    /// Optional passphrase lock for the seed file (off by default). Each answers `{"ok":true,"locked":bool,"has_lock":bool}`.
    /// While locked, `accounts_list`, `account_*`, `backup_*` and every post, edit or retract fail with code `locked`.
    /// A wrong passphrase fails with `wrong_passphrase` and leaves the file as it was. At least 8 characters to set.
    /// Seals `accounts.json`. The app stays open until `lock_now` or a restart.
    fn lock_set(&mut self, passphrase: String) -> String;
    /// Back to the plain file. Also opens a locked app.
    fn lock_clear(&mut self, passphrase: String) -> String;
    /// Opens a locked app. `changes` reports `locked`, so a UI can show an unlock screen.
    fn unlock(&mut self, passphrase: String) -> String;
    /// Locks now: seeds and passphrase leave memory. Needs a passphrase to be set.
    fn lock_now(&mut self) -> String;
    /// `{"ok":true,"boards":[{id,name,description,min_pow,threads,created_ms,last_ms,unread}]}`, most active first.
    /// `unread` is the number of unread posts in the board (see `mark_read`).
    fn boards_list(&mut self) -> String;
    /// Signed by the account's key; the creator is the board's moderator. Returns `{"ok":true,"local_id","state"}`; the board appears when mined.
    fn board_create(&mut self, account: String, name: String, description: String) -> String;
    /// `{"ok":true,"board":{id,name,description,min_pow,creator,mods,created_ms,last_ms},"threads":[{id,title,author,preview,replies,created_ms,last_ms,retracted,muted,mod_hidden,state,mine,unread,new}]}`.
    /// `board` also has `unread` (posts). A thread's `unread` is its unread replies (not by this device, not hidden, newer
    /// than its read mark); `new` is true when it was never opened and its first post is unread. Own posts never count.
    fn board_view(&mut self, board: String) -> String;
    /// `{"ok":true,"board":{id,name},"thread":{id,title,post,last_ms,reply_count},"replies":[{post,parent,parent_missing,depth}]}`.
    /// `first_unread` is the id of the first unread post in reading order (the first post, then the replies), or null.
    /// A post is `{id,author:{kind,label,key?,fingerprint?,name?},hlc,ms,text,edited,retracted,mod_hidden,muted,state,mine}`. `mine` is true for posts this device authored, anonymous ones too.
    fn thread_view(&mut self, thread: String) -> String;
    /// Read state, kept on this device in `read.json`. `kind` is `thread` or `board`: the thread (or every post of the board)
    /// counts as read up to its newest post now. Marks only move forward. Returns `{"ok":true}`; `changes` lists `boards`,
    /// `board:<id>` and `thread:<id>` (every thread of the board) when a mark moved. Errors: `invalid`, `not_found`.
    fn mark_read(&mut self, kind: String, id: String) -> String;
    /// Local search over what the reader can see: thread titles and post text (not retracted, mod-hidden or muted).
    /// Case-insensitive; every word must match and the last one by prefix. Best first, at most 50; `board` may be empty for all.
    /// `{"ok":true,"results":[{kind:"thread"|"post",board,thread,post,snippet:{text,matches:[[start,end]..]},author,ms}]}`.
    /// `matches` are UTF-16 offsets into `snippet.text`; `author` is the label readers see (never a key); for a thread, `post` is its first post.
    fn search(&mut self, query: String, board: String) -> String;
    /// `draft_id` (may be empty) is the outbox key: the same one twice makes one post, and the draft under it is cleared.
    fn thread_create(&mut self, account: String, board: String, title: String, text: String, who: String, draft_id: String) -> String;
    /// `parent` is a reply id, or empty to answer the thread. `draft_id` as in `thread_create`.
    fn reply_create(&mut self, account: String, board: String, thread: String, parent: String, text: String, who: String, draft_id: String) -> String;
    /// New text for one of the account's own, non-anonymous posts (`target` is the post id, in `board`).
    fn edit(&mut self, account: String, board: String, target: String, text: String) -> String;
    fn retract(&mut self, account: String, board: String, target: String) -> String;
    /// Hides every post of this author key (64 hex, from a post's `author.key`). Local only.
    fn mute(&mut self, key: String) -> String;
    /// Takes a key off the local mute list (not an error if it was not there). Views change: see `changes`.
    fn unmute(&mut self, key: String) -> String;
    /// `{"ok":true,"mutes":[{key,fingerprint,label}]}`: `label` is `uid ab12..` or `Name (ab12..)` when a post of the key shows a name.
    fn mutes_list(&mut self) -> String;
    /// `{"ok":true,"prefs":{theme,reduce_motion,last_modes,rail_collapsed,history_node}}`. `history_node` (default false) makes this node
    /// download and keep every announced Storage snapshot (docs/history-node.md). `theme`: `dark`, `light` or `system`
    /// (the default); `last_modes` maps a board id to `uid`, `alias` or `anonymous`. Kept in `prefs.json`.
    fn prefs_get(&mut self) -> String;
    /// `patch` is a JSON object with any of those keys: only those change, unknown keys are ignored, a bad value
    /// is `invalid`. In `last_modes` an empty mode removes the board. Returns `{"ok":true,"prefs":{..}}`; `changes` lists `prefs`.
    fn prefs_set(&mut self, patch: String) -> String;
    /// What readers will see for the next post: `{"ok":true,"kind":"uid"|"alias"|"anonymous","label","fingerprint"|null,
    /// "rotates":"per_board"|"per_thread"|"never"|"time"|null,"note_key"}`. `who_mode` is a `who` object, or `uid`,
    /// `alias`, `anonymous`; `board` may be empty for a new board. `fingerprint` and `rotates` are null when no key is
    /// shown (anonymous, or a name without the id). `note_key`: `anonymous`, `alias`, `uid_<rotates>`, `alias_uid_<rotates>`.
    fn identity_preview(&mut self, account: String, board: String, who_mode: String) -> String;
    fn draft_save(&mut self, key: String, title: String, text: String) -> String;
    /// `{"ok":true,"drafts":[{key,title,text,at}]}`.
    fn drafts_list(&mut self) -> String;
    /// `{"ok":true,"entries":[{key,kind,state,title,text,attempts,error,retry_at,refused,board,thread,parent,id,created}]}` (`board`, `thread`, `parent`: ids or null).
    /// `state`: `mining`, `queued`, `sending`, `sent` or `failed`.
    fn outbox_list(&mut self) -> String;
    fn outbox_retry(&mut self, key: String) -> String;
    /// A failed or mining entry goes back to a draft.
    fn outbox_edit(&mut self, key: String) -> String;
    /// Throws away an unsent entry for good: `failed` (refused or not) or `mining`, or `sending` for longer than the
    /// resend window. A `sent` or `queued` one is `invalid`. The local copy of a refused board, thread or reply goes too.
    fn outbox_discard(&mut self, key: String) -> String;

    /// The Network page: `{"ok":true,"link","connection","preset","link_error","send_error","peers":null,"topics":[],
    /// "boards","last_seen" (Unix ms),"outbox_pending","counters":{sent,deferred,received,received_store,suppressed,
    /// dropped:{key,board,global,intake,bad_sig,bad_pow,malformed,wrong_topic,full}},"store_error","net_error",
    /// "snapshot_state" (`idle`, `waiting`, `uploading`, `downloading`, `fetching`, `imported`, `failed`),"snapshot_error",
    /// "snapshots":{history_node,refs,published,imported_refs,imported_events,rejected}}`.
    fn network_status(&mut self) -> String;

    /// What changed since `since_rev` (a `rev` from an earlier answer; empty means never). Cheap: no view is built,
    /// so a UI can poll it and refetch only what is dirty. Drives the same loop as the other reads.
    /// Also `"locked"` and `"has_lock"`: `locked` is true while the seed file is sealed and not opened.
    /// `{"ok":true,"rev":N,"dirty":["boards","board:<id>","thread:<id>","outbox","accounts","network","drafts","prefs"]}`.
    /// A rev that is unknown or older than the last 256 changes lists everything, with `board:*` and `thread:*`
    /// for every board and thread view.
    fn changes(&mut self, since_rev: String) -> String;

    // ---- Storage (late-joiner snapshots). Delivery never waits for it: these answer at once. ----

    /// `{"ok":true,"node":{"ready","error"},"max_blob","jobs":[{id,kind:"put"|"get",state:"pending"|"done"|"error",
    /// elapsed_ms,result:{cid,sha256,bytes[,text]}|error}]}`. Never calls Storage, so a missing or slow one cannot stall it.
    fn storage_status(&mut self) -> String;
    /// Uploads `text` to Storage on a worker thread (the first call also starts the node, up to 120 s).
    /// Returns `{"ok":true,"job":N}`; the outcome shows in `storage_status`.
    fn storage_put_test(&mut self, text: String) -> String;
    /// Downloads `cid` on a worker thread. Returns `{"ok":true,"job":N}`; the bytes' sha256 and text show in `storage_status`.
    fn storage_get_test(&mut self, cid: String) -> String;

    // RustModuleContext comes from the generated scaffold, so unit tests skip it.
    #[cfg(not(test))]
    fn on_context_ready(&mut self, _ctx: &RustModuleContext) {}
}

// The builder writes the scaffold here: install, RustModuleContext, modules(), emitters.
// It does not exist in a plain `cargo test`, which tests the impl below.
#[cfg(not(test))]
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/generated/provider_gen.rs"));

/// Every module method runs inside this. A Rust panic that unwinds out of the cdylib aborts the
/// Basecamp host, so it becomes an `internal` error reply instead. (The forum lock tolerates a poisoned
/// mutex, so the next call works.)
fn guard(f: impl FnOnce() -> String) -> String {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .unwrap_or_else(|_| cairn_logic::err_json("internal", "an internal error was caught, the call did not run to the end"))
}

/// The forum sits behind one lock (`Shared`); mining workers hold a clone of it.
#[derive(Default)]
struct Cairn {
    f: forum::Shared,
}

impl CairnCoreModule for Cairn {
    // Same file layout and resume rules as Pukaar: state lives in the per-instance persistence dir.
    #[cfg(not(test))]
    fn on_context_ready(&mut self, ctx: &RustModuleContext) {
        let _ = guard(|| {
            store_blob::set_dir(std::path::Path::new(&ctx.instance_persistence_path));
            forum::install(&self.f, std::path::Path::new(&ctx.instance_persistence_path), forum::PROD);
            String::new()
        });
    }

    fn ping(&mut self) -> String {
        guard(|| {
            #[cfg(test)]
            if tests::PANIC_IN_PING.get() {
                panic!("deliberate");
            }
            "pong".into()
        })
    }

    fn version(&mut self) -> String {
        guard(|| {
            env!("CARGO_PKG_VERSION").into()
        })
    }

    fn start(&mut self, preset: String) -> String {
        guard(|| {
            let r = link::start(&preset);
            net::tick(&self.f);
            r
        })
    }

    fn send_test(&mut self, topic: String, text: String) -> String {
        guard(|| {
            link::send_test(&topic, &text)
        })
    }

    fn poll(&mut self) -> String {
        guard(|| {
            net::tick(&self.f);
            link::poll()
        })
    }

    fn store_query(&mut self, topic: String, since_ms: i64, limit: i64) -> String {
        guard(|| {
            link::store_query(&topic, since_ms, limit)
        })
    }

    fn accounts_list(&mut self) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.accounts_list())
        })
    }
    fn account_create(&mut self, name: String, policy: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.account_create(&name, &policy))
        })
    }
    fn account_rotate(&mut self, id: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.account_rotate(&id))
        })
    }
    fn backup_export(&mut self, password: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.backup_export(&password))
        })
    }
    fn backup_import(&mut self, blob: String, password: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.backup_import(&blob, &password))
        })
    }
    fn lock_set(&mut self, passphrase: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.lock_set(&passphrase))
        })
    }
    fn lock_clear(&mut self, passphrase: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.lock_clear(&passphrase))
        })
    }
    fn unlock(&mut self, passphrase: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.unlock(&passphrase))
        })
    }
    fn lock_now(&mut self) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.lock_now())
        })
    }
    fn boards_list(&mut self) -> String {
        guard(|| {
            net::tick(&self.f);
            forum::call(&self.f, |f| f.boards_list())
        })
    }
    fn board_create(&mut self, account: String, name: String, description: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.board_create(&account, &name, &description))
        })
    }
    fn board_view(&mut self, board: String) -> String {
        guard(|| {
            net::tick(&self.f);
            forum::call(&self.f, |f| f.board_view(&board))
        })
    }
    fn thread_view(&mut self, thread: String) -> String {
        guard(|| {
            net::tick(&self.f);
            forum::call(&self.f, |f| f.thread_view(&thread))
        })
    }
    fn mark_read(&mut self, kind: String, id: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.mark_read(&kind, &id))
        })
    }
    fn search(&mut self, query: String, board: String) -> String {
        guard(|| {
            net::tick(&self.f);
            forum::call(&self.f, |f| f.search(&query, &board))
        })
    }
    fn thread_create(&mut self, account: String, board: String, title: String, text: String, who: String, draft_id: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.thread_create(&account, &board, &title, &text, &who, &draft_id))
        })
    }
    fn reply_create(&mut self, account: String, board: String, thread: String, parent: String, text: String, who: String, draft_id: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.reply_create(&account, &board, &thread, &parent, &text, &who, &draft_id))
        })
    }
    fn edit(&mut self, account: String, board: String, target: String, text: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.edit(&account, &board, &target, &text))
        })
    }
    fn retract(&mut self, account: String, board: String, target: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.retract(&account, &board, &target))
        })
    }
    fn mute(&mut self, key: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.mute(&key))
        })
    }
    fn unmute(&mut self, key: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.unmute(&key))
        })
    }
    fn mutes_list(&mut self) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.mutes_list())
        })
    }
    fn prefs_get(&mut self) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.prefs_get())
        })
    }
    fn prefs_set(&mut self, patch: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.prefs_set(&patch))
        })
    }
    fn identity_preview(&mut self, account: String, board: String, who_mode: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.identity_preview(&account, &board, &who_mode))
        })
    }
    fn draft_save(&mut self, key: String, title: String, text: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.draft_save(&key, &title, &text))
        })
    }
    fn drafts_list(&mut self) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.drafts_list())
        })
    }
    fn outbox_list(&mut self) -> String {
        guard(|| {
            net::tick(&self.f);
            forum::call(&self.f, |f| f.outbox_list())
        })
    }
    fn outbox_retry(&mut self, key: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.outbox_retry(&key))
        })
    }
    fn outbox_edit(&mut self, key: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.outbox_edit(&key))
        })
    }
    fn outbox_discard(&mut self, key: String) -> String {
        guard(|| {
            forum::call(&self.f, |f| f.outbox_discard(&key))
        })
    }
    fn changes(&mut self, since_rev: String) -> String {
        guard(|| {
            net::tick(&self.f);
            let link = link::info().to_string();
            forum::call(&self.f, |f| f.changes(&since_rev, &link))
        })
    }
    fn network_status(&mut self) -> String {
        guard(|| {
            net::tick(&self.f);
            let info = link::info();
            forum::call(&self.f, |f| f.network_status(info))
        })
    }
    fn storage_status(&mut self) -> String {
        guard(|| store_blob::status_json().to_string())
    }
    fn storage_put_test(&mut self, text: String) -> String {
        guard(|| serde_json::json!({ "ok": true, "job": store_blob::put_test(&text) }).to_string())
    }
    fn storage_get_test(&mut self, cid: String) -> String {
        guard(|| serde_json::json!({ "ok": true, "job": store_blob::get_test(&cid) }).to_string())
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

    thread_local! {
        // Per thread, so `ping_and_version` on another test thread never sees it.
        pub(crate) static PANIC_IN_PING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    #[test]
    fn a_panic_in_a_module_method_becomes_an_internal_error_reply() {
        let mut c = Cairn::default();
        PANIC_IN_PING.set(true);
        let r = c.ping();
        PANIC_IN_PING.set(false);
        let v: serde_json::Value = serde_json::from_str(&r).unwrap();
        assert_eq!((v["ok"].as_bool(), v["error"]["code"].as_str()), (Some(false), Some("internal")), "{r}");
        assert_eq!(c.ping(), "pong"); // the module goes on
        // a panic while the forum lock is held poisons it; the next call still works
        let f = c.f.clone();
        let r = guard(|| forum::call(&f, |_| panic!("inside the lock")));
        assert!(r.contains("internal"), "{r}");
        assert!(c.accounts_list().contains("\"ok\":true") || c.accounts_list().contains("not ready"));
    }

    #[test]
    fn ping_and_version() {
        let mut c = Cairn::default();
        assert_eq!(c.ping(), "pong");
        assert_eq!(c.version(), "0.0.1");
    }

    // One test: the link state is a process-wide static.
    #[test]
    fn glue_reports_link_down_and_refuses_sends_without_delivery() {
        let mut c = Cairn::default();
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
