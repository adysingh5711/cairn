// Boards (spec 6): every board the core knows, most active first, plus boards still being prepared. Empty, loading and
// New board states included. opened(id, name) tells the shell to push the Board page.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../components"
import "../theme"
import "../js/Words.js" as W

Item {
    id: pg
    required property var store
    signal opened(string id, string name)

    readonly property var boards: store.boards
    // Outbox entries that create a board and are not on the network yet. The core lists a board as soon as it is mined, while its
    // outbox entry is still on its way out: an entry whose board is already in the list is not shown a second time.
    readonly property var preparing: (store.outbox || []).filter(function (e) {
        return e.kind === "board" && e.state !== "sent" && !(boards || []).some(function (b) { return b.id === e.id })
    })
    readonly property var rows: preparing.map(function (e) { return { id: "", name: e.title, description: "", pending: true } })
        .concat((boards || []).map(function (b) { return Object.assign({ pending: false }, b) }))
    // "No boards yet" is a verdict: only once the link has been online and caught up for settleMs. Before that the page says what it waits for.
    property int settleMs: 4000
    property bool settled: false
    readonly property bool online: store.linkState === "online"
    onOnlineChanged: if (online) settleTimer.restart(); else { settleTimer.stop(); settled = false }
    Component.onCompleted: if (online) settleTimer.restart()
    Timer { id: settleTimer; interval: pg.settleMs; onTriggered: pg.settled = true }
    readonly property bool nothing: boards !== null && rows.length === 0
    readonly property bool empty: nothing && settled
    readonly property bool waiting: nothing && !settled
    readonly property real colWidth: Math.min(Tokens.size.boards, width)
    property alias dialog: newBoard
    focus: true
    Keys.onPressed: function (e) { if (e.key === Qt.Key_N && !e.modifiers && !pg.empty) { newBoard.open(); e.accepted = true } }

    ColumnLayout {
        x: (pg.width - pg.colWidth) / 2
        width: pg.colWidth
        height: pg.height
        spacing: Tokens.space.lg
        RowLayout {
            Layout.fillWidth: true
            Text {
                Layout.fillWidth: true
                text: "Boards"
                color: Tokens.t.fg
                font.family: Tokens.serif
                font.pixelSize: Tokens.sizes.h2
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
            }
            FrameButton {
                visible: !pg.empty
                text: "New board"; iconName: "plus"; kind: "primary"
                onClicked: newBoard.open()
            }
        }
        SkeletonRows { visible: pg.boards === null; Layout.fillWidth: true }
        ListView {
            id: list
            visible: pg.boards !== null && !pg.empty
            Layout.fillWidth: true; Layout.fillHeight: true
            clip: true
            spacing: Tokens.space.sm
            model: pg.rows
            boundsBehavior: Flickable.StopAtBounds
            delegate: BoardRow {
                required property var modelData
                width: list.width
                board: modelData
                pending: modelData.pending
                onOpened: pg.opened(modelData.id, modelData.name)
            }
        }
        EmptyState {
            visible: pg.empty
            Layout.alignment: Qt.AlignHCenter
            Layout.topMargin: Tokens.space.x3
            lead: W.boardsEmpty
            hint: W.boardsHint
            actionText: "Start the pile"
            onAction: newBoard.open()
            MotifCairn { size: 64; open: true }
        }
        EmptyState {
            objectName: "waiting"
            visible: pg.waiting
            Layout.alignment: Qt.AlignHCenter
            Layout.topMargin: Tokens.space.x3
            lead: W.boardsWait[pg.store.linkState] || W.boardsWait.connecting
            hint: pg.store.linkState === "offline" ? "" : W.boardsHint
            MotifCairn { size: 64; open: true }
        }
        Item { visible: pg.nothing || pg.boards === null; Layout.fillHeight: true }
    }
    NewBoardDialog { id: newBoard; store: pg.store }
}
