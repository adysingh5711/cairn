// Onboarding, Accounts, Network and Settings against FakeCore: the first account and the backup step, the accounts list, rotate with
// its confirm, backup export and import (wrong password in words), network counters and the dropped list, theme and reduce motion.
pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "../src"
import "../src/theme"
import "../src/js/Format.js" as F

TestCase {
    id: tc
    name: "accountPages"
    width: 1100; height: 700
    visible: true
    when: windowShown

    FakeCore { id: fake }
    Component { id: mainC; Main { width: 1100; height: 700; autoPoll: false } }

    function init() {
        fake.calls = []
        fake.boards = []; fake.outbox = []
        fake.net = { link: "Ready", connection: "Connected", preset: "logos.dev", peers: null, last_seen: Date.now() - 12000, outbox_pending: 3,
                     counters: { sent: 41, deferred: 2, received: 380, received_store: 120, suppressed: 0,
                                 dropped: { key: 0, board: 0, global: 0, bad_sig: 1, bad_pow: 2, malformed: 0, wrong_topic: 5, full: 0 } },
                     link_error: null, send_error: "no relay answered", store_error: "peer timed out", net_error: null }
        fake.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board", epoch: 4 },
                         { id: "77b0e9c4a1d2f300", name: "Work", policy: "never", epoch: 1 }]
        fake.backupPassword = "correct horse"
        Tokens.scheme = "dark"; Tokens.reduceMotion = false
    }
    function cleanup() { Tokens.scheme = "dark"; Tokens.reduceMotion = false }
    function make(page) {
        var m = createTemporaryObject(mainC, tc, { host: fake })
        m.store.tick()
        if (page) { m.go(page); tryVerify(function () { return !m.stack.busy }) }
        return m
    }
    function find(item, name) {
        if (item.objectName === name) return item
        for (var i = 0; i < item.children.length; i++) { var r = find(item.children[i], name); if (r) return r }
        return null
    }
    function open(d) { d.open(); tryVerify(function () { return d.opened }) }

    // ---- onboarding ----
    function test_onboarding_walks_four_steps_and_creates_the_account() {
        fake.accounts = []
        var m = make()
        var pg = m.children.filter(function (c) { return c.form !== undefined })[0]
        verify(pg.visible)
        compare(pg.step, 0)
        mouseClick(find(pg, "primary"))                       // Begin
        compare(pg.step, 1)                                   // the three ways to post
        compare(find(pg, "primary").text, "Next")
        mouseClick(find(pg, "primary"))
        compare(pg.step, 2)
        verify(!find(pg, "primary").enabled)                  // no name yet
        pg.form.nameField.text = "  Mira "
        verify(find(pg, "primary").enabled)
        pg.form.policy = "per_thread"
        mouseClick(find(pg, "primary"))                       // Create account
        compare(JSON.stringify(fake.last("account_create").args), JSON.stringify(["Mira", "per_thread"]))
        compare(pg.step, 3)
        compare(m.store.accounts.length, 1)
        verify(m.onboarding)
        mouseClick(find(pg, "primary"))                       // Create a backup
        open(pg.exportDialog)
        pg.exportDialog.password = "correct horse"
        pg.exportDialog.submit()
        compare(pg.exportDialog.blob.indexOf("cairn-acct-1:"), 0)
        verify(pg.backedUp)
        pg.exportDialog.close()
        tryVerify(function () { return !pg.exportDialog.visible })
        compare(find(pg, "primary").text, "Start reading")
        mouseClick(find(pg, "primary"))
        verify(!m.onboarding)
    }
    function test_onboarding_core_error_keeps_the_name() {
        fake.accounts = []
        fake.accountReply = { ok: false, error: { code: "invalid", message: "too many accounts" } }
        var m = make()
        var pg = m.children.filter(function (c) { return c.form !== undefined })[0]
        pg.step = 2
        pg.form.nameField.text = "Mira"
        pg.create()
        compare(pg.step, 2)
        compare(pg.form.nameField.text, "Mira")
        verify(pg.form.error.indexOf("too many accounts") >= 0)
        fake.accountReply = null
    }
    function test_onboarding_skip_and_restore() {
        fake.accounts = []
        var m = make()
        var pg = m.children.filter(function (c) { return c.form !== undefined })[0]
        open(pg.importDialog)
        pg.importDialog.blob = "cairn-acct-1:AAAA"
        pg.importDialog.password = "correct horse"
        fake.accounts = [{ id: "3fa2c1d4e5f6aa11", name: "Personal", policy: "per_board", epoch: 1 }]
        pg.importDialog.submit()
        verify(fake.last("backup_import") !== null)
        pg.done()
        verify(!m.onboarding)
    }

    // ---- accounts ----
    function test_accounts_list_shows_key_and_policy() {
        var m = make("accounts")
        var pg = m.stack.currentItem
        compare(pg.list.count, 2)
        tryVerify(function () { return pg.list.itemAtIndex(0) !== null })
        compare(pg.list.itemAtIndex(0).Accessible.name, "Personal, key 4, new key for this board")
        compare(F.policyLabel("time:7"), "Every 7 days")
        compare(F.policyLabel("time:1"), "Every 1 day")
    }
    function test_rotate_asks_first_then_calls_the_core() {
        var m = make("accounts")
        var pg = m.stack.currentItem
        tryVerify(function () { return pg.list.itemAtIndex(0) !== null })
        mouseClick(find(pg, "rotate:3fa2c1d4e5f6aa11"))
        tryVerify(function () { return pg.rotateDialog.opened })
        compare(fake.last("account_rotate"), null)             // nothing before the confirm
        verify(pg.rotateDialog.message.indexOf("Your next posts use a new one") > 0)
        pg.rotateDialog.confirmed()
        compare(JSON.stringify(fake.last("account_rotate").args), JSON.stringify(["3fa2c1d4e5f6aa11"]))
        compare(m.store.accounts[0].epoch, 5)
        verify(pg.notice.indexOf("Personal") >= 0)
        pg.rotateDialog.close()
    }
    function test_cancel_rotate_calls_nothing() {
        var m = make("accounts")
        var pg = m.stack.currentItem
        pg.ask(pg.accounts[0])
        tryVerify(function () { return pg.rotateDialog.opened })
        pg.rotateDialog.close()
        compare(fake.last("account_rotate"), null)
    }
    function test_new_account_from_the_page() {
        var m = make("accounts")
        var pg = m.stack.currentItem
        open(pg.newDialog)
        pg.newDialog.form.name = "Side"
        pg.newDialog.form.policy = "time:7"
        pg.newDialog.form.submit()
        compare(JSON.stringify(fake.last("account_create").args), JSON.stringify(["Side", "time:7"]))
        tryVerify(function () { return !pg.newDialog.opened })
        compare(m.store.accounts.length, 3)
    }
    function test_export_backup_flow_and_short_password() {
        var m = make("accounts")
        var pg = m.stack.currentItem
        open(pg.exportDialog)
        pg.exportDialog.password = "short"
        pg.exportDialog.submit()
        compare(fake.last("backup_export"), null)              // under 8: not sent
        pg.exportDialog.password = "correct horse"
        pg.exportDialog.submit()
        compare(JSON.stringify(fake.last("backup_export").args), JSON.stringify(["correct horse"]))
        verify(pg.exportDialog.blobField.text.indexOf("cairn-acct-1:") === 0)
        pg.exportDialog.blobField.copyAll()
        verify(pg.exportDialog.blobField.copied)
        pg.exportDialog.close()
        tryCompare(pg.exportDialog, "password", "")            // nothing is kept
        compare(pg.exportDialog.blob, "")
    }
    function test_import_wrong_password_says_so_and_keeps_the_fields() {
        var m = make("accounts")
        var pg = m.stack.currentItem
        open(pg.importDialog)
        pg.importDialog.blob = "cairn-acct-1:AAAA"
        pg.importDialog.password = "wrong password"
        pg.importDialog.submit()
        compare(pg.importDialog.error, "That password does not open this backup. Check it and try again.")
        compare(pg.importDialog.blob, "cairn-acct-1:AAAA")
        compare(pg.importDialog.password, "wrong password")
        verify(pg.importDialog.opened)
        pg.importDialog.password = "correct horse"
        pg.importDialog.submit()
        tryVerify(function () { return !pg.importDialog.opened })
        verify(pg.notice.indexOf("Added 1 account") === 0)
    }
    function test_import_not_a_backup() {
        var m = make("accounts")
        var pg = m.stack.currentItem
        open(pg.importDialog)
        pg.importDialog.blob = "hello"
        pg.importDialog.password = "correct horse"
        pg.importDialog.submit()
        verify(pg.importDialog.error.indexOf("not a Cairn backup") >= 0)
        pg.importDialog.close()
    }

    // ---- network ----
    function test_network_counters_dropped_and_errors() {
        var m = make("network")
        var pg = m.stack.currentItem
        compare(find(pg, "counters").value, "sent 41 · received 380 · from storage 120 · deferred 2")
        compare(find(pg, "queueRow").value, "3 posts waiting to send")
        compare(find(pg, "snapshotRow").value, "not available yet")   // no snapshot is not an error
        fake.net = Object.assign({}, fake.net, { snapshots: { imported_refs: 0, published: 0, parts_done: 3, parts_total: 9 } })
        m.store.tick()
        tryCompare(find(pg, "snapshotRow"), "value", "snapshot: 3 of 9 parts")
        compare(pg.droppedTotal, 8)
        verify(!find(pg, "details").visible)                   // the technical terms sit in a fold
        compare(find(pg, "linkLine").text, "Offline. Your posts are saved here and go out when you reconnect.")   // the fixture has a send error
        mouseClick(find(pg, "detailsBtn"))
        verify(find(pg, "details").visible)
        verify(!find(pg, "droppedList").visible)               // collapsed
        pg.droppedOpen = true
        verify(find(pg, "droppedList").visible)
        compare(pg.dropped.map(function (r) { return r.label + " " + pg.drop[r.k] }).join(),
                "bad signature 1,bad proof of work 2,wrong topic 5")
        compare(pg.errorBox.text, "send: no relay answered\nstorage: peer timed out")
        verify(pg.errorBox.edit.selectByMouse)
        verify(pg.errorBox.edit.readOnly)
        verify(pg.seen.indexOf("last message 1") === 0)
        compare(find(pg, "catchText").text, "up to date")
    }
    function test_network_catching_up_and_peers() {
        var m = make("network")
        var pg = m.stack.currentItem
        m.store.catchUpCount = 120; m.store.catchingUp = true
        verify(find(pg, "catchBar").visible)
        compare(find(pg, "catchText").text, "120 new posts from the archive so far")
    }

    // ---- settings ----
    function test_theme_switch_and_reduce_motion() {
        var m = make("settings")
        var pg = m.stack.currentItem
        mouseClick(find(pg, "theme:light"))
        compare(Tokens.scheme, "light")
        verify(!Tokens.dark)
        mouseClick(find(pg, "theme:dark"))
        compare(Tokens.scheme, "dark")
        verify(Tokens.dark)
        verify(find(pg, "theme:dark").checked)
        compare(Tokens.motion.base, 160)
        pg.reduceBox.toggle(); pg.reduceBox.toggled()
        verify(Tokens.reduceMotion)
        compare(Tokens.motion.base, 0)
    }
    function test_settings_preset_readonly_and_no_dead_app_lock() {
        var m = make("settings")
        var pg = m.stack.currentItem
        compare(find(pg, "preset").text, "logos.dev")
        compare(find(pg, "appLock"), null)
    }
    function test_theme_and_motion_are_saved_and_come_back() {
        var m = make("settings")
        var pg = m.stack.currentItem
        mouseClick(find(pg, "theme:light"))
        compare(JSON.stringify(fake.last("prefs_set").args), JSON.stringify(['{"theme":"light"}']))
        pg.reduceBox.toggle(); pg.reduceBox.toggled()
        compare(fake.last("prefs_set").args[0], '{"reduce_motion":true}')
        // a fresh start: the saved values reach Tokens through the Store
        Tokens.scheme = "dark"; Tokens.reduceMotion = false
        fake.dirty = ["prefs"]
        var m2 = make()
        compare(Tokens.scheme, "light")
        verify(Tokens.reduceMotion)
        fake.dirty = ["boards", "accounts", "outbox", "network", "drafts", "board:*", "thread:*"]
        fake.prefs = { theme: "system", reduce_motion: false, last_modes: ({}), rail_collapsed: false }
    }
    function test_muted_authors_listed_and_unmuted() {
        fake.mutes = [{ key: "aa11", fingerprint: "aa11", label: "Moss (aa11)" }]
        var m = make("settings")
        var pg = m.stack.currentItem
        tryCompare(m.store, "mutes", fake.mutes)
        verify(!find(pg, "noMutes").visible)
        fake.mutes = []
        mouseClick(find(pg, "unmute:aa11"))
        compare(JSON.stringify(fake.last("unmute").args), JSON.stringify(["aa11"]))
        tryCompare(m.store.mutes, "length", 0)
        verify(find(pg, "noMutes").visible)
    }
    function test_rail_collapse_is_saved() {
        var m = make()
        m.width = 1100
        verify(m.railOpen)
        mouseClick(find(m, "rail:collapse"))
        compare(fake.last("prefs_set").args[0], '{"rail_collapsed":true}')
        verify(!m.railOpen)
        fake.prefs = { theme: "system", reduce_motion: false, last_modes: ({}), rail_collapsed: false }
    }
}
