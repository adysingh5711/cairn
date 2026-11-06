// ModePicker and Composer: who object per mode, UTF-8 byte caps, disabled reasons, Ctrl+Enter, drafts, edit. Fake bridge, no core.
pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "../src/components"
import "../src/js/Format.js" as F

TestCase {
    id: tc
    name: "composer"
    width: 640; height: 900
    visible: true
    when: windowShown

    readonly property var acct: ({ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board" })
    QtObject {
        id: fake
        property var calls: []
        property string reply: "{\"ok\":true,\"local_id\":\"k1\",\"state\":\"mining\"}"
        function callModule() { return "" }
        function callModuleAsync(mod, method, args, cb) { calls.push({ method: method, args: args }); cb(reply) }
        function last(m) { for (var i = calls.length - 1; i >= 0; i--) if (calls[i].method === m) return calls[i]; return null }
    }
    Component { id: storeC; QtObject { property var bridge: fake; property var accounts: [tc.acct]; property var drafts: null } }
    Component { id: composerC; Composer { width: 600; autofocus: false; board: "b1" } }
    Component { id: pickerC; ModePicker { width: 600; board: "b1" } }

    function init() { fake.calls = []; fake.reply = "{\"ok\":true,\"local_id\":\"k1\",\"state\":\"mining\"}" }
    function make(props) {
        var s = storeC.createObject(tc)
        return createTemporaryObject(composerC, tc, Object.assign({ store: s }, props || {}))
    }
    function fill(c) { c.title = "Keys"; c.text = "How do I rotate keys?" }

    function test_utf8_and_hints() {
        compare(F.utf8len("abc"), 3)
        compare(F.utf8len("é"), 2)
        compare(F.utf8len("€"), 3)
        compare(F.utf8len("\u{1F9F1}"), 4)
        compare(F.policyHint("per_board"), "New key for this board")
        compare(F.policyHint("time:7"), "New key every 7 days")
    }

    function test_who_per_mode() {
        var p = createTemporaryObject(pickerC, tc, { accounts: [acct] })
        compare(JSON.stringify(p.who), JSON.stringify({ mode: "uid", name: "", show_uid: false }))
        p.mode = "alias"; p.aliasName = "  Mira "; p.showUid = true
        compare(JSON.stringify(p.who), JSON.stringify({ mode: "alias", name: "Mira", show_uid: true }))
        p.showUid = false
        compare(p.who.show_uid, false)
        p.mode = "anonymous"
        compare(JSON.stringify(p.who), JSON.stringify({ mode: "anonymous", name: "", show_uid: false }))
    }

    function test_alias_problem_bytes() {
        var p = createTemporaryObject(pickerC, tc, { accounts: [acct], mode: "alias" })
        verify(p.problem.indexOf("Type a name") === 0)
        p.aliasName = "é".repeat(20)
        compare(p.problem, "")
        p.aliasName = "é".repeat(21)           // 42 bytes
        compare(p.aliasBytes, 42)
        verify(p.problem.indexOf("2 bytes over") > 0)
    }

    function test_last_mode_per_board() {
        var p = createTemporaryObject(pickerC, tc, { accounts: [acct] })
        p.mode = "anonymous"
        compare(p.lastModes.b1.mode, "anonymous")
        p.board = "b2"
        compare(p.mode, "uid")
        p.mode = "alias"; p.aliasName = "Mira"
        p.board = "b1"
        compare(p.mode, "anonymous")
        p.board = "b2"
        compare(p.mode, "alias"); compare(p.aliasName, "Mira")
    }

    function test_notes_always_visible_and_honest() {
        var p = createTemporaryObject(pickerC, tc, { accounts: [acct], mode: "anonymous" })
        var n = p.modes[2].note
        verify(n.indexOf("cannot edit") > 0 && n.indexOf("network address") > 0)
        compare(p.modes[0].label, "As you"); compare(p.modes[1].label, "Under a name"); compare(p.modes[2].label, "Anonymous")
    }

    function test_arrow_keys_move_mode() {
        var p = createTemporaryObject(pickerC, tc, { accounts: [acct] })
        p.forceActiveFocus()
        p.choose(0)
        keyClick(Qt.Key_Right); compare(p.mode, "alias")
        keyClick(Qt.Key_Right); compare(p.mode, "anonymous")
        keyClick(Qt.Key_Right); compare(p.mode, "uid")
        keyClick(Qt.Key_Left); compare(p.mode, "anonymous")
    }

    function test_disabled_reasons() {
        var c = make()
        compare(c.blocker, "Give the thread a title.")
        c.title = "T"
        compare(c.blocker, "Write something to post.")
        c.text = "x"
        compare(c.blocker, "")
        c.picker.mode = "alias"
        verify(c.blocker.indexOf("Type a name") === 0)
        c.picker.mode = "uid"
        c.title = "t".repeat(201)
        verify(c.blocker.indexOf("The title is 1 bytes over the 200") === 0)
        var r = make({ kind: "reply" })
        compare(r.blocker, "Write something to post.")
        var none = createTemporaryObject(composerC, tc, { store: null })
        compare(none.blocker, "Create an account first, then you can post.")
    }

    function test_text_cap_counts_bytes() {
        var c = make({ kind: "reply" })
        c.text = "€".repeat(2000)                 // 6000 bytes, 2000 characters
        compare(c.textBytes, 6000); compare(c.blocker, "")
        c.text = "€".repeat(2001)
        compare(c.textBytes, 6003)
        compare(c.blocker, "The text is 3 bytes over the 6000 byte limit.")
        c.text = "é".repeat(3000); compare(c.blocker, "")
        c.text = "é".repeat(3001); verify(c.blocker.indexOf("2 bytes over") > 0)
    }

    function test_ctrl_enter_posts_thread_with_who() {
        var c = make()
        fill(c)
        c.picker.mode = "alias"; c.picker.aliasName = "Mira"; c.picker.showUid = true
        var got = null
        c.posted.connect(function (r) { got = r })
        c.text = "How do I rotate keys?"
        var area = c.children.filter(function (x) { return x.field !== undefined && x.label === "Text" })[0]
        area.forceActiveFocus()
        keyClick(Qt.Key_Return, Qt.ControlModifier)
        var call = fake.last("thread_create")
        verify(call !== null)
        compare(call.args[0], acct.id); compare(call.args[1], "b1"); compare(call.args[2], "Keys")
        compare(call.args[3], "How do I rotate keys?")
        compare(JSON.parse(call.args[4]).mode, "alias"); compare(JSON.parse(call.args[4]).show_uid, true)
        verify(call.args[5] !== "")
        compare(got.local_id, "k1"); compare(got.state, "mining")
        compare(c.text, ""); compare(c.title, "")
    }

    function test_reply_call_shape() {
        var c = make({ kind: "reply", thread: "t1", replyTo: "p9" })
        c.text = "yes"
        c.picker.mode = "anonymous"
        c.post()
        var call = fake.last("reply_create")
        compare(call.args[2], "t1"); compare(call.args[3], "p9"); compare(call.args[4], "yes")
        compare(JSON.parse(call.args[5]).mode, "anonymous")
    }

    function test_blocked_post_does_not_call() {
        var c = make()
        c.post()
        compare(fake.last("thread_create"), null)
    }

    function test_error_keeps_text() {
        var c = make()
        fill(c)
        fake.reply = "{\"ok\":false,\"error\":{\"code\":\"busy\",\"message\":\"\"}}"
        var posted = false
        c.posted.connect(function () { posted = true })
        c.post()
        verify(!posted)
        compare(c.error, "Cairn is busy, try again in a moment")
        compare(c.text, "How do I rotate keys?"); compare(c.title, "Keys")
        verify(!c.posting)
        c.text = c.text + "!"                      // typing again clears the error
        compare(c.error, "")
    }

    function test_draft_saved_then_restored() {
        var c = make({ kind: "reply", thread: "t1" })
        c.text = "half written"
        tryVerify(function () { return fake.last("draft_save") !== null }, 3000)
        var d = fake.last("draft_save")
        compare(d.args[1], "")
        compare(d.args[2], "half written")
        compare(c.draftNote, "Draft saved")
        // reopen: the Store hands the draft back, the key stays the same
        var c2 = make({ kind: "reply", thread: "t1" })
        c2.store.drafts = [{ key: d.args[0], title: "", text: "half written", at: 1 }]
        compare(c2.text, "half written")
        compare(c2.draftNote, "Draft restored")
        c2.post()
        compare(fake.last("reply_create").args[6], d.args[0])      // same draft id, so the core makes one post
    }

    function test_thread_draft_keeps_title() {
        var c = make({ kind: "thread", board: "b1" })
        c.title = "Keys"; c.text = "body"
        tryVerify(function () { return fake.last("draft_save") !== null }, 3000)
        var d = fake.last("draft_save")
        compare(d.args[1], "Keys"); compare(d.args[2], "body")
        var c2 = make({ kind: "thread", board: "b1" })
        c2.store.drafts = [{ key: d.args[0], title: "Keys", text: "body", at: 1 }]
        compare(c2.title, "Keys"); compare(c2.text, "body")
    }

    function test_draft_not_restored_over_typing() {
        var c = make({ kind: "reply", thread: "t1" })
        c.text = "new words"
        c.store.drafts = [{ key: c.prefix + "1", title: "", text: "old", at: 1 }]
        compare(c.text, "new words")
    }

    function test_edit_mode_prefills_and_reuses_key() {
        var s = storeC.createObject(tc, { drafts: [{ key: "p1", title: "Per-board keys", text: "came back", at: 1 }] })
        var c = createTemporaryObject(composerC, tc, { store: s, draftId: "p1", notice: "This board refused the post: too long. Edit and send again." })
        compare(c.title, "Per-board keys"); compare(c.text, "came back")
        c.post()
        compare(fake.last("thread_create").args[5], "p1")
    }

    function test_escape_cancels() {
        var c = make()
        var n = 0
        c.cancelled.connect(function () { n++ })
        c.picker.forceActiveFocus()
        c.picker.choose(1)
        keyClick(Qt.Key_Escape)
        compare(n, 1)
    }
}
