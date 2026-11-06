// Lozenge rule (spec 4.3): a hairline, a centred 6 px diamond, 24 px of air each side. One per visible region, max.
// Give it a width (Layout.fillWidth works).
import QtQuick
import QtQuick.Shapes
import "../theme"

Item {
    id: rule
    property color color: Tokens.t.ornament     // the diamond
    property color lineColor: Tokens.t.bd       // the hairline
    readonly property real lozenge: 6
    readonly property real air: 24

    implicitWidth: 240
    implicitHeight: lozenge
    Accessible.ignored: true

    readonly property real arm: Math.max(0, (width - lozenge) / 2 - air)
    Rectangle { x: 0; y: (rule.height - 1) / 2; width: rule.arm; height: 1; color: rule.lineColor }
    Rectangle { x: rule.width - rule.arm; y: (rule.height - 1) / 2; width: rule.arm; height: 1; color: rule.lineColor }
    Shape {
        x: (rule.width - rule.lozenge) / 2; y: (rule.height - rule.lozenge) / 2
        width: rule.lozenge; height: rule.lozenge
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: rule.color
            strokeColor: "transparent"
            PathSvg { path: "M3 0 L6 3 L3 6 L0 3 Z" }
        }
    }
}
