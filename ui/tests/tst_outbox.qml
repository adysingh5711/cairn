// OutboxPage inside the shell, on FakeCore: groups, counts, plain failure words with the retry timer, Retry now,
// Edit (outbox_edit, then the Composer only once the Store holds the draft), nothing to edit on sent or refused-less kinds.
pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "../src"
import "../src/js/Format.js" as F

TestCase {
    id: tc
    name: "outbox"
    width: 1100; height: 700
    visible: true
    when: windowShown

    FakeCore { id: fake }
    ThreadFixtures { id: fx }
    Component { id: mainC; Main { width: 1100; height: 700; autoPoll: false } }

    function init() {
        fake.calls = []
        fake.boards = [{ id: "b1", name: "Rust help", description: "", threads: 1, created_ms: 1, last_ms: Date.now() }]
        fake.outbox = fx.outbox()
        fake.drafts = [{ key: "o1", title: "", text: "I set per-board keys but the old posts still show the previous key.", at: 1 },
                       { key: "o2", title: "How do I rotate keys?", text: "I set per-board keys", at: 1 }]
        fake.net = { link: "Ready", connection: "Connected", counters: { received_store: 0 } }
        fake.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board" }]
        fake.actionReply = { ok: true }
        fake.dirty = ["boards", "accounts", "outbox", "network", "drafts"]
    }
    function open() {
        var m = createTemporaryObject(mainC, tc, { host: fake })
        m.store.tick()
        m.go("outbox")
        m.stack.currentItem.now = fx.now
        return m
    }
    function row(m, key) {
        var pg = m.stack.currentItem, i = pg.rows.findIndex(function (r) { return r.e.key === key })
        if (i < 0) return null
        pg.list.positionViewAtIndex(i, ListView.Contain)
        tryVerify(function () { return pg.list.itemAtIndex(i) !== null })
        return pg.list.itemAtIndex(i)
    }
    function buttons(item) {
        var out = []
        ;(function walk(o) {
            for (var i = 0; i < o.children.length; i++) {
                var c = o.children[i]
                if (c.visible && c.Accessible.role === Accessible.Button) out.push(c.text)
                walk(c)
            }
        })(item)
        return out
    }

    function test_groups_counts_and_old_sent_entries() {
        var m = open()
        var pg = m.stack.currentItem
        compare(m.page, "outbox")
        compare(pg.rows.map(function (r) { return r.group }).join("|"),
                ["Needs you", "Needs you", "In progress", "In progress", "In progress", "In progress", "Sent in the last 24 h", "Sent in the last 24 h"].join("|"))
        compare(pg.counts.pending, 4); compare(pg.counts.failed, 2); compare(pg.counts.sent, 2)
        verify(!pg.rows.some(function (r) { return r.e.key === "o9" }))        // sent 30 h ago: left out
        compare(m.pendingCount, 6)
    }

    function test_failed_rows_say_why_in_plain_words() {
        var m = open()
        var refused = row(m, "o1"), failed = row(m, "o2")
        verify(refused !== null && failed !== null)
        compare(refused.info.label, "Refused")
        compare(failed.info.label, "Failed")
        compare(refused.target, "Reply in Rust help")
        compare(failed.target, "New thread in Rust help")
        compare(F.failLine(refused.entry, refused.now), "This board refused the post: text too long for this board. Edit and send again.")
        compare(F.failLine(failed.entry, failed.now), "Failed: no connection to the Logos network · tries 3 · retry in 40 s")
        failed.now = fx.now + 30000
        verify(F.failLine(failed.entry, failed.now).slice(-13) === "retry in 10 s")
    }

    function test_retry_only_when_it_can_retry_and_edit_only_for_threads_and_replies() {
        var m = open()
        compare(buttons(row(m, "o1")).join(), "Edit,Discard")           // refused: the board said no, so no Retry, but it can go
        compare(buttons(row(m, "o2")).join(), "Retry now,Edit,Discard")
        compare(buttons(row(m, "o3")).join(), "Edit")                   // still preparing: can go back to a draft
        compare(buttons(row(m, "o4")).join(), "")
        compare(buttons(row(m, "o6")).join(), "")                        // an edit of a post has no Composer to come back to
        compare(buttons(row(m, "o7")).join(), "Open")                  // sent: on the network, opens its thread
        compare(buttons(row(m, "o8")).join(), "Open")                  // a sent retraction opens the thread it was in
    }

    function test_discard_asks_first_then_calls_the_core_and_refreshes() {
        var m = open()
        var pg = m.stack.currentItem
        row(m, "o1").discard()
        pg.discarding = row(m, "o1").entry
        pg.discardDialog.open()
        tryVerify(function () { return pg.discardDialog.opened })
        verify(pg.discardDialog.message.indexOf("not sent") > 0)
        compare(fake.last("outbox_discard"), null)             // nothing happens before the confirm
        pg.discardDialog.confirmed()
        compare(JSON.stringify(fake.last("outbox_discard").args), JSON.stringify(["o1"]))
        compare(pg.error, "")
        pg.discardDialog.close()
    }
    function test_discard_error_is_shown_and_sent_row_opens_the_thread() {
        var m = open()
        fake.actionReply = { ok: false, error: { code: "not_found", message: "no such outbox entry" } }
        m.stack.currentItem.discard(row(m, "o1").entry)
        verify(m.stack.currentItem.error.indexOf("no such outbox entry") > 0)
        fake.threadData = null
        row(m, "o7").open()
        compare(m.page, "boards")
        compare(m.stack.depth, 3)
        compare(m.store.threadId, "t1")
        compare(m.crumbs[1], "Rust help")
    }
    function test_preparing_row_explains_itself() {
        var m = open()
        var r = row(m, "o3")
        compare(r.info.label, "Preparing")
        verify(r.Accessible.name.length > 0)
    }

    function test_retry_now_calls_the_core_and_refreshes() {
        var m = open()
        row(m, "o2").retry()
        compare(JSON.stringify(fake.last("outbox_retry").args), JSON.stringify(["o2"]))
        verify(fake.calls.filter(function (c) { return c.method === "outbox_list" }).length >= 2)
        compare(m.stack.currentItem.error, "")
    }

    function test_retry_error_is_shown() {
        var m = open()
        fake.actionReply = { ok: false, error: { code: "not_found", message: "no such outbox entry" } }
        row(m, "o2").retry()
        verify(m.stack.currentItem.error.indexOf("no such outbox entry") > 0)
    }

    function test_edit_reopens_the_composer_on_the_draft() {
        var m = open()
        var pg = m.stack.currentItem
        row(m, "o1").edit()
        compare(JSON.stringify(fake.last("outbox_edit").args), JSON.stringify(["o1"]))
        tryVerify(function () { return pg.dialogLoader.item !== null && pg.dialogLoader.item.opened })
        var d = pg.dialogLoader.item, c = d.composer
        compare(c.kind, "reply"); compare(c.board, "b1"); compare(c.thread, "t1"); compare(c.draftId, "o1")
        compare(c.text, "I set per-board keys but the old posts still show the previous key.")
        verify(d.notice.indexOf("This board refused the post: text too long") === 0)
        c.post()                                           // posted under the same key, so the core makes one post
        compare(fake.last("reply_create").args[6], "o1")
        tryVerify(function () { return pg.dialogLoader.item === null })
    }

    function test_edit_of_a_thread_restores_the_title() {
        var m = open()
        var pg = m.stack.currentItem
        row(m, "o2").edit()
        tryVerify(function () { return pg.dialogLoader.item !== null && pg.dialogLoader.item.opened })
        compare(pg.dialogLoader.item.composer.title, "How do I rotate keys?")
        compare(pg.dialogLoader.item.composer.kind, "thread")
        pg.dialogLoader.item.close()
        tryVerify(function () { return pg.dialogLoader.item === null })
    }

    function test_composer_waits_until_the_store_has_the_draft() {
        var m = open()
        var pg = m.stack.currentItem
        fake.drafts = []                                    // the core made the draft, the Store has not fetched it
        m.store.drafts = []
        row(m, "o1").edit()
        verify(pg.waiting)
        compare(pg.dialogLoader.item, null)
        fake.drafts = [{ key: "o1", title: "", text: "back again", at: 2 }]
        m.store.tick(); m.store.fetchNow("drafts")
        tryVerify(function () { return pg.dialogLoader.item !== null && pg.dialogLoader.item.opened })
        compare(pg.dialogLoader.item.composer.text, "back again")
        verify(!pg.waiting)
    }

    function test_edit_error_keeps_the_entry() {
        var m = open()
        fake.actionReply = { ok: false, error: { code: "not_found", message: "no such draft or outbox entry" } }
        row(m, "o1").edit()
        verify(m.stack.currentItem.error.indexOf("no such draft") > 0)
        compare(m.stack.currentItem.dialogLoader.item, null)
    }

    function test_empty_and_loading() {
        fake.outbox = []
        var m = open()
        verify(m.stack.currentItem.rows.length === 0); verify(m.stack.currentItem.entries !== null)
        m.store.outbox = null
        compare(m.stack.currentItem.entries, null)
    }

    function test_live_state_change_moves_a_row_between_groups() {
        var m = open()
        var pg = m.stack.currentItem
        var list = fx.outbox()
        list[2].state = "sent"
        fake.outbox = list
        fake.dirty = ["outbox"]
        m.store.tick()
        compare(pg.counts.pending, 3); compare(pg.counts.sent, 3)
        compare(row(m, "o3").info.label, "Sent")
    }
}
