// Shell and pages against FakeCore (no core): rail, shortcuts, breadcrumb, Esc, banners per link state, empty and loading states,
// the new-board flow and the first-account flow.
pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "../src"

TestCase {
    id: tc
    name: "pages"
    width: 1100; height: 700
    visible: true
    when: windowShown

    FakeCore { id: fake }
    Component { id: mainC; Main { width: 1100; height: 700; autoPoll: false } }

    readonly property var boards: [
        { id: "b1", name: "Rust help", description: "Ask anything about the core.", threads: 42, created_ms: 1, last_ms: Date.now() - 300000 },
        { id: "b2", name: "Logos testnet 0.4", description: "", threads: 1, created_ms: 1, last_ms: Date.now() - 7200000 }]
    readonly property var threads: [
        { id: "t1", title: "How do I rotate keys?", author: { kind: "uid", key: "3fa2c1d4e5f6aa", fingerprint: "3fa2c1d4e5f6", label: "uid 3fa2c1d4e5f6" },
          preview: "I set per-board but", replies: 12, created_ms: Date.now() - 7200000, last_ms: Date.now() - 300000,
          retracted: false, muted: false, mod_hidden: false, state: null, mine: false }]

    function init() {
        fake.calls = []
        fake.boards = boards; fake.threads = threads; fake.outbox = []
        fake.net = { link: "Ready", connection: "Connected", counters: { received_store: 0 } }
        fake.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board" }, { id: "77b0e9c4a1d2f300", name: "Work", policy: "never" }]
        fake.createReply = { ok: true, local_id: "k1", state: "mining" }
    }
    function make(tick) {
        var m = createTemporaryObject(mainC, tc, { host: fake })
        if (tick !== false) m.store.tick()
        return m
    }
    function find(item, name) {
        if (item.objectName === name) return item
        for (var i = 0; i < item.children.length; i++) { var r = find(item.children[i], name); if (r) return r }
        return null
    }

    function test_loading_then_boards() {
        var m = make(false)
        compare(m.store.boards, null)
        verify(m.stack.currentItem.boards === null)
        m.store.tick()
        compare(m.stack.currentItem.rows.length, 2)
        verify(!m.stack.currentItem.empty)
        compare(m.crumbs.join(), "Boards")
    }

    function test_empty_boards_only_after_the_link_has_settled() {
        fake.boards = []
        var m = make()
        var pg = m.stack.currentItem
        verify(!pg.empty)                                      // online, but only just
        verify(pg.waiting)
        tryVerify(function () { return pg.empty }, 6000)
        verify(pg.waiting === false)
    }
    function test_no_empty_verdict_while_connecting_or_offline() {
        fake.boards = []
        fake.net = { link: "Down", link_error: null }
        var m = make()
        var pg = m.stack.currentItem
        pg.settleMs = 10
        verify(pg.waiting && !pg.empty)
        compare(find(pg, "waiting").lead, "Connecting to the Logos network…")
        fake.net = { link: "Down", link_error: "no relay" }
        m.store.fetchNow("network")
        tryCompare(m.store, "linkState", "offline")
        compare(find(pg, "waiting").lead, "You are offline. Boards appear when you reconnect.")
        wait(50)
        verify(!pg.empty)
    }

    function test_rail_click_and_shortcuts() {
        var m = make()
        mouseClick(find(m, "rail:network"))
        compare(m.page, "network")
        compare(m.crumbs.join(), "Network")
        keyClick(Qt.Key_2, Qt.ControlModifier); compare(m.page, "outbox")
        keyClick(Qt.Key_3, Qt.ControlModifier); compare(m.page, "accounts")
        keyClick(Qt.Key_5, Qt.ControlModifier); compare(m.page, "settings")
        keyClick(Qt.Key_1, Qt.ControlModifier); compare(m.page, "boards")
    }

    function test_rail_collapses_and_counts_outbox() {
        fake.outbox = [{ key: "a", kind: "thread", state: "mining" }, { key: "b", kind: "reply", state: "sent" }]
        var m = make()
        compare(m.pendingCount, 1)
        compare(find(m, "rail:outbox").width, 204)
        m.width = 900
        tryCompare(find(m, "rail:outbox"), "width", 40)
    }

    function test_board_breadcrumb_and_esc() {
        var m = make()
        m.openBoard("b1", "Rust help")
        compare(m.stack.depth, 2)
        compare(m.store.boardId, "b1")
        compare(m.crumbs.join(), "Boards,Rust help")
        compare(m.stack.currentItem.threads.length, 1)
        keyClick(Qt.Key_Escape)
        compare(m.stack.depth, 1); compare(m.store.boardId, ""); compare(m.crumbs.join(), "Boards")
        m.openBoard("b1", "Rust help")
        keyClick(Qt.Key_Backspace)
        compare(m.stack.depth, 1)
        m.openBoard("b1", "Rust help")
        mouseClick(find(m, "crumb0"))
        compare(m.stack.depth, 1)
        m.openBoard("b1", "Rust help")
        mouseClick(find(m, "rail:boards"))
        compare(m.stack.depth, 1)
        keyClick(Qt.Key_Escape)                  // already at the top: nothing happens
        compare(m.stack.depth, 1)
    }

    function test_board_states() {
        var m = make()
        fake.threads = []
        m.openBoard("b1", "Rust help")
        verify(m.stack.currentItem.empty)
        m.up()
        m.store.board = null
        m.openBoard("b1", "Rust help")
        m.store.board = null                     // loading: the skeleton shows, the title falls back to the list's name
        compare(m.boardTitle, "Rust help")
    }

    function test_banners_per_link_state() {
        var m = make()
        var slot = find(m, "bannerSlot")
        compare(m.store.linkState, "online"); verify(!slot.visible); compare(m.notice, null)
        m.store.network = { link: "Ready", connection: "Disconnected", counters: { received_store: 0 } }
        verify(slot.visible); compare(slot.kind, "warn")
        compare(slot.text, "Offline. Your posts are saved. They go out after you reconnect.")
        compare(slot.actionText, "Details")
        slot.action()
        compare(m.page, "network")
        m.store.network = null
        compare(slot.kind, "info"); verify(slot.busy)
        compare(slot.text, "Connecting to the Logos network… You can still post. Your post goes out after the connection opens.")
        m.store.network = { link: "Ready", connection: "Connected", counters: { received_store: 0 } }
        m.store.catchUpCount = 120; m.store.catchingUp = true
        compare(slot.text, "Catching up: 120 new posts"); verify(find(m, "catchUpBar").visible)
        m.store.catchingUp = false
        verify(!slot.visible); verify(!find(m, "catchUpBar").visible)
        m.store.coreError = "No answer from the core"
        compare(slot.kind, "danger"); verify(slot.text.indexOf("No answer from the core") > 0)
    }

    function test_new_board_flow() {
        var m = make()
        var d = m.stack.currentItem.dialog
        d.open()
        tryVerify(function () { return d.opened })
        verify(d.blocker.indexOf("name") > 0)
        d.name = "Garden"; d.description = "Seeds and soil"
        compare(d.blocker, "")
        d.accountSelect.accountId = "77b0e9c4a1d2f300"
        d.submit()
        compare(JSON.stringify(fake.last("board_create").args), JSON.stringify(["77b0e9c4a1d2f300", "Garden", "Seeds and soil"]))
        tryVerify(function () { return !d.opened })
        compare(d.name, "")
        // The core says it is mining: the board shows as Preparing until it is on the network.
        fake.outbox = [{ key: "k1", kind: "board", state: "mining", title: "Garden" }]
        m.store.outbox = fake.outbox
        compare(m.stack.currentItem.rows[0].pending, true)
        compare(m.stack.currentItem.rows[0].name, "Garden")
    }

    function test_new_board_dialog_says_who_signs_the_board() {
        var m = make()
        var d = m.stack.currentItem.dialog
        fake.calls = []
        d.open()
        tryVerify(function () { return d.opened })
        compare(JSON.stringify(fake.last("identity_preview").args), JSON.stringify(["3fa2c1d4e5f6aa11", "", "uid"]))
        verify(d.fingerprint.length === 12)
        var t = ""
        ;(function walk(o) { for (var i = 0; i < o.children.length; i++) { var c = o.children[i]; if (c.text && c.text.indexOf("signed with a key") >= 0) t = c.text; walk(c) } })(d.contentItem)
        verify(t.indexOf("(" + d.fingerprint + ")") > 0 && t.indexOf("public") > 0 && t.indexOf("moderator") > 0)
        d.close()
    }

    function test_mined_board_is_listed_once() {
        var m = make()
        // Found in the first real run: the core lists the board while its outbox entry is still unsent.
        fake.boards = [{ id: "ab12", name: "Garden", description: "", threads: 0, last_ms: 0 }]
        m.store.boards = fake.boards
        m.store.outbox = [{ key: "k1", kind: "board", state: "queued", title: "Garden", id: "ab12" }]
        compare(m.stack.currentItem.rows.length, 1)
        compare(m.stack.currentItem.rows[0].pending, false)
    }

    function test_new_board_error_keeps_text() {
        var m = make()
        var d = m.stack.currentItem.dialog
        fake.createReply = { ok: false, error: { code: "invalid", message: "name too long" } }
        d.open()
        tryVerify(function () { return d.opened })
        d.name = "Garden"
        d.submit()
        verify(d.error.indexOf("name too long") > 0)
        compare(d.name, "Garden"); verify(d.opened)
    }

    function test_new_thread_opens_composer() {
        var m = make()
        m.openBoard("b1", "Rust help")
        var d = m.stack.currentItem.dialog
        d.open()
        tryVerify(function () { return d.opened })
        compare(d.composer.kind, "thread"); compare(d.composer.board, "b1")
        compare(d.heading, "New thread in Rust help")
    }

    function test_first_account_gate() {
        fake.accounts = []
        var m = make()
        verify(m.needsAccount)
        verify(m.onboarding)
        var gate = m.children.filter(function (c) { return c.form !== undefined })[0]
        verify(gate.visible)
        compare(gate.step, 0)
        gate.step = 2
        compare(gate.form.nameField.text, "")
        gate.form.nameField.text = "Mira"
        gate.form.policy = "never"
        gate.create()
        compare(JSON.stringify(fake.last("account_create").args), JSON.stringify(["Mira", "never"]))
        verify(!m.needsAccount)
        verify(m.onboarding)            // the backup step is still on screen
        compare(gate.step, 3)
        gate.done()
        verify(!m.onboarding)
    }
}
