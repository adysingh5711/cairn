// TEMPORARY, not shipped: every motif on one sheet, for review. Run by scripts/ui-shots.sh: qml MotifGallery.qml -- dark|light <out.png>
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "../src/components"
import "../src/theme"

Window {
    id: win
    width: 920; height: 640; visible: true
    readonly property var args: Qt.application.arguments.slice(Qt.application.arguments.indexOf("--") + 1)
    color: Tokens.t.page
    Component.onCompleted: Tokens.scheme = args[0] === "light" ? "light" : "dark"

    component Label: Text { color: Tokens.t.muted; font.pixelSize: Tokens.sizes.small }

    Rectangle { anchors.fill: parent; color: Tokens.t.page }   // grabToImage skips the window colour
    MotifLattice { anchors.fill: parent }
    ColumnLayout {
        id: sheet
        anchors { fill: parent; margins: Tokens.space.xl }
        spacing: Tokens.space.xl

        RowLayout {
            spacing: Tokens.space.x3
            ColumnLayout { Label { text: "Cairn 120" } MotifCairn { size: 120; Layout.alignment: Qt.AlignHCenter } }
            ColumnLayout { Label { text: "Cairn 64 open" } MotifCairn { size: 64; open: true; Layout.alignment: Qt.AlignHCenter } }
            ColumnLayout { Label { text: "Cairn 20, 1 to 5" }
                RowLayout { Repeater { model: 5; MotifCairn { required property int index; size: 20; count: index + 1; Layout.alignment: Qt.AlignBottom } } } }
            ColumnLayout { Label { text: "Settle" } StoneSettle { Layout.topMargin: Tokens.space.lg } }
        }
        ColumnLayout {
            spacing: Tokens.space.md
            Label { text: "Author stone: uid, alias, alias + uid, anonymous" }
            Repeater {
                model: [["uid", "uid 3fa2…"], ["alias", "Mira"], ["aliasUid", "Mira (3fa2…)"], ["anon", "Anonymous"]]
                RowLayout {
                    required property var modelData
                    spacing: Tokens.space.sm
                    StoneGlyph { kind: parent.modelData[0] }
                    Text { text: parent.modelData[1]; color: Tokens.t.fg; font.pixelSize: Tokens.sizes.body }
                }
            }
        }
        MotifRule { Layout.fillWidth: true }
        MotifPlaque {
            Layout.alignment: Qt.AlignHCenter
            Text { text: "General"; color: Tokens.t.fg; font.family: Tokens.serif; font.pixelSize: Tokens.sizes.h2 }
        }
        Item { Layout.fillHeight: true }
    }
    Timer {
        interval: 400; running: true
        onTriggered: win.contentItem.grabToImage(function (r) { r.saveToFile(win.args[1]); Qt.quit() })
    }
}
