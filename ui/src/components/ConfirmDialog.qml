// Modal yes/no. Cancel has the focus first (the safe choice), Esc cancels. destructive: the confirm button reads as a danger text.
// ConfirmDialog { title: "Rotate key?"; message: "..."; confirmText: "Rotate"; onConfirmed: ... } then open().
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "../theme"

Popup {
    id: dlg
    property string title: ""
    property string message: ""
    property string confirmText: "Confirm"
    property string cancelText: "Cancel"
    property bool destructive: false
    signal confirmed()
    signal cancelled()

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    padding: Tokens.space.xl
    width: Math.min(440, (parent ? parent.width : 440) - 2 * Tokens.space.xl)
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    onOpened: cancelBtn.forceActiveFocus()
    onClosed: if (!decided) cancelled()
    property bool decided: false
    onAboutToShow: decided = false

    Overlay.modal: Rectangle { color: Tokens.t.scrim }
    background: Rectangle { radius: Tokens.radii.dialog; color: Tokens.t.card; border.width: 1; border.color: Tokens.t.bd }
    enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Tokens.motion.base; easing.type: Tokens.motion.ease } }
    exit: Transition { NumberAnimation { property: "opacity"; to: 0; duration: Tokens.motion.fast; easing.type: Tokens.motion.ease } }

    contentItem: ColumnLayout {
        spacing: Tokens.space.lg
        Accessible.role: Accessible.AlertMessage
        Accessible.name: dlg.title + ". " + dlg.message
        Text {
            Layout.fillWidth: true
            text: dlg.title
            color: Tokens.t.fg
            font.family: Tokens.serif
            font.pixelSize: Tokens.sizes.h3
            font.weight: Font.DemiBold
            wrapMode: Text.Wrap
        }
        Text {
            Layout.fillWidth: true
            text: dlg.message
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.body
            lineHeight: 1.5
            wrapMode: Text.Wrap
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Tokens.space.sm
            FrameButton { id: cancelBtn; text: dlg.cancelText; kind: "ghost"; onClicked: dlg.close() }
            FrameButton {
                id: okBtn
                text: dlg.confirmText
                kind: dlg.destructive ? "secondary" : "primary"
                onClicked: { dlg.decided = true; dlg.confirmed(); dlg.close() }
            }
        }
    }
}
