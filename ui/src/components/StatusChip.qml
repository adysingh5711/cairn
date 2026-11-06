// Icon + word on a 16% wash of the hue. hue is a Tokens.t key: lapis, ok, warn, danger. Never colour alone.
// Use with Format.outboxState(): StatusChip { info: F.outboxState(entry) }.
import QtQuick
import QtQuick.Controls.Basic
import "../theme"

Rectangle {
    id: chip
    property string label: ""
    property string icon: ""
    property string hue: "lapis"
    // Optional {label, icon, hue} from Format.outboxState(); null falls back to the plain properties above.
    property var info: null
    readonly property string shownLabel: info ? info.label : label
    readonly property string shownIcon: info ? info.icon : icon
    readonly property var tone: Tokens.t[info ? info.hue : hue]
    readonly property real inset: shownIcon !== "" ? Tokens.space.sm + 13 + Tokens.space.xs : Tokens.space.sm
    property real maxWidth: 1e6
    property string tip: ""                      // plain-words explanation: tooltip and accessible description

    visible: shownLabel !== ""
    implicitWidth: Math.min(word.implicitWidth + inset + Tokens.space.sm, maxWidth)
    implicitHeight: Math.max(22, word.implicitHeight + 4)
    radius: Tokens.radii.chip
    color: tone.bg
    Accessible.role: Accessible.StaticText
    Accessible.name: "Status: " + shownLabel
    Accessible.description: tip
    HoverHandler { id: chipHover }
    ToolTip {
        id: tipBox
        visible: chipHover.hovered && chip.tip !== ""
        delay: 400
        text: chip.tip
        width: Math.min(implicitWidth, 320)
        contentItem: Text { text: tipBox.text; color: Tokens.t.tipFg; font.pixelSize: Tokens.sizes.small; wrapMode: Text.Wrap }
        background: Rectangle { color: Tokens.t.tipBg; border.color: Tokens.t.tipBd; radius: Tokens.radii.ctl }
    }

    Icon { x: Tokens.space.sm; y: (chip.height - 13) / 2; name: chip.shownIcon; size: 13; color: chip.tone.fg; visible: chip.shownIcon !== "" }
    Text {
        id: word
        x: chip.inset
        y: (chip.height - height) / 2
        width: chip.width - chip.inset - Tokens.space.sm
        text: chip.shownLabel
        color: chip.tone.fg
        font.pixelSize: Tokens.sizes.cap
        font.weight: Font.Medium
        font.letterSpacing: 0.6
        wrapMode: Text.Wrap
    }
}
