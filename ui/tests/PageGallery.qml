// TEMPORARY, not shipped: the shell with the Boards and Board pages in every state, each tile its own Main on a FakeCore, for review.
// Run by scripts/ui-shots.sh: qml PageGallery.qml -- dark|light <out.png> [pages|thread|outbox]  (the third argument picks the set of tiles)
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
        { id: "b1", name: "Rust help", description: "Ask anything about the core.", threads: 42, created_ms: 1, last_ms: now - 300000 },
        { id: "b2", name: "Logos testnet 0.4", description: "Notes from people running a node on the new testnet.", threads: 9, created_ms: 1, last_ms: now - 7200000 },
        { id: "b3", name: "Garden", description: "", threads: 0, created_ms: 1, last_ms: now - 86400000 * 3 }]
    readonly property var threads: [
        th(uid, "How do I rotate keys?", "I set per-board but the old posts still show the previous key. Is that expected?"),
        th(aliasUid, "Per-board keys and old posts", "Sent a test post a minute ago.", { state: "sending", mine: true, replies: 0 }),
        th(anon, "A question nobody can trace back to me", "Short and anonymous.", { replies: 1, last_ms: now - 86400000 })]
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
            { title: "Outbox loading", kind: "outboxLoading", w: 704, h: 400 }]
    })
    readonly property var tiles: allTiles[set] || pageTiles
    readonly property var pageTiles: [
        { title: "Boards, with a board being prepared", kind: "boards", w: 1432, h: 480 },
        { title: "Board", kind: "board", w: 1432, h: 520 },
        { title: "Boards, empty", kind: "boardsEmpty", w: 704, h: 400 },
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
                Text { text: tile.modelData.title; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small }
                Main {
                    id: main
                    y: 28; width: tile.modelData.w; height: tile.modelData.h
                    host: core; autoPoll: false
                    Component.onCompleted: {
                        var k = tile.modelData.kind
                        core.boards = k === "boardsEmpty" ? [] : win.boards
                        core.threads = k === "boardEmpty" ? [] : win.threads
                        core.accounts = k === "onboarding" ? [] : core.accounts
                        if (k === "boards") core.outbox = [{ key: "k1", kind: "board", state: "mining", title: "Seed swap" }, { key: "k2", kind: "reply", state: "queued" }]
                        if (k === "offline") core.net = { link: "Ready", connection: "Disconnected", counters: { received_store: 0 } }
                        if (k.indexOf("thread") === 0) core.threadData = k === "threadMine" ? fx.sample({ mine: true, author: fx.aliasUid })
                            : k === "threadEmpty" ? Object.assign(fx.sample(), { replies: [] }) : k === "threadError" ? null : fx.sample()
                        if (k.indexOf("outbox") === 0) core.outbox = k === "outboxEmpty" ? [] : fx.outbox()
                        if (k === "loading" || k === "outboxLoading") { if (k === "outboxLoading") main.go("outbox"); return }
                        store.tick()
                        if (k.indexOf("thread") === 0) {
                            main.openBoard("b1", "Rust help")
                            main.openThread("t1", "How do I rotate keys?")
                            if (k === "threadLoading") store.thread = null
                        }
                        if (k.indexOf("outbox") === 0) main.go("outbox")
                        if (k === "board" || k === "boardEmpty" || k === "boardLoading") openBoard("b1", "Rust help")
                        if (k === "boardLoading") store.board = null
                        if (k === "catching") { store.catchUpCount = 120; store.catchingUp = true }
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
