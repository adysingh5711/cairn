.pragma library
// Pure display helpers (no QML types, so qmltestrunner and node can load it). Copy follows docs/ui-direction.md section 7.

function plural(n, one, many) { return n + " " + (n === 1 ? one : (many || one + "s")) }

// "5 min", "2 h", "3 d"; older than 30 days shows the date.
function age(ms, now) {
    var s = Math.max(0, Math.floor(((now === undefined ? Date.now() : now) - ms) / 1000))
    if (s < 60) return s + " s"
    if (s < 3600) return Math.floor(s / 60) + " min"
    if (s < 86400) return Math.floor(s / 3600) + " h"
    if (s < 30 * 86400) return Math.floor(s / 86400) + " d"
    return new Date(ms).toISOString().slice(0, 10)
}
function ago(ms, now) {
    var a = age(ms, now)
    if (a.length === 3 && a.slice(1) === " s" && "01234".indexOf(a.charAt(0)) >= 0) return "just now"
    return a.charAt(4) === "-" ? "on " + a : a + " ago" // only a date ("2026-11-06") has a dash at index 4
}

// First n hex characters and an ellipsis: "3fa2…" (fingerprints, n 4) or "3fa2c1…" (account ids, n 6).
function short(hex, n) {
    hex = hex || ""
    n = n || 4
    return hex.length > n ? hex.slice(0, n) + "…" : hex
}
// Runs of white space become one space. Plain string code: no regular expressions (they can trap under Basecamp's hardened runtime).
function squash(text) {
    var out = "", gap = false
    for (var i = 0; i < text.length; i++) {
        var c = text.charAt(i)
        if (" \t\n\r\f\v\u00a0\u2028\u2029\ufeff".indexOf(c) >= 0) gap = true
        else { out += (gap && out ? " " : "") + c; gap = false }
    }
    return out
}
// The days of "time:<days>" (digits only), or -1 when p is not that form.
function timeDays(p) {
    p = p || ""
    var d = p.indexOf("time:") === 0 ? p.slice(5) : ""
    for (var i = 0; i < d.length; i++) if (d.charAt(i) < "0" || d.charAt(i) > "9") return -1
    return d === "" ? -1 : +d
}
function clip(text, n) {
    text = squash(text || "")
    if (text.length <= n) return text
    text = text.slice(0, n)
    return (text.charAt(text.length - 1) === " " ? text.slice(0, -1) : text) + "…"
}

// Author {kind, label, key?, fingerprint?, name?} from the core. The label already reads "uid 3fa2…",
// "Mira (3fa2…)" or "Anonymous", so the UI shows it as is. mode picks the StoneGlyph.
function authorLabel(a) { return a && a.label ? a.label : "Anonymous" }
function authorMode(a) {
    if (!a || a.kind === "anonymous") return "anonymous"
    if (a.kind === "alias") return a.key ? "aliasUid" : "alias"
    return "uid"
}
// Why a post or thread row collapses to one muted line ("" when it shows in full). Retracted has no [Show]: nothing to reveal.
function hiddenReason(p) {
    if (!p) return ""
    return p.retracted ? "Retracted by the author" : p.mod_hidden ? "Hidden by a moderator" : p.muted ? "You muted this author" : ""
}
function canReveal(p) { return !!p && !p.retracted }
// Chip info for a post/thread state: in flight or failed. Sent and null show no chip (Outbox keeps the Sent entry).
// st is a state string, or the outbox entry of the post (it knows "refused", so the thread says the same word as the Outbox).
function pendingInfo(st) { return (typeof st === "string" ? st : st && st.state) === "sent" ? null : outboxState(st) }
function inFlight(st) { return st === "mining" || st === "queued" || st === "sending" }
// A post that has not gone out (or was turned away): the network has no such post, so edit and retract must not ask for it.
function unsent(st) { return inFlight(st) || st === "failed" }
// The outbox entry whose post id is `id`, or null.
function entryFor(list, id) { return id && list ? (list.find(function (e) { return e.id === id }) || null) : null }
// An unsent post goes back to a draft in the Outbox: only threads and replies that are still mining or failed (as OutboxRow).
function draftable(e) { return !!e && (e.state === "failed" || e.state === "mining") && (e.kind === "thread" || e.kind === "reply") }

