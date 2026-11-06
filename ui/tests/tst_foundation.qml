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
        // never below the design: body 14, chips 12, at Basecamp's 13 pt base or any smaller one
        verify(Tokens.px(14) >= 14 && Tokens.sizes.body >= 13 && Tokens.sizes.cap >= 12)
        compare(Tokens.px(14), 14 * Math.max(1, Tokens.baseSize / 13))
        Tokens.reduceMotion = true
        compare(Tokens.motion.base, 0)
        Tokens.reduceMotion = false
        compare(Tokens.motion.base, 160)
        verify(Qt.fontFamilies().indexOf(Tokens.serif) >= 0 || Tokens.serif === "Georgia")
    }
    // The helpers hold no regular expressions (they can trap under Basecamp's hardened runtime).
    function test_format_without_regex() {
        compare(F.ago(1000000, 1000000 + 4000), "just now")
        compare(F.ago(1000000, 1000000 + 5000), "5 s ago")
        compare(F.ago(0, 40 * 86400000), "on 1970-01-01")
        compare(F.clip("  a \n\t b   c  ", 50), "a b c")
        compare(F.clip("one two three", 4), "one…") // no space left before the ellipsis
        compare(F.clip("one two three", 7), "one two…")
        compare(F.clip("", 5), "")
        compare(F.policyHint("time:3"), "New key every 3 days")
        compare(F.policyHint("time:"), "")
        compare(F.policyHint("time:3x"), "")
        compare(F.policyLabel("time:30"), "Every 30 days")
        compare(F.policyLabel("time:x"), "Unknown")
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
        compare(F.pendingInfo({ state: "failed", refused: true }).label, "Refused")
        compare(F.pendingInfo("failed").label, "Failed")
        verify(F.unsent("failed") && F.unsent("mining") && !F.unsent("sent") && !F.unsent(null))
        compare(F.entryFor([{ id: "a", key: "k" }], "a").key, "k"); compare(F.entryFor([], "a"), null); compare(F.entryFor(null, "a"), null)
        verify(F.draftable({ state: "failed", kind: "reply" }) && !F.draftable({ state: "sending", kind: "reply" }) && !F.draftable({ state: "failed", kind: "board" }))
        compare(F.errorText({ ok: false, error: { code: "invalid", message: "title empty" } }), "Check what you typed: title empty")
        compare(F.errorText({ ok: true }), "")
    }
}
