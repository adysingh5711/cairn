# Solution: LP-0026, Cairn: a private forum for Logos

**Submitted by:** TODO (owner: add your name or team name)

This file follows the solution template (`solutions/LP-0000.md` in `logos-co/lambda-prize`). It is a draft. Items marked TODO need the owner. The list of everything that is open is in `docs/SUBMISSION-CHECKLIST.md`.

## Summary

Cairn is a forum that runs as a Logos Basecamp app. Users keep a full copy of the boards they follow. Posts travel over Logos Delivery. There is no server that we run. Each post has a mode: as you, under a name, or anonymous. Accounts rotate their keys by a policy. A saved outbox keeps a failed post for a retry.

## Repository

- **Repo:** TODO (owner: make the repository public and put the URL here)
- Catalog: TODO (owner: create the catalog repository, see `docs/catalog.md`)

## Approach

- The forum rules are a Rust crate with no IO (`core/rust-lib/logic`). Time and randomness are passed in, so tests drive them. The Logos glue (`core/rust-lib/src`) is thin. The UI is QML (`ui/src`).
- Every post is a signed event with a proof of work. Each node checks both and keeps its own copy. A forum needs no server for this.
- We chose `logos.dev` with proof of work and rate limits, not RLN. A self-run RLN service needs funds and an always-on host. That breaks "no central server" and "clean environment" (`docs/decisions.md` D2). The network name is one setting.
- Catch-up has four layers so that one failure does not lose history (D3).
- We tried to make Storage snapshots the fourth layer. The format works. Transfers between nodes on the real network stalled (`docs/m0-findings.md`, M0-f to M0-i). We kept the code, called it best effort, and did not count on it.
- Why the Logos stack: Delivery lets users publish without a host. A centralised forum can remove a post or read who wrote it. Here no operator exists to do that.

## Success Criteria Checklist

- [ ] Realistic topics and organic conversations. TODO. Nothing is published, so there are no real users. Owner action.
- [x] No centralised server or service. Each client holds a full replica. The `logos.dev` entry nodes are the Logos network, not ours. Optional history nodes are run by volunteers.
- [x] Logos Delivery is used for posts (`core/rust-lib/src/link.rs`, `docs/m0-findings.md`).
- [ ] Logos Storage is used, but not proven (see Functionality). Logos Chat is not used.
- [ ] Testnet 0.4. Not met. The network has not launched. We run Delivery 0.3.3 on `logos.dev`.
- [x] One or more accounts.
- [x] Create topics and reply.
- [x] Reply by uid, by alias (with an optional uid) or without an id.
- [x] Identity rotation: never, per board, per thread, time based, and manual.
- [x] Basecamp app with local build instructions (`README.md`). It loads in Basecamp 0.3.2 (`docs/real-run.md`).
- [ ] Pre-built in a module catalog. TODO. A local test catalog works (`docs/catalog.md`). No public catalog.
- [ ] Usable by a non-expert. Partly. Pending and error states exist. No test with a real non-expert yet.
- [x] Reusable components: the logic crate has no IO, and the UI has about 40 QML components.
- [x] Offline catch-up. Proven for a fresh joiner. Not proven for a user offline for hours.
- [x] A failed send keeps the text for a retry.
- [x] Does not flood the network. By design and by unit test. No load test.
- [ ] CI green on the default branch. TODO. The workflow exists and has never run. Owner action.
- [x] README with usage steps. There are no program addresses.
- [ ] Recorded video demo. TODO. Owner action.
- [x] FURPS self-assessment (this file).
- [x] MIT and Apache-2.0 dual license.

## FURPS Self-Assessment

### Functionality

Status: core functions done. Two extras are not proven.

