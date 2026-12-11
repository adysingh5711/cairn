# First real run: Cairn UI and core together

Date: 2026-11-06. Host: Logos Basecamp 0.3.2 (portable build), macOS arm64. Network: `logos.dev`.
Check: `scripts/real-run.sh`. Result: PASS. Screenshots: `docs/screenshots/real-*.png`.

Until this run the UI only ran against a fake bridge (`ui/tests/FakeCore.qml`). This run uses the real `cairn_core` and the real `delivery_module` 0.3.3.

## What the run does
1. It builds the three portable packages: `cairn_core`, `cairn_ui` and `delivery_module` 0.3.3.
2. It installs them with `lgpm` into two new Basecamp profiles, `real-a` and `real-b`. They live in `~/.local/share/cairn-basecamp/`. Your own Basecamp profile is not touched.
3. It starts A and opens Cairn with the link `basecamp://app/cairn_ui`.
4. A makes an account, makes the board "Trailhead" and posts the thread "First stone".
5. The script then starts B as a new person. B makes an account, finds the board by catch-up, opens the thread and replies.
6. A sees the reply. Both profiles show the Outbox and the Network page.
7. The script takes a screenshot of each window at each step.

## The driver (why no one clicks)
macOS gave no click access here. `osascript` and `CGEvent` both fail without the Accessibility permission. The script therefore installs `scripts/real-run/Driver.qml` into a copy of `cairn_ui` in each profile. The driver loads the real Cairn UI unchanged. It presses the real buttons (`FrameButton.click()`) and fills the real fields. The shipped files in `ui/src` are not changed by the script.

What the driver does not test: real mouse hit-testing and keyboard focus. A person must check these once (see "Needs a human").

## Screenshots
| File | Shows |
|---|---|
| `real-a-onboarding.png` | First run, step 1. |
| `real-a-onboarding-account.png` | Step 2, account name typed. |
| `real-a-account-created.png` | Step 3, backup reminder. |
| `real-a-boards.png` | Boards, link up, "Catching up: 4 new posts". |
| `real-a-new-board-dialog.png`, `real-a-board-preparing.png`, `real-a-board-created.png` | Board created. |
| `real-a-composer.png`, `real-a-thread-pending.png`, `real-a-thread-sent.png` | Thread posted from A. |
| `real-b-onboarding.png` to `real-b-boards.png` | B's first run. |
| `real-b-boards-catchup.png` | B sees A's board by catch-up. |
| `real-b-thread-list-b.png`, `real-b-thread-b.png` | B reads A's thread. |
| `real-b-reply-composer.png`, `real-b-reply-pending.png`, `real-b-reply-sent.png` | B replies. |
| `real-a-a-sees-reply.png` | A sees B's reply. |
| `real-a-outbox-a.png`, `real-b-outbox-b.png` | Outbox. |
| `real-a-network-a.png`, `real-b-network-b.png` | Network page. |

## What worked
- Basecamp loads `cairn_ui`, `cairn_core` and `delivery_module` from a profile that `lgpm` filled. The portable packages load. Delivery 0.3.3 runs inside Basecamp 0.3.2 (the default profile has 0.4.0).
- `basecamp://app/cairn_ui` opens Cairn without a click.
- Every core call that the UI makes got a usable answer. The Store polled with no error.
- The link goes from connecting to online about 8 to 10 s after the window opens.
- A board is mined in 3.5 to 4.5 s. A thread or a reply shows as sent in about 4 s.
- The reply went from B to A in about 2 s. This is the gap between two screenshots, so the error is up to 3.5 s.

## Catch-up time
Run 5, a fresh profile B while A stayed online:
- B's link was online 8.4 s after its window opened.
- B saw A's board 8.0 s after B made its account. The banner said "Catching up: 8 new posts".
- B saw A's thread 16.0 s after B made its account.
- A fresh A also caught up 4 to 6 posts that earlier tests had left on the network (a board with 2 threads) within 15 s of its start.

The Store layer did this work (`received_store` counted 8). We did not test a profile that is offline for hours.

