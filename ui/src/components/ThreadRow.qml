// One thread in the board list (spec 6 Board). thread = board_view item {id, title, author, preview, replies, created_ms, last_ms,
// retracted, muted, mod_hidden, state, mine}. Muted, retracted and hidden rows collapse to one muted line ([Show] unless retracted).
// Enter, Space or a click emits opened().
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "../theme"
import "../js/Format.js" as F

Rectangle {
    id: row
    property var thread: ({})
    property var entry: null                      // the thread's outbox entry, when it has one (it tells Refused from Failed)
    property bool revealed: false
    property real now: Date.now()
    signal opened()

    readonly property string reason: F.hiddenReason(thread)
    readonly property bool collapsed: reason !== "" && !revealed
    readonly property var pending: F.pendingInfo(entry && entry.state === thread.state ? entry : thread.state)
    readonly property int replies: thread.replies || 0
    readonly property int unread: thread.unread || 0
    readonly property bool fresh: !!thread.new

    implicitHeight: collapsed ? mutedRow.implicitHeight + 2 * Tokens.space.sm : body.implicitHeight + 2 * Tokens.space.lg
    radius: Tokens.radii.card
    color: collapsed ? "transparent" : hover.hovered && !showBtn.hovered ? Tokens.t.hover : Tokens.t.card
    border.width: 1
    border.color: Tokens.t.bd
    Behavior on color { ColorAnimation { duration: Tokens.motion.fast; easing.type: Tokens.motion.ease } }

    activeFocusOnTab: true
    Keys.onPressed: function (e) {
        if (!collapsed && (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space)) { row.opened(); e.accepted = true }
    }
    Accessible.role: Accessible.ListItem
    Accessible.name: collapsed ? reason
        : thread.title + ", by " + F.authorLabel(thread.author) + ", " + (replies === 0 ? "no replies" : F.plural(replies, "reply", "replies"))
          + (fresh ? ", new" : unread > 0 ? ", " + F.unreadText(unread) : "") + (pending ? ", " + pending.label : "")
    Accessible.description: F.clip(thread.preview, 140)
    Accessible.onPressAction: if (!collapsed) row.opened()

    HoverHandler { id: hover; cursorShape: row.collapsed ? Qt.ArrowCursor : Qt.PointingHandCursor }
    TapHandler { enabled: !row.collapsed; onTapped: { row.forceActiveFocus(); row.opened() } }

    RowLayout {
        id: mutedRow
        visible: row.collapsed
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: Tokens.space.lg }
        Text { text: row.reason; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small; Layout.fillWidth: true; elide: Text.ElideRight }
        FrameButton { id: showBtn; visible: F.canReveal(row.thread); text: "Show"; kind: "ghost"; onClicked: row.revealed = true }
    }

    ColumnLayout {
        id: body
        visible: !row.collapsed
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: Tokens.space.lg }
        spacing: Tokens.space.xs

        RowLayout {
            Layout.fillWidth: true
            spacing: Tokens.space.md
            Text {
                id: title
                Layout.fillWidth: true
                text: row.thread.title || ""
                color: Tokens.t.fg
                font.family: Tokens.serif
                font.pixelSize: Tokens.sizes.h3
                font.weight: Font.DemiBold
                elide: Text.ElideRight
                maximumLineCount: 1
                HoverHandler { id: titleHover }
                ToolTip {
                    id: tip
                    visible: titleHover.hovered && title.truncated
                    delay: 500
                    text: title.text
                    contentItem: Text { text: tip.text; color: Tokens.t.tipFg; font.pixelSize: Tokens.sizes.small; wrapMode: Text.Wrap }
                    background: Rectangle { color: Tokens.t.tipBg; border.color: Tokens.t.tipBd; radius: Tokens.radii.ctl }
                }
            }
            UnreadChip { count: row.unread; isNew: row.fresh }
            Text {
                text: row.replies === 0 ? "No replies" : F.plural(row.replies, "reply", "replies")
                color: Tokens.t.muted
                font.pixelSize: Tokens.sizes.small
                font.features: { "tnum": 1 }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: Tokens.space.sm
            IdentityBadge { author: row.thread.author; mine: !!row.thread.mine }
            Text {
                text: "·  " + F.ago(row.thread.created_ms || row.now, row.now) + (row.replies > 0 ? "  ·  last reply " + F.age(row.thread.last_ms, row.now) : "")
                color: Tokens.t.ph
                font.pixelSize: Tokens.sizes.small
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
            Text { visible: !!row.thread.mine && F.authorMode(row.thread.author) !== "anonymous"; text: "You"; color: Tokens.t.accent; font.pixelSize: Tokens.sizes.cap; font.weight: Font.Medium }
            StoneSettle { visible: F.inFlight(row.thread.state); Layout.alignment: Qt.AlignVCenter }
            StatusChip { info: row.pending }
        }
        Text {
            visible: text !== ""
            Layout.fillWidth: true
            text: F.clip(row.thread.preview, 200)
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.body
            lineHeight: 1.4
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
        }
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
