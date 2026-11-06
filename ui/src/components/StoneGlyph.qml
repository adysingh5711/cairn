// Author stone (spec 4.2), 12 px, left of the author label. kind: "uid" filled, "alias" ring,
// "aliasUid" ring with a dot, "anon" dashed hollow. The label next to it says the same in words, so it is hidden from a screen reader.
// Default colour is `muted`, not the 22 % ornament gold: at 12 px the glyph must stay visible.
import QtQuick
import QtQuick.Shapes
import "../theme"
import "../js/Stone.js" as Stone

Item {
    id: g
    property string kind: "uid"
    property real size: 12
    property color color: Tokens.t.muted

    readonly property real line: 1.5
    readonly property bool ringed: kind === "alias" || kind === "aliasUid"
    readonly property bool hollow: ringed || kind === "anon"
    implicitWidth: size
    implicitHeight: size
    Accessible.ignored: true

    Shape {
        anchors.centerIn: parent
        width: g.size; height: g.size * 0.75
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: g.hollow ? "transparent" : g.color
            strokeColor: g.hollow ? g.color : "transparent"
            strokeWidth: g.line
            strokeStyle: g.kind === "anon" ? ShapePath.DashLine : ShapePath.SolidLine
            dashPattern: [1.6, 1.4]
            PathSvg { path: Stone.path(g.line / 2, g.line / 2, g.size - g.line, g.size * 0.75 - g.line) }
        }
    }
    Rectangle {
        visible: g.kind === "aliasUid"
        anchors.centerIn: parent
        width: g.size * 0.25; height: width; radius: width / 2
        color: g.color
    }
}
