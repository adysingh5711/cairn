// "How often do you want a fresh key?" One radio per core policy, each explained in a line of words. `policy` is the core name.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../theme"
import "../js/Format.js" as F

ColumnLayout {
    id: pp
    property string policy: "per_board"
    spacing: Tokens.space.xs
    Accessible.role: Accessible.RadioButton
    Accessible.name: "How often to get a fresh key"
    Repeater {
        model: F.policies
        ColumnLayout {
            id: opt
            required property var modelData
            Layout.fillWidth: true
            spacing: 0
            FrameRadio {
                text: opt.modelData.label
                checked: pp.policy === opt.modelData.id
                onClicked: pp.policy = opt.modelData.id
                Accessible.description: opt.modelData.note
            }
            Text {
                Layout.fillWidth: true
                Layout.leftMargin: 30
                Layout.bottomMargin: Tokens.space.xs
                text: opt.modelData.note
                color: Tokens.t.ph
                font.pixelSize: Tokens.sizes.small
                wrapMode: Text.Wrap
                Accessible.ignored: true
            }
        }
    }
}
