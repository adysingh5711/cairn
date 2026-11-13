.pragma library
// The ONE place that talks to cairn_core (pattern from Pukaar's send/decode/call).
// `bridge` is the host's `logos` object, passed in because a library script cannot see it.
function send(bridge, method, args, done) {
    if (!bridge || !bridge.callModule)
        done("error: no logos bridge (run inside Basecamp or logos-standalone-app)")
    else if (bridge.callModuleAsync)
        bridge.callModuleAsync("cairn_core", method, args, done)
    else
        done(bridge.callModule("cairn_core", method, args))
}
// Replies may be JSON, double-encoded, or a bare string. Bridge failures ({"error": ...}) become "error: ...".
function decode(v) {
    try { v = JSON.parse(v) } catch (e) {}
    if (typeof v === "string") { try { v = JSON.parse(v) } catch (e) {} }
    if (v && typeof v.error === "string") return "error: " + v.error + (v.message ? ": " + v.message : "")
    return v
}
function call(bridge, method, args, done) { send(bridge, method, args, function (raw) { done(decode(raw)) }) }

// Typed wrappers: one per core method (core/rust-lib/src/lib.rs). `done(result)` gets the decoded reply:
// an object with ok:true, or {ok:false, error:{code, message}}, or a string "error: ..." when the bridge itself failed.
// `who` is {mode:"uid"|"alias"|"anonymous", name, show_uid}; `draftId` may be "".
function ping(b, done) { call(b, "ping", [], done) }
function version(b, done) { call(b, "version", [], done) }
function start(b, preset, done) { call(b, "start", [preset || ""], done) }
function poll(b, done) { call(b, "poll", [], done) }
function storeQuery(b, topic, sinceMs, limit, done) { call(b, "store_query", [topic, sinceMs, limit], done) }
function accountsList(b, done) { call(b, "accounts_list", [], done) }
function accountCreate(b, name, policy, done) { call(b, "account_create", [name, policy], done) }
function accountRotate(b, id, done) { call(b, "account_rotate", [id], done) }
function backupExport(b, password, done) { call(b, "backup_export", [password], done) }
function backupImport(b, blob, password, done) { call(b, "backup_import", [blob, password], done) }
function boardsList(b, done) { call(b, "boards_list", [], done) }
function boardCreate(b, account, name, description, done) { call(b, "board_create", [account, name, description], done) }
function boardView(b, board, done) { call(b, "board_view", [board], done) }
function threadView(b, thread, done) { call(b, "thread_view", [thread], done) }
function threadCreate(b, account, board, title, text, who, draftId, done) {
    call(b, "thread_create", [account, board, title, text, JSON.stringify(who), draftId || ""], done)
}
function replyCreate(b, account, board, thread, parent, text, who, draftId, done) {
    call(b, "reply_create", [account, board, thread, parent || "", text, JSON.stringify(who), draftId || ""], done)
}
function edit(b, account, board, target, text, done) { call(b, "edit", [account, board, target, text], done) }
function retract(b, account, board, target, done) { call(b, "retract", [account, board, target], done) }
function mute(b, key, done) { call(b, "mute", [key], done) }
function unmute(b, key, done) { call(b, "unmute", [key], done) }
function mutesList(b, done) { call(b, "mutes_list", [], done) }
// Read marks (per device): `kind` is "thread" or "board". Views carry `unread` (and `new` on thread rows, `first_unread` on a thread).
function markRead(b, kind, id, done) { call(b, "mark_read", [kind, id], done) }
// Local search: {ok, results:[{kind:"thread"|"post", board, thread, post, snippet:{text, matches:[[start,end]]}, author, ms}]}; `board` "" for all.
function search(b, query, board, done) { call(b, "search", [query, board || ""], done) }
// `patch` is an object with any of {theme, reduce_motion, last_modes, rail_collapsed}; only those keys change.
function prefsGet(b, done) { call(b, "prefs_get", [], done) }
function prefsSet(b, patch, done) { call(b, "prefs_set", [JSON.stringify(patch)], done) }
// `who` is a who object or "uid"|"alias"|"anonymous"; `board` may be "" for a new board.
function identityPreview(b, account, board, who, done) {
    call(b, "identity_preview", [account, board || "", typeof who === "string" ? who : JSON.stringify(who)], done)
}
function draftSave(b, key, title, text, done) { call(b, "draft_save", [key, title, text], done) }
function draftsList(b, done) { call(b, "drafts_list", [], done) }
function outboxList(b, done) { call(b, "outbox_list", [], done) }
function outboxRetry(b, key, done) { call(b, "outbox_retry", [key], done) }
function outboxEdit(b, key, done) { call(b, "outbox_edit", [key], done) }
function outboxDiscard(b, key, done) { call(b, "outbox_discard", [key], done) }
function networkStatus(b, done) { call(b, "network_status", [], done) }
function changes(b, rev, done) { call(b, "changes", [String(rev || "")], done) }
// Passphrase lock (optional). Every answer is {ok:true, locked, has_lock} or {ok:false, error:{code:"locked"|"wrong_passphrase"|"invalid", message}}.
// The passphrase goes to the core and nowhere else: callers never log it or keep it.
function lockSet(b, passphrase, done) { call(b, "lock_set", [passphrase], done) }
function lockClear(b, passphrase, done) { call(b, "lock_clear", [passphrase], done) }
function unlock(b, passphrase, done) { call(b, "unlock", [passphrase], done) }
function lockNow(b, done) { call(b, "lock_now", [], done) }
