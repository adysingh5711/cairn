// Each motif instantiates, has sane implicit sizes, and StoneSettle stops under Reduce motion. Run with scripts/qmltest.sh.
import QtQuick
import QtTest
import "../src/components"
import "../src/theme"

TestCase {
    name: "motifs"
    width: 400; height: 300
    visible: true       // TestCase is hidden by default; StoneSettle only runs while visible
    when: windowShown

    Component { id: cairnC; MotifCairn {} }
    Component { id: glyphC; StoneGlyph {} }
    Component { id: ruleC; MotifRule {} }
    Component { id: plaqueC; MotifPlaque { Text { text: "General" } } }
    Component { id: latticeC; MotifLattice {} }
    Component { id: settleC; StoneSettle {} }

    function cleanup() { Tokens.reduceMotion = false }

    function test_cairn_scales_and_counts() {
        var c = createTemporaryObject(cairnC, this, { size: 64 })
        compare(c.implicitWidth, 64)
        verify(c.implicitHeight > 40 && c.implicitHeight < 64)
        c.size = 120
        compare(c.implicitWidth, 120)
        var h4 = c.implicitHeight
        c.count = 1
        verify(c.implicitHeight < h4)
        c.count = 9      // clamped to 5
        compare(c.n, 5)
        c.open = true
        verify(c.open)
        verify(c.Accessible.ignored)
    }
    function test_glyph_kinds() {
        var g = createTemporaryObject(glyphC, this)
        compare(g.implicitWidth, 12)
        compare(g.implicitHeight, 12)
        var kinds = ["uid", "alias", "aliasUid", "anon"], hollow = [false, true, true, true]
        for (var i = 0; i < kinds.length; i++) { g.kind = kinds[i]; compare(g.hollow, hollow[i], kinds[i]) }
        verify(g.Accessible.ignored)
    }
    function test_rule_plaque_lattice_sizes() {
        var r = createTemporaryObject(ruleC, this, { width: 200 })
        compare(r.implicitHeight, 6)
        compare(r.arm, (200 - 6) / 2 - 24)
        var p = createTemporaryObject(plaqueC, this)
        verify(p.implicitWidth > 2 * p.inset)
        verify(p.implicitHeight > 2 * p.inset)
        var l = createTemporaryObject(latticeC, this)
        compare(l.cell, 48)
        verify(l.implicitWidth > 0 && l.implicitHeight > 0)
        verify(r.Accessible.ignored && p.Accessible.ignored && l.Accessible.ignored)
    }
    function test_settle_stops_under_reduce_motion() {
        var s = createTemporaryObject(settleC, this)
        compare(s.implicitWidth, 26)
        compare(s.implicitHeight, 8)
        tryVerify(function () { return s.running })
        Tokens.reduceMotion = true
        tryVerify(function () { return !s.running })
        compare(s.phase, 0)
        Tokens.reduceMotion = false
        tryVerify(function () { return s.running })
        s.visible = false
        tryVerify(function () { return !s.running })
    }
}
