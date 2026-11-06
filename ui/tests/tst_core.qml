// The Core.js wrappers added for unmute, discard, preferences and identity preview: right method, right arguments.
import QtQuick
import QtTest
import "../src/js/Core.js" as Core

TestCase {
    name: "core"
    FakeCore { id: fake }

    function init() { fake.calls = [] }

    function test_wrappers_send_the_core_method_and_arguments() {
        var got = []
        var keep = function (r) { got.push(r) }
        Core.unmute(fake, "k1", keep)
        Core.mutesList(fake, keep)
        Core.outboxDiscard(fake, "d1", keep)
        Core.prefsGet(fake, keep)
        Core.prefsSet(fake, { theme: "dark" }, keep)
        Core.identityPreview(fake, "a1", "", { mode: "alias", name: "Moss", show_uid: true }, keep)
        Core.identityPreview(fake, "a1", "b1", "anonymous", keep)
        Core.markRead(fake, "thread", "t1", keep)
        Core.search(fake, "cairn", "", keep)
        Core.search(fake, "cairn", "b1", keep)
        compare(fake.calls.map(function (c) { return c.method }).join(" "), "unmute mutes_list outbox_discard prefs_get prefs_set identity_preview identity_preview mark_read search search")
        compare(fake.calls[4].args[0], "{\"theme\":\"dark\"}")
        compare(fake.calls[5].args[1], "")
        compare(JSON.parse(fake.calls[5].args[2]).name, "Moss")
        compare(fake.calls[6].args[2], "anonymous")
        compare(fake.calls[7].args.join(","), "thread,t1")
        compare(fake.calls[8].args.join(","), "cairn,")
        compare(fake.calls[9].args.join(","), "cairn,b1")
        compare(got.length, 10)
        compare(got[8].results.length, 0)
        compare(got[3].prefs.theme, "system")
        compare(got[4].prefs.theme, "dark")
        compare(got[6].note_key, "anonymous")
    }
}
