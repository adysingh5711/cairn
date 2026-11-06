// Pending / mining indicator (spec 5): three 6 px stones drop 2 px onto each other, one after another, in a 1.2 s loop.
// It stops when hidden, and stays still under Settings > Reduce motion (all durations 0 and loops frozen).
pragma ComponentBehavior: Bound
import QtQuick
import "../theme"

Item {
    id: settle
    property color color: Tokens.t.lapis.fg      // in flight
    readonly property bool running: loop.running
    property real phase                          // 0..1 over one loop; the stones read it

    implicitWidth: 3 * 6 + 2 * 4
    implicitHeight: 6 + 2
    Accessible.ignored: true

    // Stone i drops during its own third of the loop: down 2 px then back, as a triangle.
    function drop(i) {
        var p = phase * 3 - i
        return p < 0 || p > 1 ? 0 : 2 * (p < 0.5 ? p * 2 : (1 - p) * 2)
    }

    NumberAnimation on phase {
        id: loop
        from: 0; to: 1
        duration: Tokens.motion.loop || 1200
        loops: Animation.Infinite
        running: settle.visible && !Tokens.reduceMotion
        onRunningChanged: if (!running) settle.phase = 0
    }
    Repeater {
        model: 3
        Rectangle {
            required property int index
            x: index * 10; y: settle.drop(index)
            width: 6; height: 4.5; radius: 2
            color: settle.color
        }
    }
}
