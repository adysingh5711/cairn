// One board in the Boards list (spec 6). board = boards_list item {id, name, description, threads, last_ms}.
// pending: a board still being prepared (outbox entry): shows StoneSettle + "Preparing" and cannot be opened. Enter, Space or a click emits opened().
import QtQuick
import QtQuick.Layouts
import "../theme"
import "../js/Format.js" as F

Rectangle {
    id: row
    property var board: ({})
    property bool pending: false
    property real now: Date.now()
    signal opened()

    readonly property int threads: board.threads || 0
    readonly property int unread: pending ? 0 : board.unread || 0
    readonly property string meta: F.plural(threads, "thread") + (threads > 0 && board.last_ms ? " · active " + F.ago(board.last_ms, now) : "")

    implicitHeight: body.implicitHeight + 2 * Tokens.space.lg
    radius: Tokens.radii.card
    color: !pending && hover.hovered ? Tokens.t.hover : Tokens.t.card
    border.width: 1
    border.color: Tokens.t.bd
    Behavior on color { ColorAnimation { duration: Tokens.motion.fast; easing.type: Tokens.motion.ease } }

    activeFocusOnTab: !pending
    Keys.onPressed: function (e) {
        if (!pending && (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space)) { row.opened(); e.accepted = true }
    }
    Accessible.role: Accessible.ListItem
    Accessible.name: pending ? board.name + ", preparing" : board.name + ", " + meta + (unread > 0 ? ", " + F.unreadText(unread) : "")
    Accessible.description: board.description || ""
    Accessible.onPressAction: if (!pending) row.opened()

    HoverHandler { id: hover; cursorShape: row.pending ? Qt.ArrowCursor : Qt.PointingHandCursor }
    TapHandler { enabled: !row.pending; onTapped: { row.forceActiveFocus(); row.opened() } }

    RowLayout {
        id: body
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: Tokens.space.lg }
        spacing: Tokens.space.lg
        ColumnLayout {
            Layout.fillWidth: true
            spacing: Tokens.space.xs
            Text {
                Layout.fillWidth: true
                text: row.board.name || ""
                color: Tokens.t.fg
                font.family: Tokens.serif
                font.pixelSize: Tokens.sizes.h3
                font.weight: Font.DemiBold
                elide: Text.ElideRight
                maximumLineCount: 1
            }
            Text {
                visible: text !== ""
                Layout.fillWidth: true
                text: row.board.description || ""
                color: Tokens.t.muted
                font.pixelSize: Tokens.sizes.body
                elide: Text.ElideRight
                maximumLineCount: 1
            }
        }
        UnreadChip { count: row.unread; Layout.alignment: Qt.AlignVCenter }
        StoneSettle { visible: row.pending; Layout.alignment: Qt.AlignVCenter }
        StatusChip { visible: row.pending; info: F.outboxState("mining") }
        Text {
            visible: !row.pending
            text: row.meta
            color: Tokens.t.ph
            font.pixelSize: Tokens.sizes.small
            font.features: { "tnum": 1 }
        }
        Icon { visible: !row.pending; name: "chev"; size: 16; color: Tokens.t.muted }
    }
    Rectangle {
        visible: row.activeFocus
        anchors.fill: parent; anchors.margins: -4
        radius: Tokens.radii.card + 2
        color: "transparent"
        border.width: 2
        border.color: Tokens.t.focus
    }
}
