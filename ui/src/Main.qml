// Cairn shell (spec 6 and 9 step 7): left rail, banner slot, breadcrumb, StackView. Pages take `store` and never call the core.
// Rail: Ctrl+1..5. Esc or Backspace goes up one level. No account yet: OnboardingPage takes the whole window until it is done.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "theme"
import "components"
import "pages"
import "js/Format.js" as F

Item {
    id: root
    // `logos` is injected by the C++ host at runtime and has no static QML type. Tests set `host` to a fake.
    // qmllint disable unqualified
    property var host: typeof logos === "undefined" ? null : logos
    // qmllint enable unqualified
    property bool autoPoll: true
    property alias store: store
    property alias stack: stack
    property alias helpDialog: help
    property string page: "boards"
    // Saved settings (prefs.json in the core) drive the theme and motion. "system" keeps following the OS.
    Connections {
        target: store
        function onPrefsChanged() {
            if (!store.prefs) return
            Tokens.scheme = store.prefs.theme || "system"
            Tokens.reduceMotion = !!store.prefs.reduce_motion
        }
        function onLockedChanged() { if (store.locked) help.close() }
    }

    Store { id: store; bridge: root.host; autoPoll: root.autoPoll }
    property alias search: srch
    SearchState { id: srch; bridge: root.host }

    readonly property var rail: [
        { label: "Boards", icon: "board", page: "boards" }, { label: "Outbox", icon: "outbox", page: "outbox" },
        { label: "Accounts", icon: "user", page: "accounts" }, { label: "Network", icon: "network", page: "network" },
        { label: "Settings", icon: "settings", page: "settings" }
    ]
    readonly property bool collapsed: !!(store.prefs && store.prefs.rail_collapsed)
    readonly property bool railOpen: width >= Tokens.size.railBreak && !collapsed
    readonly property real margin: width >= Tokens.size.wideBreak ? Tokens.space.xxl : Tokens.space.xl
    readonly property bool needsAccount: store.accounts !== null && store.accounts.length === 0
    // Stays true after the account exists, so the backup step is shown. OnboardingPage.done clears it.
    property bool onboarding: false
    onNeedsAccountChanged: if (needsAccount) onboarding = true
    readonly property int pendingCount: (store.outbox || []).filter(function (e) { return e.state !== "sent" }).length
    property string boardName: ""
    property string threadName: ""
    readonly property bool inBoard: page === "boards" && stack.depth > 1
    readonly property bool inThread: page === "boards" && stack.depth > 2
    readonly property string boardTitle: store.board && store.board.board ? store.board.board.name : boardName
    readonly property string threadTitle: store.thread && store.thread.thread ? store.thread.thread.title : threadName
    readonly property var crumbs: inThread ? ["Boards", boardTitle, threadTitle] : inBoard ? ["Boards", boardTitle]
        : [rail.filter(function (r) { return r.page === page })[0].label]

    // What the banner slot says (copy: spec section 7). null = nothing to say.
    readonly property var notice: store.coreError !== ""
        ? { kind: "danger", text: "Cairn's background service is not answering. It tries again on its own. (" + store.coreError + ")", action: "", busy: false }
        : store.linkState === "connecting"
        ? { kind: "info", text: "Connecting to the Logos network… You can still post. Your post goes out after the connection opens.", action: "", busy: true }
        : store.linkState === "offline"
        ? { kind: "warn", text: "Offline. Your posts are saved. They go out after you reconnect.", action: "Details", busy: false }
        : store.linkState === "catchingUp"
        ? { kind: "info", text: "Catching up: " + F.plural(store.catchUpCount, "new post"), action: "", busy: false }
        : null

    function go(p) {
        if (store.locked) return
        closeSearch()
        if (p === page && stack.depth === 1) return
        store.openThread("")
        store.openBoard("")
        page = p
        stack.replace(null, { boards: boardsC, outbox: outboxC, accounts: accountsC, network: networkC, settings: settingsC }[p])
    }
    function openBoard(id, name) { boardName = name; store.openBoard(id); stack.push(boardC) }
    function openThread(id, title) { threadName = title; store.openThread(id); stack.push(threadC) }
    // From an Outbox row: board or thread of a post that is on the network.
    function openEntry(e) {
        go("boards")
        var b = e.kind === "board" ? e.id : e.board
        if (!b) return
        var bn = (store.boards || []).filter(function (x) { return x.id === b })[0]
        openBoard(b, bn ? bn.name : "Board")
        var t = e.thread || (e.kind === "thread" ? e.id : "")
        if (e.kind !== "board" && t) openThread(t, e.title || "Thread")
    }
    // A search hit: its thread, scrolled to the post that matched.
    function openHit(h) {
        var title = h.kind === "thread" ? h.snippet.text : "Thread"
        closeSearch()
        go("boards")
        var bn = (store.boards || []).filter(function (x) { return x.id === h.board })[0]
        openBoard(h.board, bn ? bn.name : "Board")
        store.jumpPost = h.post
        openThread(h.thread, title)
    }
    function focusSearch() { header.bar.focusField() }
    function closeSearch() { srch.clear(); if (header.bar.field.activeFocus && stack.currentItem) stack.currentItem.forceActiveFocus() }
    // Up one level: Thread -> Board -> Boards. A rail page at the top does nothing.
    function up() {
        if (stack.depth <= 1) return
        if (stack.depth > 2) store.openThread(""); else store.openBoard("")
        stack.pop()
    }
    // Back to the page at the given stack depth (a crumb: index + 1).
    function upTo(depth) { while (stack.depth > depth) up() }

    focus: true
    Component.onCompleted: forceActiveFocus()
    // "/" and Esc reach here only when no text field wanted the key. Esc closes the search first, then goes up a level.
    Keys.onPressed: function (e) {
        if (store.locked) return
        if (e.text === "/" && !(e.modifiers & ~Qt.ShiftModifier)) { focusSearch(); e.accepted = true }
        else if (e.key === Qt.Key_Escape && !e.modifiers) { if (srch.active || header.bar.field.activeFocus) closeSearch(); else up(); e.accepted = true }
        else if (e.key === Qt.Key_Backspace && !e.modifiers) { if (!srch.active) up(); e.accepted = true }
    }
    Shortcut { sequence: "Ctrl+K"; enabled: !root.store.locked; onActivated: root.focusSearch() }
    Instantiator {
        model: 5
        Shortcut { required property int index; enabled: !root.store.locked; sequence: "Ctrl+" + (index + 1); onActivated: root.go(root.rail[index].page) }
    }

    Rectangle { anchors.fill: parent; color: Tokens.t.page }

    OnboardingPage { visible: root.onboarding && !store.locked; anchors.fill: parent; store: root.store; onDone: root.onboarding = false }

    RowLayout {
        visible: !root.onboarding && !store.locked
        anchors.fill: parent
        spacing: 0
        Rectangle {
            id: railBox
            Layout.fillHeight: true
            Layout.preferredWidth: root.railOpen ? Tokens.size.rail : Tokens.size.railIcon
            color: Tokens.t.well
            Accessible.role: Accessible.PageTabList
            Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Tokens.t.bd }
            ColumnLayout {
                anchors { fill: parent; margins: Tokens.space.sm; topMargin: Tokens.space.lg }
                spacing: Tokens.space.xs
                RowLayout {
                    Layout.fillWidth: true; Layout.bottomMargin: Tokens.space.lg
                    Layout.leftMargin: Tokens.space.sm
                    spacing: Tokens.space.sm
                    MotifCairn { size: 20; color: Tokens.t.accent; count: 4; Layout.alignment: Qt.AlignVCenter }
                    Text {
                        visible: root.railOpen
                        text: "Cairn"
                        color: Tokens.t.fg
                        font.family: Tokens.serif
                        font.pixelSize: Tokens.sizes.h3
                        font.weight: Font.DemiBold
                        font.capitalization: Font.SmallCaps
                        font.letterSpacing: 1.2
                    }
                }
                Repeater {
                    model: root.rail
                    RailRow {
                        id: item
                        required property var modelData
                        objectName: "rail:" + modelData.page
                        label: modelData.label
                        icon: modelData.icon
                        open: root.railOpen
                        on: root.page === modelData.page
                        count: modelData.page === "outbox" ? root.pendingCount : modelData.page === "boards" ? store.unread : 0
                        noun: modelData.page === "boards" ? "unread" : "pending"
                        onActivated: root.go(modelData.page)
                    }
                }
                Item { Layout.fillHeight: true }
                RailRow { objectName: "rail:help"; label: "How Cairn works"; icon: "info"; open: root.railOpen; onActivated: help.open() }
                RailRow {
                    objectName: "rail:collapse"
                    visible: root.width >= Tokens.size.railBreak
                    label: root.collapsed ? "Show labels" : "Hide labels"
                    icon: root.collapsed ? "chev" : "back"
                    open: root.railOpen
                    onActivated: root.store.setPref({ rail_collapsed: !root.collapsed })
                }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true; Layout.fillHeight: true
            spacing: 0
            Banner {
                objectName: "bannerSlot"
                visible: root.notice !== null
                Layout.fillWidth: true
                Layout.margins: root.margin
                Layout.bottomMargin: 0
                kind: root.notice ? root.notice.kind : "info"
                text: root.notice ? root.notice.text : ""
                busy: root.notice ? root.notice.busy : false
                actionText: root.notice ? root.notice.action : ""
                onAction: root.go("network")
            }
            Rectangle {
                id: bar
                objectName: "catchUpBar"
                visible: root.store.linkState === "catchingUp"
                Layout.fillWidth: true; Layout.leftMargin: root.margin; Layout.rightMargin: root.margin
                implicitHeight: 2; color: Tokens.t.lapis.fg
            }
            HeaderBar {
                id: header
                Layout.fillWidth: true
                Layout.maximumWidth: Tokens.size.boards
                Layout.alignment: Qt.AlignHCenter
                Layout.leftMargin: root.margin; Layout.rightMargin: root.margin
                Layout.topMargin: Tokens.space.lg; Layout.bottomMargin: Tokens.space.md
                crumbs: root.crumbs
                search: srch
                boardId: root.inBoard ? store.boardId : ""
                onUpTo: function (d) { root.upTo(d) }
                onMove: function (d) { results.move(d) }
                onChoose: results.choose()
            }
            SearchPage {
                id: results
                visible: srch.active
                Layout.fillWidth: true; Layout.fillHeight: true
                Layout.leftMargin: root.margin; Layout.rightMargin: root.margin
                search: srch
                boards: store.boards || []
                onOpened: function (h) { root.openHit(h) }
            }
            StackView {
                id: stack
                Layout.fillWidth: true; Layout.fillHeight: true
                Layout.leftMargin: root.margin; Layout.rightMargin: root.margin
                visible: !srch.active
                initialItem: boardsC
                onCurrentItemChanged: if (currentItem) currentItem.forceActiveFocus()
                pushEnter: slideIn
                popEnter: slideIn
                replaceEnter: slideIn
                pushExit: fadeOut
                popExit: fadeOut
                replaceExit: fadeOut
                Transition { id: slideIn
                    ParallelAnimation {
                        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Tokens.motion.slow; easing.type: Tokens.motion.ease }
                        NumberAnimation { property: "y"; from: 8; to: 0; duration: Tokens.motion.slow; easing.type: Tokens.motion.ease }
                    }
                }
                Transition { id: fadeOut
                    NumberAnimation { property: "opacity"; to: 0; duration: Tokens.motion.fast; easing.type: Tokens.motion.ease }
                }
            }
        }
    }
    HelpDialog { id: help }
    UnlockDialog { id: gate; objectName: "unlockGate"; visible: store.locked; anchors.fill: parent; store: root.store }
    Component { id: boardsC; BoardsPage { store: root.store; onOpened: function (id, name) { root.openBoard(id, name) } } }
    Component { id: boardC; BoardPage { store: root.store; onBack: root.up(); onOpened: function (id, title) { root.openThread(id, title) } } }
    Component { id: threadC; ThreadPage { store: root.store; onBack: root.up(); onEditUnsent: function (e) { root.go("outbox"); (stack.currentItem as OutboxPage).edit(e) } } }
    Component { id: outboxC; OutboxPage { store: root.store; onOpenEntry: function (e) { root.openEntry(e) } } }
    Component { id: accountsC; AccountsPage { store: root.store } }
    Component { id: networkC; NetworkPage { store: root.store } }
    Component { id: settingsC; SettingsPage { store: root.store } }
}
