// One thread (spec 6 Thread): title, the root post, a lozenge rule with the reply count, then a flat ListView of replies
// (ReplyRow: plumb lines, indent capped at level 3, a "replying to" quote below that). store.thread is the whole thread_view reply.
// The list model is synced row by row (not replaced), so a refresh from the Store keeps the scroll position and the delegates.
// Reply opens the Composer in a dialog, and only once the Store has fetched drafts. Edit and Retract are for your own,
// non-anonymous posts: the core wants the signing account, so each of your accounts is tried until one owns the post.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "../components"
import "../theme"
import "../js/Core.js" as Core
import "../js/Format.js" as F

Item {
    id: pg
    required property var store
    signal back()
    signal editUnsent(var entry)                 // Edit on a post that has not gone out: the Outbox opens its draft

    readonly property var view: store.thread
    readonly property var info: view ? view.thread : null
    readonly property var rootPost: info ? info.post : null
    readonly property var replies: view ? view.replies : []
    readonly property bool empty: view !== null && replies.length === 0
    readonly property bool missing: replies.some(function (r) { return r.parent_missing })
    readonly property real colWidth: Math.min(Tokens.size.column, width)
    readonly property var byId: {
        var m = {}
        if (rootPost) m[rootPost.id] = rootPost
        replies.forEach(function (r) { m[r.post.id] = r.post })
        return m
    }
    property string error: ""
    property var target: null                    // the post an Edit or Retract is about
    property bool waiting: false                 // Reply was pressed before the Store had fetched drafts
    property alias list: list
    // Unread: the page scrolls to the first unread post once (or to a search hit's post), and marks the thread read after readMs
    // open, or when the reader scrolls to the end. A later unread post (it arrived while the page is open) starts the wait again.
    property int readMs: 1500
    property bool placed: false
    property alias readTimer: readTimer
    readonly property var firstUnread: view ? view.first_unread || null : null
    property alias replyDialog: replyDlg
    property alias editDialog: editor
    property alias retractDialog: confirm
    focus: true

    // ---- list model: one row per reply, updated in place ----
    ListModel { id: lm }
    onRepliesChanged: sync()
    Component.onCompleted: { sync(); arrive() }
    onViewChanged: arrive()
    function arrive() { if (view && !placed) { placed = true; readTimer.restart(); Qt.callLater(place) } }
    onFirstUnreadChanged: if (firstUnread) readTimer.restart()
    function targetIndex() {
        var id = store.jumpPost || firstUnread
        for (var i = 0; id && i < replies.length; i++) if (replies[i].post.id === id) return i
        return -1                                   // the root post, nothing unread, or a post that is not here: stay at the top
    }
    function place() {
        var i = targetIndex()
        store.jumpPost = ""
        if (i < 0) return
        list.scrolled = true                        // the header growing must not pull the list back up
        list.positionViewAtIndex(i, ListView.Beginning)
    }
    function markRead() { if (view) store.markRead("thread", store.threadId) }
    Timer { id: readTimer; interval: pg.readMs; onTriggered: pg.markRead() }
    function sync() {
        var rs = replies
        for (var i = 0; i < rs.length; i++) {
            var id = rs[i].post.id, js = JSON.stringify(rs[i])
            if (i < lm.count && lm.get(i).rid === id) { if (lm.get(i).rjson !== js) lm.setProperty(i, "rjson", js) }
            else lm.insert(i, { rid: id, rjson: js })
        }
        if (lm.count > rs.length) lm.remove(rs.length, lm.count - rs.length)
    }

    // ---- actions ----
    function openReply(post) {
        if (F.unsent(post.state)) return            // not on the network yet: nothing to reply to
        replyDlg.replyTo = post === rootPost ? "" : post.id
        replyDlg.heading = "Reply to " + F.authorLabel(post.author)
        if (store.drafts === null) waiting = true
        else replyDlg.open()
    }
    Connections { target: pg.store; function onDraftsChanged() { if (pg.waiting) { pg.waiting = false; replyDlg.open() } } }

    // Try each of your accounts until one signed the post. done(errorText): "" when it went through.
    function asOwner(call, done) {
        var ids = (store.accounts || []).map(function (a) { return a.id }), i = 0, last = null
        function step() {
            if (i >= ids.length) { done(F.errorText(last) || "None of your accounts signed this post."); return }
            call(ids[i++], function (r) { if (r && r.ok === true) done(""); else { last = r; step() } })
        }
        step()
    }
    function entryFor(post) { return F.entryFor(store.outbox, post.id) }
    // A post that never went out is not on the network: the core's edit would find nothing, so its draft is edited in the Outbox.
    function askEdit(post) {
        var e = entryFor(post)
        if (F.unsent(post.state)) { if (F.draftable(e)) editUnsent(e); return }
        target = post; editor.begin(post.text || "")
    }
    function saveEdit(text) {
        asOwner(function (a, d) { Core.edit(store.bridge, a, view.board.id, target.id, text, d) },
                function (err) { if (err === "") editor.close(); else editor.error = err })
    }
    function askRetract(post) { if (!F.unsent(post.state)) { target = post; confirm.open() } }
    function doRetract() {
        error = ""
        asOwner(function (a, d) { Core.retract(store.bridge, a, view.board.id, target.id, d) }, function (err) { pg.error = err })
    }
    function mute(post) {
        error = ""
        Core.mute(store.bridge, post.author.key, function (r) { if (!(r && r.ok === true)) pg.error = F.errorText(r) || "Could not mute this author." })
    }

    function unmute(post) {
        error = ""
        Core.unmute(store.bridge, post.author.key, function (r) { if (!(r && r.ok === true)) pg.error = F.errorText(r) || "Could not unmute this author." })
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: Tokens.space.lg
        Banner {
            visible: pg.store.threadError !== ""
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: pg.colWidth
            kind: "danger"
            text: pg.store.threadError
            actionText: "Back to the board"
            onAction: pg.back()
        }
        Banner {
            visible: pg.error !== ""
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: pg.colWidth
            kind: "danger"
            text: pg.error
        }
        SkeletonRows { visible: pg.view === null && pg.store.threadError === ""; Layout.alignment: Qt.AlignHCenter; Layout.preferredWidth: pg.colWidth }
        ListView {
            id: list
            visible: pg.view !== null
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: pg.colWidth; Layout.fillHeight: true      // the reading column; its scrollbar sits at its edge
            clip: true
            spacing: Tokens.space.sm
            model: lm
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            Accessible.role: Accessible.List
            Accessible.name: "Replies"

            // The header grows once its text has laid out: until the reader scrolls, keep the top (the title) in view.
            property bool scrolled: false
            onMovementStarted: scrolled = true
            onAtYEndChanged: if (atYEnd && scrolled) pg.markRead()
            header: Item {
                width: list.width
                height: head.implicitHeight + Tokens.space.md
                onHeightChanged: if (!list.scrolled) list.contentY = list.originY
                ColumnLayout {
                    id: head
                    width: parent.width
                    spacing: Tokens.space.md
                    Text {
                        Layout.fillWidth: true
                        text: pg.info ? pg.info.title : ""
                        color: Tokens.t.fg
                        font.family: Tokens.serif
                        font.pixelSize: Tokens.sizes.h2
                        font.weight: Font.DemiBold
                        wrapMode: Text.Wrap
                        maximumLineCount: 3
                        elide: Text.ElideRight
                        Accessible.role: Accessible.Heading
                    }
                    PostCard {
                        Layout.fillWidth: true
                        post: pg.rootPost || ({})
                        entry: pg.rootPost ? pg.entryFor(pg.rootPost) : null
                        onReply: pg.openReply(pg.rootPost)
                        onEdit: pg.askEdit(pg.rootPost)
                        onRetract: pg.askRetract(pg.rootPost)
                        onMute: pg.mute(pg.rootPost)
                        onUnmute: pg.unmute(pg.rootPost)
                    }
                    MotifRule { visible: !pg.empty; Layout.fillWidth: true; Layout.topMargin: Tokens.space.sm }
                    Text {
                        visible: !pg.empty
                        text: F.plural(pg.replies.length, "reply", "replies")
                        color: Tokens.t.muted
                        font.pixelSize: Tokens.sizes.small
                        font.features: { "tnum": 1 }
                    }
                    RowLayout {
                        visible: pg.missing
                        spacing: Tokens.space.sm
                        Icon { name: "info"; size: 16; color: Tokens.t.muted; Layout.alignment: Qt.AlignTop }
                        Text {
                            Layout.fillWidth: true
                            text: "Older posts appear as other members come online."
                            color: Tokens.t.muted
                            font.pixelSize: Tokens.sizes.small
                            wrapMode: Text.Wrap
                        }
                    }
                    EmptyState {
                        visible: pg.empty
                        Layout.alignment: Qt.AlignHCenter
                        Layout.topMargin: Tokens.space.xl
                        lead: "No replies yet. Add the next stone."
                        actionText: "Reply"
                        onAction: pg.openReply(pg.rootPost)
                        MotifCairn { size: 64; open: true }
                    }
                }
            }
            footer: Item { width: list.width; height: Tokens.space.xl }
            delegate: ReplyRow {
                id: rr
                required property string rjson
                readonly property var parentPost: pg.byId[reply.parent] || null
                width: list.width
                reply: JSON.parse(rjson)
                entry: pg.entryFor(reply.post)
                parentAuthor: parentPost ? parentPost.author : null
                parentText: parentPost ? parentPost.text : ""
                onReplyTo: pg.openReply(reply.post)
                onEdit: pg.askEdit(reply.post)
                onRetract: pg.askRetract(reply.post)
                onMute: pg.mute(reply.post)
                onUnmute: pg.unmute(reply.post)
            }
        }
    }

    ComposeDialog {
        id: replyDlg
        store: pg.store
        kind: "reply"
        board: pg.view ? pg.view.board.id : ""
        thread: pg.store.threadId
    }
    EditDialog { id: editor; onSaved: function (t) { pg.saveEdit(t) } }
    ConfirmDialog {
        id: confirm
        title: "Retract this post?"
        message: "It will show as \"Retracted by the author\" once it syncs. People who already read it may keep a copy."
        confirmText: "Retract"
        destructive: true
        onConfirmed: pg.doRetract()
    }
}
