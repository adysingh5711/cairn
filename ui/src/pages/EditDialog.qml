// Edit one of your own posts (not anonymous ones: their key is gone). open(text), then saved(text) fires with the new text.
// The page runs the core call and sets `error` on a failure, so the text stays in the field.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "../components"
import "../theme"
import "../js/Format.js" as F

Popup {
    id: dlg
    property string error: ""
    property alias text: body.text
    readonly property int bytes: F.utf8len(body.text)
    readonly property string blocker: body.text.trim() === "" ? "Write something to post." : bytes > 6000 ? "The text is " + (bytes - 6000) + " bytes over the 6000 byte limit." : ""
    signal saved(string text)

    function begin(t) { body.text = t; error = ""; open() }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    padding: Tokens.space.xl
    width: Math.min(560, (parent ? parent.width : 560) - 2 * Tokens.space.xl)
    closePolicy: Popup.CloseOnEscape
    onOpened: body.forceActiveFocus()

    Overlay.modal: Rectangle { color: Tokens.t.scrim }
    background: Rectangle { radius: Tokens.radii.dialog; color: Tokens.t.card; border.width: 1; border.color: Tokens.t.bd }

    contentItem: ColumnLayout {
        spacing: Tokens.space.md
        Text {
            text: "Edit your post"
            color: Tokens.t.fg
            font.family: Tokens.serif
            font.pixelSize: Tokens.sizes.h3
            font.weight: Font.DemiBold
            Accessible.role: Accessible.Heading
        }
        FrameArea {
            id: body
            Layout.fillWidth: true
            label: "Text"
            maximumLength: 100000
            countText: dlg.bytes + "/6000"
            countOver: dlg.bytes > 6000
            onSubmitted: if (dlg.blocker === "") dlg.saved(body.text)
        }
        Banner { visible: dlg.error !== ""; Layout.fillWidth: true; kind: "danger"; text: dlg.error }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Tokens.space.sm
            Text { text: dlg.blocker; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small; visible: text !== "" }
            FrameButton { text: "Cancel"; kind: "ghost"; onClicked: dlg.close() }
            FrameButton { text: "Save"; kind: "primary"; enabled: dlg.blocker === ""; onClicked: dlg.saved(body.text) }
        }
    }
}
