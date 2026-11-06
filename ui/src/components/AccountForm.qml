// A name and a rotation policy, then core account_create. The owner puts the buttons and calls submit().
// created(account) fires on success. A core error stays under the name and the name is kept.
import QtQuick
import QtQuick.Layouts
import "../theme"
import "../js/Core.js" as Core
import "../js/Format.js" as F

ColumnLayout {
    id: form
    property var store: null
    property string error: ""
    property bool busy: false
    property alias name: nameField.text
    property alias policy: picker.policy
    property alias nameField: nameField
    readonly property bool ready: name.trim() !== "" && !busy
    signal created(var account)

    spacing: Tokens.space.md
    function forceActiveFocus() { nameField.forceActiveFocus() }
    function reset() { nameField.text = ""; picker.policy = "per_board"; error = "" }
    function submit() {
        if (!ready) return
        busy = true; error = ""
        Core.accountCreate(store.bridge, name.trim(), policy, function (r) {
            busy = false
            if (r && r.ok === true) { form.created(r.account); form.reset() }
            else error = F.errorText(r) || "Could not create the account. Your name is kept, try again."
        })
    }

    FrameField {
        id: nameField
        Layout.fillWidth: true
        label: "Account name"
        placeholderText: "Only on this device"
        maximumLength: 40
        error: form.error
        onAccepted: form.submit()
    }
    Text { text: "How often do you want a fresh key?"; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small }
    PolicyPicker { id: picker; Layout.fillWidth: true }
    Text {
        Layout.fillWidth: true
        text: "A new key stops others linking your posts across boards. You can rotate by hand at any time."
        color: Tokens.t.ph
        font.pixelSize: Tokens.sizes.small
        wrapMode: Text.Wrap
    }
}
