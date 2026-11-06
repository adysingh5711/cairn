// IdentityBadge, ThreadRow, PostCard, ReplyRow: collapsed variants, actions, depth cap, accessible names. Run with scripts/qmltest.sh.
import QtQuick
import QtTest
import "../src/components"
import "../src/js/Format.js" as F

TestCase {
    name: "posts"
    width: 600; height: 400
    visible: true
    when: windowShown

    Component { id: badgeC; IdentityBadge {} }
    Component { id: threadC; ThreadRow { width: 560 } }
    Component { id: postC; PostCard { width: 560 } }
    Component { id: replyC; ReplyRow { width: 560 } }

    readonly property var uid: ({ kind: "uid", key: "3fa2c1d4e5f6aa", fingerprint: "3fa2c1d4e5f6", label: "uid 3fa2c1d4e5f6" })
    readonly property var aliasUid: ({ kind: "alias", name: "Mira", key: "3fa2c1d4e5f6aa", fingerprint: "3fa2c1d4e5f6", label: "Mira (3fa2c1d4e5f6)" })
    readonly property var anon: ({ kind: "anonymous", label: "Anonymous" })
    function post(author, extra) {
        return Object.assign({ id: "p", author: author, ms: Date.now() - 7200000, text: "hello", edited: false, retracted: false,
                               mod_hidden: false, muted: false, state: null, mine: false }, extra || {})
    }
    function thread(extra) {
        return Object.assign({ id: "t", title: "Keys", author: uid, preview: "p", replies: 2, created_ms: Date.now() - 7200000,
                               last_ms: Date.now() - 300000, retracted: false, muted: false, mod_hidden: false, state: null, mine: false }, extra || {})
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

    function test_badge_modes_and_fingerprint() {
        var b = createTemporaryObject(badgeC, this, { author: uid })
        compare(b.mode, "uid"); compare(b.who, "uid"); compare(b.mark, "3fa2…")
        compare(b.Accessible.name, "uid 3fa2c1d4e5f6")
        b.author = aliasUid
        compare(b.mode, "aliasUid"); compare(b.who, "Mira"); compare(b.mark, "(3fa2…)")
        b.author = { kind: "alias", name: "Mira", key: null, label: "Mira" }
        compare(b.mode, "alias"); compare(b.mark, "")
        b.author = anon
        compare(b.mode, "anonymous"); compare(b.who, "Anonymous"); compare(b.mark, "")
        compare(b.Accessible.name, "Anonymous")
        b.author = null
        compare(b.who, "Anonymous")
    }

    function test_thread_row_collapsed_variants() {
        var r = createTemporaryObject(threadC, this, { thread: thread() })
        verify(!r.collapsed)
        verify(r.Accessible.name.indexOf("Keys, by uid 3fa2c1d4e5f6, 2 replies") === 0)
        r.thread = thread({ muted: true })
        verify(r.collapsed); compare(r.Accessible.name, "You muted this author")
        r.thread = thread({ mod_hidden: true })
        compare(r.Accessible.name, "Hidden by a moderator")
        verify(buttons(r).indexOf("Show") >= 0)
        r.revealed = true
        verify(!r.collapsed)
        r.revealed = false
        r.thread = thread({ retracted: true })
        compare(r.Accessible.name, "Retracted by the author")
        compare(buttons(r).indexOf("Show"), -1)       // nothing to reveal
    }
    function test_thread_row_pending_and_open() {
        var r = createTemporaryObject(threadC, this, { thread: thread({ state: "sending", mine: true, replies: 0 }) })
        compare(r.pending.label, "Sending")
        verify(r.Accessible.name.indexOf("no replies, Sending") > 0)
        r.thread = thread({ state: "sent" })
        compare(r.pending, null)
        var n = 0
        r.opened.connect(function () { n++ })
        r.forceActiveFocus()
        keyClick(Qt.Key_Return)
        compare(n, 1)
        r.thread = thread({ muted: true })
        mouseClick(r, 5, 5)                            // collapsed rows do not open
        compare(n, 1)
    }

    function test_post_card_collapsed_variants() {
        var c = createTemporaryObject(postC, this, { post: post(uid) })
        verify(!c.collapsed)
        compare(c.Accessible.name.indexOf("Post by uid 3fa2c1d4e5f6, 2 h ago"), 0)
        c.post = post(uid, { retracted: true }); compare(c.Accessible.name, "Retracted by the author")
        c.post = post(uid, { mod_hidden: true }); compare(c.Accessible.name, "Hidden by a moderator")
        c.post = post(uid, { muted: true }); compare(c.Accessible.name, "You muted this author")
        verify(c.collapsed)
        compare(buttons(c), ["Show", "Unmute"])
        c.revealed = true
        verify(!c.collapsed)
    }
    function test_post_card_unmute_signal_and_no_unmute_without_a_key() {
        var c = createTemporaryObject(postC, this, { post: post(uid, { muted: true }) })
        var n = 0
        c.unmute.connect(function () { n++ })
        c.post = post(uid, { muted: true })
        var u = (function find(o) { if (o.objectName === "unmute") return o; for (var i = 0; i < o.children.length; i++) { var r = find(o.children[i]); if (r) return r } return null })(c)
        mouseClick(u)
        compare(n, 1)
        c.post = post({ kind: "alias", name: "Mira", key: null, label: "Mira" }, { muted: true })
        compare(buttons(c), ["Show"])
    }
    function test_sent_chip_shows_after_sending_then_fades_and_old_sent_shows_nothing() {
        var old = createTemporaryObject(postC, this, { post: post(uid, { state: "sent", mine: true }) })
        verify(!old.justSent)
        var c = createTemporaryObject(postC, this, { post: post(uid, { state: "sending", mine: true }) })
        verify(!c.justSent)
        c.post = post(uid, { state: "sent", mine: true })
        verify(c.justSent)
        compare(c.Accessible.name.indexOf("Sent"), -1)          // the chip is a status chip: found by name below
        var chip = (function find(o) { if (o.objectName === "sentChip") return o; for (var i = 0; i < o.children.length; i++) { var r = find(o.children[i]); if (r) return r } return null })(c)
        verify(chip.visible)
        compare(chip.shownLabel, "Sent")
        c.justSent = false
        tryVerify(function () { return !chip.visible })
    }
    function test_post_card_actions_follow_ownership() {
        var c = createTemporaryObject(postC, this, { post: post(uid) })
        compare(buttons(c), ["Reply", "Mute"])
        c.post = post(aliasUid, { mine: true })
        compare(buttons(c), ["Reply", "Edit", "Retract"])
        c.post = post(anon, { mine: true })            // an anonymous key is gone: no Edit, no Retract
        compare(buttons(c), ["Reply"])
        compare(c.Accessible.name.indexOf(", yours") > 0, true)
    }
    function test_anonymous_mine_is_not_just_you() {
        var b = createTemporaryObject(badgeC, this, { author: anon, mine: true })
        compare(b.who, "Anonymous (yours on this device)")
        compare(b.Accessible.name, "Anonymous (yours on this device)")
        b.mine = false
        compare(b.who, "Anonymous")
        var c = createTemporaryObject(postC, this, { post: post(anon, { mine: true }) })
        verify(c.Accessible.name.indexOf("Post by Anonymous,") === 0 && c.Accessible.name.indexOf("yours on this device") > 0)
        var t = createTemporaryObject(threadC, this, { thread: thread({ author: anon, mine: true }) })
        verify(t.Accessible.name.indexOf("You") < 0)
    }
    function test_refused_says_refused_everywhere() {
        var refused = { key: "o1", id: "p", kind: "reply", state: "failed", refused: true }
        var c = createTemporaryObject(postC, this, { post: post(uid, { mine: true, state: "failed" }), entry: refused })
        compare(c.pending.label, "Refused")
        c.entry = { key: "o1", id: "p", kind: "reply", state: "failed", refused: false }
        compare(c.pending.label, "Failed")
        c.entry = null
        compare(c.pending.label, "Failed")
        var t = createTemporaryObject(threadC, this, { thread: thread({ state: "failed", mine: true }), entry: refused })
        compare(t.pending.label, "Refused")
        compare(F.pendingInfo(refused).label, F.outboxState(refused).label)
        compare(F.pendingInfo({ state: "sent" }), null)
    }
    function test_unsent_posts_hide_retract_and_reply_and_edit_only_drafts() {
        var states = ["mining", "queued", "sending", "failed"]
        for (var i = 0; i < states.length; i++) {
            var c = createTemporaryObject(postC, this, { post: post(aliasUid, { mine: true, state: states[i] }) })
            compare(buttons(c), [], states[i] + " without an outbox entry")
        }
        var e = { key: "o1", id: "p", kind: "reply", state: "failed", refused: true }
        c = createTemporaryObject(postC, this, { post: post(aliasUid, { mine: true, state: "failed" }), entry: e })
        compare(buttons(c), ["Edit"])
        c.entry = { key: "o1", id: "p", kind: "reply", state: "queued" }          // queued has no draft to open
        c.post = post(aliasUid, { mine: true, state: "queued" })
        compare(buttons(c), [])
        c = createTemporaryObject(postC, this, { post: post(anon, { mine: true, state: "mining" }), entry: { key: "o2", id: "p", kind: "thread", state: "mining" } })
        compare(buttons(c), ["Edit"])
        c.post = post(aliasUid, { mine: true, state: "sent" })
        compare(buttons(c), ["Reply", "Edit", "Retract"])
    }
    function test_post_card_pending_edited_and_reply_key() {
        var c = createTemporaryObject(postC, this, { post: post(aliasUid, { mine: true, state: "mining", edited: true }) })
        compare(c.pending.label, "Preparing")
        verify(c.when.indexOf("edited") > 0)
        verify(c.Accessible.name.indexOf("Preparing") > 0)
        var n = 0
        c.reply.connect(function () { n++ })
        c.forceActiveFocus()
        keyClick(Qt.Key_R)
        compare(n, 0)                               // it has not gone out: no reply to it yet
        c.post = post(aliasUid, { mine: true, state: "sent" })
        keyClick(Qt.Key_R)
        compare(n, 1)
    }

    function test_reply_row_depth_cap() {
        var r = createTemporaryObject(replyC, this, { reply: { post: post(uid), parent: "x", parent_missing: false, depth: 0 } })
        compare(r.level, 0); compare(r.card.x, 0); compare(r.contextLine, "")
        r.reply = { post: post(uid), parent: "x", parent_missing: false, depth: 2 }
        compare(r.level, 2); compare(r.card.x, 48); verify(!r.deep)
        r.reply = { post: post(uid), parent: "x", parent_missing: false, depth: 3 }
        compare(r.level, 3); compare(r.card.x, 72); verify(!r.deep)
        r.parentAuthor = aliasUid
        r.parentText = "Keys rotate per board when you pick that mode"
        r.reply = { post: post(uid), parent: "x", parent_missing: false, depth: 7 }
        compare(r.level, 3); compare(r.card.x, 72); verify(r.deep)
        compare(r.contextLine, "replying to Mira (3fa2c1d4e5f6): Keys rotate per board when you pick that mode")
        compare(r.card.contextLine, r.contextLine)
        compare(r.card.width, 560 - 72)
    }
    function test_reply_row_parent_missing() {
        var r = createTemporaryObject(replyC, this, { reply: { post: post(uid), parent: "x", parent_missing: true, depth: 0 } })
        compare(r.contextLine, "Reply to a post not yet received")
    }
}
