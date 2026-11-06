// Search results (replaces the page while a query is typed): thread-title hits, then post hits. `search` is the SearchState.
// Each row shows the snippet with the matched words in bold, then board, author and age. choose() opens the current row.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../theme"
import "../js/Format.js" as F

Item {
    id: pg
    required property var search
    property var boards: []                        // boards_list rows, for the board names
    property real now: Date.now()
    property int current: 0                        // index into search.results
    property alias list: list
    signal opened(var hit)

    readonly property var hits: search.results
    readonly property bool empty: search.done && hits.length === 0 && search.error === ""
    readonly property real colWidth: Math.min(Tokens.size.boards, width)
    onHitsChanged: current = 0
    function move(delta) { if (hits.length > 0) current = Math.max(0, Math.min(hits.length - 1, current + delta)) }
    function choose() { if (hits.length > 0) opened(hits[current]) }
    function boardName(id) { var b = (boards || []).filter(function (x) { return x.id === id })[0]; return b ? b.name : "" }

    ColumnLayout {
        x: (pg.width - pg.colWidth) / 2
        width: pg.colWidth
        height: pg.height
        spacing: Tokens.space.lg
        RowLayout {
            objectName: "searching"
            visible: pg.search.searching
            spacing: Tokens.space.sm
            Icon { name: "info"; size: 16; color: Tokens.t.lapis.fg }
            Text { text: "Searching…"; color: Tokens.t.lapis.fg; font.pixelSize: Tokens.sizes.small }
        }
        Banner { visible: pg.search.error !== ""; Layout.fillWidth: true; kind: "danger"; text: pg.search.error }
        ListView {
            id: list
            visible: pg.hits.length > 0
            Layout.fillWidth: true; Layout.fillHeight: true
            clip: true
            spacing: Tokens.space.sm
            model: pg.hits
            currentIndex: pg.current
            boundsBehavior: Flickable.StopAtBounds
            Accessible.role: Accessible.List
            Accessible.name: "Search results"
            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index
                readonly property bool title: modelData.kind === "thread"
                readonly property bool first: index === 0 || list.model[index - 1].kind !== modelData.kind
                readonly property string meta: [pg.boardName(modelData.board), modelData.author, F.ago(modelData.ms, pg.now)].filter(function (x) { return x }).join(" · ")
                width: list.width
                implicitHeight: (first ? head.height + Tokens.space.sm : 0) + card.height
                color: "transparent"
                Accessible.role: Accessible.ListItem
                Accessible.name: (title ? "Thread: " : "Post: ") + modelData.snippet.text + ", " + meta
                Accessible.onPressAction: pg.opened(modelData)
                Text {
                    id: head
                    visible: row.first
                    text: row.title ? "Threads" : "Posts"
                    color: Tokens.t.muted
                    font.pixelSize: Tokens.sizes.cap
                    font.weight: Font.Medium
                    font.letterSpacing: 0.6
                    font.capitalization: Font.SmallCaps
                    height: visible ? implicitHeight : 0
                    Accessible.role: Accessible.Heading
                }
                Rectangle {
                    id: card
                    y: row.first ? head.height + Tokens.space.sm : 0
                    width: parent.width
                    height: col.implicitHeight + 2 * Tokens.space.md
                    radius: Tokens.radii.card
                    color: hover.hovered || row.index === pg.current ? Tokens.t.hover : Tokens.t.card
                    border.width: 1
                    border.color: row.index === pg.current ? Tokens.t.ctlBd : Tokens.t.bd
                    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { pg.current = row.index; pg.opened(row.modelData) } }
                    ColumnLayout {
                        id: col
                        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: Tokens.space.lg }
                        spacing: Tokens.space.xs
                        Text {
                            objectName: "snippet"
                            Layout.fillWidth: true
                            textFormat: Text.StyledText
                            text: F.highlight(row.modelData.snippet.text, row.modelData.snippet.matches, Tokens.t.fg)
                            color: row.title ? Tokens.t.fg : Tokens.t.muted
                            font.family: row.title ? Tokens.serif : Tokens.sans
                            font.pixelSize: row.title ? Tokens.sizes.h3 : Tokens.sizes.body
                            lineHeight: 1.35
                            wrapMode: Text.Wrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                        }
                        Text {
                            Layout.fillWidth: true
                            text: row.meta
                            color: Tokens.t.ph
                            font.pixelSize: Tokens.sizes.small
                            elide: Text.ElideRight
                        }
                    }
                }
            }
        }
        EmptyState {
            objectName: "searchEmpty"
            visible: pg.empty
            Layout.alignment: Qt.AlignHCenter
            Layout.topMargin: Tokens.space.x3
            lead: "Nothing found for “" + pg.search.text + "”."
            hint: "Search covers the posts this device already has."
            MotifCairn { size: 64; open: true }
        }
        Item { visible: !list.visible; Layout.fillHeight: true }
    }
}
