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
    readonly property var one: [accts[0]]
    QtObject { id: two; property var accounts: win.accts; property var drafts: [] }
    QtObject { id: single; property var accounts: win.one; property var drafts: [] }
    QtObject { id: none; property var accounts: []; property var drafts: [] }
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
            store: none; board: "b8"; heading: "New thread in Rust help"
            Component.onCompleted: { title = "No account"; text = "Cannot post yet." }
        }
    }
    Timer {
        interval: 600; running: true
        onTriggered: win.contentItem.grabToImage(function (r) { r.saveToFile(win.args[1]); Qt.quit() })
    }
}
