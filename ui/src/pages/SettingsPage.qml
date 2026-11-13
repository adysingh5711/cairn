// Settings (spec 6 Settings): theme and reduce motion (saved by the core: prefs.json), the muted authors with [Unmute], and the network
// preset (read-only: it is fixed at build time). No ornament rules here: a hairline separates the groups. The core has no setting for
// hiding moderated or anonymous posts (each one collapses with [Show] in the lists).
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../components"
import "../theme"
import "../js/Core.js" as Core
import "../js/Format.js" as F

Item {
    id: pg
    required property var store
    readonly property real colWidth: Math.min(Tokens.size.column, width)
    readonly property string preset: store.network && store.network.preset ? store.network.preset : "logos.dev"
    readonly property var themes: [{ id: "system", label: "Same as the system" }, { id: "light", label: "Light" }, { id: "dark", label: "Dark" }]
    property alias reduceBox: reduce
    property string error: ""
    // Passphrase lock. The passphrases live only in the two fields and are cleared after each call. lockError is one plain sentence.
    property string lockError: ""
    property string repeatError: ""
    property bool lockBusy: false
    property bool removing: false
    property alias newPass: np
    property alias repeatPass: rp
    property alias currentPass: cp
    readonly property var mutes: store.mutes
    focus: true
    Component.onCompleted: if (store.bridge) store.fetchNow("mutes")
    function setTheme(id) { Tokens.scheme = id; store.setPref({ theme: id }) }
    function setReduce(on) { Tokens.reduceMotion = on; store.setPref({ reduce_motion: on }) }
    function unmute(m) {
        error = ""
        Core.unmute(store.bridge, m.key, function (r) {
            if (r && r.ok === true) store.fetchNow("mutes")
            else pg.error = F.errorText(r) || "Could not unmute this author."
        })
    }

    function lockReply(r) {
        lockBusy = false
        if (r && r.ok === true) { np.text = ""; rp.text = ""; cp.text = ""; removing = false; lockError = ""; store.setLock(r) }
        else lockError = F.lockError(r)
    }
    function setLock() {
        lockError = ""; repeatError = ""
        if (np.text.length < 8) { lockError = "The passphrase needs at least 8 characters."; return }
        if (np.text !== rp.text) { repeatError = "The two passphrases do not match."; return }
        lockBusy = true
        Core.lockSet(store.bridge, np.text, function (r) { pg.lockReply(r) })
    }
    function lockNow() {
        lockError = ""
        Core.lockNow(store.bridge, function (r) { pg.lockReply(r) })
    }
    function removeLock() {
        lockError = ""
        if (cp.text === "") { lockError = "Enter your passphrase to remove the lock."; return }
        lockBusy = true
        Core.lockClear(store.bridge, cp.text, function (r) { pg.lockReply(r) })
    }

    // One group: a hairline above, then rows with the label left and the control right.
    component Group: ColumnLayout {
        property string title: ""
        Layout.fillWidth: true
        spacing: Tokens.space.md
        Rectangle { Layout.fillWidth: true; Layout.topMargin: Tokens.space.sm; height: 1; color: Tokens.t.bd }
        Text {
            text: parent.title
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.cap
            font.weight: Font.Medium
            font.capitalization: Font.SmallCaps
            font.letterSpacing: 1.2
            Accessible.role: Accessible.Heading
        }
    }
    component Line: RowLayout {
        id: ln
        property string label: ""
        default property alias controls: slot.data
        Layout.fillWidth: true
        spacing: Tokens.space.xl
        Text { text: ln.label; Layout.preferredWidth: 200; Layout.alignment: Qt.AlignTop; Layout.topMargin: 6; color: Tokens.t.fg; font.pixelSize: Tokens.sizes.body }
        ColumnLayout {
            id: slot
            Layout.fillWidth: true
            spacing: Tokens.space.xs
        }
    }
    component Note: Text {
        Layout.fillWidth: true
        color: Tokens.t.ph
        font.pixelSize: Tokens.sizes.small
        wrapMode: Text.Wrap
    }

    Flickable {
        anchors.fill: parent
        contentHeight: col.implicitHeight + Tokens.space.xl
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        ColumnLayout {
            id: col
            x: (pg.width - pg.colWidth) / 2
            width: pg.colWidth
            spacing: Tokens.space.lg
            Text {
                text: "Settings"
                color: Tokens.t.fg
                font.family: Tokens.serif
                font.pixelSize: Tokens.sizes.h2
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
            }

            Group {
                title: "Appearance"
                Line {
                    label: "Theme"
                    Repeater {
                        model: pg.themes
                        FrameRadio {
                            required property var modelData
                            objectName: "theme:" + modelData.id
                            text: modelData.label
                            checked: Tokens.scheme === modelData.id
                            onClicked: pg.setTheme(modelData.id)
                        }
                    }
                }
                Line {
                    label: "Motion"
                    FrameCheck { id: reduce; objectName: "reduceMotion"; text: "Reduce motion"; checked: Tokens.reduceMotion; onToggled: pg.setReduce(checked) }
                    Note { text: "Stops movement everywhere: page changes, fades and the loading stones. Cairn cannot read this from your system, so set it here." }
                }
            }

            Group {
                title: "Muted authors"
                Banner { visible: pg.error !== ""; Layout.fillWidth: true; kind: "danger"; text: pg.error }
                Note { visible: pg.mutes !== null && pg.mutes.length === 0; objectName: "noMutes"; text: "You have not muted anyone. Mute an author from one of their posts. Their posts then collapse for you only." }
                Repeater {
                    model: pg.mutes || []
                    RowLayout {
                        id: mu
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: Tokens.space.lg
                        Text { Layout.fillWidth: true; text: mu.modelData.label; color: Tokens.t.fg; font.pixelSize: Tokens.sizes.body; elide: Text.ElideRight }
                        FrameButton { objectName: "unmute:" + mu.modelData.key; text: "Unmute"; onClicked: pg.unmute(mu.modelData) }
                    }
                }
            }

            Group {
                title: "Passphrase lock"
                Banner { visible: pg.lockError !== "" && pg.store.hasLock && !pg.removing; Layout.fillWidth: true; kind: "danger"; text: pg.lockError }
                Line {
                    visible: !pg.store.hasLock
                    label: "Lock your keys"
                    Note { text: "Off. Choose a passphrase to seal the keys stored on this device. You enter it each time Cairn starts." }
                    FrameField {
                        id: np
                        objectName: "newPass"
                        Layout.fillWidth: true; Layout.maximumWidth: 320
                        label: "Passphrase (at least 8 characters)"
                        echoMode: TextInput.Password
                        maximumLength: 200
                        error: pg.lockError !== "" && !pg.store.hasLock ? pg.lockError : ""
                        onTextChanged: { pg.lockError = ""; pg.repeatError = "" }
                        onAccepted: rp.forceActiveFocus()
                    }
                    FrameField {
                        id: rp
                        objectName: "repeatPass"
                        Layout.fillWidth: true; Layout.maximumWidth: 320
                        label: "Repeat the passphrase"
                        echoMode: TextInput.Password
                        maximumLength: 200
                        error: pg.repeatError
                        onTextChanged: pg.repeatError = ""
                        onAccepted: pg.setLock()
                    }
                    FrameButton { objectName: "setLock"; text: pg.lockBusy ? "Locking" : "Set the passphrase"; kind: "primary"; enabled: np.text !== "" && !pg.lockBusy; onClicked: pg.setLock() }
                    Note { text: "If you forget the passphrase, nobody can recover your keys. Export a backup first." }
                }
                Line {
                    visible: pg.store.hasLock
                    label: "Lock your keys"
                    StatusChip { label: "Lock is on"; icon: "check"; hue: "ok" }
                    RowLayout {
                        spacing: Tokens.space.sm
                        FrameButton { objectName: "lockNow"; text: "Lock now"; kind: "secondary"; onClicked: pg.lockNow() }
                        FrameButton { objectName: "removeLock"; visible: !pg.removing; text: "Remove the lock"; kind: "ghost"; onClicked: { pg.lockError = ""; pg.removing = true; cp.forceActiveFocus() } }
                    }
                    FrameField {
                        id: cp
                        objectName: "currentPass"
                        visible: pg.removing
                        Layout.fillWidth: true; Layout.maximumWidth: 320
                        label: "Your passphrase"
                        echoMode: TextInput.Password
                        maximumLength: 200
                        error: pg.removing ? pg.lockError : ""
                        onAccepted: pg.removeLock()
                    }
                    RowLayout {
                        visible: pg.removing
                        spacing: Tokens.space.sm
                        FrameButton { objectName: "removeConfirm"; text: pg.lockBusy ? "Removing" : "Remove the lock"; kind: "primary"; enabled: cp.text !== "" && !pg.lockBusy; onClicked: pg.removeLock() }
                        FrameButton { text: "Cancel"; kind: "ghost"; onClicked: { cp.text = ""; pg.lockError = ""; pg.removing = false } }
                    }
                }
                Note { text: "The lock protects the keys stored on this device. It does not hide your network address." }
            }

            Group {
                title: "Network"
                Line {
                    label: "Network"
                    Text { objectName: "preset"; text: pg.preset; color: Tokens.t.fg; font.family: Tokens.mono; font.pixelSize: Tokens.sizes.body }
                    Note { text: "Shown for information. Changing the network needs a new build of Cairn." }
                }
            }
        }
    }
}
