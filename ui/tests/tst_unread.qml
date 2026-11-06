// Unread markers: chips and counts on the rows and the rail, the scroll to first_unread, when a thread is marked read, Mark all read.
// Run with scripts/qmltest.sh.
pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "../src"
import "../src/components"
import "../src/js/Format.js" as F

TestCase {
    id: tc
    name: "unread"
    width: 1100; height: 700
    visible: true
    when: windowShown

    FakeCore { id: fake }
    ThreadFixtures { id: fx }
    Component { id: mainC; Main { width: 1100; height: 700; autoPoll: false } }
    Component { id: tRowC; ThreadRow { width: 600 } }
    Component { id: bRowC; BoardRow { width: 600 } }

    function init() {
        fake.calls = []
        fake.boards = [{ id: "b1", name: "Rust help", description: "", threads: 2, created_ms: 1, last_ms: Date.now(), unread: 3 },
                       { id: "b2", name: "Garden", description: "", threads: 1, created_ms: 1, last_ms: Date.now(), unread: 2 }]
        fake.boardInfo = { id: "b1", name: "Rust help", description: "", min_pow: 12, unread: 3 }
        fake.threads = [{ id: "t1", title: "How do I rotate keys?", author: fx.uid, preview: "p", replies: 12, created_ms: 1, last_ms: 1,
                          retracted: false, muted: false, mod_hidden: false, state: null, mine: false, unread: 2, new: false }]
        fake.outbox = []; fake.drafts = []
        fake.net = { link: "Ready", connection: "Connected", counters: { received_store: 0 } }
        fake.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board" }]
        fake.actionReply = { ok: true }
        fake.threadData = fx.sample()
        fake.dirty = ["boards", "accounts", "outbox", "network", "drafts", "board:*", "thread:*"]
    }
    function find(item, name) {
        if (item.objectName === name) return item
        for (var i = 0; i < item.children.length; i++) { var r = find(item.children[i], name); if (r) return r }
        return null
    }
    function chips(item) {
        var out = []
        ;(function walk(o) { for (var i = 0; i < o.children.length; i++) { var c = o.children[i]; if (c.label !== undefined && c.isNew !== undefined && c.visible) out.push(c.label); walk(c) } })(item)
        return out
    }
    function count(method) { return fake.calls.filter(function (c) { return c.method === method }).length }
    function open(data) {
        if (data) fake.threadData = data
        var m = createTemporaryObject(mainC, tc, { host: fake })
        m.store.tick()
        m.openBoard("b1", "Rust help")
        m.stack.currentItem.opened("t1", "How do I rotate keys?")
        return m
    }

    function test_unread_text_and_cap() {
        compare(F.unreadText(3), "3 unread")
        compare(F.unreadText(250), "99+ unread")
    }

    function test_board_row_chip_and_name() {
        var r = createTemporaryObject(bRowC, tc, { board: { id: "b", name: "Rust help", threads: 4, unread: 3 } })
        compare(chips(r), ["3 unread"])
        compare(r.Accessible.name, "Rust help, 4 threads, 3 unread")
        var q = createTemporaryObject(bRowC, tc, { board: { id: "b", name: "Garden", threads: 1, unread: 0 } })
        compare(chips(q), [])
        compare(q.Accessible.name, "Garden, 1 thread")
        var p = createTemporaryObject(bRowC, tc, { board: { name: "Seed", unread: 5 }, pending: true })
        compare(chips(p), [])
    }

    function test_thread_row_chip_new_and_name() {
        var r = createTemporaryObject(tRowC, tc, { thread: { id: "t", title: "A", author: fx.uid, replies: 2, unread: 2, new: false, created_ms: 1, last_ms: 1 } })
        compare(chips(r), ["2 unread"])
        verify(r.Accessible.name.indexOf(", 2 unread") > 0)
        var n = createTemporaryObject(tRowC, tc, { thread: { id: "t", title: "B", author: fx.uid, replies: 0, unread: 0, new: true, created_ms: 1, last_ms: 1 } })
        compare(chips(n), ["New"])
        verify(n.Accessible.name.indexOf(", new") > 0)
        var z = createTemporaryObject(tRowC, tc, { thread: { id: "t", title: "C", author: fx.uid, replies: 1, created_ms: 1, last_ms: 1 } })
        compare(chips(z), [])
    }

    function test_rail_boards_item_sums_unread() {
        var m = createTemporaryObject(mainC, tc, { host: fake })
        m.store.tick()
        compare(m.store.unread, 5)
        var rail = find(m, "rail:boards")
        compare(rail.count, 5)
        compare(rail.Accessible.name, "Boards, 5 unread")
        compare(find(m, "rail:outbox").Accessible.name, "Outbox")
    }

    function test_board_page_marks_nothing_until_mark_all_read() {
        var m = createTemporaryObject(mainC, tc, { host: fake })
        m.store.tick()
        m.openBoard("b1", "Rust help")
        wait(50)
        compare(count("mark_read"), 0)
        var btn = find(m.stack.currentItem, "markAllRead")
        verify(btn.visible)
        compare(btn.Accessible.description, "3 unread")
        fake.boardInfo = { id: "b1", name: "Rust help", description: "", min_pow: 12, unread: 0 }
        btn.clicked()
        compare(count("mark_read"), 1)
        compare(fake.last("mark_read").args, ["board", "b1"])
        compare(m.store.board.board.unread, 0)             // refetched at once
        verify(!btn.visible)
    }

    function test_thread_scrolls_to_first_unread() {
        var d = fx.sample(); d.first_unread = "r6"
        var m = open(d)
        var pg = m.stack.currentItem
        compare(pg.targetIndex(), 5)
        tryVerify(function () { return pg.list.contentY > pg.list.originY + 100 })     // contentY starts at originY: the header sits above row 0
        tryVerify(function () { var it = pg.list.itemAtIndex(5); return it !== null && it.y >= pg.list.contentY - 1 && it.y < pg.list.contentY + 40 })
    }
    function test_thread_without_unread_stays_at_the_top() {
        var m = open()
        var pg = m.stack.currentItem
        compare(pg.targetIndex(), -1)
        wait(50)
        compare(pg.list.contentY, pg.list.originY)
    }
    function test_search_hit_post_wins_over_first_unread_and_is_taken_once() {
        var d = fx.sample(); d.first_unread = "r6"
        var m = createTemporaryObject(mainC, tc, { host: fake })
        fake.threadData = d
        m.store.tick()
        m.openBoard("b1", "Rust help")
        m.store.jumpPost = "r2"
        m.stack.currentItem.opened("t1", "x")
        var pg = m.stack.currentItem
        compare(pg.targetIndex(), 1)
        tryCompare(m.store, "jumpPost", "")
    }

    function test_mark_read_after_the_wait_not_before() {
        var m = open()
        var pg = m.stack.currentItem
        pg.readMs = 300
        pg.readTimer.restart()
        wait(100)
        compare(count("mark_read"), 0)
        tryVerify(function () { return tc.count("mark_read") === 1 }, 1500)
        compare(fake.last("mark_read").args, ["thread", "t1"])
        wait(500)
        compare(count("mark_read"), 1)                      // once
    }

    function test_mark_read_at_the_end_only_after_the_reader_scrolls() {
        var d = fx.sample()
        var m = open(d)
        var pg = m.stack.currentItem
        pg.readMs = 100000
        pg.readTimer.stop()
        compare(count("mark_read"), 0)
        pg.list.scrolled = true                            // what movementStarted does
        pg.list.positionViewAtEnd()
        tryVerify(function () { return count("mark_read") >= 1 })
    }

    function test_short_thread_is_not_marked_just_by_being_short() {
        var d = fx.sample(); d.replies = d.replies.slice(0, 1)
        var m = open(d)
        var pg = m.stack.currentItem
        pg.readTimer.stop()
        wait(100)
        compare(count("mark_read"), 0)
    }
}
