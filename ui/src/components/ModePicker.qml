// "Post as" (LP-0026 reply modes, spec 6 Composer): As you, Under a name, Anonymous, plus the account and its rotation hint.
// `who` is exactly what core thread_create / reply_create take. The note of the chosen mode is always on screen, never a tooltip.
// lastModes (board -> who) is remembered here and persisted by the page: bind it in, and save it when lastModesChanged fires.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "../theme"
import "../js/Format.js" as F

ColumnLayout {
    id: mp
    property var accounts: []
    property string accountId: ""
    property string board: ""
    property var lastModes: ({})
    property string mode: "uid"                  // uid | alias | anonymous
    property bool showUid: false
    property alias aliasName: aliasField.text
    readonly property int maxAlias: 40

    readonly property var account: accounts.length ? accounts[Math.max(0, accounts.findIndex(function (a) { return a.id === accountId }))] : null
    readonly property var who: ({ mode: mode, name: mode === "alias" ? aliasName.trim() : "", show_uid: mode === "alias" && showUid })
    readonly property int aliasBytes: F.utf8len(aliasName.trim())
    // Why this choice cannot be posted yet, in words ("" when it can).
    readonly property string problem: mode !== "alias" ? ""
        : aliasBytes === 0 ? "Type a name to post under."
        : aliasBytes > maxAlias ? "The name is " + (aliasBytes - maxAlias) + " bytes over the " + maxAlias + " byte limit." : ""
    readonly property var modes: [
        { id: "uid", label: "As you", stone: "uid",
          note: "Signed by this account. People can see that your posts in this board come from the same key." },
        { id: "alias", label: "Under a name", stone: "alias",
          note: showUid ? "Your name is shown with your id, so people can link it to your other posts in this board."
                        : "Your name is shown, not your id. Posts under the same name in this board can be linked to each other, not to your id." },
        { id: "anonymous", label: "Anonymous", stone: "anon",
          note: "No name and no id. Nobody can link this post to you or to your other posts. You cannot edit or retract it later. The node you connect through can still see your network address." }
    ]
    readonly property int index: mode === "alias" ? 1 : mode === "anonymous" ? 2 : 0
    property bool restoring: false

    spacing: Tokens.space.md
    function restore() {
        restoring = true
        var m = lastModes[board] || {}
        mode = m.mode || "uid"; aliasName = m.name || ""; showUid = !!m.show_uid
        restoring = false
    }
    function choose(i) { mode = modes[i].id; cards.itemAt(i).forceActiveFocus() }
    onWhoChanged: if (!restoring) { var m = Object.assign({}, lastModes); m[board] = who; lastModes = m }
    onBoardChanged: restore()
    Component.onCompleted: restore()

    Text { text: "Post as"; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small }
    RowLayout {
        Layout.fillWidth: true
        spacing: Tokens.space.sm
        Repeater {
            id: cards
            model: mp.modes
            Item {
                id: card
                required property var modelData
                required property int index
                readonly property bool on: mp.index === index
                Layout.fillWidth: true; Layout.preferredWidth: 1
                implicitHeight: Tokens.size.hit + Tokens.space.lg
                activeFocusOnTab: true
                Accessible.role: Accessible.RadioButton
                Accessible.name: modelData.label
                Accessible.description: modelData.note
                Accessible.checked: on
                Accessible.onPressAction: mp.choose(index)
                Keys.onPressed: function (e) {
                    var d = e.key === Qt.Key_Left || e.key === Qt.Key_Up ? -1 : e.key === Qt.Key_Right || e.key === Qt.Key_Down ? 1 : 0
                    if (d !== 0) mp.choose((mp.index + d + 3) % 3)
                    else if (e.key === Qt.Key_Space || e.key === Qt.Key_Return || e.key === Qt.Key_Enter) mp.choose(index)
                    else return
                    e.accepted = true
                }
                Rectangle {
                    anchors.fill: parent
                    radius: Tokens.radii.ctl
                    color: card.on ? Tokens.t.card : "transparent"
                    border.width: card.on ? 2 : 1
                    border.color: card.on ? Tokens.t.accent : Tokens.t.ctlBd
                    Rectangle {
                        visible: card.activeFocus
                        anchors.fill: parent; anchors.margins: -4
                        radius: Tokens.radii.ctl + 2
                        color: "transparent"; border.width: 2; border.color: Tokens.t.focus
                    }
                }
                MotifPlaque { anchors.fill: parent; anchors.margins: 4; inset: 0; visible: card.on }
                Row {
                    anchors.centerIn: parent
                    spacing: Tokens.space.sm
                    StoneGlyph { kind: card.modelData.stone; size: 14; color: card.on ? Tokens.t.accent : Tokens.t.muted; anchors.verticalCenter: parent.verticalCenter }
                    Text {
                        text: card.modelData.label
                        color: Tokens.t.fg
                        font.pixelSize: Tokens.sizes.body
                        font.weight: card.on ? Font.DemiBold : Font.Normal
                        Accessible.ignored: true
                    }
                }
                TapHandler { onTapped: mp.choose(card.index) }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
            }
        }
    }
    Text {
        Layout.fillWidth: true
        text: mp.modes[mp.index].note
        color: Tokens.t.muted
        font.pixelSize: Tokens.sizes.small
        lineHeight: 1.3
        wrapMode: Text.Wrap
        Accessible.role: Accessible.StaticText
        Accessible.name: "Privacy note: " + text
    }
    IdentityBadge {
        visible: mp.mode === "uid" && mp.account !== null
        author: mp.account ? { kind: "uid", fingerprint: mp.account.id, label: "uid " + mp.account.id } : null
    }
    ColumnLayout {
        visible: mp.mode === "alias"
        Layout.fillWidth: true
        spacing: Tokens.space.sm
        FrameField {
            id: aliasField
            Layout.fillWidth: true
            label: "Name"
            placeholderText: "A name for this post"
            counter: true
            maximumLength: 1000
            countText: mp.aliasBytes + "/" + mp.maxAlias
            countOver: mp.aliasBytes > mp.maxAlias
            error: mp.aliasBytes > mp.maxAlias ? mp.problem : ""
        }
        CheckBox {
            id: showId
            text: "Show my id with this name"
            checked: mp.showUid
            onToggled: mp.showUid = checked
            spacing: Tokens.space.sm
            focusPolicy: Qt.StrongFocus
            indicator: Rectangle {
                implicitWidth: 18; implicitHeight: 18
                y: (showId.height - height) / 2
                radius: Tokens.radii.chip
                color: showId.checked ? Tokens.t.primary : Tokens.t.field
                border.width: showId.visualFocus ? 2 : 1
                border.color: showId.visualFocus ? Tokens.t.focus : Tokens.t.ctlBd
                Icon { visible: showId.checked; anchors.centerIn: parent; name: "check"; size: 14; color: Tokens.t.onPrimary }
            }
            contentItem: Text {
                leftPadding: showId.indicator.width + showId.spacing
                text: showId.text
                color: Tokens.t.fg
                font.pixelSize: Tokens.sizes.body
                verticalAlignment: Text.AlignVCenter
            }
        }
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: Tokens.space.md
        Text { text: "Account"; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small }
        AccountSelect {
            visible: mp.accounts.length > 1
            accounts: mp.accounts
            accountId: mp.account ? mp.account.id : ""
            onPicked: function (id) { mp.accountId = id }
        }
        Text {
            visible: mp.accounts.length <= 1
            text: mp.account ? mp.account.name : "No account yet"
            color: Tokens.t.fg
            font.pixelSize: Tokens.sizes.body
        }
        Text {
            Layout.fillWidth: true
            text: mp.account ? F.policyHint(mp.account.policy) : ""
            color: Tokens.t.ph
            font.pixelSize: Tokens.sizes.small
            elide: Text.ElideRight
        }
    }
}
