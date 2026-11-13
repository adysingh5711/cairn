// "Post as" (LP-0026 reply modes, spec 6 Composer): As you, Under a name, Anonymous, plus the account and its rotation hint.
// `who` is exactly what core thread_create / reply_create take. The note of the chosen mode is always on screen, never a tooltip.
// lastModes (board -> who) is remembered here. The Composer seeds it (saved board -> uid|alias|anonymous wins) and saves modeChosen back.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../theme"
import "../js/Core.js" as Core
import "../js/Format.js" as F
import "../js/Words.js" as W

ColumnLayout {
    id: mp
    property var bridge: null                    // the host bridge: the key readers will see comes from the core (identity_preview)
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
        : aliasBytes > maxAlias ? "The name is " + (aliasBytes - maxAlias) + " bytes over the " + maxAlias + " byte limit."
        : F.aliasProblem(aliasName)
    readonly property var modes: [
        { id: "uid", label: "As you", stone: "uid" },
        { id: "alias", label: "Under a name", stone: "alias" },
        { id: "anonymous", label: "Anonymous", stone: "anon" }
    ]
    // What readers will see, from the core: {kind, label, fingerprint, rotates, note_key}. null while it is being asked or if it failed.
    property var preview: null
    property int asked: 0
    readonly property string policy: account ? account.policy || "" : ""
    // The note's key. The core's wins. Until it answers, the same key is worked out from the account's policy, so the note never lags or blanks.
    readonly property string noteKey: preview && preview.note_key ? preview.note_key
        : mode === "anonymous" ? "anonymous"
        : (mode === "alias" && !showUid) ? "alias"
        : (mode === "alias" ? "alias_uid_" : "uid_") + (F.timeDays(policy) >= 0 ? "time" : policy === "per_thread" ? "per_thread" : policy === "never" ? "never" : "per_board")
    readonly property string note: noteText(noteKey)
    readonly property string fingerprint: preview && preview.fingerprint ? preview.fingerprint : ""
    function noteText(k) { return W.modeNote(k, F.timeDays(policy)) }
    // Ask the core again whenever the account, its policy, the board or the mode changes.
    readonly property string previewKey: (account ? account.id + ":" + policy + ":" + (account.epoch || 0) : "") + "|" + board + "|" + mode + "|" + showUid
    onPreviewKeyChanged: refresh()
    function refresh() {
        preview = null
        if (!account || !bridge) return
        var n = ++asked
        Core.identityPreview(bridge, account.id, board, mode === "alias" ? { mode: "alias", name: "-", show_uid: showUid } : mode, function (r) {
            if (n === asked && r && r.ok === true) preview = r
        })
    }
    readonly property int index: mode === "alias" ? 1 : mode === "anonymous" ? 2 : 0
    property bool restoring: false

    spacing: Tokens.space.md
    function restore() {
        restoring = true
        var m = lastModes[board] || {}
        mode = m.mode || "uid"; aliasName = m.name || ""; showUid = !!m.show_uid
        restoring = false
    }
    function seed(saved) {
        var m = Object.assign({}, lastModes)
        Object.keys(saved).forEach(function (b) { m[b] = { mode: saved[b], name: "", show_uid: false } })
        lastModes = m; restore()
    }
    function choose(i) { mode = modes[i].id; cards.itemAt(i).forceActiveFocus() }
    signal modeChosen(string board, string mode)   // the person picked a mode for this board (not a restore): the Composer saves it
    onWhoChanged: if (!restoring) { var m = Object.assign({}, lastModes); m[board] = who; lastModes = m; modeChosen(board, mode) }
    onBoardChanged: restore()
    Component.onCompleted: { restore(); refresh() }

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
                Accessible.description: on ? mp.note : ""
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
        text: mp.note
        color: Tokens.t.muted
        font.pixelSize: Tokens.sizes.small
        lineHeight: 1.3
        wrapMode: Text.Wrap
        Accessible.role: Accessible.StaticText
        Accessible.name: "Privacy note: " + text
    }
    RowLayout {
        visible: mp.fingerprint !== ""
        spacing: Tokens.space.sm
        Text { text: "Key readers see"; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small }
        Text {
            text: mp.fingerprint
            color: Tokens.t.fg
            font.family: Tokens.mono
            font.pixelSize: Tokens.sizes.small
            Accessible.name: "Public key " + text
        }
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
            error: mp.aliasBytes > mp.maxAlias || F.aliasProblem(mp.aliasName) !== "" ? mp.problem : ""
        }
        FrameCheck { text: "Show my id with this name"; checked: mp.showUid; onToggled: mp.showUid = checked }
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
