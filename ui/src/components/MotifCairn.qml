// The cairn mark (spec 4.1): `count` stacked, balanced stones, widest at the bottom, each tilted a little.
// `open` draws the top stone as a dashed outline ("add yours"). Scales with `size` (the width). Never in lists.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import "../theme"
import "../js/Stone.js" as Stone

Item {
    id: mark
    property real size: 64
    property color color: Tokens.t.ornament
    property int count: 4
    property bool open: false

    readonly property var widths: [1.0, 0.82, 0.62, 0.42, 0.3]       // bottom to top
    readonly property var tilts: [-2, 3, -3, 2, -3]                  // degrees
    readonly property int n: Math.max(1, Math.min(5, count))
    readonly property real stoneH: size * (n > 4 ? 0.19 : 0.22)
    readonly property real gap: Math.max(1, size / 60)               // 2 px at 120
    readonly property real line: Math.max(1, size / 48)

    implicitWidth: size
    implicitHeight: n * stoneH + (n - 1) * gap
    Accessible.ignored: true

    Repeater {
        model: mark.n
        Shape {
            id: st
            required property int index
            readonly property bool isTop: index === mark.n - 1
            readonly property bool hollow: mark.open && isTop
            width: mark.size * mark.widths[index]
            height: mark.stoneH
            x: (mark.width - width) / 2
            y: mark.height - (index + 1) * mark.stoneH - index * mark.gap
            rotation: mark.tilts[index]
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                fillColor: st.hollow ? "transparent" : mark.color
                strokeColor: st.hollow ? mark.color : "transparent"
                strokeWidth: mark.line
                strokeStyle: st.hollow ? ShapePath.DashLine : ShapePath.SolidLine
                dashPattern: [3, 2.5]
                PathSvg { path: Stone.path(mark.line / 2, mark.line / 2, st.width - mark.line, st.height - mark.line) }
            }
        }
    }
}
