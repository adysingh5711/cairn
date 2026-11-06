// One post (spec 6 Thread). post = thread_view post {id, author, ms, text, edited, retracted, mod_hidden, muted, state, mine}.
// Collapsed variants: "Retracted by the author", "Hidden by a moderator", "You muted this author" ([Show] unless retracted).
// Edit and Retract only when it is mine and not anonymous (an anonymous key is gone). A post that has not gone out has no
// Retract and no Reply (the network does not know it); its Edit goes back to the draft in the Outbox (`entry` is its outbox entry). contextLine is a muted note above the text (ReplyRow).
// A muted author has [Unmute] next to [Show]. When a post of this card goes from in flight to Sent, the Sent chip and "Your post is live
// on the network" stay for 5 s and then fade; a post that was already Sent when it appeared shows nothing. Press R on the focused card to reply.
import QtQuick
import QtQuick.Layouts
import "../theme"
import "../js/Format.js" as F
import "../js/Words.js" as W

Rectangle {
    id: card
    property var post: ({})
    property string contextLine: ""
    property var entry: null                      // the post's outbox entry, when it has one
    property bool revealed: false
    property real now: Date.now()
    signal reply()
    signal edit()
    signal retract()
    signal mute()
    signal unmute()

    readonly property string reason: F.hiddenReason(post)
    readonly property bool collapsed: reason !== "" && !revealed
    readonly property bool mine: !!post.mine
    readonly property bool anonymous: F.authorMode(post.author) === "anonymous"
    readonly property bool unsent: F.unsent(post.state)
    readonly property var pending: F.pendingInfo(entry && entry.state === post.state ? entry : post.state)
    property bool justSent: false                 // true for 5 s after the post turned Sent
    readonly property string st: post.state || ""
    property string prevSt: ""
    readonly property bool canUnmute: !!post.muted && !post.retracted && !post.mod_hidden && !!(post.author && post.author.key)
    Component.onCompleted: prevSt = st
    onStChanged: { if (st === "sent" && F.inFlight(prevSt)) { justSent = true; sentTimer.restart() } prevSt = st }
    Timer { id: sentTimer; interval: 5000; onTriggered: card.justSent = false }
    readonly property string when: F.ago(post.ms || now, now) + (post.edited ? " · edited" : "")

    implicitHeight: collapsed ? mutedRow.implicitHeight + 2 * Tokens.space.sm : body.implicitHeight + 2 * Tokens.space.lg
    radius: Tokens.radii.card
    color: collapsed ? "transparent" : Tokens.t.card
    border.width: 1
    border.color: Tokens.t.bd

    activeFocusOnTab: true
    Keys.onPressed: function (e) { if (!collapsed && !unsent && e.key === Qt.Key_R) { card.reply(); e.accepted = true } }
    Accessible.role: Accessible.ListItem
    Accessible.name: collapsed ? reason
        : "Post by " + (mine && anonymous ? "Anonymous" : F.authorLabel(post.author)) + ", " + when + (mine ? (anonymous ? ", yours on this device" : ", yours") : "") + (pending ? ", " + pending.label : "")
    Accessible.description: F.clip(post.text, 140)

    RowLayout {
        id: mutedRow
        visible: card.collapsed
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: Tokens.space.lg }
        Text { text: card.reason; color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small; Layout.fillWidth: true; elide: Text.ElideRight }
        FrameButton { visible: F.canReveal(card.post); text: "Show"; kind: "ghost"; onClicked: card.revealed = true }
        FrameButton { objectName: "unmute"; visible: card.canUnmute; text: "Unmute"; kind: "ghost"; onClicked: card.unmute() }
    }

    ColumnLayout {
        id: body
        visible: !card.collapsed
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: Tokens.space.lg }
        spacing: Tokens.space.sm

        RowLayout {
            Layout.fillWidth: true
            spacing: Tokens.space.sm
            IdentityBadge { author: card.post.author; mine: card.mine }
            Text {
                text: "·  " + card.when
                color: Tokens.t.ph
                font.pixelSize: Tokens.sizes.small
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
            Text { visible: card.mine && !card.anonymous; text: "You"; color: Tokens.t.accent; font.pixelSize: Tokens.sizes.cap; font.weight: Font.Medium }
            StoneSettle { visible: F.inFlight(card.post.state); Layout.alignment: Qt.AlignVCenter }
            StatusChip { info: card.pending }
            StatusChip { objectName: "sentChip"; visible: (card.justSent || opacity > 0) && !card.pending; info: F.outboxState("sent"); opacity: card.justSent ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: Tokens.motion.slow; easing.type: Tokens.motion.ease } } }
        }
        Text {
            objectName: "postNote"
            readonly property bool on: card.justSent || card.post.state === "mining"
            visible: on || opacity > 0
            opacity: on ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Tokens.motion.slow; easing.type: Tokens.motion.ease } }
            Layout.fillWidth: true
            text: card.justSent ? W.live : W.preparing
            color: card.justSent ? Tokens.t.ok.fg : Tokens.t.muted
            font.pixelSize: Tokens.sizes.small
            wrapMode: Text.Wrap
        }
        Text {
            visible: card.reason !== "" || card.contextLine !== ""
            Layout.fillWidth: true
            text: card.reason !== "" ? card.reason : card.contextLine
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.small
            font.italic: true
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
        }
        TextEdit {
            Layout.fillWidth: true
            Layout.maximumWidth: Tokens.px(68 * 8.6)     // about 68 characters
            readOnly: true
            selectByMouse: true
            text: card.post.text || ""
            textFormat: TextEdit.PlainText
            wrapMode: TextEdit.Wrap
            color: Tokens.t.fg
            selectedTextColor: Tokens.t.onPrimary
            selectionColor: Tokens.t.primary
            font.pixelSize: Tokens.sizes.body
            Accessible.role: Accessible.StaticText
            Accessible.name: text
        }
        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: -Tokens.space.xs
            spacing: Tokens.space.xs
            FrameButton { visible: !card.unsent; text: "Reply"; kind: "ghost"; onClicked: card.reply() }
            FrameButton { visible: card.unsent ? F.draftable(card.entry) : card.mine && !card.anonymous; text: "Edit"; kind: "ghost"; onClicked: card.edit() }
            FrameButton { visible: card.mine && !card.anonymous && !card.unsent; text: "Retract"; kind: "ghost"; onClicked: card.retract() }
            FrameButton { visible: !card.mine && !!(card.post.author && card.post.author.key) && !card.canUnmute; text: "Mute"; kind: "ghost"; onClicked: card.mute() }
            FrameButton { visible: card.canUnmute; text: "Unmute"; kind: "ghost"; onClicked: card.unmute() }
            Item { Layout.fillWidth: true }
        }
    }
    Rectangle {
        visible: card.activeFocus
        anchors.fill: parent; anchors.margins: -4
        radius: Tokens.radii.card + 2
        color: "transparent"
        border.width: 2
        border.color: Tokens.t.focus
    }
}