## Integration bugs found
1. Nobody called the core `start`. Delivery never came up. The banner said "Connecting to the Logos network" for ever, and posts stayed in the Outbox. The fake bridge hid this, because it answers every method.
   Fix: `ui/src/Store.qml`. The first tick calls `Core.start(bridge, "", ...)` once.
2. After a new board was mined, Boards showed it twice: once as "Preparing" (the Outbox entry) and once as a real board. See `real-a-board-created.png`.
   Fix: `ui/src/pages/BoardsPage.qml`. A "Preparing" row is hidden when its board id is already in the list. New test: `test_mined_board_is_listed_once` in `ui/tests/tst_pages.qml`.

## Fixed after the first run: stuck "sending", rail icon, base size
1. A board's Outbox entry stayed "sending" for over 2 minutes in 2 of 3 runs (logs of those runs are gone).
   - What it was not: request id mapping and lost events in the normal flow. A run with timestamped tracing in `cairn_core` (every send, request id, route and Delivery event) showed every `messagePropagated` and `messageSent` reach the core within 1 ms of Delivery logging it, and every own post map to its outbox key before the outcome was read. The `subscription LOST` warnings in the kept log are at shutdown (after `CAIRNRR DONE`), not mid-run. In that log the board turned "sent" within the driver's 15 s sampling window.
   - Root cause: the outbox trusted one source only, Delivery's send events, and waited 120 s before it acted on silence. The SDK states that events fired while it re-arms a lost subscription are dropped ("unrecoverable"). One dropped event left the entry "sending" for 2 minutes, then it was sent again and could wait again with no end.
   - Fix (`logic/src/outbox.rs`, `src/net.rs`): (a) our own event coming back from the network, live or from the Store, marks its entry Sent. The trace shows Delivery echoes our own message to our subscription about when it reports `messagePropagated`. (b) `Sending` with no answer goes back to `Queued` after 30 s, not 120 s, and goes out again with the same bytes and id (receivers dedupe). (c) After 6 tries with no answer the entry is Failed ("no answer from the network") with Retry, not "sending" for ever.
   - Delivery 0.4 update: a node no longer receives its own publish, so (a) now only fires for the Store or a peer replaying our event; the normal confirmation is `messagePropagated` or `messageSent`, keyed by message hash. A send that Delivery refuses (NotConnected, RateLimited, no shard, 50 in flight) gets no event: the entry stays pending (Failed with a timer, no try used up, again every 30 s). `messageError` NotPropagated is retried with the usual backoff and cap. NotStored fails the entry for the user (Retry), or, when the entry is already Sent, shows on the Network page.
   - Tests: `lost_send_events_never_leave_an_entry_sending` (outbox) and `a_post_whose_send_events_are_lost_is_sent_again_then_waits_for_retry` (two nodes on the fake bus with send events dropped; fails without the fix).
2. The Cairn tile in the Basecamp rail was a plain square. The manifest path was right (`icons/cairn.png` becomes `assets/icon.png`, as for Pukaar). The PNG itself was a flat placeholder. It is now the cairn mark (`MotifCairn`, gold on transparent, 256 px).
3. `Tokens.px(n)` is now `n * max(1, baseSize / 13)`. At Basecamp's 13 pt base, body text is 14 px and chips are 12 px, as designed. A larger system font scales up; nothing scales below the design.

### Three runs after the fix (2026-11-06)
| Run | Board | Thread | Reply (B) | B saw board / thread | A saw reply |
|---|---|---|---|---|---|
| 1 | sent, 1 try | sent in 4.0 s, 1 try | sent in 5.5 s | 8.0 s / 15.5 s | 93.5 s from start |
| 2 | sent, 1 try | sent in 3.5 s, 1 try | sent in 10.5 s | 8.5 s / 16.5 s | 102.5 s |
| 3 | sent, 1 try | sent in 3.5 s, 1 try | sent in 3.5 s | 8.5 s / 16.5 s | 98.0 s |

Every entry reached "sent" with one try, in every run. The driver samples the Outbox every 15 s, so the board's exact time is not measured; it was "sent" at the first sample after it was mined. No `subscription LOST` warning during any run.

