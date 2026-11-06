// Smoke test: run `scripts/qmltest.sh` (qmltestrunner, offscreen). Loads the Tokens singleton through its qmldir.
import QtQuick
import QtTest
import "../src/theme"
import "../src/js/Format.js" as F

TestCase {
    name: "foundation"
    function test_tokens() {
        Tokens.scheme = "dark"
        compare(Tokens.t.page.toString().toLowerCase(), "#121218")
        Tokens.scheme = "light"
        compare(Tokens.t.page.toString().toLowerCase(), "#f6f3ec")
        compare(Tokens.px(14), Tokens.baseSize)
        Tokens.reduceMotion = true
        compare(Tokens.motion.base, 0)
        Tokens.reduceMotion = false
        compare(Tokens.motion.base, 160)
        verify(Qt.fontFamilies().indexOf(Tokens.serif) >= 0 || Tokens.serif === "Georgia")
    }
    function test_format() {
        compare(F.plural(1, "reply", "replies"), "1 reply")
        compare(F.plural(12, "reply", "replies"), "12 replies")
        compare(F.ago(1000000 - 5 * 60000, 1000000), "5 min ago")
        compare(F.ago(1000000, 1000000), "just now")
        compare(F.short("3fa2c1d0", 4), "3fa2…")
        compare(F.authorMode({ kind: "alias", key: "ab" }), "aliasUid")
        compare(F.outboxState({ state: "failed", refused: true }).label, "Refused")
        compare(F.outboxState("mining").hue, "lapis")
        compare(F.outboxState("nonsense"), null)
        compare(F.errorText({ ok: false, error: { code: "invalid", message: "title empty" } }), "Check what you typed: title empty")
        compare(F.errorText({ ok: true }), "")
    }
}
