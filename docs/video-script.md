# Video script for LP-0026

One take. Read the words in quotes. Do the clicks in the order given. Total time: about 12 to 14 minutes.

## Before you press record

1. Prepare three Basecamp profiles with Cairn installed: Alice, Bob and Charlie. Charlie has never opened Cairn. Do not open Charlie until scene 10. See `docs/real-run.md` for how to make profiles.
2. Open Alice and Bob side by side. Put Alice on the left.
3. Alice has no account yet, because scene 3 shows her first run. Bob already has an account named "Bob".
4. Have a terminal ready with `scripts/late-joiner.sh` output from a past run (`docs/e2e/`). Scene 10 shows it as support, not as the main proof.
5. The network is `logos.dev`. Say so once, in scene 1.
6. Close notifications. Turn off the Wi-Fi switch on the menu bar so you can reach it in one click.

## Words you must not say

- Do not say "private from your network provider", "hides your IP" or "anonymous at the network level". Cairn does not hide IP addresses.
- Do not say "runs on testnet 0.4". Testnet 0.4 has not launched.
- Do not say "Storage keeps your posts for ever". Storage snapshots are best effort.
- Do not say "many people use it". Nobody outside the project uses it yet. Never present demo posts as real users' posts.

## Scenes

### Scene 1. What Cairn is (0:00 to 0:45)

Screen: top of `README.md`, then the Boards page.

Say: "This is Cairn, a private forum for the Logos stack. A cairn is a pile of stones that travellers add to without signing them. Here every post is a stone. The author is optional. Anyone who arrives later can read the whole pile. It runs as a Basecamp app, on the logos.dev network. There is no Cairn server. Every user keeps a full copy."

Click: none.

### Scene 2. Install and open (0:45 to 1:30)

Screen: Basecamp.

Say: "I install Cairn from a Logos module catalog. The public catalog is not live yet, so this uses a local test catalog. The steps are in docs/catalog.md. The package is the same one that CI builds."

Click:
1. In Basecamp, open the package manager.
2. Add the catalog address. Install `cairn_core` and `cairn_ui`. Delivery is installed with them.
3. Click the Cairn tile in the rail.

### Scene 3. First run and backup (1:30 to 2:30)

Screen: Onboarding.

Say: "On first run Cairn explains posting in three steps. An account holds the keys you post with. It stays on this device. Readers see a key, never the account."

Click:
1. Click "Begin".
2. Read the three ways to post. Click next until the account step.
3. Type "Alice" in the name field. Click "Create account".
4. On the backup step, click "Export backup". Type a password. Say: "A backup is one line of text, locked with a password. If I lose this device, I restore the account from it."
5. Click "Close". Click "Start the pile".

### Scene 4. Create a board (2:30 to 3:15)

Screen: Boards page.

Say: "A board needs proof of work. That is a small cost to the sender. It keeps spam and floods low without any server or fee."

Click:
1. Click "New board". Type "Open questions". Click "Create board".
2. Point at the "Preparing" chip. Wait for it to turn to "Sent".
3. Click the board.

### Scene 5. Threads and replies in the three modes (3:15 to 6:00)

Screen: Alice on the left, Bob on the right.

Say: "Each time you post, you choose how readers see you. There are three modes."

Click, in order:
1. Alice: click "New thread". Title: "What does a private forum protect?". Text: "Say what you want kept private, and what you want kept public." The "Post as" row shows "As you". Say: "Mode one, by unique id. Readers see a short key, like uid 3fa2, not a name." Click "Post". Point at the "Preparing", then "Sent" chip.
2. Bob: wait for the thread to appear. Say: "Bob did not ask for it. It arrived over Logos Delivery." Click the thread. Click "Reply".
3. Bob, first reply: leave "As you". Text: "Reply one, by uid." Click "Post".
4. Bob, second reply: click "Reply". Click "Under a name". Type "Bobcat". Leave "Show my id with this name" off. Text: "Reply two, under a name only." Click "Post". Say: "Mode two, an alias. The reader sees a name and no key."
5. Bob, third reply: click "Reply". Click "Under a name". Type "Bobcat". Turn on "Show my id with this name". Text: "Reply three, name and uid." Click "Post". Say: "The same alias, with the key next to it, as the option the prize asks for."
6. Bob, fourth reply: click "Reply". Click "Anonymous". Text: "Reply four, no id at all." Click "Post". Say: "Mode three. No name and no key. The post costs more proof of work, 21 bits instead of 18."
7. Alice: show all four replies on screen. Point at the four different badges.

