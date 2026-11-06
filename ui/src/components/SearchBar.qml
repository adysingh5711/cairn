// The search field in the page header. Inside a board a small toggle picks "All boards" or "This board".
// Up and Down move through the results, Enter opens the chosen one, Esc closes. The query goes to `search` (a SearchState).
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "../theme"

RowLayout {
    id: bar
    required property var search
    property string boardId: ""                   // the open board, "" when none
    property bool thisBoard: false
    property alias field: input
    signal move(int delta)
    signal choose()
    signal closed()
    readonly property string scope: thisBoard && boardId !== "" ? boardId : ""
    onScopeChanged: search.board = scope
    function focusField() { input.forceActiveFocus(); input.selectAll() }
    Connections { target: bar.search; function onQueryChanged() { if (input.text !== bar.search.query) input.text = bar.search.query } }

    spacing: Tokens.space.sm
    FrameButton {
        objectName: "searchScope"
        visible: bar.boardId !== ""
        kind: "ghost"
        text: bar.thisBoard ? "This board" : "All boards"
        Accessible.name: "Search scope: " + text + ". Press to switch."
        onClicked: bar.thisBoard = !bar.thisBoard
    }
    TextField {
        id: input
        objectName: "searchField"
        Layout.preferredWidth: 240; Layout.minimumWidth: 140
        implicitHeight: Tokens.size.hit
        selectByMouse: true
        leftPadding: Tokens.space.xl + Tokens.space.xs; rightPadding: Tokens.space.md
        color: Tokens.t.fg
        placeholderText: "Search"
        placeholderTextColor: Tokens.t.ph
        selectionColor: Tokens.t.accent
        selectedTextColor: Tokens.t.page
        font.pixelSize: Tokens.sizes.small
        Accessible.name: bar.thisBoard ? "Search this board" : "Search all boards"
        Accessible.description: "Shortcut: slash, or Control K"
        onTextChanged: bar.search.query = text
        Keys.onPressed: function (e) {
            if (e.key === Qt.Key_Down) { bar.move(1); e.accepted = true }
            else if (e.key === Qt.Key_Up) { bar.move(-1); e.accepted = true }
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { bar.choose(); e.accepted = true }
        }
        background: Rectangle {
            radius: Tokens.radii.ctl
            color: Tokens.t.field
            border.width: input.activeFocus ? 2 : 1
            border.color: input.activeFocus ? Tokens.t.focus : input.hovered ? Tokens.t.muted : Tokens.t.ctlBd
            Icon { x: Tokens.space.md; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 14; color: Tokens.t.muted }
        }
    }
}
