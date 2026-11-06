// One row of the left rail: icon, label (only when the rail is open), optional count badge, focus ring. Enter or Space activates it.
import QtQuick
import QtQuick.Layouts
import "../theme"
import "../js/Format.js" as F

Rectangle {
    id: item
    property string label: ""
    property string icon: ""
    property bool on: false
    property bool open: true                      // the rail shows labels
    property int count: 0
    property string noun: "pending"               // what the count counts, for the accessible name: "3 pending", "3 unread"
    signal activated()

    Layout.fillWidth: true
    implicitHeight: Tokens.size.railRow
    radius: Tokens.radii.ctl
    color: on ? Tokens.t.hover : hover.hovered ? Tokens.fade(Tokens.t.hover, 0.6) : "transparent"
    activeFocusOnTab: true
    Keys.onPressed: function (e) {
        if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { item.activated(); e.accepted = true }
    }
    Accessible.role: Accessible.PageTab
    Accessible.name: label + (count > 0 ? ", " + count + " " + noun : "")
    Accessible.selected: on
    Accessible.onPressAction: item.activated()
    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
    TapHandler { onTapped: { item.forceActiveFocus(); item.activated() } }
    RowLayout {
        anchors { fill: parent; leftMargin: Tokens.space.md; rightMargin: Tokens.space.md }
        spacing: Tokens.space.md
        Icon { name: item.icon; size: 20; color: item.on ? Tokens.t.accent : Tokens.t.muted }
        Text {
            visible: item.open
            Layout.fillWidth: true
            text: item.label
            color: item.on ? Tokens.t.accent : Tokens.t.fg
            font.pixelSize: Tokens.sizes.body
            font.weight: item.on ? Font.DemiBold : Font.Normal
        }
    }
    Rectangle {
        visible: item.count > 0
        x: item.open ? parent.width - width - Tokens.space.md : parent.width - width - 2
        y: item.open ? (parent.height - height) / 2 : 2
        width: Math.max(height, badge.implicitWidth + 8); height: 16; radius: 8
        color: Tokens.t.lapis.bg; border.width: 1; border.color: Tokens.t.lapis.fg
        Text { id: badge; anchors.centerIn: parent; text: F.countText(item.count); color: Tokens.t.lapis.fg; font.pixelSize: Tokens.sizes.cap; font.features: { "tnum": 1 } }
    }
    Rectangle {
        visible: item.activeFocus
        anchors.fill: parent; anchors.margins: -2
        radius: Tokens.radii.ctl + 2
        color: "transparent"; border.width: 2; border.color: Tokens.t.focus
    }
}
