// TEMPORARY, not shipped: the shell with the Boards and Board pages in every state, each tile its own Main on a FakeCore, for review.
// Run by scripts/ui-shots.sh: qml PageGallery.qml -- dark|light <out.png> [pages|thread|outbox|onboarding|accounts|network|settings|lock]  (the third argument picks the set of tiles)
pragma ComponentBehavior: Bound
import QtQuick
import "../src"
import "../src/theme"

Window {
    id: win
    width: 1480; height: flow.implicitHeight + 2 * Tokens.space.xl; visible: true
    readonly property var args: Qt.application.arguments.slice(Qt.application.arguments.indexOf("--") + 1)
    color: Tokens.t.page
    Component.onCompleted: Tokens.scheme = args[0] === "light" ? "light" : "dark"

    readonly property string set: args[2] || "pages"
    readonly property real now: Date.now()
    readonly property var uid: ({ kind: "uid", key: "3fa2c1d4e5f6aa", fingerprint: "3fa2c1d4e5f6", label: "uid 3fa2c1d4e5f6" })
    readonly property var aliasUid: ({ kind: "alias", name: "Mira", key: "3fa2c1d4e5f6aa", fingerprint: "3fa2c1d4e5f6", label: "Mira (3fa2c1d4e5f6)" })
    readonly property var anon: ({ kind: "anonymous", label: "Anonymous" })
    function th(author, title, preview, extra) {
        return Object.assign({ id: "t", title: title, author: author, preview: preview, replies: 12, created_ms: now - 7200000, last_ms: now - 300000,
                               retracted: false, muted: false, mod_hidden: false, state: null, mine: false }, extra || {})
    }
    readonly property var boards: [
        { id: "b1", name: "Rust help", description: "Ask anything about the core.", threads: 42, created_ms: 1, last_ms: now - 300000, unread: 3 },
        { id: "b2", name: "Logos testnet 0.4", description: "Notes from people running a node on the new testnet.", threads: 9, created_ms: 1, last_ms: now - 7200000, unread: 12 },
        { id: "b3", name: "Garden", description: "", threads: 0, created_ms: 1, last_ms: now - 86400000 * 3 }]
    readonly property var threads: [
        th(uid, "How do I rotate keys?", "I set per-board but the old posts still show the previous key. Is that expected?", { unread: 2 }),
        th(aliasUid, "Per-board keys and old posts", "Sent a test post a minute ago.", { state: "sending", mine: true, replies: 0 }),
        th(anon, "A question nobody can trace back to me", "Short and anonymous.", { replies: 1, last_ms: now - 86400000, new: true })]
    function hit(kind, text, word, author, ago) {
        var at = text.toLowerCase().indexOf(word)
        return { kind: kind, board: "b1", thread: "t1", post: "r2", snippet: { text: text, matches: [[at, at + word.length]] }, author: author, ms: now - ago }
    }
    readonly property var hits: [
        hit("thread", "Rotating keys per board", "rotat", "Mira", 86400000 * 2),
        hit("post", "…the old posts keep the key they were signed with, so a rotation only changes new posts.", "rotation", "uid 9c01aabbccdd", 7200000),
        hit("post", "Rotation is per board, so café posts and garden posts use different keys.", "rotation", "Anonymous", 300000)]
    // kind: what the tile shows. w: 1432 shows the 220 px rail, 704 the 56 px icon rail.
    readonly property var allTiles: ({
        thread: [
            { title: "Thread: every author mode, depth 0 to 4, pending, failed, collapsed, missing parent", kind: "thread", w: 1432, h: 1500 },
            { title: "Thread, narrow with the icon rail", kind: "thread", w: 704, h: 900 },
            { title: "Thread, my own root post (Edit and Retract)", kind: "threadMine", w: 1432, h: 420 },
            { title: "Thread, no replies yet", kind: "threadEmpty", w: 704, h: 520 },
            { title: "Thread loading", kind: "threadLoading", w: 704, h: 400 },
            { title: "Thread not found", kind: "threadError", w: 704, h: 400 }],
        outbox: [
            { title: "Outbox: refused, failed with a timer, preparing, queued, sending, sent", kind: "outbox", w: 1432, h: 1180 },
            { title: "Outbox, narrow", kind: "outbox", w: 704, h: 1180 },
            { title: "Outbox, empty", kind: "outboxEmpty", w: 704, h: 400 },
            { title: "Outbox loading", kind: "outboxLoading", w: 704, h: 400 }],
        onboarding: [
            { title: "Onboarding 1: welcome", kind: "ob0", w: 1000, h: 640 },
            { title: "Onboarding 2: the three ways to post", kind: "obModes", w: 1000, h: 760 },
            { title: "Onboarding 3: name and key policy", kind: "ob1", w: 1000, h: 760 },
            { title: "Onboarding 3, narrow and short", kind: "ob1", w: 704, h: 520 },
            { title: "Onboarding 4: backup reminder", kind: "ob2", w: 1000, h: 560 },
            { title: "Onboarding 4, backup made", kind: "ob2done", w: 704, h: 560 }],
        accounts: [
            { title: "Accounts", kind: "acc", w: 1432, h: 330 },
            { title: "Accounts, narrow", kind: "acc", w: 704, h: 330 },
            { title: "Accounts, loading", kind: "accLoading", w: 704, h: 300 },
            { title: "Rotate now: confirm", kind: "accRotate", w: 704, h: 360 },
            { title: "Export backup: the string", kind: "accExport", w: 704, h: 520 },
            { title: "Import backup: wrong password", kind: "accImport", w: 704, h: 520 }],
        network: [
            { title: "Network: connected", kind: "net", w: 1432, h: 640 },
            { title: "Network: offline, dropped list open, last errors", kind: "netBad", w: 704, h: 900 },
            { title: "Network: catching up", kind: "netCatch", w: 704, h: 640 },
            { title: "Network loading", kind: "netLoading", w: 704, h: 300 }],
        unread: [
            { title: "Boards: unread chips and the rail count", kind: "boards", w: 1432, h: 400 },
            { title: "Board: Mark all read, unread and New chips", kind: "board", w: 1432, h: 520 },
            { title: "Boards, narrow with the icon rail badge", kind: "boards", w: 704, h: 400 }],
        search: [
            { title: "Search: results, thread titles first", kind: "searchHits", w: 1432, h: 560 },
            { title: "Search, narrow", kind: "searchHits", w: 704, h: 560 },
            { title: "Search: inside a board", kind: "searchBoard", w: 1432, h: 420 },
            { title: "Search: searching", kind: "searchWait", w: 704, h: 320 },
            { title: "Search: nothing found", kind: "searchNone", w: 704, h: 420 }],
        lock: [
            { title: "Unlock: wrong passphrase", kind: "lockGate", w: 1000, h: 520 },
            { title: "Unlock, narrow", kind: "lockGate", w: 460, h: 520 },
            { title: "Settings: passphrase lock off, fields filled", kind: "lockOff", w: 1000, h: 860 },
            { title: "Settings: lock on, removing it (wrong passphrase)", kind: "lockOn", w: 1000, h: 860 }],
        settings: [
            { title: "Settings", kind: "set", w: 1432, h: 640 },
            { title: "Settings, narrow", kind: "set", w: 704, h: 640 }]
    })
    readonly property var tiles: allTiles[set] || pageTiles
    readonly property var netFull: ({ link: "Ready", connection: "Connected", preset: "logos.dev", peers: null, last_seen: Date.now() - 12000, outbox_pending: 3,
        counters: { sent: 41, deferred: 2, received: 380, received_store: 120, suppressed: 0,
                    dropped: { key: 0, board: 0, global: 0, bad_sig: 1, bad_pow: 2, malformed: 0, wrong_topic: 5, full: 0 } },
        link_error: null, send_error: null, store_error: null, net_error: null })
    readonly property var pageTiles: [
        { title: "Boards, with a board being prepared", kind: "boards", w: 1432, h: 480 },
        { title: "Board", kind: "board", w: 1432, h: 520 },
        { title: "Boards, empty and the link is up", kind: "boardsEmpty", w: 704, h: 440 },
        { title: "Boards, empty while connecting (no verdict yet)", kind: "boardsWait", w: 704, h: 440 },
        { title: "How Cairn works (from the rail)", kind: "help", w: 704, h: 760 },
        { title: "Board, empty", kind: "boardEmpty", w: 704, h: 400 },
        { title: "Loading and connecting", kind: "loading", w: 704, h: 400 },
        { title: "Board loading", kind: "boardLoading", w: 704, h: 400 },
        { title: "Offline", kind: "offline", w: 704, h: 400 },
        { title: "Catching up", kind: "catching", w: 704, h: 400 },
        { title: "Core error", kind: "coreError", w: 704, h: 400 },
        { title: "First account", kind: "onboarding", w: 704, h: 560 }]

    ThreadFixtures { id: fx }
    Rectangle { anchors.fill: parent; color: Tokens.t.page }   // grabToImage skips the window colour
    Flow {
        id: flow
        x: Tokens.space.xl; y: Tokens.space.xl
        width: parent.width - 2 * Tokens.space.xl
        spacing: Tokens.space.xl
        Repeater {
            model: win.tiles
            Item {
                id: tile
                required property var modelData
                width: modelData.w; height: modelData.h + 28
                FakeCore { id: core }
                // Dialogs belong to the whole window: here they sit in their tile, without the scrim, so tiles do not hide each other.
                function show(d, fill) { d.modal = false; d.parent = main; d.open(); fill(d) }
                Text { text: tile.modelData.title; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small }
                Main {
                    id: main
                    y: 28; width: tile.modelData.w; height: tile.modelData.h
                    host: core; autoPoll: false
                    Component.onCompleted: {
                        var k = tile.modelData.kind
                        core.boards = k === "boardsEmpty" || k === "boardsWait" ? [] : win.boards
                        if (k === "boardsWait") core.net = { link: "Down", link_error: null }
                        if (k === "set") core.mutes = [{ key: "aa11", fingerprint: "aa11", label: "Moss (aa11bb22cc33)" }, { key: "bb22", fingerprint: "bb22", label: "uid 9c01aabbccdd" }]
                        core.boardInfo = Object.assign({}, core.boardInfo, { unread: k === "board" ? 3 : 0 })
                        core.threads = k === "boardEmpty" ? [] : win.threads
                        core.accounts = k === "onboarding" ? [] : core.accounts
                        if (k === "boards") core.outbox = [{ key: "k1", kind: "board", state: "mining", title: "Seed swap" }, { key: "k2", kind: "reply", state: "queued" }]
                        if (k === "offline") core.net = { link: "Ready", connection: "Disconnected", counters: { received_store: 0 } }
                        if (k.indexOf("thread") === 0) core.threadData = k === "threadMine" ? fx.sample({ mine: true, author: fx.aliasUid })
                            : k === "threadEmpty" ? Object.assign(fx.sample(), { replies: [] }) : k === "threadError" ? null : fx.sample()
                        if (k.indexOf("outbox") === 0 || k.indexOf("thread") === 0) core.outbox = k === "outboxEmpty" ? [] : fx.outbox()
                        if (k.indexOf("ob") === 0) core.accounts = []
                        if (k.indexOf("net") === 0) core.net = k === "netBad" ? Object.assign({}, win.netFull, { connection: "Disconnected", send_error: "no relay answered",
                            store_error: "no storage peer answered in 10 s" }) : win.netFull
                        if (k === "loading" || k === "outboxLoading" || k === "accLoading" || k === "netLoading") {
                            if (k === "outboxLoading") main.go("outbox")
                            if (k === "accLoading") main.go("accounts")
                            if (k === "netLoading") main.go("network")
                            return
                        }
                        if (k === "lockGate") { core.hasLock = true; core.lockPass = "correct horse"; core.locked = true }
                        if (k === "lockOn") { core.hasLock = true; core.lockPass = "correct horse" }
                        store.tick()
                        if (k === "lockGate") { main.children.filter(function (c) { return c.objectName === "unlockGate" })[0].field.text = "battery staple"
                            main.children.filter(function (c) { return c.objectName === "unlockGate" })[0].submit() }
                        if (k === "lockOff" || k === "lockOn") {
                            main.go("settings")
                            var sp = main.stack.currentItem
                            if (k === "lockOff") { sp.newPass.text = "correct horse"; sp.repeatPass.text = "correct hoarse"; sp.setLock() }
                            else { sp.removing = true; sp.currentPass.text = "wrong wrong"; sp.removeLock() }
                        }
                        if (k.indexOf("thread") === 0) {
                            main.openBoard("b1", "Rust help")
                            main.openThread("t1", "How do I rotate keys?")
                            if (k === "threadLoading") store.thread = null
                        }
                        if (k.indexOf("outbox") === 0) main.go("outbox")
                        if (k.indexOf("ob") === 0) {
                            var ob = main.children.filter(function (c) { return c.form !== undefined })[0]
                            ob.step = k === "ob0" ? 0 : k === "obModes" ? 1 : k === "ob1" ? 2 : 3
                            if (k === "ob2" || k === "ob2done") ob.form.name = "Personal"
                            ob.backedUp = k === "ob2done"
                        }
                        if (k.indexOf("acc") === 0) main.go("accounts")
                        if (k.indexOf("net") === 0) main.go("network")
                        if (k === "set") main.go("settings")
                        if (k === "accRotate") tile.show(main.stack.currentItem.rotateDialog, function (d) { main.stack.currentItem.ask(core.accounts[0]) })
                        if (k === "accExport") tile.show(main.stack.currentItem.exportDialog, function (d) { d.password = "correct horse"; d.submit() })
                        if (k === "accImport") tile.show(main.stack.currentItem.importDialog, function (d) {
                            d.blob = "cairn-acct-1:Zm9vYmFy"; d.password = "wrong password"; d.submit() })
                        if (k === "netBad") { main.stack.currentItem.droppedOpen = true; main.stack.currentItem.detailsOpen = true }
                        if (k === "boardsEmpty") main.stack.currentItem.settled = true
                        if (k === "help") tile.show(main.helpDialog, function (d) {})
                        if (k === "board" || k === "boardEmpty" || k === "boardLoading") openBoard("b1", "Rust help")
                        if (k === "boardLoading") store.board = null
                        if (k.indexOf("search") === 0) {
                            core.searchResults = k === "searchNone" ? [] : win.hits
                            core.holdSearch = k === "searchWait"
                            main.search.debounceMs = 10
                            if (k === "searchBoard") openBoard("b1", "Rust help")
                            main.focusSearch()
                            main.search.query = k === "searchNone" ? "zebra" : "rotat"
                        }
                        if (k === "catching" || k === "netCatch") { store.catchUpCount = 120; store.catchingUp = true }
                        if (k === "coreError") store.coreError = "No answer from the core"
                    }
                }
            }
        }
    }
    Timer {
        interval: 600; running: true
        onTriggered: win.contentItem.grabToImage(function (r) { r.saveToFile(win.args[1]); Qt.quit() })
    }
}
