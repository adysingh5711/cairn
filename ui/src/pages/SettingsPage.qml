// Settings (spec 6 Settings), only what exists: theme and reduce motion (the UI, this session), the network preset (read-only:
// it is fixed at build time) and an App lock row that is not built yet. The core has no setting for hiding moderated or
// anonymous posts (each one collapses with [Show] in the lists), and no way to save UI settings, so those are left out.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "../components"
import "../theme"

Item {
    id: pg
    required property var store
    readonly property real colWidth: Math.min(Tokens.size.column, width)
    readonly property string preset: store.network && store.network.preset ? store.network.preset : "logos.dev"
    readonly property var themes: [{ id: "system", label: "Same as the system" }, { id: "light", label: "Light" }, { id: "dark", label: "Dark" }]
    property alias reduceBox: reduce
    focus: true

    // One group: a lozenge rule above (spec: one per visible region), then rows with the label left and the control right.
    component Group: ColumnLayout {
        property string title: ""
        Layout.fillWidth: true
        spacing: Tokens.space.md
        MotifRule { Layout.fillWidth: true; Layout.topMargin: Tokens.space.sm }
        Text {
            text: parent.title
            color: Tokens.t.muted
            font.pixelSize: Tokens.sizes.cap
            font.weight: Font.Medium
            font.capitalization: Font.SmallCaps
            font.letterSpacing: 1.2
            Accessible.role: Accessible.Heading
        }
    }
    component Line: RowLayout {
        id: ln
        property string label: ""
        default property alias controls: slot.data
        Layout.fillWidth: true
        spacing: Tokens.space.xl
        Text { text: ln.label; Layout.preferredWidth: 200; Layout.alignment: Qt.AlignTop; Layout.topMargin: 6; color: Tokens.t.fg; font.pixelSize: Tokens.sizes.body }
        ColumnLayout {
            id: slot
            Layout.fillWidth: true
            spacing: Tokens.space.xs
        }
    }
    component Note: Text {
        Layout.fillWidth: true
        color: Tokens.t.ph
        font.pixelSize: Tokens.sizes.small
        wrapMode: Text.Wrap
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
                text: "Settings"
                color: Tokens.t.fg
                font.family: Tokens.serif
                font.pixelSize: Tokens.sizes.h2
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
            }

            Group {
                title: "Appearance"
                Line {
                    label: "Theme"
                    Repeater {
                        model: pg.themes
                        FrameRadio {
                            required property var modelData
                            objectName: "theme:" + modelData.id
                            text: modelData.label
                            checked: Tokens.scheme === modelData.id
                            onClicked: Tokens.scheme = modelData.id
                        }
                    }
                }
                Line {
                    label: "Motion"
                    CheckBox {
                        id: reduce
                        objectName: "reduceMotion"
                        text: "Reduce motion"
                        checked: Tokens.reduceMotion
                        onToggled: Tokens.reduceMotion = checked
                        font.pixelSize: Tokens.sizes.body
                        spacing: Tokens.space.sm
                        focusPolicy: Qt.StrongFocus
                        implicitHeight: Tokens.size.hit
                        indicator: Rectangle {
                            implicitWidth: 18; implicitHeight: 18
                            x: 2; y: (reduce.height - height) / 2
                            radius: Tokens.radii.chip
                            color: reduce.checked ? Tokens.t.accent : "transparent"
                            border.width: reduce.visualFocus ? 2 : 1
                            border.color: reduce.visualFocus ? Tokens.t.focus : Tokens.t.ctlBd
                            Icon { visible: reduce.checked; anchors.centerIn: parent; name: "check"; size: 14; color: Tokens.t.page }
                        }
                        contentItem: Text { leftPadding: reduce.indicator.width + reduce.spacing + 4; text: reduce.text; font: reduce.font; color: Tokens.t.fg; verticalAlignment: Text.AlignVCenter }
                    }
                    Note { text: "Stops movement everywhere: page changes, fades and the loading stones. Cairn cannot read this from your system, so set it here." }
                    Note { text: "These choices last until you close Cairn." }
                }
            }

            Group {
                title: "Network"
                Line {
                    label: "Network"
                    Text { objectName: "preset"; text: pg.preset; color: Tokens.t.fg; font.family: Tokens.mono; font.pixelSize: Tokens.sizes.body }
                    Note { text: "Shown for information. Changing the network needs a new build of Cairn." }
                }
            }

            Group {
                title: "Security"
                Line {
                    label: "App lock"
                    FrameButton { objectName: "appLock"; text: "Lock Cairn with a password"; iconName: "lock"; enabled: false; Layout.alignment: Qt.AlignLeft }
                    Note { text: "Coming soon. For now, protect your accounts with a backup from the Accounts page." }
                }
            }
        }
    }
}
