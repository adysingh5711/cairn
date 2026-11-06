// Export backup: a password (8 or more characters), core backup_export, then the string in a selectable field with Copy.
// The password is never kept: closing the dialog clears it and the string. Core errors show in words under the field.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "../theme"
import "../js/Core.js" as Core
import "../js/Format.js" as F

Popup {
    id: dlg
    property var store: null
    property string error: ""
    property bool busy: false
    property string blob: ""
    property alias password: pw.text
    property alias blobField: out
    signal exported()

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    padding: Tokens.space.xl
    width: Math.min(520, (parent ? parent.width : 520) - 2 * Tokens.space.xl)
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    onOpened: pw.forceActiveFocus()
    onClosed: { pw.text = ""; blob = ""; error = "" }

    function submit() {
        if (pw.text.length < 8 || busy) return
        busy = true; error = ""
        Core.backupExport(store.bridge, pw.text, function (r) {
            busy = false
            if (r && r.ok === true) { blob = r.blob; dlg.exported() }
            else error = F.backupError(r)
        })
    }

    Overlay.modal: Rectangle { color: Tokens.t.scrim }
    background: Rectangle { radius: Tokens.radii.dialog; color: Tokens.t.card; border.width: 1; border.color: Tokens.t.bd }
    enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Tokens.motion.base; easing.type: Tokens.motion.ease } }
    exit: Transition { NumberAnimation { property: "opacity"; to: 0; duration: Tokens.motion.fast; easing.type: Tokens.motion.ease } }

    contentItem: ColumnLayout {
        spacing: Tokens.space.md
        Text {
            Layout.fillWidth: true
            text: dlg.blob === "" ? "Export a backup" : "Your backup"
            color: Tokens.t.fg
            font.family: Tokens.serif
            font.pixelSize: Tokens.sizes.h3
            font.weight: Font.DemiBold
            Accessible.role: Accessible.Heading
        }
        Text {
            Layout.fillWidth: true
            text: dlg.blob === ""
                ? "Your keys live on this device only. The backup is one line of text, locked with a password you choose. Without the password it is useless, and we cannot recover it."
                : "Keep this text and the password in a safe place. Anyone who has both can post as you. Cairn does not store either."
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.body
            lineHeight: 1.5
            wrapMode: Text.Wrap
        }
        FrameField {
            id: pw
            visible: dlg.blob === ""
            Layout.fillWidth: true
            label: "Password (at least 8 characters)"
            echoMode: TextInput.Password
            maximumLength: 200
            error: dlg.error
            onAccepted: dlg.submit()
        }
        SelectableText { id: out; visible: dlg.blob !== ""; Layout.fillWidth: true; label: "Backup text"; text: dlg.blob; mono: true }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Tokens.space.sm
            FrameButton { text: dlg.blob === "" ? "Cancel" : "Done"; kind: dlg.blob === "" ? "ghost" : "primary"; onClicked: dlg.close() }
            FrameButton {
                visible: dlg.blob === ""
                text: dlg.busy ? "Locking" : "Create backup"
                kind: "primary"
                enabled: pw.text.length >= 8 && !dlg.busy
                onClicked: dlg.submit()
            }
        }
    }
}
