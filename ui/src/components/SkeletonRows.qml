// Loading state (spec 7): three plain rows in the hover fill, no shimmer. After 2 s a "Still loading…" line joins them.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../theme"

ColumnLayout {
    id: sk
    property int rows: 3
    property real rowHeight: 72
    spacing: Tokens.space.sm
    Accessible.role: Accessible.StaticText
    Accessible.name: "Loading"

    Repeater {
        model: sk.rows
        Rectangle { Layout.fillWidth: true; implicitHeight: sk.rowHeight; radius: Tokens.radii.card; color: Tokens.t.hover; opacity: 0.6 }
    }
    Text {
        id: still
        visible: false
        text: "Still loading…"
        color: Tokens.t.ph
        font.pixelSize: Tokens.sizes.small
    }
    Timer { running: sk.visible; interval: 2000; onTriggered: still.visible = true }
}