### Scene 6. Identity rotation (6:00 to 7:15)

Screen: Alice, Accounts page, then the composer.

Say: "Using one key everywhere lets anyone link your posts. So Cairn rotates keys. You choose how often."

Click:
1. Alice: click "Accounts". Open the account "Alice".
2. Point at "How often do you want a fresh key?". Read the four choices: "Every board", "Every thread", "Every 7 days", "Never". Say: "The default is a key per board. Never is there, with its warning."
3. Click "Every thread". Click "Save".
4. Open the board and click "New thread". Point at the key preview in the composer. Say: "The preview shows the key readers will see before I post."
5. Click "Cancel".
6. Click "Accounts", then "Use a new key now". Click the confirm button. Say: "I can also rotate by hand. Older posts keep the key they were made with."
7. Return to the composer. Point at the changed key in the preview.

### Scene 7. Offline post, Outbox and Retry (7:15 to 9:00)

Screen: Alice.

Say: "If a send fails, the text stays on this device. I will show that."

Click:
1. Turn off Wi-Fi in the menu bar. Wait for the banner "Offline. Your posts are saved. They go out after you reconnect."
2. Alice: open the board. Click "New thread". Title: "Posted while offline". Text: "This text must not be lost." Click "Post".
3. Click "Outbox". Point at the row. Say: "The post is saved. It is pending, not lost."
4. Wait until the row says "Failed" with the reason in words. Say: "After six tries Cairn stops and asks me. I can use Retry now, Edit or Discard." Point at the three buttons. If this takes too long, stop the recording, wait, and start again from this click.
5. Turn Wi-Fi on. Click "Retry now". Say: "The same text goes out."
6. Wait for the chip to turn to "Sent". Click the board. Show the thread. In Bob, show that it arrived.

### Scene 8. Search and unread (9:00 to 10:00)

Screen: Bob.

Say: "Cairn keeps a local index. Search never leaves the device."

Click:
1. Bob: click "Boards". Point at the "New" chip and the unread count on the board.
2. Click the board. Point at the unread chips on the threads. Click a thread. Say: "It scrolls to the first unread post and marks the thread read."
3. Click "Back". Click "Mark all read". The chips go away.
4. Click the search field. Type "private". Press Enter. Click a hit. Say: "Search finds the post and opens the thread at that post."
5. Click the "This board" and "All boards" toggle once to show the scope.

### Scene 9. The Network page and the limits (10:00 to 11:00)

Screen: Alice.

Say: "Cairn does not flood the network. Each node limits what it sends and what it works on. The Network page shows the state."

Click:
1. Click "Network". Point at the link state, the peer count and "Catching up".
2. Point at the snapshot line. Say: "Storage snapshots are an extra layer, and they are best effort. Here the page says whether a snapshot is available."
3. Click "Technical details". Point at "Dropped" and the reasons. Say: "Posts that arrived and were not shown are counted by reason: unreadable, too many from one key, too many in one board."
4. Say: "A burst of three posts is allowed, then one every five seconds. The limits are in budget.rs, with tests."

### Scene 10. Alice and Bob go offline, Charlie joins and gets the history (11:00 to 12:30)

Screen: all three windows.

Say: "Now the late joiner. Alice and Bob go offline. Charlie has never used Cairn."

Click:
1. Close the Alice window. Close the Bob window. Say: "Both are off."
2. Open the Charlie profile. Click the Cairn tile.
3. Click "Begin". Type "Charlie". Click "Create account". Click "Skip for now". Click "Start the pile".
4. On Boards, point at "Catching up". Say: "Charlie has no copy. He asks the Logos Delivery Store nodes for the recent history."
5. Wait for "Open questions" to appear. Click it. Open the thread. Show the replies in all three modes.
6. Say: "Charlie got the history while Alice and Bob were offline. The history came from Delivery and its Store peers, and from other nodes online on logos.dev. It did not come from Alice or Bob. If no such node is online, a new joiner sees nothing old, and the app shows no error."
7. Switch to the terminal. Show the output of `scripts/late-joiner.sh` from `docs/e2e/`. Say: "This script tests the same thing without the UI. It prints PASS."

