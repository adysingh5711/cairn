// The one place pages read core data from (spec section 9, step 3). Pages bind to these properties and never call Core.
// Polls changes(rev) every 1.5 s, one core call in flight, and refetches only what the core says is dirty.
import QtQuick
import "js/Core.js" as Core
import "js/Format.js" as F

QtObject {
    id: store

    // The host's `logos` object (or a fake in tests). Without it nothing is polled.
    property var bridge: null
    property bool autoPoll: true
    property int pollMs: 1500
    property int maxBackoffMs: 15000

    // Data. null means "not fetched yet" (pages show skeleton rows), an empty list means "fetched, nothing there".
    property var boards: null
    property var accounts: null
    property var outbox: null
    property var drafts: null
    property var network: null
    // prefs_get: {theme, reduce_motion, last_modes, rail_collapsed}; null until fetched. mutes: mutes_list rows, fetched on first use (Settings).
    property var prefs: null
    property var mutes: null
    // Passphrase lock, from `changes` and from the lock_* replies. While `locked`, the shell shows the unlock screen and holds no keys.
    property bool locked: false
    property bool hasLock: false
    // The open board and thread. Pages call openBoard / openThread; "" closes. *Error is a plain sentence or "".
    property string boardId: ""
    property var board: null
    property string boardError: ""
    property string threadId: ""
    property var thread: null
    property string threadError: ""
    // Unread posts in every board (the rail's Boards badge). Moves when the core says `boards` is dirty (a new post, or a mark_read).
    readonly property int unread: (boards || []).reduce(function (n, b) { return n + (b.unread || 0) }, 0)
    // A post id the next opened thread scrolls to (a search hit). The thread page takes it once and clears it.
    property string jumpPost: ""

    // Transport trouble (bridge missing, core not ready, call failed). "" when the last tick went fine.
    property string coreError: ""
    property string rev: ""
    property int failures: 0
    // connecting | online | catchingUp | offline, from network_status. catchUpCount: posts that came from Storage in this catch-up.
    readonly property string linkState: deriveLink(network, catchingUp)
    property bool catchingUp: false
    property int catchUpCount: 0

    // One signal per kind of data, so a page can react (for example a "3 new replies" pill) instead of polling a property.
    signal refreshed(string what)

    // ---- polling ----
    property bool busy: false
    property double busyAt: 0
    property int gen: 0
    property var queue: []
    property var stale: ({})          // tags whose fetch failed: retried next tick
    property double lastStoreGrowth: 0
    property int lastStoreCount: -1

    readonly property Timer timer: Timer {
        running: store.autoPoll && store.bridge !== null
        repeat: true
        triggeredOnStart: true
        interval: Math.min(store.maxBackoffMs, store.pollMs * Math.pow(2, Math.min(store.failures, 6)))
        onTriggered: store.tick()
    }

    // The core does not bring Delivery up by itself: the first tick asks it to (empty preset = the default network).
    property bool started: false

    function tick() {
        if (!started) { started = true; Core.start(bridge, "", function () {}) }
        // A call that never came back must not stall the poller for ever.
        if (busy && Date.now() - busyAt > 20000) { busy = false; gen++ }
        if (busy) return
        if (catchingUp && Date.now() - lastStoreGrowth > 5000) catchingUp = false
        busy = true
        busyAt = Date.now()
        var g = gen
        Core.changes(bridge, rev, function (r) {
            if (g !== gen) return
            if (typeof r === "string" || !r || r.ok !== true) { fail(F.errorText(r) || "No answer from the core"); finish(); return }
            rev = String(r.rev)
            setLock(r)
            if (Object.keys(stale).length === 0) { failures = 0; coreError = "" }
            plan(r.dirty || [])
            next(g)
        })
    }
    // r has `locked` and `has_lock` (a changes snapshot or a lock_* reply). Locking drops the accounts we hold; unlocking fetches them again.
    function setLock(r) {
        if (!r) return
        var was = locked
        if (r.locked !== undefined) locked = !!r.locked
        if (r.has_lock !== undefined) hasLock = !!r.has_lock
        if (locked && !was) accounts = null
        else if (was && !locked && bridge) fetchNow("accounts")
    }
    function fail(text) { coreError = text; failures++ }
    function finish() { busy = false }

    // dirty tags -> data names to fetch. board:* and thread:* mean every view; an outbox change also moves live badges in the thread.
    function plan(dirty) {
        var want = Object.keys(stale).concat(queue)
        stale = ({})
        for (var i = 0; i < dirty.length; i++) {
            var tag = dirty[i]
            if (tag === "board:*" || tag === "board:" + boardId) want.push("board")
            else if (tag === "thread:*" || tag === "thread:" + threadId) want.push("thread")
            else if (tag === "outbox") { want.push("outbox"); want.push("thread") }
            else if (tag === "boards" && mutes !== null) { want.push("boards"); want.push("mutes") }
            else if (tag.indexOf("board:") !== 0 && tag.indexOf("thread:") !== 0) want.push(tag)
        }
        var seen = {}
        queue = want.filter(function (w) { return !seen[w] && (seen[w] = true) })
    }
    function next(g) {
        if (g !== gen) return
        if (queue.length === 0) { finish(); return }
        var name = queue[0]
        queue = queue.slice(1)
        fetchOne(name, function () { next(g) })
    }

    function fetchOne(name, then) {
        var done = function (r) { applied(name, r); then() }
        if (name === "boards") Core.boardsList(bridge, done)
        else if (name === "accounts") Core.accountsList(bridge, done)
        else if (name === "outbox") Core.outboxList(bridge, done)
        else if (name === "drafts") Core.draftsList(bridge, done)
        else if (name === "network") Core.networkStatus(bridge, done)
        else if (name === "prefs") Core.prefsGet(bridge, done)
        else if (name === "mutes") Core.mutesList(bridge, done)
        else if (name === "board" && boardId !== "") Core.boardView(bridge, boardId, done)
        else if (name === "thread" && threadId !== "") Core.threadView(bridge, threadId, done)
        else then()
    }

    function applied(name, r) {
        var view = name === "board" || name === "thread"
        if (typeof r === "string" || !r) { stale[name] = true; fail(F.errorText(r) || "No answer from the core"); return }
        if (r.ok !== true) {
            // Sealed keys are not a fault: the unlock screen explains it, and the data comes back after the unlock.
            if (r.error && r.error.code === "locked") { setLock({ locked: true }); return }
            if (view) { setView(name, null, F.errorText(r)); return }
            stale[name] = true
            fail(F.errorText(r))
            return
        }
        if (name === "boards") boards = r.boards
        else if (name === "accounts") accounts = r.accounts
        else if (name === "outbox") outbox = r.entries
        else if (name === "drafts") drafts = r.drafts
        else if (name === "network") { network = r; watchCatchUp(r) }
        else if (name === "prefs") prefs = r.prefs
        else if (name === "mutes") mutes = r.mutes
        else setView(name, r, "")
        refreshed(name)
    }
    function setView(name, data, err) {
        if (name === "board") { board = data; boardError = err }
        else { thread = data; threadError = err }
    }

    // The core has no "catching up" flag. Posts arriving from Storage show it: the counter grew in the last 5 s.
    function watchCatchUp(n) {
        var c = n.counters ? n.counters.received_store : 0
        if (lastStoreCount >= 0 && c > lastStoreCount) {
            if (!catchingUp) catchUpCount = 0
            catchUpCount += c - lastStoreCount
            lastStoreGrowth = Date.now()
            catchingUp = true
        } else if (catchingUp && Date.now() - lastStoreGrowth > 5000) {
            catchingUp = false
        }
        lastStoreCount = c
    }
    function deriveLink(n, catching) {
        if (!n) return "connecting"
        var conn = n.connection || ""
        if (n.link === "Ready") {
            // Real Delivery strings, passed through by link.rs (docs: logos-delivery-module query-node):
            // "Disconnected" | "PartiallyConnected" | "Connected"; null until the first event.
            if (conn === "Disconnected" || n.send_error) return "offline"
            if (conn === "Connected" || conn === "PartiallyConnected") return catching ? "catchingUp" : "online"
            return "connecting"
        }
        return n.link === "Down" && n.link_error ? "offline" : "connecting"
    }

    // ---- what pages call ----
    function openBoard(id) {
        boardId = id; board = null; boardError = ""
        if (id !== "" && bridge) fetchNow("board")
    }
    function openThread(id) {
        threadId = id; thread = null; threadError = ""
        if (id !== "" && bridge) fetchNow("thread")
    }
    // Change a setting: the new value shows at once, the core keeps it (prefs.json). A failed save only means it is gone after a restart.
    function setPref(patch) {
        var next = Object.assign({}, prefs || {}, patch)
        if (patch.last_modes) next.last_modes = Object.assign({}, (prefs || {}).last_modes || {}, patch.last_modes)
        prefs = next
        if (bridge) Core.prefsSet(bridge, patch, function (r) { if (r && r.ok === true && r.prefs) prefs = r.prefs })
    }
    // Mark a thread or a whole board read. The core tags boards, the board and the thread dirty; the views are also refetched now so the chips clear at once.
    function markRead(kind, id) {
        if (!bridge || id === "") return
        Core.markRead(bridge, kind, id, function (r) {
            if (!(r && r.ok === true)) return
            fetchNow("boards")
            if (boardId !== "") fetchNow("board")
            if (threadId !== "") fetchNow("thread")
        })
    }
    // Used right after a page opens a view. If a tick is running, the view is queued behind it, so there is still one call at a time.
    function fetchNow(name) {
        if (busy) { if (queue.indexOf(name) < 0) queue = queue.concat([name]); return }
        busy = true
        busyAt = Date.now()
        var g = gen
        fetchOne(name, function () { if (g === gen) finish() })
    }
}
