// New thread / reply composer (spec 6 Composer). Posts with the chosen mode, autosaves a draft, never drops the text on an error.
// kind "thread" has a title, "reply" does not. draftId (from outbox_edit) opens that draft as an edit. After a post the core answers
// {local_id, state:"mining"}: posted(result) fires, the fields clear, and the page shows the pending post in place.
import QtQuick
import QtQuick.Layouts
import "../theme"
import "../js/Core.js" as Core
import "../js/Format.js" as F
import "../js/Words.js" as W

ColumnLayout {
    id: cp
    property var store: null                      // Store: bridge, accounts, drafts
    property string kind: "thread"                // thread | reply
    property string board: ""
    property string thread: ""                    // reply only
    property string replyTo: ""                    // reply only, "" = the root post
    property string heading: ""
    property string notice: ""                    // why the text came back (Refused), shown above the fields
    property string draftId: ""                   // set by Edit from the Outbox
    property bool autofocus: true
    property alias title: titleField.text
    property alias text: body.text
    property alias picker: picker
    property string error: ""
    property string draftNote: ""
    property bool posting: false
    signal posted(var result)
    signal cancelled()

    readonly property int maxText: 6000
    readonly property int maxTitle: 200
    readonly property int textBytes: F.utf8len(text)
    readonly property int titleBytes: F.utf8len(title.trim())
    readonly property bool isThread: kind === "thread"
    // Why Post is off, in words ("" when it can go).
    readonly property string blocker: picker.account === null ? "Create an account first, then you can post."
        : isThread && titleBytes === 0 ? "Give the thread a title."
        : isThread && titleBytes > maxTitle ? "The title is " + (titleBytes - maxTitle) + " bytes over the " + maxTitle + " byte limit."
        : text.trim() === "" ? "Write something to post."
        : textBytes > maxText ? "The text is " + (textBytes - maxText) + " bytes over the " + maxText + " byte limit."
        : picker.problem

    property string draftKey: ""
    property bool touched: false
    property bool restored: false
    property bool loading: false
    readonly property string prefix: "d:" + kind + ":" + F.short(board, 12) + ":" + F.short(thread, 12) + ":" + F.short(replyTo, 12) + ":"

    spacing: Tokens.space.md
    function ensureKey() { if (draftKey === "") draftKey = draftId !== "" ? draftId : prefix + Date.now(); return draftKey }
    function bridge() { return store ? store.bridge : null }
    function focusFirst() { (isThread && title === "" ? titleField : body).forceActiveFocus() }

    // Put a saved draft back once the Store has fetched them (never over what the user already typed).
    function restore() {
        var ds = store ? store.drafts : null
        if (restored || touched || !ds) return
        var d = ds.find(function (x) { return draftId !== "" ? x.key === draftId : x.key.indexOf(prefix) === 0 })
        restored = true
        if (!d) return
        loading = true
        draftKey = d.key; title = d.title || ""; text = d.text || ""
        loading = false
        draftNote = "Draft restored"
    }
    Connections { target: cp.store; function onDraftsChanged() { cp.restore() } }
    // The last mode of each board comes back from the saved preferences (once, when they arrive) and goes back there when it changes.
    property bool modesSeeded: false
    property bool ready: false                    // false at start-up and while seeding: the picker's own values are not a choice
    function seedModes() {
        var saved = store && store.prefs ? store.prefs.last_modes || {} : null
        if (modesSeeded || !saved) return
        modesSeeded = true
        var r = ready; ready = false
        picker.seed(saved); ready = r
    }
    Connections { target: cp.store; function onPrefsChanged() { cp.seedModes() } }
    Component.onCompleted: { restore(); seedModes(); ready = true; if (autofocus) focusFirst() }
    function edited() { if (!loading) { touched = true; error = ""; saver.restart() } }
    onTitleChanged: edited()
    onTextChanged: edited()

    Timer {
        id: saver
        interval: 800
        onTriggered: {
            if ((cp.text.trim() === "" && cp.title.trim() === "") || cp.posting) return
            Core.draftSave(cp.bridge(), cp.ensureKey(), cp.title.trim(), cp.text, function (r) {
                cp.draftNote = r && r.ok === true ? "Draft saved" : "Draft not saved: " + (F.errorText(r) || "no answer from the core")
            })
        }
    }

    function clear() {
        saver.stop()
        loading = true
        title = ""; text = ""
        loading = false
        draftKey = ""; touched = false; restored = true; draftNote = ""
    }
    function post() {
        if (blocker !== "" || posting) return
        posting = true; error = ""
        saver.stop()
        var done = function (r) {
            posting = false
            if (r && r.ok === true) { cp.clear(); cp.posted(r) }
            else error = F.errorText(r) || "Could not post. Your text is kept, try again."
        }
        var acct = picker.account.id, who = picker.who, key = ensureKey()
        if (isThread) Core.threadCreate(bridge(), acct, board, title.trim(), text, who, key, done)
        else Core.replyCreate(bridge(), acct, board, thread, replyTo, text, who, key, done)
    }

    Keys.onEscapePressed: cancelled()
    Text {
        visible: cp.heading !== ""
        text: cp.heading
        color: Tokens.t.fg
        font.family: Tokens.serif
        font.pixelSize: Tokens.sizes.h3
        font.weight: Font.DemiBold
        Layout.fillWidth: true
        elide: Text.ElideRight
        Accessible.role: Accessible.Heading
    }
    Banner { visible: cp.notice !== ""; Layout.fillWidth: true; kind: "danger"; text: cp.notice }
    FrameField {
        id: titleField
        visible: cp.isThread
        Layout.fillWidth: true
        label: "Title"
        counter: true
        maximumLength: 1000
        countText: cp.titleBytes + "/" + cp.maxTitle
        countOver: cp.titleBytes > cp.maxTitle
        onAccepted: body.forceActiveFocus()
        field.Keys.onPressed: function (e) {
            if ((e.key === Qt.Key_Return || e.key === Qt.Key_Enter) && (e.modifiers & Qt.ControlModifier)) { cp.post(); e.accepted = true }
        }
    }
    FrameArea {
        id: body
        Layout.fillWidth: true
        label: cp.isThread ? "Text" : "Your reply"
        maximumLength: 100000                       // the byte cap is checked and explained, not silently cut
        minHeight: cp.isThread ? 160 : 96
        countText: cp.textBytes + "/" + cp.maxText
        countOver: cp.textBytes > cp.maxText
        onSubmitted: cp.post()
    }
    ModePicker {
        id: picker
        Layout.fillWidth: true
        bridge: cp.bridge()
        accounts: cp.store && cp.store.accounts ? cp.store.accounts : []
        board: cp.board
        onModeChosen: function (b, mode) {
            if (b !== "" && cp.store && cp.ready && cp.store.prefs && (cp.store.prefs.last_modes || {})[b] !== mode) cp.store.setPref({ last_modes: ({ [b]: mode }) })
        }
    }
    Text {
        objectName: "preparingHint"
        Layout.fillWidth: true
        text: W.preparingAhead
        color: Tokens.t.ph
        font.pixelSize: Tokens.sizes.small
        wrapMode: Text.Wrap
    }
    Banner { visible: cp.error !== ""; Layout.fillWidth: true; kind: "danger"; text: cp.error }
    RowLayout {
        Layout.fillWidth: true
        spacing: Tokens.space.md
        Text {
            text: cp.draftNote
            visible: text !== ""
            color: Tokens.t.ph
            font.pixelSize: Tokens.sizes.small
            Accessible.role: Accessible.StaticText
        }
        Text {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignRight
            text: cp.blocker !== "" ? cp.blocker : (Qt.platform.os === "osx" ? "Cmd" : "Ctrl") + "+Enter to post"
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.small
            wrapMode: Text.Wrap
        }
        FrameButton { text: "Cancel"; kind: "ghost"; onClicked: cp.cancelled() }
        FrameButton {
            id: postBtn
            text: cp.posting ? "Posting" : "Post"
            kind: "primary"
            enabled: cp.blocker === "" && !cp.posting
            Accessible.description: cp.blocker
            onClicked: cp.post()
        }
    }
}
