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
    if (/^[0-4] s$/.test(a)) return "just now"
    return /^\d{4}-/.test(a) ? "on " + a : a + " ago"
}

// First n hex characters and an ellipsis: "3fa2…" (fingerprints, n 4) or "3fa2c1…" (account ids, n 6).
function short(hex, n) {
    hex = hex || ""
    n = n || 4
    return hex.length > n ? hex.slice(0, n) + "…" : hex
}
function clip(text, n) {
    text = (text || "").replace(/\s+/g, " ").trim()
    return text.length > n ? text.slice(0, n).trimEnd() + "…" : text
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
function pendingInfo(st) { return st === "sent" ? null : outboxState(st) }
function inFlight(st) { return st === "mining" || st === "queued" || st === "sending" }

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
    if (st === "failed") return e.refused ? { label: "Refused", icon: "x", hue: "danger" } : { label: "Failed", icon: "warn", hue: "danger" }
    return null
}
// One plain line for a failed entry: why, and when the core tries again. now in ms.
function failLine(e, now) {
    if (!e || e.state !== "failed") return ""
    var why = e.error || "unknown error"
    if (e.refused) return "This board refused the post: " + why + ". Edit and send again."
    var wait = e.retry_at ? Math.max(0, Math.ceil((e.retry_at - (now === undefined ? Date.now() : now)) / 1000)) : 0
    return "Failed: " + why + (e.attempts ? " · tries " + e.attempts : "") + (wait ? " · retry in " + wait + " s" : "")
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
