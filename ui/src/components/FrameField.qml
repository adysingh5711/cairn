// Single-line field with a visible 1 px edge, a 2 px gold ring on focus, an optional counter and an inline error line.
import QtQuick
import QtQuick.Controls.Basic
import "../theme"

Column {
    id: ff
    property alias text: input.text
    property alias placeholderText: input.placeholderText
    property alias echoMode: input.echoMode
    property alias maximumLength: input.maximumLength
    property alias field: input
    property string label: ""
    property string error: ""             // plain sentence under the field; the text stays
    property string countText: input.length + "/" + input.maximumLength   // callers count bytes instead
    property bool countOver: false
    property bool counter: false          // "n/max" at the right while there is a limit
    signal accepted()

    spacing: Tokens.space.xs
    function forceActiveFocus() { input.forceActiveFocus() }

    Text {
        visible: ff.label !== ""
        text: ff.label
        color: Tokens.t.muted
        font.pixelSize: Tokens.sizes.small
    }
    TextField {
        id: input
        width: parent.width
        implicitHeight: Tokens.size.hit + Tokens.space.xs
        selectByMouse: true
        leftPadding: Tokens.space.md; rightPadding: Tokens.space.md
        color: enabled ? Tokens.t.fg : Tokens.t.disabled
        placeholderTextColor: Tokens.t.ph
        selectionColor: Tokens.t.accent
        selectedTextColor: Tokens.t.page
        font.pixelSize: Tokens.sizes.body
        Accessible.name: ff.label !== "" ? ff.label : placeholderText
        Accessible.description: ff.error
        onAccepted: ff.accepted()
        background: Rectangle {
            radius: Tokens.radii.ctl
            color: input.enabled ? Tokens.t.field : Tokens.t.well
            border.width: input.activeFocus ? 2 : 1
            border.color: input.activeFocus ? Tokens.t.focus : ff.error !== "" ? Tokens.t.danger.fg
                : !input.enabled ? Tokens.t.bd : input.hovered ? Tokens.t.muted : Tokens.t.ctlBd
        }
    }
    Row {
        width: parent.width
        visible: ff.error !== "" || ff.counter
        Text {
            width: parent.width - (count.visible ? count.width : 0)
            text: ff.error
            color: Tokens.t.danger.fg
            font.pixelSize: Tokens.sizes.small
            wrapMode: Text.Wrap
        }
        Text {
            id: count
            visible: ff.counter
            text: ff.countText
            color: ff.countOver ? Tokens.t.danger.fg : Tokens.t.ph
            font.pixelSize: Tokens.sizes.small
            font.features: { "tnum": 1 }
        }
    }
}
