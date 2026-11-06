// Test driver for scripts/real-run.sh. NOT part of the shipped app. The script installs this as src/Main.qml of an
// installed COPY of cairn_ui, and moves the real Main.qml to CairnMain.qml. The real UI runs unchanged. This file
// presses its real buttons and fills its real fields, because macOS here gives no click access (no Accessibility).
// Each "CAIRNRR shot <name>" line in the Basecamp log tells the script to take a screenshot of the window. ROLE is replaced by sed.
import QtQuick
import QtQuick.Controls.Basic
import "theme"

Item {
    id: drv
    readonly property string role: "@ROLE@"
    property alias app: app
    property int idx: 0
    property double t0: Date.now()
    property double stepAt: Date.now()
    property double holdUntil: 0
    property string boardName: "Trailhead"
    property string threadTitle: "First stone"
    property var memo: ({})

    CairnMain { id: app; anchors.fill: parent }

    function say(s) { console.log("CAIRNRR " + s) }
    function secs() { return ((Date.now() - t0) / 1000).toFixed(1) }
    // All visual descendants of it (and Popup content), depth first.
    function all(it, out) {
        out = out || []
        if (!it) return out
        out.push(it)
        var kids = it.children || []
        for (var i = 0; i < kids.length; i++) all(kids[i], out)
        if (it.contentItem && it.contentItem !== it) all(it.contentItem, out)
        return out
    }
    function find(root, pred) { return all(root, []).filter(function (x) { try { return pred(x) } catch (e) { return false } }) }
    function btn(root, text) {
        var r = find(root, function (x) { return x.text === text && x.clicked !== undefined && x.click !== undefined && x.visible && x.enabled })
        return r.length ? r[0] : null
    }
    function press(root, text) { var b = btn(root, text); if (b) { b.click(); return true } say("MISSING button '" + text + "'"); return false }
    function onboarding() { var r = find(app, function (x) { return x.titles !== undefined && x.step !== undefined && x.form !== undefined }); return r.length ? r[0] : null }
    function composer() { var r = find(app.Overlay.overlay, function (x) { return x.blocker !== undefined && x.picker !== undefined && x.visible }); return r.length ? r[0] : null }
    function page() { return app.stack.currentItem }
    function st() { return app.store }
    function ob() { return st().outbox || [] }
    function pending() { return ob().filter(function (e) { return e.state !== "sent" }).length }
    function mine() { var r = (st().boards || []).filter(function (b) { return b.name === boardName }); return r.length ? r[0] : null }
    function threads() { return st().board && st().board.threads ? st().board.threads : [] }
    function replies() { return st().thread && st().thread.replies ? st().thread.replies : [] }

    readonly property var stepsBoth: [
        { n: "onboarding", wait: function () { var o = onboarding(); return o && o.visible && o.step === 0 && st().accounts !== null },
          act: function () { var o = onboarding(); say("tokens baseSize=" + Tokens.baseSize + " px14=" + Tokens.px(14) + " serif=" + Tokens.serif
              + " sans=" + Tokens.sans + " mono=" + Tokens.mono + " dark=" + Tokens.dark + " qt=" + Qt.version + " width=" + drv.width + " height=" + drv.height
              + " appFont=" + Qt.application.font.family + "/" + Qt.application.font.pointSize) }, shot: true },
        { n: "onboarding-account", wait: function () { return true }, act: function () { var o = onboarding(); press(o, "Begin"); o.form.name = drv.role === "a" ? "Alder" : "Birch" }, shot: true },
        { n: "create-account", wait: function () { return onboarding().form.ready },
          act: function () { memo.accT = Date.now(); press(onboarding(), "Create account") }, shot: false },
        { n: "account-created", wait: function () { return onboarding().step === 2 }, act: function () {}, shot: true },
        { n: "boards", wait: function () { return true }, act: function () { press(onboarding(), "Skip for now") }, shot: true }
    ]
    readonly property var stepsA: [
        { n: "new-board-dialog", wait: function () { return !app.onboarding && st().boards !== null && (btn(page(), "Start the pile") || btn(page(), "New board")) },
          act: function () { press(page(), btn(page(), "Start the pile") ? "Start the pile" : "New board"); var d = page().dialog; d.name = boardName; d.description = "Where the first stones go" }, shot: true },
        { n: "board-preparing", wait: function () { return true }, act: function () { memo.boardT = Date.now(); press(page().dialog.contentItem, "Create board") }, shot: true },
        { n: "board-created", wait: function () { return mine() !== null },
          act: function () { say("board mined in " + ((Date.now() - memo.boardT) / 1000).toFixed(1) + " s") }, shot: true },
        { n: "board-empty", wait: function () { return true },
          act: function () { var b = mine(); memo.board = b.id; app.openBoard(b.id, b.name) }, shot: true },
        { n: "composer", wait: function () { return st().board !== null && btn(page(), "New thread") },
          act: function () { press(page(), "New thread"); var c = composer()
              memo.cp = c; c.title = threadTitle; c.text = "Hello from profile A. This stone was placed first, so anyone who arrives later can still read it." }, shot: true },
        { n: "thread-pending", wait: function () { return memo.cp.blocker === "" },
          act: function () { memo.postT = Date.now(); press(memo.cp, "Post") }, shot: true },
        { n: "thread-sent", wait: function () { return ob().some(function (e) { return e.kind === "thread" }) && ob().filter(function (e) { return e.kind === "thread" && e.state !== "sent" }).length === 0 && threads().length > 0 },
          act: function () { say("thread sent in " + ((Date.now() - memo.postT) / 1000).toFixed(1) + " s") }, shot: true },
        { n: "thread-a", wait: function () { return true },
          act: function () { var t = threads()[0]; app.openThread(t.id, t.title) }, shot: true },
        { n: "a-sees-reply", wait: function () { return replies().length >= 1 },
          act: function () { say("A saw the reply after " + secs() + " s since start") }, shot: true, timeout: 600 },
        { n: "outbox-a", wait: function () { return true }, act: function () { app.go("outbox") }, shot: true },
        { n: "network-a", wait: function () { return true }, act: function () { app.go("network") }, shot: true },
        { n: "done", wait: function () { return true }, act: function () { say("DONE") }, shot: false }
    ]
    readonly property var stepsB: [
        { n: "boards-catchup", wait: function () { return !app.onboarding && mine() !== null },
          act: function () { say("B saw the board " + ((Date.now() - memo.accT) / 1000).toFixed(1) + " s after its account, linkState=" + st().linkState) }, shot: true, timeout: 600 },
        { n: "board-b", wait: function () { return true },
          act: function () { var b = mine(); app.openBoard(b.id, b.name) }, shot: true },
        { n: "thread-list-b", wait: function () { return threads().length > 0 },
          act: function () { say("B saw the thread " + ((Date.now() - memo.accT) / 1000).toFixed(1) + " s after its account, linkState=" + st().linkState) }, shot: true, timeout: 600 },
        { n: "thread-b", wait: function () { return true },
          act: function () { var t = threads()[0]; app.openThread(t.id, t.title) }, shot: true },
        { n: "reply-composer", wait: function () { return st().thread !== null && st().drafts !== null && btn(page(), "Reply") },
          act: function () { press(page(), "Reply"); var d = page().replyDialog; memo.cp = d.composer; d.composer.text = "Hello back from profile B. I read your stone." }, shot: true },
        { n: "reply-pending", wait: function () { return memo.cp.blocker === "" },
          act: function () { memo.postT = Date.now(); press(memo.cp, "Post") }, shot: true },
        { n: "reply-sent", wait: function () { return pending() === 0 && ob().length > 0 },
          act: function () { say("reply sent in " + ((Date.now() - memo.postT) / 1000).toFixed(1) + " s") }, shot: true },
        { n: "outbox-b", wait: function () { return true }, act: function () { app.go("outbox") }, shot: true },
        { n: "network-b", wait: function () { return true }, act: function () { app.go("network") }, shot: true },
        { n: "done", wait: function () { return true }, act: function () { say("DONE") }, shot: false }
    ]
    readonly property var steps: stepsBoth.concat(role === "a" ? stepsA : stepsB)

    Connections { target: app.store; function onLinkStateChanged() { drv.say("link " + app.store.linkState + " at " + drv.secs() + " s") } }
    Component.onCompleted: say("driver start role=" + role)

    Timer {
        interval: 500; repeat: true; running: true
        onTriggered: {
            if (drv.idx >= drv.steps.length || Date.now() < drv.holdUntil) return
            var s = drv.steps[drv.idx]
            var ok = false
            try { ok = s.wait() } catch (e) { ok = false }
            var limit = (s.timeout || 90) * 1000
            if (!ok && Date.now() - drv.stepAt > limit) {
                drv.say("TIMEOUT at step " + s.n + " state=" + JSON.stringify({ link: app.store.linkState, net: app.store.network, err: app.store.coreError, ob: app.store.outbox }))
                drv.say("shot " + s.n + "-timeout"); drv.idx = drv.steps.length; return
            }
            if (!ok) return
            try { s.act() } catch (e) { drv.say("ERROR in " + s.n + ": " + e); drv.say("shot " + s.n + "-error"); drv.idx = drv.steps.length; return }
            drv.say("step " + s.n + " at " + drv.secs() + " s")
            if (s.shot) { drv.holdUntil = Date.now() + 3500; drv.say("shot " + s.n) }
            drv.idx++; drv.stepAt = Date.now()
        }
    }
    // Every 15 s: the link and the counters, for the timings in docs/real-run.md.
    Timer { interval: 15000; repeat: true; running: true; onTriggered: { drv.say("outbox " + JSON.stringify(drv.ob().map(function (e) { return e.kind + ":" + e.state + ":" + e.attempts }))); drv.say("net " + drv.secs() + " s " + JSON.stringify(app.store.network ? { link: app.store.network.link, conn: app.store.network.connection, c: app.store.network.counters, err: app.store.network.link_error } : null)) } } }
