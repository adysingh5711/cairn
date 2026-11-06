// One radio row: a round dot and a label. The owner keeps `checked` in step (one choice per group). Space or Enter selects.
import QtQuick
import QtQuick.Controls.Basic
import "../theme"

RadioButton {
    id: rb
    implicitHeight: Tokens.size.hit
    spacing: Tokens.space.sm
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    font.pixelSize: Tokens.sizes.body
    Keys.onReturnPressed: rb.toggle()
    indicator: Rectangle {
        implicitWidth: 18; implicitHeight: 18
        x: 2; y: (rb.height - height) / 2
        radius: 9
        color: "transparent"
        border.width: rb.visualFocus ? 2 : 1
        border.color: rb.visualFocus ? Tokens.t.focus : Tokens.t.ctlBd
        Rectangle { visible: rb.checked; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: Tokens.t.accent }
    }
    contentItem: Text {
        leftPadding: rb.indicator.width + rb.spacing + 4
        text: rb.text
        font: rb.font
        color: Tokens.t.fg
        verticalAlignment: Text.AlignVCenter
    }
}
