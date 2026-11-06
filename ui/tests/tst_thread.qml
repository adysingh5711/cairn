// ThreadPage inside the shell, on FakeCore: reply flow, retract confirm, Edit only on your own non-anonymous posts, depth cap,
// pending badge refresh, scroll kept on refresh, a 500-reply thread. Run with scripts/qmltest.sh.
pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "../src"

TestCase {
    id: tc
    name: "thread"
    width: 1100; height: 700
    visible: true
    when: windowShown

    FakeCore { id: fake }
    ThreadFixtures { id: fx }
    Component { id: mainC; Main { width: 1100; height: 700; autoPoll: false } }

    function init() {
        fake.calls = []
        fake.boards = [{ id: "b1", name: "Rust help", description: "", threads: 1, created_ms: 1, last_ms: Date.now() }]
        fake.threads = []
        fake.outbox = []
        fake.drafts = []
        fake.net = { link: "Ready", connection: "Connected", counters: { received_store: 0 } }
        fake.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board" }, { id: "77b0e9c4a1d2f300", name: "Work", policy: "never" }]
        fake.createReply = { ok: true, local_id: "k1", state: "mining" }
        fake.actionReply = { ok: true }
        fake.threadData = fx.sample()
        fake.dirty = ["boards", "accounts", "outbox", "network", "drafts", "board:*", "thread:*"]
    }
    // The sample thread with r3 (mine, Mira with key) already on the network, so Edit and Retract go to the core.
    function sentSample() {
        var d = fx.sample()
        d.replies[2].post.state = "sent"
        return d
    }
    // Opens the thread the way a user does: Boards, the board, then a row.
    function open() {
        var m = createTemporaryObject(mainC, tc, { host: fake })
        m.store.tick()
        m.openBoard("b1", "Rust help")
        m.stack.currentItem.opened("t1", "How do I rotate keys?")
        return m
    }
    // The delegate of reply i. ListView builds delegates on the next polish, so wait for it.
    function row(m, i) {
        var list = m.stack.currentItem.list
        list.positionViewAtIndex(i, ListView.Contain)
        tryVerify(function () { return list.itemAtIndex(i) !== null })
        return list.itemAtIndex(i)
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

    function test_open_from_board_breadcrumb_and_esc() {
        var m = open()
        compare(m.stack.depth, 3)
        compare(m.store.threadId, "t1")
        compare(m.crumbs.join(), "Boards,Rust help,How do I rotate keys?")
        compare(m.stack.currentItem.list.count, 12)
        keyClick(Qt.Key_Escape)
        compare(m.stack.depth, 2); compare(m.store.threadId, ""); compare(m.store.boardId, "b1")
        m.stack.currentItem.opened("t1", "How do I rotate keys?")
        m.upTo(1)
        compare(m.stack.depth, 1); compare(m.store.boardId, "")
    }

    function test_depth_cap_quote_and_missing_parent() {
        var m = open()
        var pg = m.stack.currentItem
        compare(row(m, 3).level, 3); verify(!row(m, 3).deep); compare(row(m, 3).contextLine, "")
        var deep = row(m, 4)
        compare(deep.depth, 4); compare(deep.level, 3); verify(deep.deep)
        compare(deep.contextLine, "replying to uid 9c01aabbccdd: Level three, the last indent.")
        compare(row(m, 0).level, 0)
        compare(row(m, 11).contextLine, "Reply to a post not yet received")
        verify(pg.missing)
        pg.list.positionViewAtBeginning()
        compare(m.stack.currentItem.replies.length, 12)
    }

    function test_no_missing_note_and_empty_state() {
        var d = fx.sample()
        d.replies = d.replies.slice(0, 2)
        fake.threadData = d
        var m = open()
        verify(!m.stack.currentItem.missing); verify(!m.stack.currentItem.empty)
        d.replies = []
        fake.threadData = d
        m.store.openThread("t1")
        verify(m.stack.currentItem.empty)
    }

    function test_loading_and_error() {
        fake.threadData = null
        var m = open()
        verify(m.store.threadError.indexOf("no such thread") > 0)
        compare(m.stack.currentItem.view, null)
        m.store.thread = null; m.store.threadError = ""
        compare(m.crumbs[2], "How do I rotate keys?")      // the title from the board list while loading
    }

    function test_reply_flow_waits_for_drafts() {
        var m = open()
        var pg = m.stack.currentItem
        m.store.drafts = null
        row(m, 1).card.reply()
        verify(pg.waiting); verify(!pg.replyDialog.opened)
        m.store.drafts = []
        verify(!pg.waiting)
        tryVerify(function () { return pg.replyDialog.opened })
        var c = pg.replyDialog.composer
        compare(c.kind, "reply"); compare(c.board, "b1"); compare(c.thread, "t1"); compare(c.replyTo, "r2")
        compare(pg.replyDialog.heading, "Reply to uid 9c01aabbccdd")
        c.text = "Thanks, that explains it."
        c.post()
        var call = fake.last("reply_create")
        compare(call.args[0], "3fa2c1d4e5f6aa11"); compare(call.args[1], "b1"); compare(call.args[2], "t1")
        compare(call.args[3], "r2"); compare(call.args[4], "Thanks, that explains it.")
        tryVerify(function () { return !pg.replyDialog.opened })
    }

    function test_reply_to_root_uses_empty_parent() {
        var m = open()
        var pg = m.stack.currentItem
        pg.openReply(pg.rootPost)
        tryVerify(function () { return pg.replyDialog.opened })
        compare(pg.replyDialog.composer.replyTo, "")
        compare(pg.replyDialog.heading, "Reply to Mira (3fa2c1d4e5f6)")
    }

    function test_reply_error_keeps_text() {
        fake.createReply = { ok: false, error: { code: "invalid", message: "text too long" } }
        var m = open()
        var pg = m.stack.currentItem
        pg.openReply(pg.rootPost)
        tryVerify(function () { return pg.replyDialog.opened })
        pg.replyDialog.composer.text = "keep me"
        pg.replyDialog.composer.post()
        verify(pg.replyDialog.composer.error.indexOf("text too long") > 0)
        compare(pg.replyDialog.composer.text, "keep me"); verify(pg.replyDialog.opened)
    }

    function test_retract_asks_first_and_tries_each_account() {
        fake.threadData = sentSample()
        var m = open()
        var pg = m.stack.currentItem
        fake.actionReply = function (method, args) {
            return args[0] === "3fa2c1d4e5f6aa11" ? { ok: false, error: { code: "not_found", message: "not your key" } } : { ok: true }
        }
        row(m, 2).card.retract()
        tryVerify(function () { return pg.retractDialog.opened })
        compare(fake.last("retract"), null)
        pg.retractDialog.close()                       // cancel: nothing sent
        compare(fake.last("retract"), null)
        row(m, 2).card.retract()
        tryVerify(function () { return pg.retractDialog.opened })
        pg.retractDialog.confirmed()
        var call = fake.last("retract")
        compare(JSON.stringify(call.args), JSON.stringify(["77b0e9c4a1d2f300", "b1", "r3"]))
        compare(pg.error, "")
    }

    function test_retract_error_is_shown() {
        fake.threadData = sentSample()
        var m = open()
        var pg = m.stack.currentItem
        fake.actionReply = { ok: false, error: { code: "busy", message: "" } }
        pg.askRetract(sentSample().replies[2].post)
        pg.doRetract()
        verify(pg.error.indexOf("busy") > 0)
    }

    function test_edit_buttons_only_on_own_non_anonymous_posts() {
        fake.threadData = sentSample()
        var m = open()
        var mine = buttons(row(m, 2).card)             // r3: mine, Mira with key
        verify(mine.indexOf("Edit") >= 0 && mine.indexOf("Retract") >= 0); verify(mine.indexOf("Mute") < 0)
        var theirs = buttons(row(m, 1).card)           // r2: someone else, has a key
        verify(theirs.indexOf("Edit") < 0 && theirs.indexOf("Retract") < 0 && theirs.indexOf("Mute") >= 0)
        var anon = buttons(row(m, 7).card)             // r8: anonymous and mine
        verify(anon.indexOf("Edit") < 0 && anon.indexOf("Retract") < 0 && anon.indexOf("Mute") < 0)
        var noKey = buttons(row(m, 5).card)            // r6: a name only, no key to mute
        verify(noKey.indexOf("Mute") < 0 && noKey.indexOf("Reply") >= 0)
        var pg = m.stack.currentItem
        fake.threadData = fx.sample({ mine: true })
        m.store.openThread("t1")
        pg.list.positionViewAtBeginning()
        var rootButtons = buttons(pg.list.headerItem)
        verify(rootButtons.indexOf("Edit") >= 0 && rootButtons.indexOf("Retract") >= 0)
    }

    function test_unsent_posts_never_reach_the_core_and_edit_goes_to_the_outbox() {
        fake.outbox = fx.outbox()
        var m = open()
        var pg = m.stack.currentItem
        var mining = fx.sample().replies[2].post, refused = fx.sample().replies[6].post, sending = fx.sample().replies[7].post
        // r3 is still preparing, r7 was refused, r8 is sending: no Retract, no Reply
        for (var i = 0; i < 3; i++) {
            var b = buttons(row(m, [2, 6, 7][i]).card)
            verify(b.indexOf("Retract") < 0 && b.indexOf("Reply") < 0, "row " + [2, 6, 7][i] + ": " + b)
        }
        compare(row(m, 6).card.pending.label, "Refused")             // the same word as the Outbox
        verify(buttons(row(m, 2).card).indexOf("Edit") >= 0)
        verify(buttons(row(m, 7).card).indexOf("Edit") < 0)          // sending: no draft to open yet
        fake.calls = []
        pg.askRetract(mining); pg.askRetract(refused)
        pg.openReply(refused)
        verify(!pg.retractDialog.opened && !pg.replyDialog.opened)
        pg.askEdit(sending)
        compare(fake.calls.length, 0)
        // Edit on a refused reply: the Outbox opens its draft through outbox_edit, never the core edit
        row(m, 6).card.edit()
        compare(m.page, "outbox")
        compare(fake.last("edit"), null)
        compare(fake.last("outbox_edit").args[0], "o1")
    }

    function test_edit_saves_through_core() {
        fake.threadData = sentSample()
        var m = open()
        var pg = m.stack.currentItem
        row(m, 2).card.edit()
        tryVerify(function () { return pg.editDialog.opened })
        compare(pg.editDialog.text, "Two levels down, and mine, still being prepared.")
        pg.editDialog.text = "   "
        verify(pg.editDialog.blocker !== "")
        pg.editDialog.text = "Better words."
        compare(pg.editDialog.blocker, "")
        pg.editDialog.saved(pg.editDialog.text)
        compare(JSON.stringify(fake.last("edit").args), JSON.stringify(["3fa2c1d4e5f6aa11", "b1", "r3", "Better words."]))
        tryVerify(function () { return !pg.editDialog.opened })
    }

    function test_edit_failure_keeps_text_in_dialog() {
        fake.threadData = sentSample()
        var m = open()
        var pg = m.stack.currentItem
        fake.actionReply = { ok: false, error: { code: "invalid", message: "text too long" } }
        row(m, 2).card.edit()
        tryVerify(function () { return pg.editDialog.opened })
        pg.editDialog.text = "Better words."
        pg.editDialog.saved("Better words.")
        verify(pg.editDialog.error.indexOf("text too long") > 0)
        verify(pg.editDialog.opened); compare(pg.editDialog.text, "Better words.")
    }

    function test_mute_sends_the_author_key() {
        var m = open()
        row(m, 1).card.mute()
        compare(JSON.stringify(fake.last("mute").args), JSON.stringify(["9c01aabbccdd11"]))
    }

    function test_pending_badge_refreshes_when_the_outbox_is_dirty() {
        var m = open()
        var card = row(m, 2).card
        compare(card.pending.label, "Preparing")
        compare(row(m, 6).card.pending.label, "Failed")
        var d = fx.sample()
        d.replies[2].post.state = "sending"
        d.replies[6].post.state = null
        fake.threadData = d
        fake.dirty = ["outbox"]                         // only the outbox is dirty: the Store refetches the open thread too
        m.store.tick()
        compare(row(m, 2).card.pending.label, "Sending")
        compare(row(m, 6).card.pending, null)
        compare(fake.calls.filter(function (c) { return c.method === "thread_view" }).length >= 2, true)
    }

    function test_scroll_position_and_rows_survive_a_refresh() {
        fake.threadData = fx.big(120)
        var m = open()
        var pg = m.stack.currentItem
        var first = row(m, 60)
        pg.list.positionViewAtIndex(60, ListView.Beginning)
        wait(50)
        var y = pg.list.contentY, off = first.y - y
        verify(!pg.list.atYBeginning)
        var d = fx.big(121)                             // one more reply at the end, and the visible row changed
        d.replies[60].post.text = "Edited in place."
        fake.threadData = d
        fake.dirty = ["thread:*"]
        m.store.tick()
        compare(pg.list.count, 121)
        compare(pg.list.contentY, y)
        compare(first.y - pg.list.contentY, off)
        verify(pg.list.itemAtIndex(60) === first)       // same delegate, updated in place
        compare(first.reply.post.text, "Edited in place.")
    }

    function test_500_replies_scroll_with_few_delegates() {
        fake.threadData = fx.big(500)
        var m = open()
        var list = m.stack.currentItem.list
        compare(list.count, 500)
        var t = Date.now()
        for (var i = 0; i < 500; i += 25) {
            list.positionViewAtIndex(i, ListView.Beginning)
            wait(0)
            verify(list.contentItem.children.length < 60)
        }
        list.positionViewAtEnd()
        verify(Date.now() - t < 20000)
        verify(list.contentHeight > 500 * 60)
    }
}
