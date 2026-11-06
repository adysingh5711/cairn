// The Composer in a modal (spec 6 Composer): New thread, or a reply (kind "reply" with thread and replyTo, "" = the root post).
// Posted or Cancel (or Esc) closes it. The Composer keeps its draft when it is cancelled.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import "../components"
import "../theme"

Popup {
    id: dlg
    property var store: null
    property string kind: "thread"
    property string board: ""
    property string thread: ""
    property string replyTo: ""
    property string heading: ""
    property string notice: ""
    property string draftId: ""
    property alias composer: cp
    signal posted(var result)

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    padding: Tokens.space.xl
    width: Math.min(640, (parent ? parent.width : 640) - 2 * Tokens.space.xl)
    height: Math.min(implicitHeight, (parent ? parent.height : 800) - 2 * Tokens.space.xl)
    closePolicy: Popup.CloseOnEscape
    onOpened: cp.focusFirst()

    Overlay.modal: Rectangle { color: Tokens.t.scrim }
    background: Rectangle { radius: Tokens.radii.dialog; color: Tokens.t.card; border.width: 1; border.color: Tokens.t.bd }
    enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Tokens.motion.base; easing.type: Tokens.motion.ease } }
    exit: Transition { NumberAnimation { property: "opacity"; to: 0; duration: Tokens.motion.fast; easing.type: Tokens.motion.ease } }

    contentItem: Flickable {
        clip: true
        contentWidth: width
        contentHeight: cp.implicitHeight
        implicitHeight: cp.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        Composer {
            id: cp
            width: parent.width
            store: dlg.store
            kind: dlg.kind
            board: dlg.board
            thread: dlg.thread
            replyTo: dlg.replyTo
            heading: dlg.heading
            notice: dlg.notice
            draftId: dlg.draftId
            autofocus: false
            onPosted: function (r) { dlg.posted(r); dlg.close() }
            onCancelled: dlg.close()
        }
    }
}
