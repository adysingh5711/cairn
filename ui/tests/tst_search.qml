// Search: the 250 ms debounce, one call in flight, snippet emphasis by UTF-16 offsets (emoji and accents), the results page,
// Enter opens the thread at the post, Esc closes, "/" and Ctrl+K focus the field. Run with scripts/qmltest.sh.
pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "../src"
import "../src/js/Format.js" as F

TestCase {
    id: tc
    name: "search"
    width: 1100; height: 700
    visible: true
    when: windowShown

    FakeCore { id: fake }
    ThreadFixtures { id: fx }
    Component { id: mainC; Main { width: 1100; height: 700; autoPoll: false } }
    Component { id: stateC; SearchState { } }

    function hit(kind, text, matches, extra) {
        return Object.assign({ kind: kind, board: "b1", thread: "t1", post: "r2", snippet: { text: text, matches: matches }, author: "Mira", ms: Date.now() - 7200000 }, extra || {})
    }
    function init() {
        fake.calls = []; fake.held = []; fake.holdSearch = false
        fake.boards = [{ id: "b1", name: "Rust help", description: "", threads: 1, created_ms: 1, last_ms: Date.now(), unread: 0 }]
        fake.threads = []; fake.outbox = []; fake.drafts = []
        fake.net = { link: "Ready", connection: "Connected", counters: { received_store: 0 } }
        fake.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board" }]
        fake.threadData = fx.sample()
        fake.searchResults = []
    }
    function searches() { return fake.calls.filter(function (c) { return c.method === "search" }) }
    function find(item, name) {
        if (item.objectName === name) return item
        for (var i = 0; i < item.children.length; i++) { var r = find(item.children[i], name); if (r) return r }
        return null
    }
    function make() {
        var m = createTemporaryObject(mainC, tc, { host: fake })
        m.store.tick()
        return m
    }

    // ---- snippet emphasis ----
    function test_highlight_plain_and_escaped() {
        compare(F.highlight("secret cairn", [[7, 12]]), "secret <b>cairn</b>")
        compare(F.highlight("a <b> & c", [[2, 5]]), "a <b>&lt;b&gt;</b> &amp; c")
        compare(F.highlight("abc", []), "abc")
        compare(F.highlight("abc", [[1, 2]], "#fff"), "a<b><font color=\"#fff\">b</font></b>c")
    }
    function test_highlight_uses_utf16_offsets_with_multibyte_text() {
        // The emoji is 2 UTF-16 units (4 UTF-8 bytes), "é" is 1 unit (2 bytes): the core's offsets count UTF-16 units.
        var text = "café 🪨 cairn pile"
        var s = text.indexOf("cairn")
        compare(s, 8)                                       // c a f é space (2 units) space = 8; a UTF-8 offset would be 11
        compare(F.highlight(text, [[s, s + 5]]), "café 🪨 <b>cairn</b> pile")
        compare(F.highlight(text, [[0, 4]]), "<b>café</b> 🪨 cairn pile")
        compare(F.highlight("🪨🪨 x", [[0, 2], [2, 4]]), "<b>🪨</b><b>🪨</b> x")
    }
    function test_highlight_skips_bad_ranges() {
        compare(F.highlight("abcdef", [[4, 9], [1, 3], [2, 5], [-1, 2], [3, 3]]), "a<b>bc</b>d<b>ef</b>")
        compare(F.highlight("abc", [[5, 7]]), "abc")
    }

    // ---- state: debounce and in-flight ----
    function test_debounce_sends_one_call_after_the_last_key() {
        var s = createTemporaryObject(stateC, tc, { bridge: fake })
        s.query = "c"; wait(100); s.query = "ca"; wait(100); s.query = "cai"
        verify(s.searching)
        compare(searches().length, 0)
        wait(150)
        compare(searches().length, 0)                      // 250 ms have not passed since the last key
        tryVerify(function () { return searches().length === 1 })
        compare(searches()[0].args, ["cai", ""])
        verify(s.done && !s.searching)
    }
    function test_never_a_second_call_while_one_is_in_flight() {
        fake.holdSearch = true
        var s = createTemporaryObject(stateC, tc, { bridge: fake, debounceMs: 20 })
        s.query = "ca"
        tryVerify(function () { return searches().length === 1 })
        s.query = "cai"
        wait(120)                                           // the timer fired, the first reply is still out
        compare(searches().length, 1)
        s.query = "cair"
        wait(120)
        compare(searches().length, 1)
        fake.searchResults = [hit("post", "cairn", [[0, 5]])]   // what the second call will be answered with
        fake.held.shift()()                                 // the first reply arrives: it is stale, so the newest query goes out
        tryVerify(function () { return searches().length === 2 })
        compare(searches()[1].args[0], "cair")
        verify(!s.done)                                     // the stale answer was not shown
        tryCompare(fake.held, "length", 1)
        fake.held.shift()()
        verify(s.done)
        compare(s.results.length, 1)
        compare(searches().length, 2)
    }
    function test_clearing_the_query_drops_results_and_sends_nothing() {
        fake.searchResults = [hit("post", "cairn", [[0, 5]])]
        var s = createTemporaryObject(stateC, tc, { bridge: fake, debounceMs: 10 })
        s.query = "cairn"
        tryVerify(function () { return s.done })
        s.clear()
        compare(s.results.length, 0); verify(!s.active); verify(!s.searching)
        wait(60)
        compare(searches().length, 1)
        s.query = "   "
        wait(60)
        compare(searches().length, 1)                       // blanks are not a query
    }
    function test_thread_hits_come_first_and_scope_is_sent() {
        fake.searchResults = [hit("post", "p1", []), hit("thread", "t1", []), hit("post", "p2", [])]
        var s = createTemporaryObject(stateC, tc, { bridge: fake, debounceMs: 10, board: "b1" })
        s.query = "x"
        tryVerify(function () { return s.done })
        compare(s.results.map(function (h) { return h.snippet.text }), ["t1", "p1", "p2"])
        compare(searches()[0].args, ["x", "b1"])
    }
    function test_error_is_a_sentence() {
        var s = createTemporaryObject(stateC, tc, { bridge: null, debounceMs: 10 })
        s.query = "x"
        tryVerify(function () { return s.done })
        verify(s.error !== "")
    }

    // ---- shell ----
    function test_slash_and_ctrl_k_focus_the_field_and_typing_does_not_retrigger() {
        var m = make()
        var f = find(m, "searchField")
        verify(!f.activeFocus)
        keyClick(Qt.Key_Slash)
        verify(f.activeFocus)
        keyClick(Qt.Key_Slash)                              // typed into the field, not a shortcut
        compare(f.text, "/")
        keyClick(Qt.Key_Escape)
        verify(!f.activeFocus); compare(f.text, "")
        keyClick(Qt.Key_K, Qt.ControlModifier)
        verify(f.activeFocus)
    }
    function test_results_page_groups_and_emphasises() {
        fake.searchResults = [hit("post", "see the cairn here", [[8, 13]]), hit("thread", "Cairn basics", [[0, 5]], { post: "t1" })]
        var m = make()
        m.search.debounceMs = 10
        var f = find(m, "searchField")
        keyClick(Qt.Key_Slash)
        keyClick("c"); keyClick("a")
        tryVerify(function () { return m.search.done })
        verify(!m.stack.visible)
        var sp = m.search.results
        compare(sp[0].kind, "thread")                       // thread titles first
        var list = null
        ;(function walk(o) { if (o.Accessible && o.Accessible.name === "Search results") list = o; for (var i = 0; i < o.children.length; i++) walk(o.children[i]) })(m)
        verify(list !== null)
        tryVerify(function () { return list.itemAtIndex(1) !== null })
        var snip = find(list.itemAtIndex(1), "snippet")
        var at = snip.text.indexOf(' color="#'), end = snip.text.indexOf('"', at + 9)   // strip ` color="#HEX"`
        compare(snip.text.slice(0, at) + snip.text.slice(end + 1), "see the <b><font>cairn</font></b> here")
        verify(snip.text.indexOf("<b>") >= 0 && snip.text.indexOf("cairn</font></b> here") > 0)
        verify(list.itemAtIndex(1).Accessible.name.indexOf("Rust help") > 0 && list.itemAtIndex(1).Accessible.name.indexOf("Mira") > 0)
        verify(find(m, "searching") !== null)
    }
    function test_empty_and_searching_states() {
        fake.holdSearch = true
        var m = make()
        m.search.debounceMs = 10
        keyClick(Qt.Key_Slash)
        keyClick("z")
        var searching = find(m, "searching")
        tryVerify(function () { return searching.visible })
        tryVerify(function () { return fake.held.length === 1 })
        fake.held.shift()()
        tryVerify(function () { return find(m, "searchEmpty").visible })
        verify(!searching.visible)
        compare(find(m, "searchEmpty").lead, "Nothing found for “z”.")
    }
    function test_arrows_and_enter_open_the_thread_at_the_post() {
        fake.searchResults = [hit("post", "one", [[0, 3]], { post: "r2" }), hit("post", "two", [[0, 3]], { post: "r6" })]
        var m = make()
        m.search.debounceMs = 10
        keyClick(Qt.Key_Slash); keyClick("o")
        tryVerify(function () { return m.search.done })
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        compare(m.stack.depth, 3)
        verify(m.stack.visible && !m.search.active)
        compare(m.store.threadId, "t1")
        compare(m.store.boardId, "b1")
        tryCompare(m.store, "jumpPost", "")                 // taken when the view arrived
    }
    function test_enter_scrolls_to_the_hit_post() {
        fake.searchResults = [hit("post", "one", [[0, 3]], { post: "r8" })]
        var m = make()
        m.search.debounceMs = 10
        keyClick(Qt.Key_Slash); keyClick("o")
        tryVerify(function () { return m.search.done })
        keyClick(Qt.Key_Return)
        var pg = m.stack.currentItem
        tryVerify(function () { return pg.list.contentY > pg.list.originY + 100 })
    }
    function test_esc_closes_search_then_goes_up() {
        fake.searchResults = [hit("post", "one", [[0, 3]])]
        var m = make()
        m.search.debounceMs = 10
        m.openBoard("b1", "Rust help")
        keyClick(Qt.Key_Slash); keyClick("o")
        tryVerify(function () { return m.search.done })
        keyClick(Qt.Key_Escape)
        verify(!m.search.active); verify(m.stack.visible)
        compare(m.stack.depth, 2)                           // the first Esc only closed the search
        keyClick(Qt.Key_Escape)
        compare(m.stack.depth, 1)
    }
    function test_scope_toggle_only_in_a_board() {
        var m = make()
        var scope = find(m, "searchScope")
        verify(!scope.visible)
        m.openBoard("b1", "Rust help")
        verify(scope.visible)
        compare(scope.text, "All boards")
        scope.clicked()
        compare(scope.text, "This board")
        compare(m.search.board, "b1")
        m.up()
        compare(m.search.board, "")
    }
}
