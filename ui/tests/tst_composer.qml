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
    FakeCore { id: core }
    Component { id: storeC; QtObject { property var bridge: fake; property var accounts: [tc.acct]; property var drafts: null; property var prefs: null; property var saved: []; function setPref(p) { saved.push(p) } } }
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

    function test_alias_lookalike_problem() {
        var p = createTemporaryObject(pickerC, tc, { accounts: [acct], mode: "alias" })
        p.aliasName = "ANONYMOUS"
        verify(p.problem.indexOf("Anonymous") > 0)
        p.aliasName = "dead-beef"
        verify(p.problem.indexOf("key") > 0)
        p.aliasName = "Moss"
        compare(p.problem, "")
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

    function test_composer_saves_the_chosen_mode_and_restores_it_from_prefs() {
        var st = createTemporaryObject(storeC, tc, { prefs: { last_modes: { b1: "anonymous" } } })
        var c = createTemporaryObject(composerC, tc, { store: st, board: "b1" })
        compare(c.picker.mode, "anonymous")                    // seeded from the saved preferences
        compare(st.saved.length, 0)                            // restoring is not a choice
        c.picker.mode = "alias"
        compare(JSON.stringify(st.saved[0]), JSON.stringify({ last_modes: { b1: "alias" } }))
    }
    function test_notes_always_visible_and_honest() {
        var p = createTemporaryObject(pickerC, tc, { accounts: [acct], mode: "anonymous" })
        var n = p.note
        verify(n.indexOf("cannot be edited") > 0 && n.indexOf("network address") > 0 && n.indexOf("remembers that the post is yours") > 0)
        compare(p.modes[0].label, "As you"); compare(p.modes[1].label, "Under a name"); compare(p.modes[2].label, "Anonymous")
    }

    function test_every_note_key_in_plain_words() {
        var cases = [
            ["per_board", "uid", false, "uid_per_board", "Readers see a key that is new for this board. Your posts on other boards do not match it."],
            ["per_thread", "uid", false, "uid_per_thread", "Readers see a key that is new for each thread. Your posts in other threads do not match it."],
            ["never", "uid", false, "uid_never", "Readers see the same key on every board. Anyone can link all your posts."],
            ["time:7", "uid", false, "uid_time", "Readers see a key that changes every 7 days. Posts made in the same period can be linked."],
            ["per_board", "alias", false, "alias", "Readers see this name with no key. Anyone can post under the same name. Posts under one name on one board can be linked to each other."],
            ["per_board", "alias", true, "alias_uid_per_board", "Readers see this name together with a key that is new for this board. Your posts on other boards do not match it."],
            ["per_thread", "alias", true, "alias_uid_per_thread", "Readers see this name together with a key that is new for each thread. Your posts in other threads do not match it."],
            ["never", "alias", true, "alias_uid_never", "Readers see this name together with the same key on every board. Anyone can link all your posts."],
            ["time:1", "alias", true, "alias_uid_time", "Readers see this name together with a key that changes every 1 day. Posts made in the same period can be linked."],
            ["never", "anonymous", false, "anonymous", "No name and no key. This post cannot be edited or retracted. Your network address can still be seen by the network. This device remembers that the post is yours so you can see it as yours; no one else can link it to you."]
        ]
        for (var i = 0; i < cases.length; i++) {
            var c = cases[i]
            core.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: c[0], epoch: 1 }]
            var p = createTemporaryObject(pickerC, tc, { bridge: core, accounts: core.accounts, mode: c[1], aliasName: "Moss", showUid: c[2] })
            compare(p.preview.note_key, c[3], c[3] + " from the core")
            compare(p.noteKey, c[3])
            compare(p.note, c[4], c[3])
            compare(createTemporaryObject(pickerC, tc, { accounts: core.accounts, mode: c[1], aliasName: "Moss", showUid: c[2] }).note, c[4], c[3] + " without a core")
        }
    }

    function test_preview_shows_the_key_for_this_board_not_the_account_id() {
        core.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board", epoch: 1 }]
        core.calls = []
        var p = createTemporaryObject(pickerC, tc, { bridge: core, accounts: core.accounts })
        var fp1 = p.fingerprint
        verify(fp1.length === 12 && fp1 !== "3fa2c1d4e5f6")
        compare(JSON.stringify(core.last("identity_preview").args), JSON.stringify(["3fa2c1d4e5f6aa11", "b1", "uid"]))
        p.board = "b2"
        verify(p.fingerprint !== fp1)                                  // a new key for this board
        compare(core.last("identity_preview").args[1], "b2")
        p.mode = "alias"; p.aliasName = "Mira"
        compare(p.fingerprint, "")                                     // a name alone has no key
        p.showUid = true
        verify(p.fingerprint !== "")
        compare(JSON.parse(core.last("identity_preview").args[2]).show_uid, true)
        p.mode = "anonymous"
        compare(p.fingerprint, "")
        // never: the same key on every board
        core.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "never", epoch: 1 }]
        p.accounts = core.accounts
        p.mode = "uid"
        var a = p.fingerprint
        p.board = "b3"
        compare(p.fingerprint, a)
        compare(a, "3fa2c1d4e5f6")
    }

    function test_preview_follows_a_pick_of_account_and_ignores_stale_answers() {
        core.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board", epoch: 1 }, { id: "77b0e9c4a1d2f300", name: "Work", policy: "per_thread", epoch: 1 }]
        var p = createTemporaryObject(pickerC, tc, { bridge: core, accounts: core.accounts })
        compare(p.noteKey, "uid_per_board")
        p.accountId = "77b0e9c4a1d2f300"
        compare(p.noteKey, "uid_per_thread")
        compare(core.last("identity_preview").args[0], "77b0e9c4a1d2f300")
        core.preview = { ok: false, error: { code: "not_found", message: "x" } }     // the core cannot say: no key is shown, the note stays true to the policy
        p.accountId = "3fa2c1d4e5f6aa11"
        compare(p.fingerprint, ""); compare(p.noteKey, "uid_per_board")
        core.preview = null
    }

    function test_composer_passes_the_bridge_to_the_picker() {
        var c = createTemporaryObject(composerC, tc, { store: storeC.createObject(tc, { bridge: core }) })
        compare(c.picker.bridge, core)
        verify(c.picker.fingerprint !== "")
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
