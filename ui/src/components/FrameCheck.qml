// Check box in the Cairn frame style: 18 px square, gold fill when on, focus ring, label in body type.
// FrameCheck { text: "Reduce motion"; checked: ...; onToggled: ... }
import QtQuick
import QtQuick.Controls.Basic
import "../theme"

CheckBox {
    id: box
    font.pixelSize: Tokens.sizes.body
    spacing: Tokens.space.sm
    focusPolicy: Qt.StrongFocus
    implicitHeight: Math.max(Tokens.size.hit, contentItem.implicitHeight)
    indicator: Rectangle {
        implicitWidth: 18; implicitHeight: 18
        x: 2; y: (box.height - height) / 2
        radius: Tokens.radii.chip
        color: box.checked ? Tokens.t.primary : Tokens.t.field
        border.width: box.visualFocus ? 2 : 1
        border.color: box.visualFocus ? Tokens.t.focus : Tokens.t.ctlBd
        Icon { visible: box.checked; anchors.centerIn: parent; name: "check"; size: 14; color: Tokens.t.onPrimary }
    }
    contentItem: Text {
        leftPadding: box.indicator.width + box.spacing + 4
        text: box.text
        color: Tokens.t.fg
        font: box.font
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.Wrap
    }
}
