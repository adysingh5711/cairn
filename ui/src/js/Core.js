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