## Seen, not fixed
- The public network keeps old boards. Each run adds one more "Trailhead" board. The driver takes the first one in the list (the most recent). A clean run needs no cleanup.
- Basecamp itself logs `Failed to CREATE_NODE ... Should create metadata store` for its own `storage_module`. It is not from Cairn.

## Real fonts and sizes in Basecamp
From the driver log:
- `Tokens.baseSize` is 13 (not 10, not 14). The system font is `.AppleSystemUIFont` at 13 pt.
- Before the fix `Tokens.px(14)` was therefore 13, and all sizes were about 7% smaller than the 14 px design. Now `px(14)` is 14 (see above).
- Serif is "Hoefler Text" (the second name in the list; "Iowan Old Style" is not installed). Sans is `.AppleSystemUIFont`. Mono is `monospace`.
- The dark theme was on, because the system was dark. The view was 1503 by 861 points. The rail is open, and the wide margin is used.
- Hoefler Text looks right in the screenshots. The small caps "Cairn" in the rail and the board titles read well.

## Needs a human
- Click the Cairn tile in the Basecamp rail once, and click through one flow with the mouse. This tests hit-testing, focus rings and the Esc and Backspace keys. The driver cannot.
- Give Terminal (or your IDE) the Screen Recording permission, so `screencapture` shows the Basecamp window.
- Optional: grant Accessibility to Terminal. Then a click tool could replace the driver.

## Manual run
`scripts/real-run.sh --manual` installs the plain packages in both profiles, starts both, opens Cairn in each and stops. Then:
1. In A: Begin, type a name, Create account, Skip for now, Start the pile, name the board, Create board.
2. Open the board, New thread, write a title and text, Post.
3. In B: do the same account steps. Wait for the board to appear (about 10 to 20 s). Open the thread, Reply, Post.
4. Look at Outbox and Network in both.
5. Stop: `kill $(cat $TMPDIR/cairn-real-run/a.pid) $(cat $TMPDIR/cairn-real-run/b.pid)`.

Run again: `scripts/real-run.sh` (add `SKIP_BUILD=1` to reuse `result-core` and `result-ui`). It wipes only `real-a` and `real-b`.

## Forum end to end and returning user (2026-11-13): PASS
Both scripts ran on `logos.dev` with the Delivery module 0.3.3 dev build and `logosctl` as the host. `scripts/lib-host.sh` maps the old `logoscore` flags, and it needed no change.

**Forum end to end** (`scripts/forum-e2e.sh`, log `docs/e2e/forum-e2e-2026-11-13.out`): PASS, all 11 steps. A and B were Ready in 6 to 8 s. B found the board and the thread through catch-up (`received_store` 2). B's reply reached A. A's post written while offline stayed `queued`, then went out with the same id, and B saw it.

**Returning user** (`OFFLINE_MIN=10 scripts/returning-user.sh`, log `docs/e2e/returning-user-2026-11-13.out`): PASS. B was offline from 23:23:47 to 23:33:47, with A gone. B started again, was Ready in 7 s, and showed all 3 replies. The result line is: `PASS: B showed all 3 replies after 10 min offline`.

Which layer caught up: Delivery backfill. The B log shows "recv service backfilling missed messages after coming back online" and "missed messages detected, checking store" (`missedCount=2`). The `logos.dev` Store node was queried 4 times. B counted `received` 3 and `received_store` 0. This run did not use the peer digest or Storage layers.

A first run of `forum-e2e.sh` failed. The cause was timing, not the product. The dev build of `cairn_core` is not optimised, so mining a board takes about 70 s. The script waited only 60 s for "sent", so it saw no board and failed every step after it (log kept as `docs/e2e/forum-e2e-2026-11-13-run1.out`). The waits for "sent" and "queued" are now 300 s in both scripts. The second run passed. The 60 s waits would pass again with a release build.

Delivery module: v0.3.3. Core: `cairn_core` 0.0.1, built from this repo with Nix on this Mac. The `cache.nix.logos.co` cache was unreachable during the build, so Nix built from source.
