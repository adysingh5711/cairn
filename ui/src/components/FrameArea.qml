// Multi-line field: same frame as FrameField. Ctrl/Cmd+Enter fires submitted(). Grows to minHeight and scrolls past maxHeight.
import QtQuick
import QtQuick.Controls.Basic
import "../theme"

Column {
    id: fa
    property alias text: area.text
    property alias placeholderText: area.placeholderText
    property alias field: area
    property string label: ""
    property string error: ""
    property int maximumLength: 6000
    property string countText: area.length + "/" + maximumLength   // callers count bytes instead
    property bool countOver: false
    property real minHeight: 96
    property real maxHeight: 320
    signal submitted()

    spacing: Tokens.space.xs
    function forceActiveFocus() { area.forceActiveFocus() }

    Text {
        visible: fa.label !== ""
        text: fa.label
        color: Tokens.t.muted
        font.pixelSize: Tokens.sizes.small
    }
    ScrollView {
        width: parent.width
        height: Math.min(fa.maxHeight, Math.max(fa.minHeight, area.implicitHeight))
        TextArea {
            id: area
            wrapMode: TextEdit.Wrap
            selectByMouse: true
            padding: Tokens.space.md
            color: enabled ? Tokens.t.fg : Tokens.t.disabled
            placeholderTextColor: Tokens.t.ph
            selectionColor: Tokens.t.accent
            selectedTextColor: Tokens.t.page
            font.pixelSize: Tokens.sizes.body
            Accessible.name: fa.label !== "" ? fa.label : placeholderText
            Accessible.description: fa.error
            onTextChanged: if (length > fa.maximumLength) remove(fa.maximumLength, length)
            Keys.onPressed: function (e) {
                if ((e.key === Qt.Key_Return || e.key === Qt.Key_Enter) && (e.modifiers & Qt.ControlModifier)) {
                    fa.submitted()
                    e.accepted = true
                }
            }
            background: Rectangle {
                radius: Tokens.radii.ctl
                color: area.enabled ? Tokens.t.field : Tokens.t.well
                border.width: area.activeFocus ? 2 : 1
                border.color: area.activeFocus ? Tokens.t.focus : fa.error !== "" ? Tokens.t.danger.fg
                    : !area.enabled ? Tokens.t.bd : area.hovered ? Tokens.t.muted : Tokens.t.ctlBd
            }
        }
    }
    Row {
        width: parent.width
        Text {
            width: parent.width - (count.visible ? count.width : 0)
            text: fa.error
            color: Tokens.t.danger.fg
            font.pixelSize: Tokens.sizes.small
            wrapMode: Text.Wrap
        }
        Text {
            id: count
            text: fa.countText
            color: fa.countOver ? Tokens.t.danger.fg : Tokens.t.ph
            font.pixelSize: Tokens.sizes.small
            font.features: { "tnum": 1 }
        }
    }
}
