// Store dirty handling against a fake bridge (no core). Run with scripts/qmltest.sh.
import QtQuick
import QtTest
import "../src"

TestCase {
    id: tc
    name: "store"

    // Answers every call from `replies`; `dirty` and `fail` are what the next changes() says.
    QtObject {
        id: fake
        property var calls: []
        property var dirty: []
        property int rev: 1
        property bool fail: false
        function reset() { calls = []; dirty = []; fail = false }
        function callModule() { return "" }   // Core.send wants both, as the real bridge has
        function callModuleAsync(mod, method, args, cb) {
            calls.push(method + (args.length ? ":" + args[0] : ""))
            if (fail) { cb("{\"error\":\"boom\"}"); return }
            var r = { ok: true }
            if (method === "changes") { r.rev = rev; r.dirty = dirty }
            else if (method === "boards_list") r.boards = [{ id: "b1" }]
            else if (method === "board_view") r.id = args[0]
            else if (method === "thread_view") r.id = args[0]
            else if (method === "outbox_list") r.entries = []
            else if (method === "accounts_list") r.accounts = []
            else if (method === "drafts_list") r.drafts = []
            else if (method === "network_status") { r.link = "Ready"; r.connection = "Connected"; r.counters = { received_store: 0 } }
            cb(JSON.stringify(r))
        }
    }
    Store { id: store; bridge: fake; autoPoll: false }

    function init() {
        fake.reset()
        store.openBoard("")
        store.openThread("")
        store.rev = "1"
        fake.rev = 2
        store.failures = 0
        store.catchingUp = false
        store.lastStoreCount = -1
        store.coreError = ""
    }

    function test_first_tick_fetches_everything_global_once() {
        store.rev = ""
        fake.dirty = ["boards", "board:*", "thread:*", "outbox", "accounts", "network", "drafts"]
        store.tick()
        compare(fake.calls[0], "changes:")
        // no board or thread is open, so board:* and thread:* fetch nothing
        compare(fake.calls.filter(function (c) { return c.indexOf("_view") > 0 }).length, 0)
        verify(fake.calls.indexOf("boards_list") > 0)
        verify(fake.calls.indexOf("network_status") > 0)
        compare(store.boards.length, 1)
        compare(store.linkState, "online")
        compare(store.coreError, "")
        compare(store.rev, "2")
        verify(!store.busy)
    }

    function test_only_dirty_data_is_refetched() {
        store.openBoard("b1")
        store.openThread("t1")
        fake.reset()
        fake.dirty = ["board:other", "thread:other"]
        store.tick()
        compare(fake.calls, ["changes:1"])
        fake.reset()
        fake.rev = 3
        fake.dirty = ["board:b1", "accounts"]
        store.tick()
        compare(fake.calls, ["changes:2", "board_view:b1", "accounts_list"])
    }

    function test_outbox_dirty_also_refetches_open_thread() {
        store.openThread("t1")
        fake.reset()
        fake.dirty = ["outbox"]
        store.tick()
        compare(fake.calls, ["changes:1", "outbox_list", "thread_view:t1"])
        // a wildcard reaches every open view
        store.openBoard("b1")
        fake.reset()
        fake.rev = 3
        fake.dirty = ["board:*", "thread:*"]
        store.tick()
        compare(fake.calls, ["changes:2", "board_view:b1", "thread_view:t1"])
    }

    function test_error_sets_coreError_and_recovers() {
        fake.fail = true
        store.tick()
        verify(store.coreError !== "")
        compare(store.failures, 1)
        verify(!store.busy)
        fake.fail = false
        fake.dirty = []
        store.tick()
        compare(store.coreError, "")
        compare(store.failures, 0)
    }

    function test_link_summary() {
        compare(store.deriveLink(null, false), "connecting")
        compare(store.deriveLink({ link: "Starting" }, false), "connecting")
        compare(store.deriveLink({ link: "Down", link_error: "no Delivery" }, false), "offline")
        compare(store.deriveLink({ link: "Ready", connection: "Disconnected" }, false), "offline")
        compare(store.deriveLink({ link: "Ready", connection: "PartiallyConnected" }, false), "online")
        compare(store.deriveLink({ link: "Ready", connection: "Connected" }, true), "catchingUp")
        compare(store.deriveLink({ link: "Ready", connection: "Connected", send_error: "x" }, false), "offline")
        compare(store.deriveLink({ link: "Ready", connection: "Connected" }, false), "online")
        compare(store.deriveLink({ link: "Ready" }, false), "connecting")
        compare(store.deriveLink({ link: "Ready", connection: "garbage" }, false), "connecting")
    }

    function test_catch_up_follows_storage_counter() {
        store.watchCatchUp({ counters: { received_store: 10 } })
        verify(!store.catchingUp)
        store.watchCatchUp({ counters: { received_store: 40 } })
        verify(store.catchingUp)
        compare(store.catchUpCount, 30)
    }
}
