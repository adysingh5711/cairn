// Import backup: paste the backup text and its password, core backup_import. It merges: nothing here is removed.
// A wrong password or a damaged text shows in words and both fields are kept. imported(count) fires on success.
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
    property alias blob: area.text
    property alias password: pw.text
    property alias blobField: area
    property alias passwordField: pw
    readonly property bool ready: blob.trim() !== "" && password !== "" && !busy
    signal imported(int count)

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    padding: Tokens.space.xl
    width: Math.min(520, (parent ? parent.width : 520) - 2 * Tokens.space.xl)
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    onOpened: area.forceActiveFocus()
    onClosed: { area.text = ""; pw.text = ""; error = "" }

    function submit() {
        if (!ready) return
        busy = true; error = ""
        Core.backupImport(store.bridge, blob.trim(), password, function (r) {
            busy = false
            if (r && r.ok === true) { store.fetchNow("accounts"); dlg.imported(r.imported); dlg.close() }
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
            text: "Import a backup"
            color: Tokens.t.fg
            font.family: Tokens.serif
            font.pixelSize: Tokens.sizes.h3
            font.weight: Font.DemiBold
            Accessible.role: Accessible.Heading
        }
        Text {
            Layout.fillWidth: true
            text: "Paste the backup text and type its password. The accounts in it are added to the ones on this device. Nothing is removed."
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.body
            lineHeight: 1.5
            wrapMode: Text.Wrap
        }
        FrameArea {
            id: area
            Layout.fillWidth: true
            label: "Backup text"
            placeholderText: "cairn-acct-1:…"
            maximumLength: 20000
            minHeight: 72; maxHeight: 140
            countText: ""
            onSubmitted: pw.forceActiveFocus()
        }
        FrameField {
            id: pw
            Layout.fillWidth: true
            label: "Password"
            echoMode: TextInput.Password
            maximumLength: 200
            error: dlg.error
            onAccepted: dlg.submit()
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Tokens.space.sm
            FrameButton { text: "Cancel"; kind: "ghost"; onClicked: dlg.close() }
            FrameButton { text: dlg.busy ? "Opening" : "Import"; kind: "primary"; enabled: dlg.ready; onClicked: dlg.submit() }
        }
    }
}
