// Read-only text people can select, with a Copy button (the QML clipboard is TextEdit.copy()). Used for the backup string and the
// network errors. mono: fixed-width face for strings that are read character by character.
import QtQuick
import QtQuick.Layouts
import "../theme"

ColumnLayout {
    id: st
    property string label: ""
    property alias text: edit.text
    property bool mono: false
    property bool copied: false
    property alias edit: edit
    spacing: Tokens.space.xs

    function copyAll() { edit.selectAll(); edit.copy(); edit.deselect(); copied = true; reset.restart() }
    Timer { id: reset; interval: 2000; onTriggered: st.copied = false }

    RowLayout {
        Layout.fillWidth: true
        Text { visible: st.label !== ""; Layout.fillWidth: true; text: st.label; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small }
        FrameButton {
            text: st.copied ? "Copied" : "Copy"
            iconName: st.copied ? "check" : "copy"
            kind: "ghost"
            enabled: edit.text !== ""
            Accessible.description: "Copy " + st.label
            onClicked: st.copyAll()
        }
    }
    Rectangle {
        Layout.fillWidth: true
        implicitHeight: Math.min(200, edit.contentHeight + 2 * Tokens.space.md)
        radius: Tokens.radii.ctl
        color: Tokens.t.field
        border.width: edit.activeFocus ? 2 : 1
        border.color: edit.activeFocus ? Tokens.t.focus : Tokens.t.ctlBd
        Flickable {
            anchors.fill: parent; anchors.margins: Tokens.space.md
            clip: true
            contentHeight: edit.contentHeight
            boundsBehavior: Flickable.StopAtBounds
            TextEdit {
                id: edit
                width: parent.width
                readOnly: true
                selectByMouse: true
                wrapMode: TextEdit.WrapAnywhere
                color: Tokens.t.fg
                selectionColor: Tokens.t.accent
                selectedTextColor: Tokens.t.page
                font.pixelSize: st.mono ? Tokens.sizes.small : Tokens.sizes.body
                font.family: st.mono ? Tokens.mono : Tokens.sans
                Accessible.name: st.label
                Accessible.role: Accessible.StaticText
            }
        }
    }
}
