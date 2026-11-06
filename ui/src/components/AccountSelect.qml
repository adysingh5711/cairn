// Account dropdown for the composer. accounts = core accounts_list rows {id, name, ...}. A pick emits picked(id); the owner sets accountId.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import "../theme"

ComboBox {
    id: combo
    property var accounts: []
    property string accountId: ""
    readonly property int pos: Math.max(0, accounts.findIndex(function (a) { return a.id === accountId }))

    model: accounts
    textRole: "name"
    currentIndex: pos
    signal picked(string id)
    onActivated: function (i) { picked(accounts[i].id) }
    implicitHeight: Tokens.size.hit
    implicitWidth: Tokens.px(200)
    font.pixelSize: Tokens.sizes.body
    focusPolicy: Qt.StrongFocus
    Accessible.name: "Account"

    contentItem: Text {
        leftPadding: Tokens.space.md
        rightPadding: Tokens.space.xxl
        text: combo.displayText
        font: combo.font
        color: Tokens.t.fg
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }
    indicator: Icon {
        name: "chevd"; size: 16; color: Tokens.t.muted
        x: combo.width - width - Tokens.space.md; y: (combo.height - height) / 2
    }
    background: Rectangle {
        radius: Tokens.radii.ctl
        color: Tokens.t.btn
        border.width: 1
        border.color: Tokens.t.ctlBd
        Rectangle {
            visible: combo.visualFocus
            anchors.fill: parent; anchors.margins: -4
            radius: Tokens.radii.ctl + 2
            color: "transparent"
            border.width: 2
            border.color: Tokens.t.focus
        }
    }
    delegate: ItemDelegate {
        id: row
        required property var modelData
        required property int index
        width: combo.width
        height: Tokens.size.hit
        highlighted: combo.highlightedIndex === row.index
        contentItem: Text {
            text: row.modelData.name
            font: combo.font
            color: Tokens.t.fg
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
        }
        background: Rectangle { color: row.highlighted ? Tokens.t.hover : "transparent" }
    }
    popup: Popup {
        y: combo.height + 2
        width: combo.width
        padding: 1
        contentItem: ListView {
            implicitHeight: Math.min(contentHeight, Tokens.size.hit * 6)
            model: combo.popup.visible ? combo.delegateModel : null
            clip: true
        }
        background: Rectangle { radius: Tokens.radii.ctl; color: Tokens.t.card; border.width: 1; border.color: Tokens.t.ctlBd }
    }
}
