// What the search field and the results page share. The query is debounced (debounceMs after the last key), and only one search
// call is ever in flight: a key typed meanwhile waits for the reply, whose stale answer is dropped, and then the newest query goes out.
import QtQuick
import "js/Core.js" as Core
import "js/Format.js" as F

QtObject {
    id: s
    property var bridge: null
    property string query: ""                    // what the field says
    property string board: ""                    // "" searches every board, else one board id
    property int debounceMs: 250

    property var results: []                     // core rows, thread titles first, then posts
    property bool searching: false               // a search is waiting, in flight, or about to go out
    property bool done: false                    // `results` answer the current query and scope
    property string error: ""
    readonly property string text: query.trim()
    readonly property bool active: text !== ""
    property bool inFlight: false

    onQueryChanged: changed()
    onBoardChanged: changed()
    function changed() {
        done = false; error = ""
        if (query.trim() === "") { timer.stop(); results = []; searching = false; return }
        searching = true
        timer.restart()
    }
    readonly property Timer timer: Timer { interval: s.debounceMs; onTriggered: s.run() }

    function run() {
        var q = query.trim(), b = board
        if (inFlight || q === "") return             // the reply of the call in flight starts the next one
        inFlight = true
        Core.search(bridge, q, b, function (r) {
            inFlight = false
            if (q !== s.query.trim() || b !== s.board) { if (s.query.trim() !== "" && !s.timer.running) s.run(); return }   // stale: ask again with the newest
            if (typeof r === "string" || !r || r.ok !== true) { s.error = F.errorText(r) || "Search did not answer."; s.results = [] }
            else s.results = r.results.filter(function (h) { return h.kind === "thread" }).concat(r.results.filter(function (h) { return h.kind !== "thread" }))
            s.searching = false; s.done = true
        })
    }
    // Close: the field empties and the results go.
    function clear() { query = "" }
}
