// TEMPORARY, not shipped: a fake `logos` bridge answering the cairn_core calls the shell and pages make. Not a test itself.
// Set the data properties, then Store.tick() once (replies are synchronous) to fill a Store from it.
import QtQuick

QtObject {
    id: fake
    property var calls: []
    property var boards: []
    property var accounts: [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board", epoch: 1, created: 0 }]
    property var outbox: []
    property var drafts: []
    property var threads: []
    property var boardInfo: ({ id: "b1", name: "Rust help", description: "Ask anything about the core.", min_pow: 12 })
    property var net: ({ link: "Ready", connection: "Connected", counters: { received_store: 0 } })
    property var threadData: null              // the thread_view reply body {board, thread, replies}; null: not_found
    property var actionReply: ({ ok: true })   // edit, retract, mute, unmute, outbox_retry, outbox_edit, outbox_discard
    property var createReply: ({ ok: true, local_id: "k1", state: "mining" })
    property var accountReply: null            // null: answers with the account it was asked for
    property string backupPassword: "correct horse"   // the password backup_import accepts
    property var mutes: []                     // mutes_list rows {key, fingerprint, label}
    property var prefs: ({ theme: "system", reduce_motion: false, last_modes: ({}), rail_collapsed: false })
    property var preview: null                 // identity_preview answer; null: a per-board uid key
    property string rev: "2"
    property var dirty: ["boards", "accounts", "outbox", "network", "drafts", "board:*", "thread:*"]

    function callModule() { return "" }
    function last(m) { for (var i = calls.length - 1; i >= 0; i--) if (calls[i].method === m) return calls[i]; return null }
    function callModuleAsync(mod, method, args, cb) {
        calls.push({ method: method, args: args })
        var r = { ok: true }
        if (method === "changes") { r.rev = rev; r.dirty = dirty }
        else if (method === "boards_list") r.boards = boards
        else if (method === "accounts_list") r.accounts = accounts
        else if (method === "outbox_list") r.entries = outbox
        else if (method === "drafts_list") r.drafts = drafts
        else if (method === "mutes_list") r.mutes = mutes
        else if (method === "prefs_get") r.prefs = prefs
        else if (method === "prefs_set") { prefs = Object.assign({}, prefs, JSON.parse(args[0])); r.prefs = prefs }
        else if (method === "identity_preview") r = preview || { ok: true, kind: args[2] === "anonymous" ? "anonymous" : "uid", label: args[2] === "anonymous" ? "Anonymous" : "uid 9f3a61c0b2d4",
            fingerprint: args[2] === "anonymous" ? null : "9f3a61c0b2d4", rotates: args[2] === "anonymous" ? null : "per_board", note_key: args[2] === "anonymous" ? "anonymous" : "uid_per_board" }
        else if (method === "network_status") { if (net === null) r = { ok: false, error: { code: "offline", message: "no network" } }; else r = Object.assign({ ok: true }, net) }
        else if (method === "board_view") { r.board = boardInfo; r.threads = threads }
        else if (method === "thread_view") r = threadData ? Object.assign({ ok: true }, threadData) : { ok: false, error: { code: "not_found", message: "no such thread" } }
        else if (method === "board_create" || method === "thread_create" || method === "reply_create") r = createReply
        else if (["edit", "retract", "mute", "unmute", "outbox_retry", "outbox_edit", "outbox_discard"].indexOf(method) >= 0) r = typeof actionReply === "function" ? actionReply(method, args) : actionReply
        else if (method === "account_create") r = accountReply || { ok: true, account: { id: "77b0e9c4a1d2f300", name: args[0], policy: args[1], epoch: 1, created: 0 } }
        if (method === "account_create" && r.ok === true) accounts = accounts.concat([r.account])
        else if (method === "account_rotate") {
            var hit = accounts.filter(function (a) { return a.id === args[0] })[0]
            if (!hit) r = { ok: false, error: { code: "not_found", message: "no such account" } }
            else { hit.epoch = (hit.epoch || 1) + 1; accounts = accounts.slice(); r.account = hit }
        }
        else if (method === "backup_export") r = args[0].length < 8 ? { ok: false, error: { code: "invalid", message: "password must be at least 8 characters" } }
            : { ok: true, blob: "cairn-acct-1:AAAA0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_0123456789abcdefghijklmnop" }
        else if (method === "backup_import") r = args[0].indexOf("cairn-acct-1:") !== 0 ? { ok: false, error: { code: "invalid", message: "not a Cairn backup" } }
            : args[1] !== backupPassword ? { ok: false, error: { code: "invalid", message: "wrong password or damaged backup" } }
            : { ok: true, imported: 1, accounts: accounts }
        cb(JSON.stringify(r))
    }
}
