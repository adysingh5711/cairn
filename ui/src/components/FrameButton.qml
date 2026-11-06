// Button. kind: "primary" (gold, one per view), "secondary" (default), "ghost" (no fill). Gold focus ring, 2 px, offset 2.
import QtQuick
import QtQuick.Controls.Basic
import "../theme"

Button {
    id: fb
    property string kind: "secondary"
    property string iconName: ""
    readonly property bool solid: kind === "primary" && enabled
    readonly property bool hot: enabled && (hovered || down)
    readonly property color ink: !enabled ? Tokens.t.disabled : solid ? Tokens.t.onPrimary : Tokens.t.fg
    readonly property color fill: !enabled ? (kind === "primary" ? Tokens.wash(Tokens.t.accent, Tokens.t.well) : "transparent")
        : solid ? (hot ? Tokens.t.primaryHover : Tokens.t.primary)
        : kind === "ghost" ? (hot ? Tokens.t.hover : "transparent")
        : hot ? Qt.tint(Tokens.t.btn, Tokens.fade(Tokens.t.fg, 0.18)) : Tokens.t.btn

    implicitHeight: Tokens.size.hit
    leftPadding: text === "" ? Tokens.space.sm : Tokens.space.lg
    rightPadding: leftPadding
    topPadding: Tokens.space.xs + 2
    bottomPadding: topPadding
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    font.pixelSize: Tokens.sizes.body
    font.weight: solid ? Font.DemiBold : Font.Medium
    scale: down && enabled ? 0.97 : 1
    Behavior on scale { NumberAnimation { duration: Tokens.motion.fast; easing.type: Tokens.motion.ease } }
    Accessible.role: Accessible.Button
    Accessible.name: text
    Accessible.onPressAction: fb.clicked()
    HoverHandler { cursorShape: Qt.PointingHandCursor }

    contentItem: Row {
        spacing: Tokens.space.sm
        Icon { visible: fb.iconName !== ""; name: fb.iconName; size: 16; color: fb.ink; anchors.verticalCenter: parent.verticalCenter }
        Text {
            visible: fb.text !== ""
            text: fb.text; font: fb.font; color: fb.ink
            anchors.verticalCenter: parent.verticalCenter
        }
    }
    background: Rectangle {
        radius: Tokens.radii.ctl
        color: fb.fill
        border.width: 1
        border.color: fb.kind === "secondary" ? (fb.enabled ? Tokens.t.ctlBd : Tokens.t.bd) : "transparent"
        Behavior on color { ColorAnimation { duration: Tokens.motion.fast; easing.type: Tokens.motion.ease } }
        // Focus ring: 2 px gold, 2 px outside the control.
        Rectangle {
            visible: fb.visualFocus
            anchors.fill: parent; anchors.margins: -4
            radius: Tokens.radii.ctl + 2
            color: "transparent"
            border.width: 2
            border.color: Tokens.t.focus
        }
    }
}
