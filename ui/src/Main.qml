// Cairn view. QML-only: every call goes to cairn_core through js/Core.js.
import QtQuick
import "js/Core.js" as Core
import "theme"

Item {
    id: root
    // Temporary token check: removed when the shell lands (spec section 9, step 7).
    Rectangle { anchors.fill: parent; color: Tokens.t.page }
    Row {
        anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter; bottomMargin: Tokens.space.xl }
        spacing: Tokens.space.sm
        Repeater {
            model: ["page", "well", "card", "hover", "accent", "primary", "ornament"]
            Rectangle { required property string modelData; width: 40; height: 40; radius: Tokens.radii.ctl; color: Tokens.t[modelData]; border.color: Tokens.t.bd }
        }
        Repeater {
            model: ["lapis", "ok", "warn", "danger"]
            Rectangle { required property string modelData; width: 40; height: 40; radius: Tokens.radii.ctl; color: Tokens.t[modelData].bg; border.color: Tokens.t[modelData].fg }
        }
    }
    property string status: "calling cairn_core..."

    Text {
        id: title
        anchors.centerIn: parent
        text: "Cairn"
        font.pixelSize: 32
        color: Tokens.t.fg
        font.family: Tokens.serif
    }
    Text {
        anchors.top: title.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.topMargin: 12
        text: root.status
        color: Tokens.t.muted
    }

    Component.onCompleted: {
        // qmllint disable unqualified
        // `logos` is injected by the C++ host at runtime; it has no static QML type.
        var bridge = typeof logos === "undefined" ? null : logos
        // qmllint enable unqualified
        Core.call(bridge, "ping", [], function (p) {
            Core.call(bridge, "version", [], function (v) { root.status = "core: " + p + ", v" + v })
        })
    }
}
