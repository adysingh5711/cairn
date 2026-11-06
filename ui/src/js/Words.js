.pragma library
// Plain-language copy used in more than one place (mode notes, the Preparing explanation, the help page, the network sentence).
.import "Format.js" as F

var preparing = "Cairn is doing a small calculation that keeps spam out. It takes a few seconds."
var preparingAhead = "When you post, Cairn does a small calculation that keeps spam out. It takes a few seconds."
var live = "Your post is live on the network."

// The note for each posting mode, by the core's note_key (identity_preview) or a plain mode name. days: the rotation period of a time policy.
function modeNote(k, days) {
    var key = k.indexOf("alias_uid_") === 0 ? k.slice(10) : k.indexOf("uid_") === 0 ? k.slice(4) : ""
    var name = k.indexOf("alias_uid_") === 0 ? "Readers see this name together with " : "Readers see "
    if (k === "anonymous") return "No name and no key. This post cannot be edited or retracted. Your network address can still be seen by the network. This device remembers that the post is yours so you can see it as yours; no one else can link it to you."
    if (k === "alias") return "Readers see this name with no key. Anyone can post under the same name. Posts under one name on one board can be linked to each other."
    if (key === "per_board") return name + "a key that is new for this board. Your posts on other boards do not match it."
    if (key === "per_thread") return name + "a key that is new for each thread. Your posts in other threads do not match it."
    if (key === "never") return name + "the same key on every board. Anyone can link all your posts."
    if (key === "time") return name + "a key that changes every " + F.plural(days > 0 ? days : 1, "day") + ". Posts made in the same period can be linked."
    return ""
}
// Onboarding: the three modes before the first post. The anonymous and name notes are the Composer's own words.
var modes = [
    { stone: "uid", label: "As you", note: "Readers see a short key, like uid 3fa2…, not a name. It is yours alone, and people can tell your posts apart. You choose how often the key changes." },
    { stone: "alias", label: "Under a name", note: modeNote("alias", 0) },
    { stone: "anon", label: "Anonymous", note: modeNote("anonymous", 0) }
]

// The sentence at the top of the Network page.
var linkLine = {
    online: "Connected. Your posts go out and new posts come in.",
    connecting: "Connecting to the Logos network. You can still post. Your post goes out after the connection opens.",
    catchingUp: "Connected, and catching up on posts you missed.",
    offline: "Offline. Your posts are saved here and go out when you reconnect."
}
// What an empty Boards page says while the network is not ready yet, then when it is.
var boardsWait = {
    connecting: "Connecting to the Logos network…",
    catchingUp: "Catching up with the network…",
    offline: "You are offline. Boards appear when you reconnect.",
    online: "Looking for boards on the Logos network…"
}
var boardsEmpty = "No boards yet."
var boardsHint = "Boards appear as other members come online. You can also start the first one."

// The help page: [heading, text] pairs.
var help = [
    ["Boards and threads", "A board is a topic, like Rust help or Garden. Inside a board, people start threads and reply to each other. Anyone who arrives later can read all of it."],
    ["Three ways to post", "As you: readers see a short key, not a name. Under a name: readers see a name you type, with no key. Anonymous: no name and no key. " + modes[2].note],
    ["Why a post takes a few seconds", preparing + " After that your post is sent. The word Sent means Cairn handed it to the network. It then spreads to other members."],
    ["If you are offline", "You can still write. Cairn saves your post in the Outbox and sends it when you reconnect. If a board refuses a post, the Outbox shows why and lets you edit it or discard it."],
    ["What Cairn cannot hide", "The network can see your network address (your IP address) when you post or read. Cairn does not hide it. A VPN or Tor hides it, if you need that. Anyone on a board can read your posts, and the keys you post under."]
]
