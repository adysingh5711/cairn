// TEMPORARY, not shipped: the composer in every mode and error state, for review.
// Run by scripts/ui-shots.sh: qml ComposerGallery.qml -- dark|light <out.png>
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../src/components"
import "../src/theme"

Window {
    id: win
    width: 1480; height: grid.implicitHeight + 2 * Tokens.space.xl; visible: true
    readonly property var args: Qt.application.arguments.slice(Qt.application.arguments.indexOf("--") + 1)
    color: Tokens.t.page
    Component.onCompleted: Tokens.scheme = args[0] === "light" ? "light" : "dark"

    readonly property var accts: [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board" },
                                  { id: "77b0e9c4a1d2f300", name: "Work", policy: "time:7" }]
    readonly property var never: ({ id: "a1b2c3d4e5f60718", name: "Personal", policy: "never" })
    readonly property var perThread: ({ id: "c0ffee0123456789", name: "Personal", policy: "per_thread" })
    readonly property var one: [accts[0]]
    // The fake core answers identity_preview, so the key and the note under "Post as" are the real kind (policy -> note).
    FakeCore { id: core; accounts: [win.accts[0], win.accts[1], win.never, win.perThread] }
    QtObject { id: two; property var bridge: core; property var accounts: win.accts; property var drafts: []; property var prefs: null; function setPref(p) {} }
    QtObject { id: single; property var bridge: core; property var accounts: win.one; property var drafts: []; property var prefs: null; function setPref(p) {} }
    QtObject { id: none; property var bridge: core; property var accounts: []; property var drafts: []; property var prefs: null; function setPref(p) {} }
    QtObject { id: forever; property var bridge: core; property var accounts: [win.never]; property var drafts: []; property var prefs: null; function setPref(p) {} }
    QtObject { id: perThreadStore; property var bridge: core; property var accounts: [win.perThread]; property var drafts: []; property var prefs: null; function setPref(p) {} }
    readonly property string bulk: "Das Schlüsselmaterial dreht sich pro Brett. ".repeat(150)

    Rectangle { anchors.fill: parent; color: Tokens.t.page }
    GridLayout {
        id: grid
        columns: 2
        x: Tokens.space.xl; y: Tokens.space.xl
        width: parent.width - 2 * Tokens.space.xl
        columnSpacing: Tokens.space.xl; rowSpacing: Tokens.space.xl
        Composer {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; autofocus: false
            store: single; board: "b1"; heading: "New thread in Rust help"
        }
        Composer {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; autofocus: false
            store: two; board: "b2"; heading: "New thread in Rust help"
            Component.onCompleted: {
                title = "How do I rotate keys?"; text = "I set per-board, but my old posts still show the previous key."
                picker.mode = "alias"; picker.aliasName = "Mira"; picker.showUid = true; draftNote = "Draft saved"
            }
        }
        Composer {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; autofocus: false
            store: two; board: "b3"; heading: "New thread in Rust help"
            Component.onCompleted: { title = "A question"; text = "Asked without a name."; picker.mode = "anonymous" }
        }
        Composer {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; autofocus: false
            store: single; board: "b4"; kind: "reply"; thread: "t1"; heading: "Replying to uid 9c01…"
            Component.onCompleted: { text = "Thanks, that explains it."; picker.mode = "alias"; picker.aliasName = "" }
        }
        Composer {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; autofocus: false
            store: single; board: "b5"; kind: "reply"; thread: "t1"; heading: "Replying to Mira (3fa2…)"
            Component.onCompleted: { text = "Still here when the core said no."; error = "Cairn is busy, try again in a moment" }
        }
        Composer {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; autofocus: false
            store: single; board: "b6"; heading: "New thread in Rust help"
            Component.onCompleted: { title = "Too long"; text = win.bulk; picker.mode = "alias"; picker.aliasName = "Ünïcödé ".repeat(8) }
        }
        Composer {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; autofocus: false
            store: single; board: "b7"; draftId: "p1"; heading: "Edit and send again"
            notice: "This board refused the post: text too long for this board. Edit and send again."
            Component.onCompleted: { title = "Per-board keys"; text = "The text that came back from the Outbox." }
        }
        Composer {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; autofocus: false
            store: forever; board: "b9"; heading: "As you, one key everywhere"
            Component.onCompleted: { title = "Same key on every board"; text = "Readers can link this to my other boards." }
        }
        Composer {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; autofocus: false
            store: perThreadStore; board: "b10"; heading: "As you, a key for each thread"
            Component.onCompleted: { title = "New key per thread"; text = "Each thread gets its own key." }
        }
        Composer {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; autofocus: false
            store: two; board: "b11"; heading: "A name with a key, key changes every 7 days"
            Component.onCompleted: {
                title = "Name and key"; text = "Mira, with a key that rotates."
                picker.accountId = "77b0e9c4a1d2f300"; picker.mode = "alias"; picker.aliasName = "Mira"; picker.showUid = true
            }
        }
        Composer {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; autofocus: false
            store: none; board: "b8"; heading: "New thread in Rust help"
            Component.onCompleted: { title = "No account"; text = "Cannot post yet." }
        }
    }
    Timer {
        interval: 600; running: true
        onTriggered: win.contentItem.grabToImage(function (r) { r.saveToFile(win.args[1]); Qt.quit() })
    }
}
