// Cairn view. QML-only: every call goes to cairn_core through js/Core.js.
import QtQuick
import "js/Core.js" as Core

Item {
    id: root
    property string status: "calling cairn_core..."

    Text {
        id: title
        anchors.centerIn: parent
        text: "Cairn"
        font.pixelSize: 32
    }
    Text {
        anchors.top: title.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.topMargin: 12
        text: root.status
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
