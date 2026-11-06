// New board: name, one-line description, and the account that creates it (core board_create). The core answers at once with
// {local_id, state:"mining"}: created(result) fires, the dialog closes, and the board shows as "Preparing" in the list.
// A core error stays inside the dialog and the text is kept. Esc cancels.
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
    property bool posting: false
    property alias name: nameField.text
    property alias description: descField.text
    property alias accountSelect: acct
    readonly property var accounts: store && store.accounts ? store.accounts : []
    readonly property string blocker: accounts.length === 0 ? "Create an account first." : name.trim() === "" ? "Give the board a name." : ""
    // The key that signs the board, from the core (identity_preview for a new board); "" until it answers.
    property string fingerprint: ""
    readonly property string creator: accounts.length === 0 ? "" : acct.accountId !== "" ? acct.accountId : accounts[0].id
    property int asked: 0
    onCreatorChanged: refresh()
    function refresh() {
        fingerprint = ""
        if (creator === "" || !store) return
        var n = ++asked
        Core.identityPreview(store.bridge, creator, "", "uid", function (r) { if (n === asked && r && r.ok === true && r.fingerprint) fingerprint = r.fingerprint })
    }
    signal created(var result)

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    padding: Tokens.space.xl
    width: Math.min(480, (parent ? parent.width : 480) - 2 * Tokens.space.xl)
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    onOpened: { nameField.forceActiveFocus(); refresh() }
    onClosed: error = ""

    function submit() {
        if (blocker !== "" || posting) return
        posting = true; error = ""
        var id = acct.accountId !== "" ? acct.accountId : accounts[0].id
        Core.boardCreate(store.bridge, id, name.trim(), description.trim(), function (r) {
            posting = false
            if (r && r.ok === true) { dlg.created(r); nameField.text = ""; descField.text = ""; dlg.close() }
            else error = F.errorText(r) || "Could not create the board. Your text is kept, try again."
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
            text: "New board"
            color: Tokens.t.fg
            font.family: Tokens.serif
            font.pixelSize: Tokens.sizes.h3
            font.weight: Font.DemiBold
            Accessible.role: Accessible.Heading
        }
        FrameField {
            id: nameField
            Layout.fillWidth: true
            label: "Name"
            maximumLength: 80
            onAccepted: descField.forceActiveFocus()
        }
        FrameField {
            id: descField
            Layout.fillWidth: true
            label: "Description (optional)"
            maximumLength: 200
            onAccepted: dlg.submit()
        }
        Text { text: "Create as"; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small }
        AccountSelect {
            id: acct
            Layout.fillWidth: true
            accounts: dlg.accounts
            onPicked: function (id) { accountId = id }
        }
        Text {
            Layout.fillWidth: true
            text: "The board is signed with a key" + (dlg.fingerprint !== "" ? " (" + dlg.fingerprint + ")" : "") + ". Boards are public, so anyone can see that key. As the creator you are a moderator of this board."
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.small
            lineHeight: 1.3
            wrapMode: Text.Wrap
            Accessible.role: Accessible.StaticText
            Accessible.name: "Privacy note: " + text
        }
        Banner { visible: dlg.error !== ""; Layout.fillWidth: true; kind: "danger"; text: dlg.error }
        RowLayout {
            Layout.fillWidth: true
            spacing: Tokens.space.sm
            Text {
                Layout.fillWidth: true
                text: dlg.blocker
                color: Tokens.t.muted
                font.pixelSize: Tokens.sizes.small
                wrapMode: Text.Wrap
            }
            FrameButton { text: "Cancel"; kind: "ghost"; onClicked: dlg.close() }
            FrameButton {
                text: dlg.posting ? "Creating" : "Create board"
                kind: "primary"
                enabled: dlg.blocker === "" && !dlg.posting
                Accessible.description: dlg.blocker
                onClicked: dlg.submit()
            }
        }
    }
}
