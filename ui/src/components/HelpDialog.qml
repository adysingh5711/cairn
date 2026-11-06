// "How Cairn works": one plain-language sheet, reached from the rail. Copy lives in js/Words.js. Esc or Close shuts it. No ornament.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "../theme"
import "../js/Words.js" as W

Popup {
    id: dlg
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    padding: Tokens.space.xl
    width: Math.min(560, (parent ? parent.width : 560) - 2 * Tokens.space.xl)
    height: Math.min(col.implicitHeight + 2 * padding, (parent ? parent.height : 700) - 2 * Tokens.space.xl)
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    onOpened: closeBtn.forceActiveFocus()

    Overlay.modal: Rectangle { color: Tokens.t.scrim }
    background: Rectangle { radius: Tokens.radii.dialog; color: Tokens.t.card; border.width: 1; border.color: Tokens.t.bd }
    enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Tokens.motion.base; easing.type: Tokens.motion.ease } }
    exit: Transition { NumberAnimation { property: "opacity"; to: 0; duration: Tokens.motion.fast; easing.type: Tokens.motion.ease } }

    contentItem: Flickable {
        clip: true
        contentWidth: width
        contentHeight: col.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        ColumnLayout {
            id: col
            width: parent.width
            spacing: Tokens.space.lg
            Accessible.role: Accessible.Dialog
            Accessible.name: "How Cairn works"
            Text {
                Layout.fillWidth: true
                text: "How Cairn works"
                color: Tokens.t.fg
                font.family: Tokens.serif
                font.pixelSize: Tokens.sizes.h2
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
            }
            Repeater {
                model: W.help
                ColumnLayout {
                    id: sec
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: Tokens.space.xs
                    Text { text: sec.modelData[0]; color: Tokens.t.fg; font.pixelSize: Tokens.sizes.lead; font.weight: Font.DemiBold; Accessible.role: Accessible.Heading }
                    Text { Layout.fillWidth: true; text: sec.modelData[1]; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.body; lineHeight: 1.4; wrapMode: Text.Wrap }
                }
            }
            FrameButton { id: closeBtn; Layout.alignment: Qt.AlignRight; text: "Close"; kind: "primary"; onClicked: dlg.close() }
        }
    }
}
