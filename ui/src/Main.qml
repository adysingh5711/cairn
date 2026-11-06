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
    property string page: "boards"

    Store { id: store; bridge: root.host; autoPoll: root.autoPoll }

    readonly property var rail: [
        { label: "Boards", icon: "board", page: "boards" }, { label: "Outbox", icon: "outbox", page: "outbox" },
        { label: "Accounts", icon: "user", page: "accounts" }, { label: "Network", icon: "network", page: "network" },
        { label: "Settings", icon: "settings", page: "settings" }
    ]
    readonly property bool railOpen: width >= Tokens.size.railBreak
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
        ? { kind: "danger", text: "Cairn cannot reach its core: " + store.coreError + ". It tries again on its own.", action: "", busy: false }
        : store.linkState === "connecting"
        ? { kind: "info", text: "Connecting to the Logos network… You can still post. Your post goes out after the connection opens.", action: "", busy: true }
        : store.linkState === "offline"
        ? { kind: "warn", text: "Offline. Your posts are saved. They go out after you reconnect.", action: "Details", busy: false }
        : store.linkState === "catchingUp"
        ? { kind: "info", text: "Catching up: " + F.plural(store.catchUpCount, "new post"), action: "", busy: false }
        : null

    function go(p) {
        if (p === page && stack.depth === 1) return
        store.openThread("")
        store.openBoard("")
        page = p
        stack.replace(null, { boards: boardsC, outbox: outboxC, accounts: accountsC, network: networkC, settings: settingsC }[p])
    }
    function openBoard(id, name) { boardName = name; store.openBoard(id); stack.push(boardC) }
    function openThread(id, title) { threadName = title; store.openThread(id); stack.push(threadC) }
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
    Keys.onPressed: function (e) {
        if ((e.key === Qt.Key_Escape || e.key === Qt.Key_Backspace) && !e.modifiers) { up(); e.accepted = true }
    }
    Instantiator {
        model: 5
        Shortcut { required property int index; sequence: "Ctrl+" + (index + 1); onActivated: root.go(root.rail[index].page) }
    }

    Rectangle { anchors.fill: parent; color: Tokens.t.page }

    OnboardingPage { visible: root.onboarding; anchors.fill: parent; store: root.store; onDone: root.onboarding = false }

    RowLayout {
        visible: !root.onboarding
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
                    Rectangle {
                        id: item
                        objectName: "rail:" + modelData.page
                        required property var modelData
                        required property int index
                        readonly property bool on: root.page === modelData.page
                        readonly property int count: modelData.page === "outbox" ? root.pendingCount : 0
                        Layout.fillWidth: true
                        implicitHeight: Tokens.size.railRow
                        radius: Tokens.radii.ctl
                        color: on ? Tokens.t.hover : hover.hovered ? Tokens.fade(Tokens.t.hover, 0.6) : "transparent"
                        activeFocusOnTab: true
                        Keys.onPressed: function (e) {
                            if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { root.go(modelData.page); e.accepted = true }
                        }
                        Accessible.role: Accessible.PageTab
                        Accessible.name: modelData.label + (count > 0 ? ", " + count + " pending" : "")
                        Accessible.selected: on
                        Accessible.onPressAction: root.go(modelData.page)
                        HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { item.forceActiveFocus(); root.go(item.modelData.page) } }
                        RowLayout {
                            anchors { fill: parent; leftMargin: Tokens.space.md; rightMargin: Tokens.space.md }
                            spacing: Tokens.space.md
                            Icon { name: item.modelData.icon; size: 20; color: item.on ? Tokens.t.accent : Tokens.t.muted }
                            Text {
                                visible: root.railOpen
                                Layout.fillWidth: true
                                text: item.modelData.label
                                color: item.on ? Tokens.t.accent : Tokens.t.fg
                                font.pixelSize: Tokens.sizes.body
                                font.weight: item.on ? Font.DemiBold : Font.Normal
                            }
                        }
                        Rectangle {
                            visible: item.count > 0
                            x: root.railOpen ? parent.width - width - Tokens.space.md : parent.width - width - 2
                            y: root.railOpen ? (parent.height - height) / 2 : 2
                            width: Math.max(height, badge.implicitWidth + 8); height: 16; radius: 8
                            color: Tokens.t.lapis.bg; border.width: 1; border.color: Tokens.t.lapis.fg
                            Text { id: badge; anchors.centerIn: parent; text: item.count; color: Tokens.t.lapis.fg; font.pixelSize: Tokens.sizes.cap; font.features: { "tnum": 1 } }
                        }
                        Rectangle {
                            visible: item.activeFocus
                            anchors.fill: parent; anchors.margins: -2
                            radius: Tokens.radii.ctl + 2
                            color: "transparent"; border.width: 2; border.color: Tokens.t.focus
                        }
                    }
                }
                Item { Layout.fillHeight: true }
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
            // Same column as the pages, so the crumbs line up with the title. A single crumb repeats the page title: hidden.
            RowLayout {
                visible: root.crumbs.length > 1
                Layout.fillWidth: true
                Layout.maximumWidth: Tokens.size.boards
                Layout.alignment: Qt.AlignHCenter
                Layout.margins: root.margin
                Layout.bottomMargin: Tokens.space.md
                spacing: Tokens.space.sm
                Accessible.role: Accessible.Grouping
                Accessible.name: "You are here: " + root.crumbs.join(", ")
                Repeater {
                    model: root.crumbs
                    RowLayout {
                        id: crumb
                        required property string modelData
                        required property int index
                        readonly property bool last: index === root.crumbs.length - 1
                        spacing: Tokens.space.sm
                        Text {
                            objectName: "crumb" + crumb.index
                            text: crumb.modelData
                            color: crumb.last ? Tokens.t.fg : Tokens.t.accent
                            font.pixelSize: Tokens.sizes.small
                            font.weight: crumb.last ? Font.DemiBold : Font.Normal
                            font.underline: !crumb.last && link.hovered
                            Layout.maximumWidth: 320
                            elide: Text.ElideRight
                            Accessible.role: crumb.last ? Accessible.StaticText : Accessible.Link
                            HoverHandler { id: link; cursorShape: crumb.last ? Qt.ArrowCursor : Qt.PointingHandCursor }
                            TapHandler { enabled: !crumb.last; onTapped: root.upTo(crumb.index + 1) }
                        }
                        Icon { visible: !crumb.last; name: "chev"; size: 12; color: Tokens.t.ph }
                    }
                }
                Item { Layout.fillWidth: true }
            }
            StackView {
                id: stack
                Layout.fillWidth: true; Layout.fillHeight: true
                Layout.leftMargin: root.margin; Layout.rightMargin: root.margin
                Layout.topMargin: root.crumbs.length > 1 ? 0 : root.notice ? Tokens.space.lg : root.margin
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
    Component { id: boardsC; BoardsPage { store: root.store; onOpened: function (id, name) { root.openBoard(id, name) } } }
    Component { id: boardC; BoardPage { store: root.store; onBack: root.up(); onOpened: function (id, title) { root.openThread(id, title) } } }
    Component { id: threadC; ThreadPage { store: root.store; onBack: root.up(); onEditUnsent: function (e) { root.go("outbox"); (stack.currentItem as OutboxPage).edit(e) } } }
    Component { id: outboxC; OutboxPage { store: root.store } }
    Component { id: accountsC; AccountsPage { store: root.store } }
    Component { id: networkC; NetworkPage { store: root.store } }
    Component { id: settingsC; SettingsPage { store: root.store } }
}
