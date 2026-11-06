// First run, no account yet (spec 6 Onboarding, reduced to one panel): a name and how often to get a fresh key, then core
// account_create. The full five-step page comes later. created(account) fires on success.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../components"
import "../theme"
import "../js/Core.js" as Core
import "../js/Format.js" as F

Item {
    id: gate
    required property var store
    property string policy: "per_board"
    property string error: ""
    property bool busy: false
    property alias nameField: nameField
    signal created(var account)

    readonly property var policies: [
        { id: "per_board", label: "Every board" }, { id: "per_thread", label: "Every thread" },
        { id: "time:7", label: "Every 7 days" }, { id: "never", label: "Never" }
    ]
    function create() {
        if (nameField.text.trim() === "" || busy) return
        busy = true; error = ""
        Core.accountCreate(store.bridge, nameField.text.trim(), policy, function (r) {
            busy = false
            if (r && r.ok === true) gate.created(r.account)
            else error = F.errorText(r) || "Could not create the account. Try again."
        })
    }
    onCreated: function (a) { store.accounts = [a] }
    Component.onCompleted: nameField.forceActiveFocus()

    MotifLattice { anchors.fill: parent }
    ColumnLayout {
        anchors.centerIn: parent
        width: Math.min(560, parent.width - 2 * Tokens.space.xl)
        spacing: Tokens.space.md
        MotifCairn { Layout.alignment: Qt.AlignHCenter; size: 96 }
        Text {
            Layout.alignment: Qt.AlignHCenter
            text: "Create your first account"
            color: Tokens.t.fg
            font.family: Tokens.serif
            font.pixelSize: Tokens.sizes.h1
            Accessible.role: Accessible.Heading
        }
        Text {
            Layout.fillWidth: true
            text: "A forum where every post is a stone. Your account stays on this device."
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.lead
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
        }
        MotifRule { Layout.fillWidth: true; Layout.topMargin: Tokens.space.sm }
        FrameField {
            id: nameField
            Layout.fillWidth: true
            label: "Account name"
            placeholderText: "Only on this device"
            maximumLength: 40
            error: gate.error
            onAccepted: gate.create()
        }
        Text { text: "Get a fresh key"; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small }
        Repeater {
            model: gate.policies
            FrameRadio {
                required property var modelData
                text: modelData.label
                checked: gate.policy === modelData.id
                onClicked: gate.policy = modelData.id
            }
        }
        Text {
            Layout.fillWidth: true
            text: "A new key stops others linking your posts across boards."
            color: Tokens.t.ph
            font.pixelSize: Tokens.sizes.small
            wrapMode: Text.Wrap
        }
        FrameButton {
            Layout.alignment: Qt.AlignRight
            text: gate.busy ? "Creating" : "Create account"
            kind: "primary"
            enabled: nameField.text.trim() !== "" && !gate.busy
            onClicked: gate.create()
        }
    }
}
