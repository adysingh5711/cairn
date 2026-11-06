// Empty page: a motif in the slot (MotifCairn open, 64 px), one lead line, at most one primary button.
// EmptyState { lead: "No threads yet. Start the pile."; actionText: "New thread"; MotifCairn { ... } }
import QtQuick
import QtQuick.Layouts
import "../theme"

ColumnLayout {
    id: es
    default property alias motif: slot.data
    property string lead: ""
    property string actionText: ""
    property string hint: ""                      // a second, smaller line: what to do or what to expect
    signal action()

    spacing: Tokens.space.lg
    Item { id: slot; Layout.alignment: Qt.AlignHCenter; implicitWidth: childrenRect.width; implicitHeight: childrenRect.height }
    Text {
        Layout.alignment: Qt.AlignHCenter
        Layout.maximumWidth: 360
        text: es.lead
        color: Tokens.t.muted
        font.pixelSize: Tokens.sizes.lead
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        Accessible.role: Accessible.StaticText
    }
    Text {
        visible: es.hint !== ""
        Layout.alignment: Qt.AlignHCenter
        Layout.maximumWidth: 360
        text: es.hint
        color: Tokens.t.ph
        font.pixelSize: Tokens.sizes.small
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        Accessible.role: Accessible.StaticText
    }
    FrameButton {
        visible: es.actionText !== ""
        Layout.alignment: Qt.AlignHCenter
        text: es.actionText
        kind: "primary"
        onClicked: es.action()
    }
}