// Why a name cannot be used as an alias ("" when it can): it reads as Anonymous or as a key (8+ hex digits).
// Same rule as the core (alias_problem in event.rs); the core is the one that enforces it.
function aliasProblem(name) {
    var l = (name || "").toLowerCase(), n = "", hex = true
    for (var i = 0; i < l.length; i++) {          // keep a-z, 0-9 and every UTF-16 unit from U+00C0 up
        var c = l.charCodeAt(i)
        if (c >= 0x30 && c <= 0x39 || c >= 0x61 && c <= 0x7a || c >= 0xc0) {
            n += l[i]
            if (!(c >= 0x30 && c <= 0x39 || c >= 0x61 && c <= 0x66)) hex = false
        }
    }
    if (n === "anonymous") return "That name reads as Anonymous. Pick another."
    if (n.length >= 8 && hex) return "That name looks like a key. Pick another."
    return ""
}
// Bytes of a string as UTF-8: the core caps text, title and alias in bytes, not characters.
function utf8len(s) {
    s = s || ""
    var n = 0
    for (var i = 0; i < s.length; i++) {
        var c = s.charCodeAt(i)
        if (c < 0x80) n += 1
        else if (c < 0x800) n += 2
        else if (c >= 0xD800 && c < 0xDC00 && i + 1 < s.length && (s.charCodeAt(i + 1) & 0xFC00) === 0xDC00) { n += 4; i++ }
        else n += 3
    }
    return n
}
// One line for the account rotation policy (core policy names: never, per_board, per_thread, time:<days>).
function policyHint(p) {
    if (p === "per_board") return "New key for this board"
    if (p === "per_thread") return "New key for every thread"
    if (p === "never") return "Same key on every board"
    var d = timeDays(p)
    return d >= 0 ? "New key every " + plural(d, "day") : ""
}

// What to say for the "Post as" choice of the composer. who = {mode, name, show_uid}.
function whoLabel(who) {
    if (who.mode === "anonymous") return "Anonymous"
    if (who.mode === "alias") return who.name + (who.show_uid ? " (with your key)" : "")
    return "As you"
}

// Outbox or post state -> {label, icon, hue}. hue is a Tokens.t key (lapis, ok, warn, danger). null: nothing to show.
// e is an outbox entry {state, refused, retry_at, error} or just a state string.
function outboxState(e) {
    var st = typeof e === "string" ? e : e && e.state
    if (st === "mining") return { label: "Preparing", icon: "settle", hue: "lapis" }
    if (st === "queued") return { label: "Queued", icon: "clock", hue: "lapis" }
    if (st === "sending") return { label: "Sending", icon: "send", hue: "lapis" }
    if (st === "sent") return { label: "Sent", icon: "check", hue: "ok" }
    if (st === "failed") return e && e.refused ? { label: "Refused", icon: "x", hue: "danger" } : { label: "Failed", icon: "warn", hue: "danger" }
    return null
}
// The core's send error in plain words (free text from Delivery or the core; unknown ones show as they are).
function plainReason(r) {
    r = (r || "").trim()
    return r === "" ? "unknown error" : r === "offline" ? "no connection to the Logos network" : r
}
// One plain line for a failed entry: why, and when the core tries again. now in ms.
function failLine(e, now) {
    if (!e || e.state !== "failed") return ""
    var why = plainReason(e.error)
    if (e.refused) return "This board refused the post: " + why + ". Edit and send again."
    var wait = e.retry_at ? Math.max(0, Math.ceil((e.retry_at - (now === undefined ? Date.now() : now)) / 1000)) : 0
    return "Failed: " + why + (e.attempts ? " · tries " + e.attempts : "")
        + (wait ? " · retry in " + wait + " s" : e.retry_at ? " · retrying now" : " · press Retry now")
}

