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

## Seen, not fixed
- In 2 of 3 runs a board's Outbox entry stayed "sending" for over 2 minutes. The Delivery log said the message was propagated. In the other run it turned "sent" within about 60 s. The thread and reply entries always turned "sent" in about 4 s. A possible cause: the log shows `subscription LOST` warnings for `messagePropagated`, `messageSent` and `messageError` from `cairn_core`. Events that arrive during a re-arm are lost. The board still reached B. Next step: in `core/rust-lib/src/net.rs`, let a "sending" entry expire to a re-check (for example match against the Delivery send state at each tick).
- The Cairn tile in the Basecamp rail shows a plain grey-blue square, not the Cairn icon. Check that `icons/cairn.png` is in the package and that the manifest `icon` path is right.
- The public network keeps old boards. Each run adds one more "Trailhead" board. The driver takes the first one in the list (the most recent). A clean run needs no cleanup.
- Basecamp itself logs `Failed to CREATE_NODE ... Should create metadata store` for its own `storage_module`. It is not from Cairn.

## Real fonts and sizes in Basecamp
From the driver log:
- `Tokens.baseSize` is 13 (not 10, not 14). The system font is `.AppleSystemUIFont` at 13 pt.
- `Tokens.px(14)` is therefore 13. All sizes are about 7% smaller than the 14 px design. Body text is 13 px. The hero is 37 px, h1 is 28 px.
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
