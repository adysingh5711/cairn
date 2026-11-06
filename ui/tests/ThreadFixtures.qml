// TEMPORARY, not shipped: thread_view and outbox_list bodies for tests and the PageGallery. Not a test itself.
import QtQuick

QtObject {
    id: fx
    readonly property real now: Date.now()
    readonly property real min: 60000
    readonly property var uid: ({ kind: "uid", key: "3fa2c1d4e5f6aa", fingerprint: "3fa2c1d4e5f6", label: "uid 3fa2c1d4e5f6" })
    readonly property var uid2: ({ kind: "uid", key: "9c01aabbccdd11", fingerprint: "9c01aabbccdd", label: "uid 9c01aabbccdd" })
    readonly property var alias: ({ kind: "alias", name: "Mira", key: null, label: "Mira" })
    readonly property var aliasUid: ({ kind: "alias", name: "Mira", key: "3fa2c1d4e5f6aa", fingerprint: "3fa2c1d4e5f6", label: "Mira (3fa2c1d4e5f6)" })
    readonly property var anon: ({ kind: "anonymous", label: "Anonymous" })

    function post(id, author, text, extra) {
        return Object.assign({ id: id, author: author, hlc: 1, ms: now - 120 * min, text: text, edited: false, retracted: false, mod_hidden: false,
                               muted: false, state: null, mine: false }, extra || {})
    }
    function reply(id, depth, parent, author, text, extra, missing) {
        return { post: post(id, author, text, extra), parent: parent, parent_missing: !!missing, depth: depth }
    }
    function view(root, replies) {
        return { board: { id: "b1", name: "Rust help" },
                 thread: { id: root.id, title: "How do I rotate keys?", post: root, last_ms: now - 5 * min, reply_count: replies.length }, replies: replies }
    }
    // Every author mode, depth 0 to 4, pending, failed, collapsed and parent_missing.
    function sample(rootExtra) {
        var root = post("t1", aliasUid, "I set per-board keys but the old posts still show the previous key. Is that expected, or did the rotation not apply?", rootExtra)
        return view(root, [
            reply("r1", 0, "t1", anon, "Top level reply from nobody in particular."),
            reply("r2", 1, "r1", uid2, "Nested one level. Old posts keep the key they were signed with."),
            reply("r3", 2, "r2", aliasUid, "Two levels down, and mine, still being prepared.", { mine: true, state: "mining" }),
            reply("r4", 3, "r3", uid2, "Level three, the last indent."),
            reply("r5", 4, "r4", anon, "Depth four stays at level three and quotes the post it answers."),
            reply("r6", 0, "t1", alias, "A name only, no key shown."),
            reply("r7", 0, "t1", uid, "Mine, refused by the board.", { mine: true, state: "failed" }),
            reply("r8", 0, "t1", anon, "Anonymous and mine: no Edit, no Retract, because the key is gone.", { mine: true, state: "sending" }),
            reply("r9", 0, "t1", uid2, "x", { retracted: true }),
            reply("r10", 0, "t1", uid2, "x", { muted: true }),
            reply("r11", 0, "t1", uid2, "x", { mod_hidden: true }),
            reply("r12", 0, "zz", uid2, "The post this answers has not reached this node yet.", {}, true)
        ])
    }
    // n replies for the smooth-scroll check: depth cycles 0..5, authors cycle.
    function big(n) {
        var as = [uid, uid2, aliasUid, alias, anon], rs = []
        for (var i = 0; i < n; i++)
            rs.push(reply("b" + i, i % 6, i === 0 ? "t1" : "b" + (i - 1), as[i % 5], "Reply number " + i + ". " + (i % 7 === 0 ? "A longer one that wraps onto a second line so the rows do not all have the same height in the list." : "Short.")))
        return view(post("t1", uid, "Root of a long thread."), rs)
    }

    function entry(key, kind, state, extra) {
        return Object.assign({ key: key, kind: kind, state: state, title: kind === "thread" ? "How do I rotate keys?" : "", text: "I set per-board keys but the old posts still show the previous key.",
                               attempts: 0, error: null, retry_at: null, refused: false, board: "b1", thread: kind === "thread" ? null : "t1", parent: null, id: null,
                               created: now - 10 * min }, extra || {})
    }
    // Refused, failed with a retry timer, then in progress and sent.
    function outbox() {
        return [
            entry("o1", "reply", "failed", { id: "r7", refused: true, error: "text too long for this board", attempts: 1 }),
            entry("o2", "thread", "failed", { error: "offline", attempts: 3, retry_at: now + 40000, created: now - 20 * min }),
            entry("o3", "reply", "mining", { id: "r3", created: now - 1 * min, text: "Preparing the proof of work for this one." }),
            entry("o4", "reply", "queued", { id: "r8", created: now - 2 * min, text: "Queued behind the one before." }),
            entry("o5", "thread", "sending", { title: "Seed swap", text: "Anyone want to swap seeds?", created: now - 3 * min }),
            entry("o6", "edit", "sending", { text: "A corrected sentence.", created: now - 4 * min }),
            entry("o7", "reply", "sent", { created: now - 60 * min, text: "This one is on the network." }),
            entry("o8", "retract", "sent", { text: "retract", created: now - 5 * 60 * min }),
            entry("o9", "reply", "sent", { created: now - 30 * 60 * min, text: "Sent yesterday, left out of the list." })
        ]
    }
}
