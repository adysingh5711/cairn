// Accounts (spec 6 Accounts and rotation): every account with its key number and rotation policy, [Rotate now] behind a confirm,
// [+ New], Export backup and Import backup. The core has no rename, so there is none here.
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
    property string error: ""
    property string notice: ""
    property var target: null                       // the account the Rotate confirm is about
    readonly property var accounts: store.accounts
    readonly property real colWidth: Math.min(Tokens.size.boards, width)
    property alias newDialog: newDlg
    property alias rotateDialog: rotateDlg
    property alias exportDialog: exportDlg
    property alias importDialog: importDlg
    property alias list: list
    focus: true

    function rotate(a) {
        error = ""; notice = ""
        Core.accountRotate(store.bridge, a.id, function (r) {
            if (r && r.ok === true) { store.fetchNow("accounts"); pg.notice = "A new key is ready for " + a.name + ". Your next posts use it." }
            else pg.error = F.errorText(r) || "Could not rotate the key. Nothing changed."
        })
    }
    function ask(a) { target = a; rotateDlg.open() }

    ConfirmDialog {
        id: rotateDlg
        title: "Rotate key?"
        message: "Your next posts use a new key. Old posts keep the old one." + (pg.target ? " This changes the key of " + pg.target.name + "." : "")
        confirmText: "Rotate now"
        onConfirmed: pg.rotate(pg.target)
    }
    NewAccountDialog { id: newDlg; store: pg.store; onCreated: function (a) { pg.notice = a.name + " is ready."; pg.store.fetchNow("accounts") } }
    ExportBackupDialog { id: exportDlg; store: pg.store }
    ImportBackupDialog { id: importDlg; store: pg.store; onImported: function (n) { pg.notice = "Added " + F.plural(n, "account") + " from the backup." } }

    ColumnLayout {
        x: (pg.width - pg.colWidth) / 2
        width: pg.colWidth
        height: pg.height
        spacing: Tokens.space.lg
        RowLayout {
            Layout.fillWidth: true
            spacing: Tokens.space.sm
            Text {
                Layout.fillWidth: true
                text: "Accounts"
                color: Tokens.t.fg
                font.family: Tokens.serif
                font.pixelSize: Tokens.sizes.h2
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
            }
            FrameButton { objectName: "importBtn"; text: "Import backup"; kind: "ghost"; onClicked: importDlg.open() }
            FrameButton { objectName: "exportBtn"; text: "Export backup"; kind: "ghost"; enabled: pg.accounts !== null && pg.accounts.length > 0; onClicked: exportDlg.open() }
            FrameButton { objectName: "newBtn"; text: "New"; iconName: "plus"; kind: "primary"; onClicked: newDlg.open() }
        }
        Banner { visible: pg.error !== ""; Layout.fillWidth: true; kind: "danger"; text: pg.error }
        Banner { visible: pg.notice !== "" && pg.error === ""; Layout.fillWidth: true; kind: "info"; text: pg.notice; dismissible: true; onDismissed: pg.notice = "" }
        SkeletonRows { visible: pg.accounts === null; Layout.fillWidth: true }
        ListView {
            id: list
            visible: pg.accounts !== null
            Layout.fillWidth: true; Layout.fillHeight: true
            clip: true
            spacing: Tokens.space.sm
            model: pg.accounts
            boundsBehavior: Flickable.StopAtBounds
            delegate: Rectangle {
                id: row
                required property var modelData
                width: list.width
                implicitHeight: line.implicitHeight + 2 * Tokens.space.lg
                height: implicitHeight
                radius: Tokens.radii.card
                color: Tokens.t.card
                border.width: 1; border.color: Tokens.t.bd
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData.name + ", key number " + modelData.epoch + ", new key " + F.policyLabel(modelData.policy).toLowerCase()
                RowLayout {
                    id: line
                    anchors { fill: parent; margins: Tokens.space.lg }
                    spacing: Tokens.space.lg
                    StoneGlyph { kind: "uid"; Layout.alignment: Qt.AlignVCenter }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: Tokens.space.xs
                        RowLayout {
                            spacing: Tokens.space.md
                            Text { text: row.modelData.name; color: Tokens.t.fg; font.pixelSize: Tokens.sizes.lead; font.weight: Font.DemiBold; elide: Text.ElideRight; Layout.maximumWidth: 280 }
                            Text { text: "id " + F.short(row.modelData.id, 6); color: Tokens.t.muted; font.family: Tokens.mono; font.pixelSize: Tokens.sizes.small }
                        }
                        Text {
                            Layout.fillWidth: true
                            text: "Key #" + row.modelData.epoch + " · New key: " + F.policyLabel(row.modelData.policy).toLowerCase()
                            color: Tokens.t.muted
                            font.pixelSize: Tokens.sizes.small
                            font.features: { "tnum": 1 }
                            wrapMode: Text.Wrap
                        }
                    }
                    FrameButton { objectName: "rotate:" + row.modelData.id; text: "Rotate now"; onClicked: pg.ask(row.modelData) }
                }
            }
        }
    }
}
