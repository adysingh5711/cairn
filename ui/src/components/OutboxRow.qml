// One outbox entry (spec 6 Outbox): chip with the state word, what it is and where it goes, a text preview, and for a failed entry
// the reason in plain words with [Retry now] and [Edit]. entry = outbox_list item {key, kind, state, title, text, attempts, error,
// retry_at, refused, board, thread, created}. `target` is "Reply in Rust help" and so on (the page knows the board names).
// Refused entries have no Retry (the board said no). Edit only for threads and replies: they have a Composer to come back to.
// Discard (behind a confirm in the page) for every failed or refused entry, so nothing stays in "Needs you" for good. A Sent entry
// says it is on the network and opens its board or thread.
import QtQuick
import QtQuick.Layouts
import "../theme"
import "../js/Format.js" as F
import "../js/Words.js" as W

Rectangle {
    id: row
    property var entry: ({})
    property string target: ""
    property real now: Date.now()
    signal retry()
    signal edit()
    signal discard()
    signal open()

    readonly property var info: F.outboxState(entry)
    readonly property bool failed: entry.state === "failed"
    readonly property bool canEdit: (failed || entry.state === "mining") && (entry.kind === "thread" || entry.kind === "reply")
    readonly property bool sent: entry.state === "sent"
    readonly property bool canOpen: sent && (entry.kind === "board" ? !!entry.id : !!entry.board && !!(entry.thread || (entry.kind === "thread" && entry.id)))
    readonly property string preview: F.clip(entry.title ? entry.title + ": " + entry.text : entry.kind === "retract" ? "" : entry.text, 140)

    implicitHeight: col.implicitHeight + 2 * Tokens.space.lg
    radius: Tokens.radii.card
    color: Tokens.t.card
    border.width: 1
    border.color: Tokens.t.bd
    Accessible.role: Accessible.ListItem
    Accessible.name: (info ? info.label + ", " : "") + target + (failed ? ". " + F.failLine(entry, now) : "")
    Accessible.description: preview

    ColumnLayout {
        id: col
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: Tokens.space.lg }
        spacing: Tokens.space.sm
        RowLayout {
            Layout.fillWidth: true
            spacing: Tokens.space.sm
            StatusChip { info: row.info; tip: row.entry.state === "mining" ? W.preparing : "" }
            StoneSettle { visible: F.inFlight(row.entry.state); Layout.alignment: Qt.AlignVCenter }
            Text {
                Layout.fillWidth: true
                text: row.target
                color: Tokens.t.muted
                font.pixelSize: Tokens.sizes.small
                elide: Text.ElideRight
            }
            Text { text: F.ago(row.entry.created || row.now, row.now); color: Tokens.t.ph; font.pixelSize: Tokens.sizes.small }
        }
        Text {
            visible: row.preview !== ""
            Layout.fillWidth: true
            text: row.preview
            color: Tokens.t.fg
            font.pixelSize: Tokens.sizes.body
            lineHeight: 1.4
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
        }
        Text {
            visible: row.entry.state === "mining"
            Layout.fillWidth: true
            text: W.preparing
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.small
            wrapMode: Text.Wrap
        }
        Text {
            visible: row.failed
            Layout.fillWidth: true
            text: F.failLine(row.entry, row.now)
            color: Tokens.t.danger.fg
            font.pixelSize: Tokens.sizes.small
            wrapMode: Text.Wrap
        }
        RowLayout {
            visible: row.failed || row.canEdit || row.sent
            spacing: Tokens.space.sm
            FrameButton { visible: row.failed && !row.entry.refused; text: "Retry now"; iconName: "retry"; onClicked: row.retry() }
            FrameButton { visible: row.canEdit; text: "Edit"; iconName: "edit"; onClicked: row.edit() }
            FrameButton { objectName: "discard"; visible: row.failed; text: "Discard"; kind: "ghost"; onClicked: row.discard() }
            Text { visible: row.sent; text: "On the network"; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small; Layout.alignment: Qt.AlignVCenter }
            FrameButton { objectName: "open"; visible: row.canOpen; text: "Open"; kind: "ghost"; onClicked: row.open() }
            Item { Layout.fillWidth: true }
        }
    }
}
