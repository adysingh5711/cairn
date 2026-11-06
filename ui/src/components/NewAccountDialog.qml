// New account (Accounts page): the shared AccountForm in a dialog. created(account) fires and the dialog closes.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "../theme"

Popup {
    id: dlg
    property var store: null
    property alias form: form
    signal created(var account)

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    padding: Tokens.space.xl
    width: Math.min(480, (parent ? parent.width : 480) - 2 * Tokens.space.xl)
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    onOpened: form.forceActiveFocus()
    onClosed: form.reset()

    Overlay.modal: Rectangle { color: Tokens.t.scrim }
    background: Rectangle { radius: Tokens.radii.dialog; color: Tokens.t.card; border.width: 1; border.color: Tokens.t.bd }
    enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Tokens.motion.base; easing.type: Tokens.motion.ease } }
    exit: Transition { NumberAnimation { property: "opacity"; to: 0; duration: Tokens.motion.fast; easing.type: Tokens.motion.ease } }

    contentItem: ColumnLayout {
        spacing: Tokens.space.md
        Text {
            Layout.fillWidth: true
            text: "New account"
            color: Tokens.t.fg
            font.family: Tokens.serif
            font.pixelSize: Tokens.sizes.h3
            font.weight: Font.DemiBold
            Accessible.role: Accessible.Heading
        }
        AccountForm { id: form; store: dlg.store; Layout.fillWidth: true; onCreated: function (a) { dlg.created(a); dlg.close() } }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Tokens.space.sm
            FrameButton { text: "Cancel"; kind: "ghost"; onClicked: dlg.close() }
            FrameButton { text: form.busy ? "Creating" : "Create account"; kind: "primary"; enabled: form.ready; onClicked: form.submit() }
        }
    }
}
