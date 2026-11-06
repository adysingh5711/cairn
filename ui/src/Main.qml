// Cairn view. QML-only: every call goes to cairn_core through js/Core.js, and only Store.qml makes calls.
import QtQuick
import "theme"

Item {
    id: root

    // `logos` is injected by the C++ host at runtime; it has no static QML type.
    // qmllint disable unqualified
    readonly property var host: typeof logos === "undefined" ? null : logos
    // qmllint enable unqualified

    Store { id: store; bridge: root.host }

    // Temporary status line until the shell lands (spec section 9, step 7).
    readonly property string status: store.coreError !== "" ? store.coreError
        : store.boards === null ? "Opening Cairn..."
        : store.linkState + ", " + store.boards.length + " boards, " + (store.outbox ? store.outbox.length : 0) + " in outbox"

    Rectangle { anchors.fill: parent; color: Tokens.t.page }
    Text {
        id: title
        anchors.centerIn: parent
        text: "Cairn"
        font.pixelSize: Tokens.sizes.h1
        color: Tokens.t.fg
        font.family: Tokens.serif
    }
    Text {
        anchors.top: title.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.topMargin: Tokens.space.md
        text: root.status
        color: store.coreError !== "" ? Tokens.t.danger.fg : Tokens.t.muted
        font.pixelSize: Tokens.sizes.body
    }
}
