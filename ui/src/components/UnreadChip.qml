// Quiet "3 unread" or "New" chip in the lapis (info) hue: not gold, not red. Hidden when there is nothing to say.
// Colour never carries it alone: the words do, and the accessible name says them too.
import QtQuick
import "../theme"
import "../js/Format.js" as F

Rectangle {
    id: chip
    property int count: 0
    property bool isNew: false                   // a thread this device has never opened
    readonly property string label: isNew ? "New" : count > 0 ? F.unreadText(count) : ""

    visible: label !== ""
    implicitWidth: word.implicitWidth + 2 * Tokens.space.sm
    implicitHeight: Math.max(20, word.implicitHeight + 4)
    radius: Tokens.radii.chip
    color: Tokens.t.lapis.bg
    Accessible.role: Accessible.StaticText
    Accessible.name: label
    Text {
        id: word
        anchors.centerIn: parent
        text: chip.label
        color: Tokens.t.lapis.fg
        font.pixelSize: Tokens.sizes.cap
        font.weight: Font.Medium
        font.features: { "tnum": 1 }
    }
}
