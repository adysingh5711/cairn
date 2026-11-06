// A reply in the flat thread list (spec 6 Thread): plumb lines for the reply tree (1 px per level, a 4 px lozenge where it branches)
// and a PostCard. reply = thread_view item {post, parent, parent_missing, depth}. Indent is 24 px per level, capped at level 3.
// Deeper replies stay at level 3 and say "replying to <author>: <quote>" (the page passes the parent's author and text).
pragma ComponentBehavior: Bound
import QtQuick
import "../theme"
import "../js/Format.js" as F

Item {
    id: row
    property var reply: ({})
    property var parentAuthor: null
    property string parentText: ""
    property var entry: null                      // the reply's outbox entry, when it has one
    signal replyTo()
    signal edit()
    signal retract()
    signal mute()
    signal unmute()

    readonly property int step: 24
    readonly property int maxLevel: 3
    readonly property int depth: reply.depth || 0
    readonly property int level: Math.min(depth, maxLevel)
    readonly property bool deep: depth > maxLevel
    readonly property string contextLine: reply.parent_missing ? "Reply to a post not yet received"
        : deep ? "replying to " + F.authorLabel(parentAuthor) + ": " + F.clip(parentText, 60) : ""
    readonly property alias card: card

    implicitHeight: card.implicitHeight
    height: implicitHeight

    Repeater {
        model: row.level
        Rectangle {
            required property int index
            x: index * row.step + 8; y: 0
            width: 1; height: row.height + Tokens.space.sm    // reaches the next row across the gap
            color: Tokens.t.bd
        }
    }
    // Branch: a short tick from the last line to the card, with a lozenge on the line.
    Rectangle {
        visible: row.level > 0
        x: (row.level - 1) * row.step + 8; y: 20; width: row.step - 8; height: 1
        color: Tokens.t.ctlBd
    }
    Rectangle {
        visible: row.level > 0
        x: (row.level - 1) * row.step + 8 - 2; y: 20 - 2; width: 4; height: 4
        rotation: 45
        color: Tokens.t.ctlBd
    }
    PostCard {
        id: card
        x: row.level * row.step
        width: row.width - x
        post: row.reply.post || ({})
        entry: row.entry
        contextLine: row.contextLine
        onReply: row.replyTo()
        onEdit: row.edit()
        onRetract: row.retract()
        onMute: row.mute()
        onUnmute: row.unmute()
    }
}
