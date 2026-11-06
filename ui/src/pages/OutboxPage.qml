// The Outbox (spec 6 Outbox): every entry the core holds, in three groups: Needs you (failed), In progress, Sent in the last 24 h.
// A failed entry shows its reason in plain words and "retry in N s" (counted down here, one tick a second). [Retry now] calls
// outbox_retry. [Edit] calls outbox_edit, waits for the Store to fetch the draft it made, then opens the Composer on that draft.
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
    signal openEntry(var entry)                   // a Sent row: the shell opens its board or thread
    property var discarding: null                 // the entry the Discard confirm is about
    property real now: Date.now()
    property string error: ""
    property var editing: null                    // the entry being edited, once the core has made its draft
    property bool waiting: false                  // the draft is made, the Store has not handed it over yet
    readonly property real day: 86400000

    readonly property var entries: store.outbox
    readonly property var rows: group(entries)
    readonly property var counts: ({
        pending: (entries || []).filter(function (e) { return e.state !== "sent" && e.state !== "failed" }).length,
        failed: (entries || []).filter(function (e) { return e.state === "failed" }).length,
        sent: (entries || []).filter(function (e) { return e.state === "sent" && e.created > now - day }).length })
    readonly property real colWidth: Math.min(Tokens.size.column, width)
    property alias dialogLoader: dlg
    property alias list: list
    focus: true

    // Rows in group order, newest first inside a group. Sent entries older than 24 h are left out.
    function group(list) {
        var order = { "Needs you": 0, "In progress": 1, "Sent in the last 24 h": 2 }
        var out = (list || []).map(function (e) {
            return { e: e, group: e.state === "failed" ? "Needs you" : e.state === "sent" ? "Sent in the last 24 h" : "In progress" }
        }).filter(function (r) { return r.group !== "Sent in the last 24 h" || r.e.created > Date.now() - day })
        return out.sort(function (a, b) { return order[a.group] - order[b.group] || b.e.created - a.e.created })
    }
    function boardName(id) {
        var b = (store.boards || []).find(function (x) { return x.id === id })
        return b ? b.name : ""
    }
    function targetText(e) {
        var b = boardName(e.board), inb = b !== "" ? " in " + b : ""
        return e.kind === "thread" ? "New thread" + inb : e.kind === "reply" ? "Reply" + inb : e.kind === "board" ? "New board"
            : e.kind === "edit" ? "Edit of your post" + inb : e.kind === "retract" ? "Retraction" + inb : "Post"
    }

    function retry(e) {
        error = ""
        Core.outboxRetry(store.bridge, e.key, function (r) {
            if (r && r.ok === true) store.fetchNow("outbox")
            else pg.error = F.errorText(r) || "Could not retry. Your text is kept."
        })
    }
    function edit(e) {
        error = ""
        Core.outboxEdit(store.bridge, e.key, function (r) {
            if (r && r.ok === true) { pg.editing = e; pg.waiting = true; store.fetchNow("drafts"); pg.tryOpen() }
            else pg.error = F.errorText(r) || "Could not open it for editing. Your text is kept."
        })
    }
    function discard(e) {
        error = ""
        Core.outboxDiscard(store.bridge, e.key, function (r) {
            if (r && r.ok === true) store.fetchNow("outbox")
            else pg.error = F.errorText(r) || "Could not discard it. Nothing changed."
        })
    }
    // Open the Composer only once the Store holds the draft: it fills its fields from there.
    function tryOpen() {
        if (!waiting || !store.drafts) return
        var k = editing.key
        if (store.drafts.some(function (d) { return d.key === k })) { waiting = false; dlg.active = true }
    }
    Connections { target: pg.store; function onDraftsChanged() { pg.tryOpen() } }
    Timer { running: pg.visible; interval: 1000; repeat: true; onTriggered: pg.now = Date.now() }

    ConfirmDialog {
        id: discardDlg
        title: "Discard this?"
        message: pg.discarding ? "Cairn forgets " + (pg.discarding.kind === "board" ? "this new board" : "this " + pg.targetText(pg.discarding).toLowerCase())
            + " and its text. It is not sent and you cannot get it back." : ""
        confirmText: "Discard"
        destructive: true
        onConfirmed: pg.discard(pg.discarding)
    }
    property alias discardDialog: discardDlg
    Loader {
        id: dlg
        active: false
        onLoaded: (item as ComposeDialog).open()
        sourceComponent: ComposeDialog {
            store: pg.store
            kind: pg.editing.kind
            board: pg.editing.board || ""
            thread: pg.editing.thread || ""
            replyTo: pg.editing.parent || ""
            draftId: pg.editing.key
            heading: pg.editing.kind === "thread" ? "Edit your thread" : "Edit your reply"
            notice: pg.editing.refused ? F.failLine(pg.editing, pg.now) : ""
            onClosed: dlg.active = false
        }
    }

    ColumnLayout {
        x: (pg.width - pg.colWidth) / 2
        width: pg.colWidth
        height: pg.height
        spacing: Tokens.space.lg
        RowLayout {
            Layout.fillWidth: true
            spacing: Tokens.space.lg
            Text {
                text: "Outbox"
                color: Tokens.t.fg
                font.family: Tokens.serif
                font.pixelSize: Tokens.sizes.h2
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
            }
            Item { Layout.fillWidth: true }
            Text {
                visible: pg.entries !== null && pg.entries.length > 0
                text: "Pending " + pg.counts.pending + " · Failed " + pg.counts.failed + " · Sent in 24 h " + pg.counts.sent
                color: Tokens.t.muted
                font.pixelSize: Tokens.sizes.small
                font.features: { "tnum": 1 }
            }
        }
        Banner { visible: pg.error !== ""; Layout.fillWidth: true; kind: "danger"; text: pg.error }
        SkeletonRows { visible: pg.entries === null; Layout.fillWidth: true }
        EmptyState {
            visible: pg.entries !== null && pg.rows.length === 0
            Layout.alignment: Qt.AlignHCenter
            Layout.topMargin: Tokens.space.x3
            lead: "Nothing is waiting. Posts you send stay here until they reach the network."
        }
        ListView {
            id: list
            visible: pg.rows.length > 0
            Layout.fillWidth: true; Layout.fillHeight: true
            clip: true
            spacing: Tokens.space.sm
            model: pg.rows
            boundsBehavior: Flickable.StopAtBounds
            section.property: "group"
            section.criteria: ViewSection.FullString
            section.delegate: Text {
                required property string section
                width: list.width
                topPadding: Tokens.space.md
                bottomPadding: Tokens.space.xs
                text: section
                color: Tokens.t.muted
                font.pixelSize: Tokens.sizes.cap
                font.weight: Font.Medium
                font.capitalization: Font.SmallCaps
                font.letterSpacing: 1.2
                Accessible.role: Accessible.Heading
            }
            delegate: OutboxRow {
                required property var modelData
                width: list.width
                entry: modelData.e
                now: pg.now
                target: pg.targetText(modelData.e)
                onRetry: pg.retry(modelData.e)
                onEdit: pg.edit(modelData.e)
                onDiscard: { pg.discarding = modelData.e; discardDlg.open() }
                onOpen: pg.openEntry(modelData.e)
            }
        }
        Item { visible: pg.rows.length === 0; Layout.fillHeight: true }
    }
}
