// Plaque corners (spec 4.4): four 10 px L-shaped ticks around a title, no box. Never on posts.
// MotifPlaque { Text { text: "General" } }
import QtQuick
import QtQuick.Shapes
import "../theme"

Item {
    id: plaque
    default property alias content: holder.data
    property color color: Tokens.t.ornament
    property real inset: Tokens.space.md        // air between the ticks and the content
    readonly property real tick: 10
    readonly property real line: 1

    implicitWidth: holder.childrenRect.width + 2 * inset
    implicitHeight: holder.childrenRect.height + 2 * inset
    Accessible.ignored: true

    Item { id: holder; x: plaque.inset; y: plaque.inset; width: parent.width - 2 * plaque.inset; height: parent.height - 2 * plaque.inset }
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: "transparent"
            strokeColor: plaque.color
            strokeWidth: plaque.line
            capStyle: ShapePath.FlatCap
            joinStyle: ShapePath.MiterJoin
            PathSvg {
                path: {
                    var o = plaque.line / 2, t = plaque.tick, w = plaque.width - o, h = plaque.height - o
                    return "M" + o + " " + t + " L" + o + " " + o + " L" + t + " " + o
                        + " M" + (w - t) + " " + o + " L" + w + " " + o + " L" + w + " " + t
                        + " M" + w + " " + (h - t) + " L" + w + " " + h + " L" + (w - t) + " " + h
                        + " M" + t + " " + h + " L" + o + " " + h + " L" + o + " " + (h - t)
                }
            }
        }
    }
}
