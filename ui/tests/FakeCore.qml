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
    property var actionReply: ({ ok: true })   // edit, retract, mute, unmute, mark_read, outbox_retry, outbox_edit, outbox_discard
    property var createReply: ({ ok: true, local_id: "k1", state: "mining" })
    property var accountReply: null            // null: answers with the account it was asked for
    property string backupPassword: "correct horse"   // the password backup_import accepts
    property var mutes: []                     // mutes_list rows {key, fingerprint, label}
    property var prefs: ({ theme: "system", reduce_motion: false, last_modes: ({}), rail_collapsed: false })
    property var searchResults: []             // search answer rows {kind, board, thread, post, snippet:{text, matches}, author, ms}
    property bool holdSearch: false            // search replies wait in `held` (call each function to answer)
    property var held: []
    property var preview: null                 // identity_preview answer; null: worked out from the account policy (previewFor)
    property bool locked: false                // passphrase lock: sealed and not opened (accounts_list answers `locked`)
    property bool hasLock: false
    property string lockPass: ""
    property string rev: "2"
    property var dirty: ["boards", "accounts", "outbox", "network", "drafts", "board:*", "thread:*"]

    function callModule() { return "" }
    // identity_preview as the core answers it: the key follows the account policy (a new one per board or thread, the same one for never),
    // anonymous and a name alone have no key. The fake key is made from the account and the board, so different boards show different keys.
    function previewFor(args) {
        if (preview) return preview
        var a = accounts.filter(function (x) { return x.id === args[0] })[0] || accounts[0]
        var w = args[2]
        try { w = JSON.parse(w) } catch (e) { w = { mode: w } }
        if (w.mode === "anonymous") return { ok: true, kind: "anonymous", label: "Anonymous", fingerprint: null, rotates: null, note_key: "anonymous" }
        if (w.mode === "alias" && !w.show_uid) return { ok: true, kind: "alias", label: w.name || "", fingerprint: null, rotates: null, note_key: "alias" }
        var p = a.policy || "per_board", rot = p.indexOf("time:") === 0 ? "time" : p
        var scope = rot === "never" ? "" : String(args[1] || "0")
        var hex = ""
        for (var i = 0; i < scope.length; i++) hex += scope.charCodeAt(i).toString(16)
        var fp = (hex + a.id).slice(0, 12)
        var alias = w.mode === "alias"
        return { ok: true, kind: alias ? "alias" : "uid", label: alias ? (w.name || "") + " (" + fp + ")" : "uid " + fp, fingerprint: fp, rotates: rot,
                 note_key: (alias ? "alias_uid_" : "uid_") + rot }
    }
    function last(m) { for (var i = calls.length - 1; i >= 0; i--) if (calls[i].method === m) return calls[i]; return null }
    function callModuleAsync(mod, method, args, cb) {
        calls.push({ method: method, args: args })
        var r = { ok: true }
        if (method === "changes") { r.rev = rev; r.dirty = dirty; r.locked = locked; r.has_lock = hasLock }
        else if (method === "lock_set" || method === "lock_clear" || method === "unlock" || method === "lock_now") {
            var bad = function (code, message) { return { ok: false, error: { code: code, message: message } } }
            if (method === "lock_set") {
                if (locked) r = bad("locked", "the app is locked")
                else if (hasLock) r = bad("invalid", "a passphrase is already set, clear it first")
                else if (args[0].length < 8) r = bad("invalid", "passphrase must be at least 8 characters")
                else { lockPass = args[0]; hasLock = true }
            } else if (method === "lock_now") {
                if (!hasLock) r = bad("invalid", "no passphrase is set"); else locked = true
            } else if (args[0] !== lockPass) r = bad("wrong_passphrase", "wrong passphrase")
            else if (method === "unlock") locked = false
            else if (method === "lock_clear") { locked = false; hasLock = false; lockPass = "" }
            if (r.ok === true) { r.locked = locked; r.has_lock = hasLock }
        }
        else if (method === "boards_list") r.boards = boards
        else if (method === "accounts_list") { if (locked) r = { ok: false, error: { code: "locked", message: "the app is locked, enter your passphrase first" } }; else r.accounts = accounts }
        else if (method === "outbox_list") r.entries = outbox
        else if (method === "drafts_list") r.drafts = drafts
        else if (method === "mutes_list") r.mutes = mutes
        else if (method === "search") {
            r.results = typeof searchResults === "function" ? searchResults(args[0], args[1]) : searchResults
            if (holdSearch) { held.push(function () { cb(JSON.stringify(r)) }); return }
        }
        else if (method === "prefs_get") r.prefs = prefs
        else if (method === "prefs_set") { prefs = Object.assign({}, prefs, JSON.parse(args[0])); r.prefs = prefs }
        else if (method === "identity_preview") r = previewFor(args)
        else if (method === "network_status") { if (net === null) r = { ok: false, error: { code: "offline", message: "no network" } }; else r = Object.assign({ ok: true }, net) }
        else if (method === "board_view") { r.board = boardInfo; r.threads = threads }
        else if (method === "thread_view") r = threadData ? Object.assign({ ok: true }, threadData) : { ok: false, error: { code: "not_found", message: "no such thread" } }
        else if (method === "board_create" || method === "thread_create" || method === "reply_create") r = createReply
        else if (["edit", "retract", "mute", "unmute", "outbox_retry", "outbox_edit", "outbox_discard", "mark_read"].indexOf(method) >= 0) r = typeof actionReply === "function" ? actionReply(method, args) : actionReply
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
