// The strip above every page: breadcrumbs on the left (a single crumb repeats the page title, so it is hidden), the search field on the right.
// Same column as the pages, so the crumbs line up with the title.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../theme"

RowLayout {
    id: head
    required property var crumbs
    required property var search
    property string boardId: ""
    property alias bar: bar
    signal upTo(int depth)
    signal move(int delta)
    signal choose()

    spacing: Tokens.space.lg
    Accessible.role: Accessible.Grouping
    Accessible.name: crumbs.length > 1 ? "You are here: " + crumbs.join(", ") : ""
    RowLayout {
        visible: head.crumbs.length > 1
        Layout.fillWidth: true; Layout.minimumWidth: 0
        spacing: Tokens.space.sm
        Repeater {
            model: head.crumbs
            RowLayout {
                id: crumb
                required property string modelData
                required property int index
                readonly property bool last: index === head.crumbs.length - 1
                spacing: Tokens.space.sm
                Text {
                    objectName: "crumb" + crumb.index
                    text: crumb.modelData
                    color: crumb.last ? Tokens.t.fg : Tokens.t.accent
                    font.pixelSize: Tokens.sizes.small
                    font.weight: crumb.last ? Font.DemiBold : Font.Normal
                    font.underline: !crumb.last && link.hovered
                    Layout.maximumWidth: 320
                    elide: Text.ElideRight
                    Accessible.role: crumb.last ? Accessible.StaticText : Accessible.Link
                    HoverHandler { id: link; cursorShape: crumb.last ? Qt.ArrowCursor : Qt.PointingHandCursor }
                    TapHandler { enabled: !crumb.last; onTapped: head.upTo(crumb.index + 1) }
                }
                Icon { visible: !crumb.last; name: "chev"; size: 12; color: Tokens.t.ph }
            }
        }
    }
    Item { visible: head.crumbs.length <= 1; Layout.fillWidth: true }
    SearchBar { id: bar; search: head.search; boardId: head.boardId; onMove: function (d) { head.move(d) }; onChoose: head.choose() }
}
