// Placeholder for a rail page that has not been built yet (Outbox, Accounts, Network, Settings).
import QtQuick
import "../theme"

Item {
    property string title: ""
    Text {
        id: head
        text: parent.title
        color: Tokens.t.fg
        font.family: Tokens.serif
        font.pixelSize: Tokens.sizes.h2
        font.weight: Font.DemiBold
        Accessible.role: Accessible.Heading
    }
    Text {
        anchors.top: head.bottom; anchors.topMargin: Tokens.space.sm
        text: "This page arrives in a later build."
        color: Tokens.t.muted
        font.pixelSize: Tokens.sizes.body
    }
}