### Scene 11. How it is built (12:30 to 13:15)

Screen: `README.md` layout section, then the CI page.

Say: "The core is a Rust crate with no input or output, with tests. A glue crate talks to Logos Delivery. The UI is QML in small reusable components. Every post is signed and carries proof of work. Each node checks both. Licence is MIT and Apache 2.0."

Click: scroll the README layout table. Open the Actions tab and show the latest run. Say "CI is green" only when the run is green on the day.

### Scene 12. What this demo does not claim (13:15 to 14:00)

Screen: `README.md`, section "What is not proven".

Say, word for word: "These are the limits. Cairn does not hide your IP address. A node that you connect to can see that you connect. Mixnet routing is preferred, but it is not part of this build. Storage snapshots are best effort. They work only while a node that holds them is online. I have not shown a second node finishing a download on the real network. The guaranteed catch-up uses Delivery and the Store. Logos Chat is not used. This runs on the logos.dev network today. Testnet 0.4 has not launched. I will move to it after it launches. The public catalog is not live yet. And nobody outside the project uses this forum yet. The posts in this video were written for the demo."

Click: none.

## LP-0026 lines and scenes

Each row is a line of `docs/ideation/LP-0026.md`. The "State" column is the honest state on the day of writing.

| LP-0026 line | Scene | State |
|---|---|---|
| A number of realistic topics and organic conversations taking place | None | Not shown. Nobody outside the project uses it. Scene 12 says so. |
| Applications must not depend on any centralised server or service | 1, 10 | Shown. The `logos.dev` entry nodes are an open question for the organizers. |
| Use the Logos stack, eg: Logos Storage, Logos Delivery, Logos Chat | 5, 9, 10, 12 | Delivery shown. Storage is best effort and not proven. Chat is not used. |
| Testnet 0.4: the forum is deployed and operates end-to-end against Logos testnet 0.4 | 12 | Not met. Testnet 0.4 has not launched. Scene 12 says so. |
| Ability to have one or more accounts to post from | 3, 6 | Shown. |
| Ability to create new topics and reply to existing ones | 4, 5 | Shown. |
| Option to reply via unique id, or alias (alongside optional uid), or without revealing any id | 5 | Shown, four replies. |
| Consider privacy implication of keeping the same identity across the whole platform, or having manual or automated identity rotation | 6 | Shown, with automatic policies and manual rotation. |
| Optional extra: your own niche-specific flair/feature(s) | 8, 9 | Local search, unread state, and the Network page. |
| Provide a Logos Basecamp app GUI with local build instructions and loadable in Basecamp | 2, 11 | Shown. Build steps are in `README.md`. |
| Serve pre-built in a Logos module catalog for easier installation to Basecamp | 2 | Local test catalog only. The public catalog is an owner action. |
| The forum must be functional, and usable by a non-expert: navigation, browsing, clear error and pending states | 3, 4, 5, 7, 8 | Shown. No outside user test yet. |
| With sound software design/architecture (Supportability), reusable components | 11 | Shown in the README layout. |
| If offline when a msg is sent, an app has a means to obtain past msgs | 10 | Shown for a fresh joiner. A returning user who was offline for hours is not tested. |
| If sending a msg fails (eg offline), the text remains available locally to retry another time | 7 | Shown. |
| Does not flood the network | 4, 5, 9 | Limits and proof of work shown. No load test. |
| Software design/architecture is sound for the application | 11 | Shown. |
| CI must be green on the default branch | 11 | True only when the run is green on the day. The first run is an owner action. |
| A README documents end-to-end usage: deployment steps, program addresses, and step-by-step instructions via Basecamp app | 2, 11 | README exists. It has no program addresses, because Cairn has no chain program. |
| A recorded video demo of the end-to-end flow is included in the submission | All | This script. |
| Use of the blockchain module is out of scope | 11 | Not used. |
