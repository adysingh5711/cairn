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
- [ ] Testnet 0.4. Partly met. We re-pinned to the 0.4 modules (Delivery 0.4.1) and the final-tree check passed 8 of 8 steps (`docs/e2e/`, dated 2026-12-11). We still run on `logos.dev` with RLN off. The network policy is open (`docs/decisions.md` D13).
- [x] One or more accounts.
- [x] Create topics and reply.
- [x] Reply by uid, by alias (with an optional uid) or without an id.
- [x] Identity rotation: never, per board, per thread, time based, and manual.
- [x] Basecamp app with local build instructions (`README.md`). It loads in Basecamp 0.3.2 (`docs/real-run.md`, a 2026-11-06 run). The pins now target Basecamp 0.4.1 (`docs/pins.md`).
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

## Evidence Table

One row for each line of LP-0026. States: Done, Partly, Not yet, Owner action. A video scene is the plan in `docs/video-script.md`. The video is not recorded, so a scene is not proof. Run logs are in `docs/e2e/`. Test names are in `core/rust-lib/logic/src`, `core/rust-lib/src` and `ui/tests`.

| Criterion | State | Proof |
|---|---|---|
| Realistic topics and organic conversations | Owner action | None. Nobody outside the project uses Cairn. The video script says so in Scene 12 (`docs/video-script.md`). |
| No centralised server or service | Done | Each client holds a full replica (`core/rust-lib/logic/tests/convergence.rs`, test `any_delivery_order_with_duplicates_gives_the_same_state`). `docs/decisions.md` D2 and D8. The `logos.dev` entry nodes are an open question for the organizers (`docs/SUBMISSION-CHECKLIST.md`). |
| Logos Delivery for posts | Done | `docs/e2e/forum-e2e-2026-11-13.out` (12 PASS), `docs/e2e/late-joiner-2026-11-13.out`, `docs/e2e/returning-user-2026-11-13.out`, `docs/real-run.md`. |
| Logos Storage | Partly | Experimental. Tests: `a_snapshot_is_published_once_and_a_node_with_no_history_recovers_from_it_alone` (`core/rust-lib/src/net.rs`) and the snapshot tests in `core/rust-lib/logic/src/snapshot.rs`. Real network: a 16 KiB download passed twice (`docs/e2e/storage-two-node-connect-run1-2026-11-14.out`, `docs/e2e/storage-two-node-connect-run2-2026-11-14.out`), the snapshot check failed (`docs/e2e/snapshot-e2e-2026-11-14.out`). `docs/m0-findings.md` M0-k. `docs/decisions.md` D8 and D12. `docs/security.md` section 14. |
| Logos Chat | Not yet | Optional. Not used. `docs/decisions.md` D11. |
| Testnet 0.4, end to end | Partly | The re-pin is done: Delivery 0.4.1, builder 0.4.0, Storage 3.1.0, Basecamp 0.4.1 (`docs/pins.md`, `docs/decisions.md` D5). The 2026-12-11 runs in `docs/e2e/` use `logos.dev` with RLN off. Whether to move to `logos.test` is open (`docs/decisions.md` D13). |
| One or more accounts | Done | Tests in `core/rust-lib/logic/src/keys.rs` (`accounts_are_isolated`) and `core/rust-lib/logic/src/backup.rs`. UI: `ui/tests/tst_account_pages.qml`. Video: Scene 3 and 6. |
| Create topics and reply | Done | `core/rust-lib/logic/src/reducer.rs` (`replies_form_a_tree_through_parent`). `docs/e2e/forum-e2e-2026-11-13.out` (steps 1 to 3). `docs/real-run.md` (A posts, B replies). `ui/tests/tst_thread.qml`. Video: Scene 4 and 5. |
| Reply by uid, by alias, or without an id | Done | `core/rust-lib/logic/src/event.rs` (`every_who_mode_roundtrips_on_thread_and_reply`, `alias_without_uid_carries_no_uid_bytes`), `core/rust-lib/logic/src/reducer.rs` (`who_modes_show_the_right_author`), `ui/tests/tst_composer.qml`. `docs/security.md` section 3. Video: Scene 5. |
| Identity rotation or a policy for it | Done | `core/rust-lib/logic/src/keys.rs` (`manual_rotation_changes_keys`, `time_based_rotates_on_day_boundaries_since_creation`, `anonymous_keys_always_differ`). `docs/security.md` sections 4 and 5. Video: Scene 6. |
| Optional extra: own flair | Done | Local search (`core/rust-lib/logic/src/search.rs`, `ui/tests/tst_search.qml`), unread markers (`core/rust-lib/logic/src/unread.rs`, `ui/tests/tst_unread.qml`), Network page (`ui/src/pages/NetworkPage.qml`). Video: Scene 8 and 9. |
| Basecamp GUI with local build steps, loadable in Basecamp | Done | `README.md` (build steps). `docs/real-run.md` (loads in Basecamp 0.3.2 with a test driver in the 2026-11-06 run, screenshots in `docs/screenshots/`). No person has used it with a mouse and keyboard yet. Video: Scene 2 and 11. |
| Pre-built in a Logos module catalog | Owner action | A local test catalog works (`docs/catalog.md`). No public catalog exists. |
| Usable by a non-expert, clear error and pending states | Partly | Pending and error states: `ui/tests/tst_outbox.qml` (`test_failed_rows_say_why_in_plain_words`), `ui/tests/tst_pages.qml`. Screenshots: `docs/screenshots/real-a-a-sees-reply.png`. No test with a real non-expert. Video: Scene 3 to 8. |
| Reusable components, sound design | Done | The logic crate has no IO (`core/rust-lib/logic/src/lib.rs`). `ui/src/components/` holds the UI parts. `docs/decisions.md`. Video: Scene 11. |
| Offline: a means to get past messages | Done | A fresh node reads the history (`docs/e2e/late-joiner-2026-11-13.out`, 3 of 3). A returning node was offline 10 min and showed all 3 replies (`docs/e2e/returning-user-2026-11-13.out`). Store keeps about 72 h and the look-back is 71 h (`docs/m0-findings.md` M0-j, `scripts/store-retention.sh`, test `since_is_capped_at_71_hours` in `core/rust-lib/logic/src/store.rs`). A user offline for more than 71 h relies on peers or Storage, and Storage is experimental. Video: Scene 10. |
| A failed send keeps the text for a retry | Done | `core/rust-lib/logic/src/outbox.rs` (`offline_then_retry_resends_the_same_event`, `restart_restores_drafts_and_pending`), `a_post_made_offline_waits_in_the_outbox_then_goes_out_with_the_same_id` (`core/rust-lib/src/net.rs`), `docs/e2e/forum-e2e-2026-11-13.out` (steps 4 and 5). `docs/security.md` section 8. Video: Scene 7. |
| Does not flood the network | Partly | Tested in code, not under load on the network. `core/rust-lib/logic/src/budget.rs` (`posts_burst_three_then_one_per_five_seconds_then_twenty_per_ten_minutes`, `fifty_nodes_and_a_thousand_posts_stay_inside_the_budget`, `forged_requests_never_take_room_from_own_posts`). `docs/security.md` sections 6, 7 and 13. Video: Scene 9. |
| Sound software design and architecture | Done | `docs/decisions.md`, `README.md` (layout), `docs/security.md`. `core/rust-lib/logic/tests/convergence.rs`. Video: Scene 11. |
| CI green on the default branch | Owner action | `.github/workflows/ci.yml` exists and has never run. The owner pushes the repository and fixes what fails. |
| README with end-to-end usage | Partly | `README.md` has deployment and Basecamp steps. It has no program addresses, because Cairn has no chain program. It still has TODO fields for the catalog URL, the CI badge and the video. |
| Recorded video demo | Owner action | The script is `docs/video-script.md`. The owner records it. |
| FURPS self-assessment | Partly | This file. The submitter name and the repository URL are TODO fields. |
| Evaluators run from a clean environment | Not yet | Cairn was built only on one Mac. `docs/SUBMISSION-CHECKLIST.md`. |
| MIT and Apache-2.0 dual license | Done | `LICENSE-MIT`, `LICENSE-APACHE`, `THIRD_PARTY_LICENSES`. |
| No use of the blockchain module | Done | Not used. `docs/video-script.md` Scene 11. |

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
  - Testnet 0.4: the modules are re-pinned and checked, but we run on `logos.dev` with RLN off. The network policy is open (`docs/decisions.md` D13).
  - `scripts/returning-user.sh` failed once on a send stall under 0.4.1 and passed on retry (`docs/e2e/returning-user-2026-12-11-try1.out`, then `docs/e2e/returning-user-2026-12-11.out`).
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
- Gaps: no run from a clean machine. The Rust SDK source is staged by Nix and is not in git. The threat model is in `docs/security.md`. Account seeds are plain files until an app lock exists.

## Supporting Materials

- `README.md`: usage, build, limits.
- `docs/SUBMISSION-CHECKLIST.md`: every LP-0026 line with its state.
- `docs/real-run.md` and `docs/screenshots/`: the two-profile run.
- `docs/m0-findings.md`: network checks, including the failed Storage runs.
- Video: TODO. Owner records a narrated walkthrough. It must show setup, all three modes, rotation, the offline outbox and retry, catch-up with a peer offline, the Network page, and the limits above.

## Terms & Conditions

TODO (owner): in the final submission, state that you read and agree to the [Terms & Conditions](https://github.com/logos-co/lambda-prize/blob/master/TERMS.md).
