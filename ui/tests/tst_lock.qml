// Passphrase lock (A11): the unlock gate (wrong passphrase in words, unlock opens the app, nothing reachable while locked) and the Settings
// row (set needs two matching fields, Lock now, Remove the lock). Against FakeCore, which keeps the passphrase in `lockPass`.
pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "../src"
import "../src/theme"

TestCase {
    id: tc
    name: "lock"
    width: 1100; height: 700
    visible: true
    when: windowShown

    FakeCore { id: fake }
    Component { id: mainC; Main { width: 1100; height: 700; autoPoll: false } }

    function init() {
        fake.calls = []
        fake.locked = false; fake.hasLock = false; fake.lockPass = ""
        fake.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board", epoch: 1 }]
        fake.boards = []
        Tokens.scheme = "dark"
    }
    function make(page) {
        var m = createTemporaryObject(mainC, tc, { host: fake })
        m.store.tick()
        if (page && !m.store.locked) { m.go(page); tryVerify(function () { return !m.stack.busy }) }
        return m
    }
    function find(item, name) {
        if (item.objectName === name) return item
        for (var i = 0; i < item.children.length; i++) { var r = find(item.children[i], name); if (r) return r }
        return null
    }
    function type(f, text) { f.forceActiveFocus(); f.text = text }

    // ---- the gate ----
    function test_locked_shows_the_gate_and_no_page() {
        fake.hasLock = true; fake.lockPass = "correct horse"; fake.locked = true
        var m = make()
        var gate = find(m, "unlockGate")
        verify(m.store.locked)
        verify(gate.visible)
        verify(!find(m, "rail:boards").visible)             // the rail is hidden with the pages
        m.go("settings")                                    // no way in
        compare(m.page, "boards")
        compare(m.store.accounts, null)
        compare(m.store.coreError, "")                      // a sealed app is not a fault
    }
    function test_wrong_passphrase_shows_the_error_and_stays_locked() {
        fake.hasLock = true; fake.lockPass = "correct horse"; fake.locked = true
        var m = make()
        var gate = find(m, "unlockGate")
        type(gate.field, "battery staple")
        mouseClick(find(gate, "unlock"))
        compare(gate.error, "That passphrase is wrong. Try again.")
        verify(gate.visible)
        verify(m.store.locked)
    }
    function test_unlock_clears_the_gate_and_loads_the_accounts() {
        fake.hasLock = true; fake.lockPass = "correct horse"; fake.locked = true
        var m = make()
        var gate = find(m, "unlockGate")
        verify(!find(gate, "unlock").enabled)               // nothing typed yet
        type(gate.field, "correct horse")
        mouseClick(find(gate, "unlock"))
        verify(!m.store.locked)
        verify(!gate.visible)
        compare(gate.passphrase, "")                        // the passphrase does not stay in the field
        verify(find(m, "rail:boards").visible)
        tryCompare(m.store, "accounts", fake.accounts)
    }

    // ---- Settings ----
    function test_set_needs_two_matching_fields() {
        var m = make("settings")
        var pg = m.stack.currentItem
        type(pg.newPass, "short")
        mouseClick(find(pg, "setLock"))
        compare(pg.newPass.error, "The passphrase needs at least 8 characters.")
        compare(fake.last("lock_set"), null)
        type(pg.newPass, "correct horse")
        type(pg.repeatPass, "correct hoarse")
        mouseClick(find(pg, "setLock"))
        compare(pg.repeatPass.error, "The two passphrases do not match.")
        compare(fake.last("lock_set"), null)                // a mismatch never reaches the core
        type(pg.repeatPass, "correct horse")
        compare(pg.repeatPass.error, "")
        mouseClick(find(pg, "setLock"))
        compare(fake.last("lock_set").args[0], "correct horse")
        verify(m.store.hasLock)
        verify(!m.store.locked)                             // setting the lock leaves the app open
        compare(pg.newPass.text, "")                        // both fields are cleared
        compare(pg.repeatPass.text, "")
        verify(find(pg, "lockNow").visible)
    }
    function test_lock_now_closes_the_app() {
        fake.hasLock = true; fake.lockPass = "correct horse"
        var m = make("settings")
        mouseClick(find(m.stack.currentItem, "lockNow"))
        verify(m.store.locked)
        verify(find(m, "unlockGate").visible)
        compare(m.store.accounts, null)                     // the keys are dropped from the UI too
    }
    function test_remove_the_lock_asks_for_the_passphrase() {
        fake.hasLock = true; fake.lockPass = "correct horse"
        var m = make("settings")
        var pg = m.stack.currentItem
        mouseClick(find(pg, "removeLock"))
        verify(pg.currentPass.visible)
        type(pg.currentPass, "wrong wrong")
        mouseClick(find(pg, "removeConfirm"))
        compare(pg.currentPass.error, "That passphrase is wrong. Try again.")
        verify(m.store.hasLock)
        type(pg.currentPass, "correct horse")
        mouseClick(find(pg, "removeConfirm"))
        verify(!m.store.hasLock)
        verify(find(pg, "setLock").visible)
    }
}
