// Network status (spec 6 Network): everything network_status reports, in words. Plain words first; the technical terms (Delivery link, peers,
// counters, dropped, errors) sit in a "Technical details" fold. Plain text, no ornament.
// Link state comes from the Store (it also drives the banner). Peers: Delivery does not report them, and the page says so.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../components"
import "../theme"
import "../js/Format.js" as F
import "../js/Words.js" as W

Item {
    id: pg
    required property var store
    property real now: Date.now()
    property bool droppedOpen: false
    property bool detailsOpen: false
    readonly property var n: store.network
    readonly property var c: n && n.counters ? n.counters : ({})
    readonly property var drop: c.dropped || ({})
    readonly property real colWidth: Math.min(Tokens.size.column, width)
    readonly property var link: ({
        online: { label: "Connected", icon: "check", hue: "ok" },
        connecting: { label: "Connecting", icon: "clock", hue: "lapis" },
        catchingUp: { label: "Catching up", icon: "clock", hue: "lapis" },
        offline: { label: "Offline", icon: "warn", hue: "warn" } })[store.linkState]
    readonly property var reasons: [
        { k: "bad_sig", label: "bad signature" }, { k: "bad_pow", label: "bad proof of work" }, { k: "wrong_topic", label: "wrong topic" },
        { k: "malformed", label: "unreadable" }, { k: "key", label: "too many from one key" }, { k: "board", label: "too many in one board" },
        { k: "global", label: "too many overall" }, { k: "full", label: "no room left" }]
    readonly property var dropped: reasons.filter(function (r) { return (drop[r.k] || 0) > 0 })
    readonly property int droppedTotal: dropped.reduce(function (s, r) { return s + drop[r.k] }, 0)
    readonly property string errors: n ? [["link", n.link_error], ["send", n.send_error], ["storage", n.store_error], ["network", n.net_error]]
        .filter(function (e) { return !!e[1] }).map(function (e) { return e[0] + ": " + e[1] }).join("\n") : ""
    readonly property string seen: !n || !n.last_seen ? "no message yet" : "last message " + F.age(n.last_seen, now) + " ago"
    property alias errorBox: errBox
    focus: true
    Timer { running: pg.visible; interval: 1000; repeat: true; onTriggered: pg.now = Date.now() }

    component Row2: RowLayout {
        id: r2
        property string key: ""
        property string value: ""
        property bool muted: false
        Layout.fillWidth: true
        spacing: Tokens.space.lg
        Text { text: r2.key; Layout.preferredWidth: 160; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.body }
        Text {
            Layout.fillWidth: true
            text: r2.value
            color: r2.muted ? Tokens.t.ph : Tokens.t.fg
            font.pixelSize: Tokens.sizes.body
            font.features: { "tnum": 1 }
            wrapMode: Text.Wrap
        }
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
                text: "Network"
                color: Tokens.t.fg
                font.family: Tokens.serif
                font.pixelSize: Tokens.sizes.h2
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
            }
            SkeletonRows { visible: pg.n === null; Layout.fillWidth: true }
            ColumnLayout {
                visible: pg.n !== null
                Layout.fillWidth: true
                spacing: Tokens.space.lg
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Tokens.space.md
                    StatusChip { objectName: "linkChip"; info: pg.link }
                    Text {
                        Layout.fillWidth: true
                        text: (pg.n && pg.n.preset ? pg.n.preset : "logos.dev") + " · " + pg.seen
                        color: Tokens.t.muted
                        font.pixelSize: Tokens.sizes.body
                        wrapMode: Text.Wrap
                    }
                }
                Text { objectName: "linkLine"; Layout.fillWidth: true; text: W.linkLine[pg.store.linkState] || ""; color: Tokens.t.fg; font.pixelSize: Tokens.sizes.body; wrapMode: Text.Wrap }
                Rectangle { Layout.fillWidth: true; height: 1; color: Tokens.t.bd }
                Row2 { key: "Older posts"; value: pg.n && pg.n.store_error ? "not answering right now" : "can be loaded" }
                Row2 {
                    objectName: "snapshotRow"
                    key: "Snapshot"
                    // Best effort: never an error. Without a holder online it just is not there yet.
                    // While parts are moving: "snapshot: 3 of 9 parts".
                    value: pg.n && pg.n.snapshots && pg.n.snapshots.parts_total > 0 ? "snapshot: " + pg.n.snapshots.parts_done + " of " + pg.n.snapshots.parts_total + " parts"
                        : pg.n && pg.n.snapshots && (pg.n.snapshots.imported_refs > 0 || pg.n.snapshots.published > 0) ? "available" : "not available yet"
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Tokens.space.lg
                    Text { text: "Catching up"; Layout.preferredWidth: 160; Layout.alignment: Qt.AlignTop; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.body }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: Tokens.space.sm
                        Text {
                            objectName: "catchText"
                            text: pg.store.catchingUp ? F.plural(pg.store.catchUpCount, "new post") + " from the archive so far" : "up to date"
                            color: Tokens.t.fg
                            font.pixelSize: Tokens.sizes.body
                            font.features: { "tnum": 1 }
                        }
                        Rectangle {
                            visible: pg.store.catchingUp
                            objectName: "catchBar"
                            Layout.fillWidth: true; implicitHeight: 4; radius: 2
                            color: Tokens.t.lapis.bg
                            Rectangle { width: parent.width * 0.35; height: parent.height; radius: 2; color: Tokens.t.lapis.fg }
                        }
                    }
                }
                Row2 { objectName: "queueRow"; key: "Waiting to send"; value: pg.n && pg.n.outbox_pending > 0 ? F.plural(pg.n.outbox_pending, "post") + " waiting to send" : "nothing waiting" }
                FrameButton {
                    objectName: "detailsBtn"
                    text: "Technical details"; iconName: pg.detailsOpen ? "chevd" : "chev"; kind: "ghost"
                    Layout.alignment: Qt.AlignLeft
                    Accessible.description: pg.detailsOpen ? "Expanded" : "Collapsed"
                    onClicked: pg.detailsOpen = !pg.detailsOpen
                }
                ColumnLayout {
                    objectName: "details"
                    visible: pg.detailsOpen
                    Layout.fillWidth: true
                    spacing: Tokens.space.lg
                Row2 { key: "Delivery link"; value: !pg.n ? "" : ({ Connected: "connected", PartiallyConnected: "partly connected", Disconnected: "disconnected" })[pg.n.connection] || "starting" }
                Row2 { key: "Peers"; value: pg.n && typeof pg.n.peers === "number" ? String(pg.n.peers) : "not reported by Delivery"; muted: !(pg.n && typeof pg.n.peers === "number") }
                Row2 {
                    objectName: "counters"
                    key: "Counters"
                    value: "sent " + (pg.c.sent || 0) + " · received " + (pg.c.received || 0) + " · from storage " + (pg.c.received_store || 0) + " · deferred " + (pg.c.deferred || 0)
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Tokens.space.sm
                    Item {
                        id: head
                        Layout.fillWidth: true
                        implicitHeight: Math.max(Tokens.size.hit, hrow.implicitHeight)
                        activeFocusOnTab: pg.droppedTotal > 0
                        Keys.onPressed: function (e) { if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { pg.droppedOpen = !pg.droppedOpen; e.accepted = true } }
                        Accessible.role: Accessible.Button
                        Accessible.name: "Dropped, " + pg.droppedTotal
                        Accessible.description: pg.droppedOpen ? "Expanded" : "Collapsed"
                        Accessible.onPressAction: pg.droppedOpen = !pg.droppedOpen
                        TapHandler { enabled: pg.droppedTotal > 0; onTapped: { head.forceActiveFocus(); pg.droppedOpen = !pg.droppedOpen } }
                        HoverHandler { cursorShape: pg.droppedTotal > 0 ? Qt.PointingHandCursor : Qt.ArrowCursor }
                        RowLayout {
                            id: hrow
                            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
                            spacing: Tokens.space.sm
                            Icon { visible: pg.droppedTotal > 0; name: pg.droppedOpen ? "chevd" : "chev"; size: 16; color: Tokens.t.accent }
                            Text { text: "Dropped (" + pg.droppedTotal + ")"; color: pg.droppedTotal > 0 ? Tokens.t.accent : Tokens.t.muted; font.pixelSize: Tokens.sizes.body; font.features: { "tnum": 1 } }
                            Text {
                                Layout.fillWidth: true
                                text: pg.droppedTotal === 0 ? "Cairn refused nothing." : pg.droppedOpen ? "" : pg.dropped.map(function (r) { return r.label + " " + pg.drop[r.k] }).join(" · ")
                                color: Tokens.t.muted
                                font.pixelSize: Tokens.sizes.small
                                elide: Text.ElideRight
                            }
                        }
                        Rectangle { visible: head.activeFocus; anchors.fill: parent; anchors.margins: -2; radius: Tokens.radii.ctl; color: "transparent"; border.width: 2; border.color: Tokens.t.focus }
                    }
                    ColumnLayout {
                        objectName: "droppedList"
                        visible: pg.droppedOpen && pg.droppedTotal > 0
                        Layout.fillWidth: true
                        Layout.leftMargin: Tokens.space.xl
                        spacing: Tokens.space.xs
                        Text { text: "Posts that arrived and were not shown, by reason:"; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small }
                        Repeater {
                            model: pg.dropped
                            Text {
                                required property var modelData
                                text: modelData.label + ": " + pg.drop[modelData.k]
                                color: Tokens.t.fg
                                font.pixelSize: Tokens.sizes.body
                                font.features: { "tnum": 1 }
                            }
                        }
                    }
                }
                SelectableText {
                    id: errBox
                    Layout.fillWidth: true
                    label: "Last errors"
                    text: pg.errors !== "" ? pg.errors : "No errors."
                    mono: true
                }
                }
            }
        }
    }
}
