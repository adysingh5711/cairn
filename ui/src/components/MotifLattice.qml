// Khatam lattice (spec 4.5): an 8-point star on a square grid (48 px cell), a small square at each cell corner, hairlines only.
// Very low alpha, faded out toward the centre where the content is. Drawn once, never animated.
// Only for Onboarding, Unlock and large empty states. Never behind dense text, lists or dialogs.
import QtQuick
import "../theme"

Item {
    id: lat
    property real cell: 48
    property color color: Tokens.fade(Tokens.t.fg, Tokens.dark ? 0.04 : 0.06)
    property bool fade: true          // the radial mask
    implicitWidth: 480
    implicitHeight: 320
    Accessible.ignored: true

    Canvas {
        id: cv
        anchors.fill: parent
        renderStrategy: Canvas.Cooperative
        layer.enabled: true
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        Connections { target: lat; function onColorChanged() { cv.requestPaint() } function onFadeChanged() { cv.requestPaint() } function onCellChanged() { cv.requestPaint() } }

        // Two squares make the star: tips at k * 45 degrees, radius r. Tips of neighbouring stars meet on the cell edge.
        function poly(c, cx, cy, r, a0) {
            for (var i = 0; i < 4; i++) {
                var a = a0 + i * Math.PI / 2
                if (i === 0) c.moveTo(cx + r * Math.cos(a), cy + r * Math.sin(a))
                else c.lineTo(cx + r * Math.cos(a), cy + r * Math.sin(a))
            }
            c.closePath()
        }
        onPaint: {
            var c = getContext("2d")
            c.reset()
            c.strokeStyle = lat.color
            c.lineWidth = 0.5
            var s = lat.cell, r = s / 2, q = Math.SQRT1_2
            c.beginPath()
            for (var y = 0; y <= height / s + 1; y++)
                for (var x = 0; x <= width / s + 1; x++) {
                    poly(c, x * s + r, y * s + r, r, 0)                 // star: upright square
                    poly(c, x * s + r, y * s + r, r, Math.PI / 4)       // star: turned square
                    poly(c, x * s, y * s, r * (1 - q) * 1.4142, Math.PI / 4)   // corner square, vertices on the star tips' diagonals
                }
            c.stroke()
            if (lat.fade) {
                c.globalCompositeOperation = "destination-in"
                var m = Math.max(width, height) / 2
                var g = c.createRadialGradient(width / 2, height / 2, m * 0.25, width / 2, height / 2, m)
                g.addColorStop(0, "rgba(0,0,0,0)")
                g.addColorStop(1, "rgba(0,0,0,1)")
                c.fillStyle = g
                c.fillRect(0, 0, width, height)
            }
        }
    }
}
