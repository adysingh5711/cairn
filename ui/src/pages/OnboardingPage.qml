// First run (spec 6 Onboarding), four steps on a lattice backdrop: 1 the cairn idea in two sentences, 2 the three ways to post in plain words (the Composer's own notes), 3 the first account with
// a rotation policy explained in words, 4 the backup reminder. Restore from backup is on step 1 for people who have one.
// Nothing leaves this device here. done() fires when the person leaves step 3 (Main then shows the forum).
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../components"
import "../theme"
import "../js/Words.js" as W

Item {
    id: pg
    required property var store
    property int step: 0                      // 0 welcome, 1 posting modes, 2 account, 3 backup
    property bool backedUp: false
    property alias form: form
    property alias exportDialog: exportDlg
    property alias importDialog: importDlg
    signal done()
    readonly property var titles: ["Welcome to Cairn", "Three ways to post", "Name this account", "Back up your account"]
    readonly property int last: titles.length - 1

    onVisibleChanged: if (visible) forceActiveFocus()
    function create() { form.submit() }
    onStepChanged: if (step === 2) form.forceActiveFocus()

    MotifLattice { anchors.fill: parent }
    Flickable {
        id: scroll
        anchors.fill: parent
        contentHeight: Math.max(col.implicitHeight + 2 * Tokens.space.xl, height)
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        ColumnLayout {
            id: col
            x: (scroll.width - width) / 2
            y: Math.max(Tokens.space.xl, (scroll.height - implicitHeight) / 2)
            width: Math.min(560, scroll.width - 2 * Tokens.space.xl)
            spacing: Tokens.space.md

            MotifCairn { visible: pg.step === 0; Layout.alignment: Qt.AlignHCenter; size: 96 }
            Text {
                Layout.fillWidth: true
                text: pg.step === 0 ? "Cairn" : pg.titles[pg.step]
                color: Tokens.t.fg
                font.family: Tokens.serif
                font.pixelSize: pg.step === 0 ? Tokens.sizes.hero : Tokens.sizes.h1
                font.weight: Font.Normal
                horizontalAlignment: pg.step === 0 ? Text.AlignHCenter : Text.AlignLeft
                wrapMode: Text.Wrap
                Accessible.role: Accessible.Heading
                Accessible.name: pg.titles[pg.step]
            }

            // Step 1: the idea.
            Text {
                visible: pg.step === 0
                Layout.fillWidth: true
                text: "A cairn is a pile of stones that travellers add to without signing them. Here every post is a stone, and anyone who arrives later can read the whole pile."
                color: Tokens.t.muted
                font.pixelSize: Tokens.sizes.lead
                lineHeight: 1.4
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
            }
            Text {
                visible: pg.step === 0
                Layout.fillWidth: true
                text: "Add yours with your name, a nickname, or none at all. Your account stays on this device."
                color: Tokens.t.muted
                font.pixelSize: Tokens.sizes.lead
                lineHeight: 1.4
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
            }

            // Step 2: the three modes, so the first meeting with them is not in the middle of a post.
            Text {
                visible: pg.step === 1
                Layout.fillWidth: true
                text: "Each time you post, you choose how readers see you."
                color: Tokens.t.muted
                font.pixelSize: Tokens.sizes.lead
                lineHeight: 1.4
                wrapMode: Text.Wrap
            }
            Repeater {
                model: W.modes
                RowLayout {
                    id: mrow
                    required property var modelData
                    visible: pg.step === 1
                    Layout.fillWidth: true
                    spacing: Tokens.space.md
                    StoneGlyph { kind: mrow.modelData.stone; size: 16; color: Tokens.t.accent; Layout.alignment: Qt.AlignTop; Layout.topMargin: 2 }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: Tokens.space.xs
                        Text { text: mrow.modelData.label; color: Tokens.t.fg; font.pixelSize: Tokens.sizes.body; font.weight: Font.DemiBold }
                        Text { Layout.fillWidth: true; text: mrow.modelData.note; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small; lineHeight: 1.3; wrapMode: Text.Wrap }
                    }
                }
            }

            // Step 3: the account.
            AccountForm {
                id: form
                visible: pg.step === 2
                store: pg.store
                Layout.fillWidth: true
                onCreated: function (a) { pg.store.accounts = [a]; pg.step = 3 }
            }

            // Step 4: the reminder.
            Text {
                visible: pg.step === 3
                Layout.fillWidth: true
                text: "Your account is " + (form.name !== "" ? form.name : "ready") + ". Its keys live on this device and nowhere else. If you lose the device or reinstall Cairn, they are gone for good."
                color: Tokens.t.muted
                font.pixelSize: Tokens.sizes.lead
                lineHeight: 1.4
                wrapMode: Text.Wrap
            }
            Text {
                visible: pg.step === 3
                Layout.fillWidth: true
                text: "A backup is one line of text, locked with a password you choose. Keep it somewhere safe. You can also do this later from Accounts."
                color: Tokens.t.muted
                font.pixelSize: Tokens.sizes.body
                lineHeight: 1.5
                wrapMode: Text.Wrap
            }
            StatusChip { visible: pg.step === 3 && pg.backedUp; label: "Backup created"; icon: "check"; hue: "ok" }

            MotifRule { Layout.fillWidth: true; Layout.topMargin: Tokens.space.sm; Layout.bottomMargin: Tokens.space.sm }

            RowLayout {
                Layout.fillWidth: true
                spacing: Tokens.space.sm
                // Step dots. The words are for screen readers.
                Row {
                    spacing: Tokens.space.sm
                    Layout.alignment: Qt.AlignVCenter
                    Accessible.role: Accessible.StaticText
                    Accessible.name: "Step " + (pg.step + 1) + " of " + pg.titles.length
                    Repeater {
                        model: pg.titles.length
                        Rectangle {
                            required property int index
                            width: 8; height: 8; radius: 4
                            color: index === pg.step ? Tokens.t.accent : "transparent"
                            border.width: 1; border.color: index <= pg.step ? Tokens.t.accent : Tokens.t.ctlBd
                        }
                    }
                }
                Item { Layout.fillWidth: true }
                FrameButton { visible: pg.step === 0; text: "Restore from backup"; kind: "ghost"; onClicked: importDlg.open() }
                FrameButton { visible: pg.step === 1 || pg.step === 2; text: "Back"; kind: "ghost"; onClicked: pg.step-- }
                FrameButton { visible: pg.step === 3 && !pg.backedUp; text: "Skip for now"; kind: "ghost"; onClicked: pg.done() }
                FrameButton {
                    objectName: "primary"
                    text: pg.step < 2 ? (pg.step === 0 ? "Begin" : "Next") : pg.step === 2 ? (form.busy ? "Creating" : "Create account")
                        : pg.backedUp ? "Start reading" : "Create a backup"
                    kind: "primary"
                    enabled: pg.step !== 2 || form.ready
                    onClicked: pg.step < 2 ? pg.step++ : pg.step === 2 ? form.submit() : pg.backedUp ? pg.done() : exportDlg.open()
                }
            }
        }
    }
    ExportBackupDialog { id: exportDlg; store: pg.store; onExported: pg.backedUp = true }
    ImportBackupDialog { id: importDlg; store: pg.store; onImported: pg.done() }
}
