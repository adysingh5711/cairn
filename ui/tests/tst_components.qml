// StatusChip and FrameButton states. Run with scripts/qmltest.sh.
import QtQuick
import QtTest
import "../src/components"
import "../src/theme"
import "../src/js/Format.js" as F

TestCase {
    name: "components"
    width: 400; height: 200
    when: windowShown

    Component { id: chipC; StatusChip {} }
    Component { id: btnC; FrameButton { text: "Post" } }

    function hex(c) { return c.toString().toLowerCase() }

    function test_chip_uses_state_word_icon_and_hue() {
        var c = createTemporaryObject(chipC, this, { info: F.outboxState("sending") })
        compare(c.shownLabel, "Sending")
        compare(c.shownIcon, "send")
        compare(c.Accessible.name, "Status: Sending")
        compare(hex(c.color), hex(Tokens.t.lapis.bg))
        c.info = F.outboxState({ state: "failed", refused: true })
        compare(c.shownLabel, "Refused")
        compare(hex(c.color), hex(Tokens.t.danger.bg))
        verify(c.width > 0)
    }
    function test_chip_hidden_without_word() {
        var c = createTemporaryObject(chipC, this, { info: F.outboxState("nonsense") })
        verify(!c.visible)
    }

    function test_button_kinds_and_disabled() {
        var b = createTemporaryObject(btnC, this, { kind: "primary" })
        verify(b.solid)
        compare(hex(b.fill), hex(Tokens.t.primary))
        compare(hex(b.ink), hex(Tokens.t.onPrimary))
        b.enabled = false
        verify(!b.solid)
        compare(hex(b.ink), hex(Tokens.t.disabled))
        b.enabled = true
        b.kind = "ghost"
        compare(hex(b.fill), "#00000000")
        b.kind = "secondary"
        compare(hex(b.fill), hex(Tokens.t.btn))
        compare(b.Accessible.name, "Post")
    }
    function test_button_click_and_focus_ring() {
        var b = createTemporaryObject(btnC, this)
        var n = 0
        b.clicked.connect(function () { n++ })
        b.forceActiveFocus()
        verify(b.activeFocus)
        keyClick(Qt.Key_Space)
        compare(n, 1)
        b.enabled = false
        mouseClick(b)
        compare(n, 1)
    }
}
