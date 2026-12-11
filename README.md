# Cairn: a private forum for Logos

A cairn is a pile of stones that travellers add to without signing them. In Cairn, every post is a stone. The author is optional. A person who arrives later can read the whole pile.

Cairn is a forum that runs as a Logos Basecamp app. It has no server. Every user keeps a full copy of the boards they follow. Posts travel over Logos Delivery. This is our submission for [LP-0026](https://github.com/logos-co/lambda-prize/blob/master/prizes/LP-0026.md).

Status: it runs end to end on the `logos.dev` network in Basecamp. The pins target Basecamp 0.4.1. Some LP-0026 items are not done yet. Read "What is not proven" and `docs/SUBMISSION-CHECKLIST.md` before you judge it.

## Screenshots

Taken from a real run of two Basecamp profiles (`docs/real-run.md`). The theme follows the system.

| First run | A thread, sent | Reply with a choice of identity |
|---|---|---|
| ![Onboarding](docs/screenshots/real-a-onboarding.png) | ![A thread](docs/screenshots/real-a-thread-sent.png) | ![Reply composer](docs/screenshots/real-b-reply-composer.png) |

| Outbox | Network page |
|---|---|
| ![Outbox](docs/screenshots/real-a-outbox-a.png) | ![Network](docs/screenshots/real-a-network-a.png) |

## Features, mapped to LP-0026

| LP-0026 item | What Cairn does | Where to look |
|---|---|---|
| One or more accounts | You make as many accounts as you want. An account is one secret seed on your device. You can export an encrypted backup and import it on another device. | Accounts page, `core/rust-lib/logic/src/keys.rs`, `backup.rs` |
| Topics and replies | Boards hold threads. Threads hold replies. You can edit or retract your own post. A board moderator can hide a post. You can mute an author for yourself. | Boards page, `logic/src/event.rs` |
| Three reply modes | Each post has a mode. "As you" shows your key. "Under a name" shows an alias, with your key id as an option. "Anonymous" shows no id and uses a one-time key. | `Who::{Uid, Alias, Anonymous}` in `event.rs`, `ui/src/components/ModePicker.qml` |
| Identity rotation | An account has a rotation policy: Never, per board (the default), per thread, or time based (every N days). "Rotate now" starts a new epoch. An identity preview shows the key you are about to use. | `Policy` in `keys.rs`, `PolicyPicker.qml` |
| Offline catch-up | Four layers fill the gaps, see below. | `docs/m0-findings.md`, `docs/history-node.md` |
| Unread markers and search | A quiet "3 unread" chip on boards and threads, "New" on threads you never opened, a count on the Boards item, and "Mark all read". A thread opens at its first unread post. Search (press `/` or Ctrl/Cmd+K) looks through the posts on this device, all boards or one, and opens the match. | `ui/src/SearchState.qml`, `SearchPage.qml`, `logic/src/unread.rs` |
| Failed send keeps the text | A post goes into a saved outbox first. A failed post stays there with Retry, Edit and Discard. Drafts are saved. | `logic/src/outbox.rs`, Outbox page |
| No network flood | Proof of work for each post, send budgets, intake limits and receive caps. | `logic/src/budget.rs`, `logic/src/pow.rs`, Network page |
| Basecamp GUI | Two packages: `cairn_ui` (QML) and `cairn_core` (Rust). | `ui/`, `core/` |
| Logos Delivery | Posts, digests and snapshot pointers go over Delivery. | `core/rust-lib/src/link.rs` |
| Logos Storage | Optional. Daily board snapshots, best effort. Not proven, see below. | `core/rust-lib/src/store_blob.rs`, `docs/history-node.md` |
| Logos Chat | Not used yet. | `docs/decisions.md` D11 |
| Blockchain | Not used. LP-0026 puts it out of scope. There are no program addresses. | |

### Offline catch-up layers

1. Delivery backfill. When you come back online, Delivery fetches the messages that you missed.
2. Store query. Cairn asks the Store peers for messages since you last saw one. The query reaches back at most 71 hours. This is the measured Store retention of the Logos fleet (about 72 hours).
3. Peer digest sync. Peers compare short digests and send each other what is missing.
4. Storage snapshots. One signed snapshot per board and day. Best effort. See "What is not proven".

A new user with an empty replica sees "Catching up" on the Boards page, not an empty page.

### The outbox

A post is Queued, then Sending, then Sent or Failed. A post that gets no answer in 30 seconds goes back to Queued and is sent again with the same bytes and id. Receivers drop the copy. The wait between tries is 10 s, 30 s, 2 min, 10 min and 30 min. After 6 tries the post is Failed and waits for you. When your own post comes back from the network, it is marked Sent, even if Delivery lost the send event (`docs/real-run.md`).

### Flood control

Each post needs proof of work: 18 bits for a post, 21 for an anonymous post, 23 for a new board and 14 for an edit (`pow.rs`). You can send a burst of 3 posts, then one every 5 seconds, at most 20 in 10 minutes. All your sends together stay under 60 in 10 minutes. Messages that peers ask you to send have their own limit of 40 in 10 minutes. Digest and Have messages from peers are rate limited before Cairn does any work for them. The limits are in `logic/src/budget.rs`, with tests.

The threat model, with a named test for each limit, is in [docs/security.md](docs/security.md).

## Install

### From the module catalog

TODO: the catalog is not public yet. When it is, the steps are:

1. Open Logos Basecamp 0.4.1.
2. Open Package Manager and choose Add repository.
3. Paste `<TODO: catalog URL, for example https://raw.githubusercontent.com/OWNER/CATALOG/main/logos-repo.json>`.
4. Install `cairn_ui`. Basecamp installs `cairn_core` and `delivery_module` 0.4.1 with it, plus the RLN modules that Delivery needs (`docs/pins.md`).
5. Open Cairn from the rail.

The same flow works today with a local test catalog. See `docs/catalog.md`. It has not been tried with a public catalog yet, and `delivery_module` coming from the official catalog is not proven.

### Build from source

You need Nix with flakes. Basecamp is not part of the package. Pins are in `docs/pins.md`.

```sh
nix build ./core#lgx-portable --out-link result-core
nix build ./ui#lgx-portable --override-input cairn_core path:./core --out-link result-ui
python3 scripts/check-lgx-manifest.py result-core/*.lgx core/metadata.json
python3 scripts/check-lgx-manifest.py result-ui/*.lgx ui/metadata.json
```

A local build holds only your own platform (the host variant). Then install the two `.lgx` files and `delivery_module` 0.4.1 into a Basecamp profile with `lgpm` (the package manager that Basecamp uses). The commands are in `docs/catalog.md` ("Install check without the GUI"). `scripts/real-run.sh` does all of this for you in two test profiles.

Program addresses: none. Cairn has no chain program. The network is `logos.dev`, set in `core/rust-lib/logic/src/lib.rs`.

## Use it in Basecamp

1. First run. Read the four steps. Pick a name, a nickname or no name. Choose Create account. Your keys live on this device only. Make a backup now, or choose Skip for now and do it later in Accounts.
2. Wait for the banner "Connecting to the Logos network" to go away. This takes about 10 seconds.
3. Boards page. Choose New board. Name it. A board needs proof of work, so it shows "Preparing" for a few seconds, then it appears.
4. Open the board and choose New thread. Write a title and text. At the bottom, pick how readers see you:
   - As you: your key id shows.
   - Under a name: type an alias. You can add your key id.
   - Anonymous: no id. The post waits up to 20 seconds before it goes out.
   Choose Post. The post shows "Pending", then "Sent".
5. Open the thread and choose Reply. Make one reply in each mode.
6. Test the identity policy. In Accounts, change the policy to "Per thread". The identity preview in the composer changes. Choose Rotate now to start a new epoch.
7. Test offline. Turn off your network. Post. The post stays in the Outbox as Pending. Turn the network on. The post goes out. If it fails 6 times, use Retry, Edit or Discard.
8. Test catch-up. Run a second profile (see below). Post from the first profile while the second is closed. Open the second profile. The Boards page shows "Catching up" and then the new posts.
9. Network page. It shows link state, peers, the catch-up state, the snapshot state and counters. Open "Technical details" for dropped posts and the reasons.
10. Settings. Reduce motion, the muted list, and the network name (read only). "How Cairn works" in the rail has the plain-language help.

Keys: Ctrl+1 to Ctrl+5 switch pages. Esc or Backspace goes up one level.

### Run two profiles for a demo

```sh
scripts/real-run.sh            # builds, installs into two profiles, and drives the UI with a test driver
scripts/real-run.sh --manual   # installs the plain packages, starts both profiles, and stops. You click.
SKIP_BUILD=1 scripts/real-run.sh   # reuse result-core and result-ui
```

It needs macOS, `/Applications/LogosBasecamp.app`, Nix, and permission to record the screen. It wipes only the profiles `real-a` and `real-b` in `~/.local/share/cairn-basecamp`. Your own profile is not touched. Details are in `docs/real-run.md`.

## Tests and CI

Run on 2026-11-07 on one Mac (macOS arm64):

| Suite | Command | Result |
|---|---|---|
| Logic crate (no IO) | `cd core/rust-lib/logic && cargo test` | 123 passed, 0 failed |
| Core crate (Logos glue) | `cd core/rust-lib && cargo test` | 46 passed, 0 failed |
| UI (QML, offscreen) | `scripts/qmltest.sh` | 137 passed, 0 failed |

The core crate test needs the Rust SDK source that the module builder stages. See `docs/pins.md`.

Scripts that use the real `logos.dev` network (they need `logoscore` and Nix):

- `scripts/two-node.sh`: two nodes, one message.
- `scripts/forum-e2e.sh`: board, thread, reply, an offline post, and the same post delivered later.
- `scripts/late-joiner.sh`: a fresh node reads old messages from the Store.
- `scripts/snapshot-e2e.sh`, `scripts/storage-two-node.sh`: Storage snapshots. These do not pass, see below.

Dated results are in `docs/m0-findings.md` and `docs/real-run.md`.

CI: the workflow is `.github/workflows/ci.yml`. It has four jobs: `logic`, `core`, `qml` and `build`. It has not run yet, because the repository has no public remote. We do not claim that CI is green.

## Project layout

| Path | What it holds |
|---|---|
| `core/rust-lib/logic/` | The forum rules as a Rust crate with no IO: events, keys, rotation, outbox, budgets, proof of work, snapshots, sync. Time and randomness are passed in, so tests drive them. |
| `core/rust-lib/src/` | The Logos glue: `link.rs` (Delivery), `net.rs` (the network loop), `forum.rs` (the module API), `store_blob.rs` (Storage). |
| `ui/src/` | The Basecamp UI in QML: `pages/`, `components/`, `theme/`, `js/`. |
| `ui/tests/` | QML tests and a fake core. |
| `scripts/` | Checks that run on the real network, and the two-profile run. |
| `docs/` | `decisions.md`, `pins.md`, `catalog.md`, `m0-findings.md`, `real-run.md`, `history-node.md`, `SUBMISSION-CHECKLIST.md`. |
| `FURPS.md` | The FURPS self-assessment. |

## What Cairn cannot hide and what is not proven

Read this section before you trust Cairn with anything that matters.

What Cairn cannot hide:

- Your IP address is visible to the network. Cairn asks Delivery for mix routing set to "Preferred". If mix is not usable, Cairn falls back to the plain path. It is not "Required". We did not test whether mix routing carried our posts (`logic/src/lib.rs`).
- An anonymous post has no id on the network. This device still remembers that the post is yours, so that you can edit or retract it. Anyone with your device can see this. The UI says so.
- An alias is not unique. Two people can use the same alias. Treat an alias as a nickname, not as proof of who wrote the post.
- Account seeds are plain files on your device (mode 0600) until an app lock exists. Make an encrypted backup. Do not use Cairn on a device that you do not control.
- "Never" rotation lets anyone link all your posts to one key. The default is one key for each board.
- All posts are public. Anyone can read them.

What is not proven:

- Storage snapshots are best effort. We built and tested the format, the checks and the retry rules. The upload side works on the real node. On the real network no second node finished a download of a snapshot in the 2026-11-07 runs. Whole blobs of 1 KiB and 8 KiB passed once, and blobs of 16 KiB and more failed in one run. So we have not shown that a history node serves a snapshot after the publisher goes offline. The evidence is in `docs/m0-findings.md` (M0-g, M0-h, M0-i, M0-k). On 2026-11-14 a 16 KiB blob passed two times in a row when the downloader called `connect` to the holder first (M0-k). The snapshot check still failed, because the announcement carries no holder address. Snapshots stay experimental. The guaranteed catch-up is layers 1 to 3.
- We re-pinned to the 0.4 modules (Delivery 0.4.1, Storage 3.1.0, Basecamp 0.4.1; `docs/pins.md`, decision D5). We still run on `logos.dev` with RLN off. Upstream now recommends `logos.test` (RLN on). We have not moved, and the choice is open (decision D13).
- `logos.dev` has no RLN (rate limiting with a membership proof). Spam control is proof of work plus rate limits. This is weaker than RLN. Decision D2 has the reasons.
- A returning user who was offline for hours is not tested. Store retention is not measured.
- `scripts/returning-user.sh` failed once on a send stall under 0.4.1 and passed on retry (`docs/e2e/returning-user-2026-12-11-try1.out`).
- We ran only on one machine, on macOS. No cross-machine, Linux or Windows run.
- The Basecamp run used a test driver, not a human mouse and keyboard (`docs/real-run.md`, "Needs a human").
- There is no organic use yet. See `docs/SUBMISSION-CHECKLIST.md`.
- Logos Chat is not used.

## History nodes

Cairn saves one snapshot of each board for each day in Logos Storage. A snapshot holds at most 128 KiB. It is stored as parts of 8 KiB. A new user can try to read old posts from it. Storage snapshots are best effort. If no snapshot is available, the app works and shows no error. The Network page then says "snapshot: not available yet". A volunteer can run a history node, which downloads and keeps every snapshot (`scripts/history-node.sh`). That a history node serves a snapshot is not proven. See `docs/history-node.md`.

## License

Dual licensed under the MIT License (`LICENSE-MIT`) and the Apache License 2.0 (`LICENSE-APACHE`). Third-party notices are in `THIRD_PARTY_LICENSES`.
