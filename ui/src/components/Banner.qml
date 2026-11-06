// One banner for the slot under the title bar. kind: "info" (lapis), "warn" (amber), "danger" (carmine). Gold never appears here.
// A banner the user must act on has actionText and never closes by itself. Only a banner with no action can be dismissed.
import QtQuick
import QtQuick.Layouts
import "../theme"

Rectangle {
    id: bn
    property string kind: "info"
    property string text: ""
    property string actionText: ""
    property bool busy: false            // spinner: only for "Connecting" (spec 5)
    property bool dismissible: false
    signal action()
    signal dismissed()

    readonly property var tone: Tokens.t[kind === "warn" ? "warn" : kind === "danger" ? "danger" : "lapis"]
    readonly property bool canDismiss: dismissible && actionText === ""

    implicitHeight: row.implicitHeight + 2 * Tokens.space.md
    radius: Tokens.radii.ctl
    color: tone.bg
    border.width: 1
    border.color: tone.fg
    Accessible.role: Accessible.AlertMessage
    Accessible.name: (kind === "info" ? "Notice: " : kind === "warn" ? "Warning: " : "Problem: ") + text

    RowLayout {
        id: row
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: Tokens.space.lg }
        spacing: Tokens.space.md
        Icon {
            id: lead
            name: bn.busy ? "retry" : bn.kind === "info" ? "info" : "warn"
            size: 18
            color: bn.tone.fg
            Layout.alignment: Qt.AlignTop
            RotationAnimation on rotation {
                running: bn.busy && bn.visible && Tokens.motion.loop > 0
                from: 0; to: 360; loops: Animation.Infinite; duration: 1200
                onRunningChanged: if (!running) lead.rotation = 0
            }
        }
        Text {
            Layout.fillWidth: true
            text: bn.text
            color: bn.tone.fg
            font.pixelSize: Tokens.sizes.body
            wrapMode: Text.Wrap
        }
        FrameButton { visible: bn.actionText !== ""; text: bn.actionText; kind: "secondary"; onClicked: bn.action() }
        FrameButton {
            visible: bn.canDismiss
            iconName: "x"; kind: "ghost"
            Accessible.name: "Dismiss"
            onClicked: bn.dismissed()
        }
    }
}