- Accounts: many accounts per device, encrypted backup and import. Evidence: `keys.rs`, `backup.rs`, `ui/tests/tst_account_pages.qml`.
- Boards, threads, replies, edit, retract, moderator hide, local mute. Evidence: `event.rs`, `reducer.rs`, `ui/tests/tst_thread.qml`. Real run: profile A posts, profile B replies, A sees it (`docs/real-run.md`).
- Three reply modes, per post. Evidence: `Who` in `event.rs`, `ui/tests/tst_composer.qml`.
- Rotation policies: Never, per board, per thread, time based, and Rotate now. An identity preview shows the key before you post. Evidence: `keys.rs` tests.
- Gaps:
  - Storage snapshots do not work between nodes on the real network. Evidence: `docs/m0-findings.md` (M0-g to M0-i). Layers 1 to 3 give the guaranteed catch-up.
  - No Chat. No images. No search. No unread markers.
  - Testnet 0.4 not run. The switch is the preset plus the pins (`docs/pins.md`).
  - Aliases are not unique. Anonymous posts are remembered on the posting device.

### Usability

Status: partly shown.

- A four-step first run, a "How Cairn works" sheet, a Sent chip, and a "Preparing" state with a plain explanation. Evidence: `docs/screenshots/real-*.png`.
- Pending, failed and empty states. An empty board shows "Catching up" while sync runs.
- Keys: Ctrl+1 to Ctrl+5, Esc to go up.
- Gaps:
  - No catalog install. The install steps in `README.md` have a TODO.
  - No person tried it with a mouse and keyboard in Basecamp. The real run used a test driver.
  - No hallway test with a non-expert.

### Reliability

Status: shown for one machine.

- Outbox. A post is saved before it is sent. Retry with back-off. Failed after 6 tries. A post with no answer in 30 s is sent again with the same id, and receivers drop the copy. Our own post coming back marks it Sent. Evidence: `outbox.rs` tests, `docs/real-run.md` (three runs, every entry Sent in one try).
- Catch-up. `scripts/late-joiner.sh` passed twice: a fresh node read 3 messages from the Store. In the real run a fresh profile saw a board in about 8 s and a thread in about 16 s. `scripts/forum-e2e.sh` gave 12 PASS on 2026-11-07, including an offline post that was delivered later.
- Every exported core method runs inside `catch_unwind`, so a Rust panic does not stop the Basecamp host.
- Gaps: a user offline for hours is not tested. Store retention is not measured. Only one machine was used.

### Performance

Status: limits set and tested in code. Not load tested.

- Proof of work: 18 bits for a post, 21 anonymous, 23 for a board, 14 for an edit. A board takes 3.5 to 4.5 s on our Mac.
- Send limits: burst 3, then 1 per 5 s, at most 20 in 10 min. 60 in 10 min for all sends. 40 in 10 min for answers to peers. Intake limits on peer messages before any work. Evidence: `budget.rs` tests, including forged requests.
- The Network page shows counters and dropped posts with reasons.
- Gaps: no measure of many users. The proof of work cost on a slow device is not measured.

### Supportability

Status: structure good, CI not run.

- Tests run on 2026-11-07: logic crate 123 passed, core crate 46 passed, QML 137 passed. All with 0 failed.
- CI: `.github/workflows/ci.yml` has jobs `logic`, `core`, `qml` and `build`. It has never run. Status: not green, not red, not run. TODO: owner pushes the repository and fixes what fails.
- Pins are exact and in one table (`docs/pins.md`). Decisions are in `docs/decisions.md`. Run logs are dated (`docs/m0-findings.md`, `docs/real-run.md`).
- A CI guard stops regex literals in the UI code, which can crash under Basecamp's hardened runtime.
- Gaps: no run from a clean machine. The Rust SDK source is staged by Nix and is not in git. No `security.md` threat model (the limits are in `README.md`). Account seeds are plain files until an app lock exists.

## Supporting Materials

- `README.md`: usage, build, limits.
- `docs/SUBMISSION-CHECKLIST.md`: every LP-0026 line with its state.
- `docs/real-run.md` and `docs/screenshots/`: the two-profile run.
- `docs/m0-findings.md`: network checks, including the failed Storage runs.
- Video: TODO. Owner records a narrated walkthrough. It must show setup, all three modes, rotation, the offline outbox and retry, catch-up with a peer offline, the Network page, and the limits above.

## Terms & Conditions

TODO (owner): in the final submission, state that you read and agree to the [Terms & Conditions](https://github.com/logos-co/lambda-prize/blob/master/TERMS.md).