// A core reply that is not ok -> one plain sentence (or "" when it is ok).
var errorWords = {
    invalid: "Check what you typed",
    not_found: "That item is gone or has not arrived yet",
    busy: "Cairn is busy, try again in a moment",
    offline: "You are offline. Your post is saved and goes out later",
    store: "No storage peer answered",
    internal: "Something went wrong inside Cairn"
}
function errorText(r) {
    if (typeof r === "string") return r.indexOf("error: ") === 0 ? r.slice(7) : ""
    if (!r || r.ok !== false) return ""
    var e = r.error || {}
    var lead = errorWords[e.code] || "Something went wrong"
    return e.message ? lead + ": " + e.message : lead
}

// A lock_set / lock_clear / unlock / lock_now failure in words.
function lockError(r) {
    var e = r && r.error ? r.error : {}
    if (e.code === "wrong_passphrase") return "That passphrase is wrong. Try again."
    if (e.code === "locked") return "Cairn is locked. Unlock it first."
    if ((e.message || "").indexOf("at least") >= 0) return "The passphrase needs at least 8 characters."
    return errorText(r) || "Something went wrong. Try again."
}

// Rotation policies (core names) in words: the chooser lists and the Accounts rows read from here.
var policies = [
    { id: "per_board", label: "Every board", note: "You post under a different key in each board. Nobody can tell that two boards have the same writer." },
    { id: "per_thread", label: "Every thread", note: "A different key in every thread. The strongest separation, and the most keys." },
    { id: "time:7", label: "Every 7 days", note: "Your key changes once a week. Older posts keep the key they were made with." },
    { id: "never", label: "Never", note: "One key everywhere. Easy to recognise you, but anyone can link all your posts." }
]
function policyLabel(p) {
    var hit = policies.filter(function (x) { return x.id === p })[0]
    var d = timeDays(p)
    return hit ? hit.label : d >= 0 ? "Every " + plural(d, "day") : "Unknown"
}
// A backup_import / backup_export failure in words. The core says "wrong password or damaged backup" for a bad password.
function backupError(r) {
    var m = r && r.error && r.error.message ? r.error.message : ""
    if (m.indexOf("wrong password") >= 0) return "That password does not open this backup. Check it and try again."
    if (m.indexOf("at least") >= 0) return "The password needs at least 8 characters."
    if (m.indexOf("nothing to back up") >= 0) return "There is nothing to back up yet."
    if (r && r.error && r.error.code === "invalid") return "This is not a Cairn backup, or it is damaged. Paste the whole text."
    return errorText(r) || "Something went wrong. Try again."
}

// "3 unread" for a chip or an accessible name; "99+" is the largest number shown.
function countText(n) { return n > 99 ? "99+" : String(n) }
function unreadText(n) { return countText(n) + " unread" }

// A search snippet as StyledText: html-escaped, the matched parts bold (and in `color` when given). `matches` are UTF-16 [start, end)
// offsets into `text`, which is what a JS string indexes by, so slices line up even with emoji or accents. Bad or overlapping ranges are skipped.
function esc(s) { return s.split("&").join("&amp;").split("<").join("&lt;").split(">").join("&gt;") }
function highlight(text, matches, color) {
    text = text || ""
    var ms = (matches || []).filter(function (m) { return m && m[0] >= 0 && m[1] > m[0] && m[0] < text.length })
        .sort(function (a, b) { return a[0] - b[0] })
    var out = "", at = 0
    for (var i = 0; i < ms.length; i++) {
        var s = ms[i][0], e = Math.min(ms[i][1], text.length)
        if (s < at) continue
        var open = color ? "<b><font color=\"" + color + "\">" : "<b>"
        out += esc(text.slice(at, s)) + open + esc(text.slice(s, e)) + (color ? "</font></b>" : "</b>")
        at = e
    }
    return out + esc(text.slice(at))
}
