// One board (spec 6 Board): plaque title, description, [New thread], the thread list. store.board is the whole board_view
// reply {board, threads}. Loading skeleton while it is null, empty state, a core error, and a syncing note while the link is not online.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../components"
import "../theme"
import "../js/Format.js" as F

Item {
    id: pg
    required property var store
    signal opened(string id, string title)
    signal back()

    readonly property var view: store.board
    readonly property var info: view ? view.board : null
    readonly property var threads: view ? view.threads : []
    readonly property int unread: info ? info.unread || 0 : 0
    readonly property bool empty: view !== null && threads.length === 0
    readonly property bool syncing: store.linkState === "connecting" || store.linkState === "catchingUp"
    readonly property real colWidth: Math.min(Tokens.size.boards, width)
    property alias dialog: compose
    focus: true
    Keys.onPressed: function (e) { if (e.key === Qt.Key_N && !e.modifiers && info) { compose.open(); e.accepted = true } }

    ColumnLayout {
        x: (pg.width - pg.colWidth) / 2
        width: pg.colWidth
        height: pg.height
        spacing: Tokens.space.lg
        Banner {
            visible: pg.store.boardError !== ""
            Layout.fillWidth: true
            kind: "danger"
            text: pg.store.boardError
            actionText: "Back to Boards"
            onAction: pg.back()
        }
        RowLayout {
            visible: pg.info !== null
            Layout.fillWidth: true
            spacing: Tokens.space.lg
            MotifPlaque {
                Layout.fillWidth: true
                Layout.preferredHeight: heading.implicitHeight + 2 * inset
                Column {
                    id: heading
                    width: parent.width
                    spacing: Tokens.space.xs
                    Text {
                        width: parent.width
                        text: pg.info ? pg.info.name : ""
                        color: Tokens.t.fg
                        font.family: Tokens.serif
                        font.pixelSize: Tokens.sizes.h1
                        elide: Text.ElideRight
                        Accessible.role: Accessible.Heading
                    }
                    Text {
                        visible: text !== ""
                        width: parent.width
                        text: pg.info ? pg.info.description : ""
                        color: Tokens.t.muted
                        font.pixelSize: Tokens.sizes.body
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                    }
                }
            }
            // Nothing is marked read by opening a board: only this button does it.
            FrameButton {
                objectName: "markAllRead"
                Layout.alignment: Qt.AlignTop
                visible: pg.unread > 0
                text: "Mark all read"; kind: "ghost"
                Accessible.description: F.unreadText(pg.unread)
                onClicked: pg.store.markRead("board", pg.store.boardId)
            }
            FrameButton {
                Layout.alignment: Qt.AlignTop
                visible: !pg.empty
                text: "New thread"; iconName: "plus"; kind: "primary"
                onClicked: compose.open()
            }
        }
        RowLayout {
            visible: pg.syncing && pg.info !== null
            spacing: Tokens.space.sm
            Icon { name: "info"; size: 16; color: Tokens.t.lapis.fg }
            Text {
                text: "Syncing. Older threads appear as other members come online."
                color: Tokens.t.lapis.fg
                font.pixelSize: Tokens.sizes.small
            }
        }
        SkeletonRows { visible: pg.view === null && pg.store.boardError === ""; Layout.fillWidth: true }
        ListView {
            id: list
            visible: pg.view !== null && !pg.empty
            Layout.fillWidth: true; Layout.fillHeight: true
            clip: true
            spacing: Tokens.space.sm
            model: pg.threads
            boundsBehavior: Flickable.StopAtBounds
            delegate: ThreadRow {
                required property var modelData
                width: list.width
                thread: modelData
                entry: F.entryFor(pg.store.outbox, modelData.id)
                onOpened: pg.opened(modelData.id, modelData.title)
            }
        }
        EmptyState {
            visible: pg.empty
            Layout.alignment: Qt.AlignHCenter
            Layout.topMargin: Tokens.space.x3
            lead: "No threads yet. Start the pile."
            actionText: "New thread"
            onAction: compose.open()
            MotifCairn { size: 64; open: true }
        }
        Item { visible: pg.view === null || pg.empty; Layout.fillHeight: true }
    }
    ComposeDialog {
        id: compose
        store: pg.store
        board: pg.store.boardId
        heading: pg.info ? "New thread in " + pg.info.name : "New thread"
    }
}
