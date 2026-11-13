// The gate shown while the passphrase lock is closed (core: changes.locked). It covers the whole window and eats every click, so no page is
// reachable. One field, one button. The passphrase is sent to the core and cleared at once: it is never kept, shown or logged.
// UnlockDialog { store: root.store; visible: root.store.locked }
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../theme"
import "../js/Core.js" as Core
import "../js/Format.js" as F

Item {
    id: gate
    property var store: null
    property string error: ""
    property bool busy: false
    property alias passphrase: pw.text
    property alias field: pw

    focus: visible
    onVisibleChanged: { pw.text = ""; error = ""; busy = false; if (visible) pw.forceActiveFocus() }

    function submit() {
        if (pw.text === "" || busy) return
        busy = true; error = ""
        Core.unlock(store.bridge, pw.text, function (r) {
            busy = false
            if (r && r.ok === true) { pw.text = ""; store.setLock(r) }
            else error = F.lockError(r)
        })
    }

    Rectangle { anchors.fill: parent; color: Tokens.t.page }
    MouseArea { anchors.fill: parent; hoverEnabled: true; onWheel: function (w) { w.accepted = true } }   // nothing behind it gets a click

    ColumnLayout {
        anchors.centerIn: parent
        width: Math.min(380, parent.width - 2 * Tokens.space.xl)
        spacing: Tokens.space.lg
        MotifCairn { size: 44; color: Tokens.t.accent; count: 4; Layout.alignment: Qt.AlignHCenter }
        Text {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: "Cairn is locked"
            color: Tokens.t.fg
            font.family: Tokens.serif
            font.pixelSize: Tokens.sizes.h2
            font.weight: Font.DemiBold
            Accessible.role: Accessible.Heading
        }
        Text {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: "Enter your passphrase to open your keys. Until then you cannot read or post."
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.body
            lineHeight: 1.5
            wrapMode: Text.Wrap
        }
        MotifRule { Layout.fillWidth: true }
        FrameField {
            id: pw
            Layout.fillWidth: true
            label: "Passphrase"
            echoMode: TextInput.Password
            maximumLength: 200
            error: gate.error
            onAccepted: gate.submit()
        }
        FrameButton {
            objectName: "unlock"
            Layout.fillWidth: true
            text: gate.busy ? "Unlocking" : "Unlock"
            kind: "primary"
            enabled: pw.text !== "" && !gate.busy
            onClicked: gate.submit()
        }
    }
}
