// TEMPORARY, not shipped: every thread row, post and reply state on one sheet, for review.
// Run by scripts/ui-shots.sh: qml PostGallery.qml -- dark|light <out.png>
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../src/components"
import "../src/theme"

Window {
    id: win
    width: 1400; height: 1560; visible: true
    readonly property var args: Qt.application.arguments.slice(Qt.application.arguments.indexOf("--") + 1)
    color: Tokens.t.page
    Component.onCompleted: Tokens.scheme = args[0] === "light" ? "light" : "dark"

    readonly property real now: Date.now()
    readonly property real min: 60000
    readonly property var uid: ({ kind: "uid", key: "3fa2c1d4e5f6aa", fingerprint: "3fa2c1d4e5f6", label: "uid 3fa2c1d4e5f6" })
    readonly property var uid2: ({ kind: "uid", key: "9c01aabbccdd11", fingerprint: "9c01aabbccdd", label: "uid 9c01aabbccdd" })
    readonly property var alias: ({ kind: "alias", name: "Mira", key: null, label: "Mira" })
    readonly property var aliasUid: ({ kind: "alias", name: "Mira", key: "3fa2c1d4e5f6aa", fingerprint: "3fa2c1d4e5f6", label: "Mira (3fa2c1d4e5f6)" })
    readonly property var anon: ({ kind: "anonymous", label: "Anonymous" })
    function post(author, text, extra) {
        return Object.assign({ id: "p", author: author, ms: now - 120 * min, text: text, edited: false, retracted: false, mod_hidden: false,
                               muted: false, state: null, mine: false }, extra || {})
    }
    function thread(author, title, extra) {
        return Object.assign({ id: "t", title: title, author: author, preview: "I set per-board but the old posts still show the previous key. Is that expected, or did the rotation not apply?",
                               replies: 12, created_ms: now - 120 * min, last_ms: now - 5 * min, retracted: false, muted: false, mod_hidden: false,
                               state: null, mine: false }, extra || {})
    }
    function reply(depth, author, text, extra, missing) { return { post: post(author, text, extra), parent: "x", parent_missing: !!missing, depth: depth } }

    readonly property var threads: [
        thread(uid, "How do I rotate keys?"),
        thread(aliasUid, "Per-board keys and old posts", { state: "sending", mine: true, replies: 0 }),
        thread(anon, "A question nobody can trace back to me, asked in a very long title that has to be elided somewhere before the end of the row", { replies: 1 }),
        thread(alias, "Failed one", { state: "failed", mine: true, replies: 0 }),
        thread(uid2, "x", { muted: true }),
        thread(uid2, "x", { mod_hidden: true }),
        thread(uid2, "x", { retracted: true })
    ]
    readonly property var posts: [
        post(uid, "Root post body. Keys rotate per board when you pick that mode in Accounts, and old posts keep the key they were signed with.", { edited: true }),
        post(aliasUid, "My own post, still being prepared. The chip marks it, the text stays at full contrast.", { mine: true, state: "mining" }),
        post(aliasUid, "Just sent. For five seconds the chip says Sent and the line below confirms it, then both fade.", { mine: true, state: "sent" }),
        post(alias, "Queued and signed by a name only.", { mine: true, state: "queued" }),
        post(anon, "Anonymous and mine: no Edit, no Retract, because the key is gone.", { mine: true, state: "sending" }),
        post(uid2, "Refused by the board.", { mine: true, state: "failed" }),
        post(uid2, "x", { retracted: true }), post(uid2, "x", { mod_hidden: true }), post(uid2, "x", { muted: true }),
        post(uid2, "A muted post after Show.", { muted: true }, true)
    ]
    readonly property var replies: [
        reply(0, anon, "Top level reply."),
        reply(1, uid2, "Nested one level."),
        reply(2, aliasUid, "Two levels down."),
        reply(3, uid, "Level three, the last indent."),
        reply(5, anon, "Depth five stays at level three and quotes its parent."),
        reply(0, uid2, "The parent has not reached this node yet.", {}, true)
    ]

    Rectangle { anchors.fill: parent; color: Tokens.t.page }   // grabToImage skips the window colour
    RowLayout {
        anchors { fill: parent; margins: Tokens.space.xl }
        spacing: Tokens.space.xl
        ColumnLayout {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop
            spacing: Tokens.space.sm
            Repeater { model: win.threads; ThreadRow { required property var modelData; Layout.fillWidth: true; thread: modelData; now: win.now } }
            Item { Layout.preferredHeight: Tokens.space.md }
            Repeater {
                model: win.posts
                PostCard {
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true; post: modelData; now: win.now
                    revealed: index === win.posts.length - 1
                    Component.onCompleted: if (modelData.state === "sent") justSent = true
                }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop
            spacing: Tokens.space.sm
            Repeater {
                model: win.replies
                ReplyRow {
                    required property var modelData
                    Layout.fillWidth: true; reply: modelData
                    parentAuthor: win.uid; parentText: "Keys rotate per board when you pick that mode in Accounts"
                    card.now: win.now
                }
            }
        }
    }
    Timer {
        interval: 400; running: true
        onTriggered: win.contentItem.grabToImage(function (r) { r.saveToFile(win.args[1]); Qt.quit() })
    }
}
