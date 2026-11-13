# Remaining work for LP-0026

Date: 2026-11-13. Start point: commit `9c1b22b`.

This is an ordered backlog. Each slice is small. Do the slices in order inside each part. Part A is for agents. Part B is for the owner. Part C is optional and comes last.

Sources: `docs/SUBMISSION-CHECKLIST.md`, `docs/decisions.md` (D1 to D11), `docs/ideation/comparision.md`, `docs/idea-docs/architecture-comparision.md`.

## What the repo already has

- Accounts, backup, boards, threads, replies, three reply modes, rotation policies.
- Edit, retract, moderator hide, mute.
- Outbox with retry, drafts, proof of work, budgets.
- Catch-up through Delivery, the Store nodes and digest sync.
- Unread markers and search.
- README, `FURPS.md` (draft), the submission checklist, `ci.yml` with 4 jobs.
- A local test catalog (`docs/catalog.md`).

## What is still missing for LP-0026

| LP-0026 line | Missing | Part |
|---|---|---|
| Organic conversations | Real users | B |
| Storage use | One download that passes | A9 |
| Chat use | Optional | C2 |
| Testnet 0.4 | The network is not out yet | A8, B7 |
| Loadable in Basecamp | A human click-through | B4 |
| Catalog | A public catalog | B3 |
| Non-expert use | A test with a non-expert | B5 |
| Past messages | A test after hours offline | A3, A4 |
| CI green | A first run | B1, B2 |
| README | The catalog URL | A13 |
| Video | Script, then recording | A7, B6 |
| Clean clone | A build on a second machine | A6, B4 |

---

## Part A: agents can build these now

One agent at a time. Each slice ends with its check and one commit.

### A1. Alias look-alike rule

- Goal: refuse an alias that reads as "Anonymous" or as a key fingerprint. Remove bidi and control characters from an alias.
- Reuse: the rule in Agora (`native/backend/ForumBackend.cpp`, line 67) and in Forumer (`aliasProblem`). Read them. Do not copy code.
- Files: `core/rust-lib/logic/src/event.rs` (the `who_ok` check), `ui/src/components/ModePicker.qml` (one error line).
- Check: `cargo test` in `core/rust-lib/logic` with three new cases: "anonymous" in mixed case, 8 hex digits, a bidi override character. `scripts/qmltest.sh` passes.
- Time: 15 minutes. Needs UX: yes (one error text). Needs testnet: no.
- Note: old events with such an alias must still decode. Apply the rule on create and on display, not on decode.

### A2. `docs/security.md`

- Goal: a threat model. Each limit names the constant and the test that proves it.
- Reuse: the layout of `docs/security.md` in Logos Forum. Our numbers are in `logic/src/budget.rs`, `pow.rs`, `event.rs`.
- Files: `docs/security.md` (new), one link in `README.md`.
- Check: every test name in the file exists (`grep -c` for each name in `core/rust-lib`).
- Time: 20 minutes. Needs UX: no. Needs testnet: no.

### A3. Returning-user script

- Goal: prove catch-up for a user who was offline, not only for a fresh user.
- Files: `scripts/returning-user.sh` (new, start from `scripts/late-joiner.sh`). `docs/real-run.md` gets the dated result.
- Steps in the script: A and B exchange a post. B stops. A sends 3 posts. A stops. B waits `OFFLINE_MIN` minutes (default 10), then starts. B must show the 3 posts.
- Check: the script prints PASS. Run it one time with `OFFLINE_MIN=10`.
- Time: 20 minutes. Needs UX: no. Needs testnet: yes (`logos.dev`).

### A4. Measure Store retention, then set the look-back

- Goal: know how far back the fleet Store nodes answer. Forumer asks for 30 days. Cairn asks for 48 hours.
- Files: `scripts/store-retention.sh` (new, small: query a known old topic with a growing time span). Then `SPAN_MAX_MS` in `core/rust-lib/logic/src/store.rs`. Then the "48 hours" text in `README.md`.
- Check: the script prints the oldest message age that came back. `cargo test` passes after the change.
- Time: 20 minutes. Needs UX: no. Needs testnet: yes.
- Stop rule: if the fleet keeps less than 48 hours, change nothing and record the number.

### A5. Commit run output for each real-network script

- Goal: evidence for each claim, as Logos Forum has in `docs/e2e/`.
- Files: each script in `scripts/` gets one `tee` line to `docs/e2e/<script>-<date>.out`. No new script.
- Check: run `scripts/forum-e2e.sh` and `scripts/late-joiner.sh`. Two `.out` files exist and end in PASS.
- Time: 15 minutes. Needs UX: no. Needs testnet: yes.

### A6. macOS package from CI

- Goal: a darwin-arm64 `.lgx` from CI. Today the `build` job is Linux only.
- Files: `.github/workflows/ci.yml` (a matrix on the `build` job: `ubuntu-latest`, `macos-14`).
- Check: `python3 -c "import yaml,sys; yaml.safe_load(open('.github/workflows/ci.yml'))"` passes. The real check is the first CI run (B2).
- Time: 10 minutes. Needs UX: no. Needs testnet: no.

### A7. Video script

- Goal: a scene list with the exact words and clicks, so that the owner records in one take.
- Files: `docs/video-script.md` (new). Start from "Suggested video scenes" in `docs/SUBMISSION-CHECKLIST.md`.
- Must show: all three reply modes, rotation, an offline post and Retry, the Network page, and this scene: Alice and Bob go offline, a fresh Charlie starts and gets the history. An evaluator asked for that scene on PR 168.
- Check: each LP-0026 line maps to a scene number in a table at the end.
- Time: 15 minutes. Needs UX: no. Needs testnet: no.

### A8. Re-pin check script for testnet 0.4

- Goal: one command that runs every check in `docs/pins.md`, "Change a pin", steps 2 to 5.
- Files: `scripts/repin-check.sh` (new, calls the existing scripts in order and stops on the first failure). `docs/pins.md` gets one line.
- Check: the script passes on the current pins.
- Time: 15 minutes. Needs UX: no. Needs testnet: yes.
- Use: on the day that 0.4 is out (B7).

### A9. Storage: one bounded try at the download

- Goal: test one fix for the stalled download: a direct connection to the holder. Today `store_blob.rs` calls `uploadUrl`, `downloadToUrl` and `exists`. Forumer also calls `connect` on the Storage module before a download. Logos Forum uses `downloadManifest` and then `downloadChunks`.
- Files: `core/rust-lib/src/store_blob.rs`, `scripts/storage-two-node.sh`.
- Steps: read the Storage calls in Forumer (`src/forumer_backend.cpp`, about lines 1210 to 2411). Add a `connect` to the announced holder before the download. Run `scripts/storage-two-node.sh` with a 16 KiB blob.
- Check: the script prints PASS for 16 KiB two times in a row.
- Time: 20 minutes. Retry limit: 2. Needs UX: no. Needs testnet: yes.
- Stop rule: if it fails two times, stop all Storage work. Agora needed patches to Storage and libp2p for public downloads (`patches/README.md` in its repo). We cannot ship a patched Storage module. Keep snapshots as "experimental" and record the result in `docs/m0-findings.md`.

### A10. Passphrase lock for the seed file (core)

- Goal: account seeds are not plain files. A reviewer of a privacy app looks for this.
- Reuse: the Argon2 and ChaCha20-Poly1305 code in `core/rust-lib/logic/src/backup.rs`. No new crate.
- Files: `core/rust-lib/logic/src/persist.rs` or `keys.rs` (seal and open), `core/rust-lib/src/forum.rs` (`lock_set`, `unlock`, and a `locked` flag in `changes`).
- Check: `cargo test` with these cases: a wrong passphrase fails, the right passphrase opens, a file with no lock still opens.
- Time: 20 minutes. Needs UX: no. Needs testnet: no.
- The lock is optional for the user. Default: off, with a prompt in onboarding.

### A11. Passphrase lock (UI)

- Goal: an unlock screen and a "Set a passphrase" row in Settings.
- Files: `ui/src/pages/SettingsPage.qml`, one new `ui/src/components/UnlockDialog.qml`, `ui/tests/`.
- First step: run `/impeccable` on the two screens.
- Check: `scripts/qmltest.sh` passes with one new test for a wrong passphrase.
- Time: 20 minutes. Needs UX: yes. Needs testnet: no.

### A12. Evidence table in `FURPS.md`

- Goal: each LP-0026 line links to a test, a run log or a video scene.
- Files: `FURPS.md`.
- Check: every path in the table exists (`ls`).
- Time: 15 minutes. Needs UX: no. Needs testnet: no.
- Do this after A2, A3, A5 and A7.

### A13. README pass after the owner actions

- Goal: remove each TODO. Put in the catalog URL, the CI badge and the video link. If A4 changed the look-back, change the "48 hours" text. If A9 failed, say that Storage snapshots are experimental.
- Files: `README.md`, `FURPS.md`, `docs/SUBMISSION-CHECKLIST.md`.
- Check: `grep -n TODO README.md FURPS.md` prints nothing.
- Time: 15 minutes. Needs UX: no. Needs testnet: no.
- Blocked by: B1, B2, B3, B6.

### A14. RLN membership state (only after an owner decision)

- Goal: Cairn works on an RLN preset. The preset becomes a setting. The outbox waits for a membership and says so.
- Reuse: Agora reads `rlnState` from the Delivery module and `get_membership_state` from `liblogos_rln_module` (`native/forum/qml/ForumController.qml`, about lines 156 to 164). Our D2 notes hold the facts about the gifter.
- Files: `core/rust-lib/src/link.rs`, `core/rust-lib/logic/src/lib.rs` (`PRESET`), `ui/src/pages/NetworkPage.qml`, `ui/src/pages/SettingsPage.qml`.
- Check: on `logos.test` the Network page shows the membership state. `scripts/two-node.sh` passes on `logos.dev` as before.
- Time: 2 slices of 20 minutes (core, then UI). Needs UX: yes. Needs testnet: yes.
- Blocked by: the owner decision on the RLN network policy (B8).

---

## Part B: owner only

| # | Action | Why an agent cannot do it |
|---|---|---|
| B1 | Create the public GitHub repo. Read `.gitignore` first. Push. | Needs the owner account. Publishing is an owner decision. |
| B2 | Watch the first CI run. Give the failure log to a fixer agent. Repeat until green. | Needs the repo. |
| B3 | Create the catalog repo (a fork of `logos-modules-release-base`). Set `indexUrl`. Run the release workflows: core, then UI (`docs/catalog.md`). | Needs the owner account. |
| B4 | Install from the catalog in stock Basecamp on a clean Mac user and on a clean Linux machine. Click through one full flow with mouse and keyboard (`docs/real-run.md`, "Needs a human"). | Needs clean machines and a human. |
| B5 | Give the app to one person who is not a developer. Watch. Write down where the person stops. | Needs a real person. |
| B6 | Record the narrated video from `docs/video-script.md`. | Needs the owner voice. |
| B7 | On the day that testnet 0.4 is out: tell an agent to do the re-pin (below). | Needs the release. |
| B8 | Decide the RLN network policy (see "Testnet 0.4"). Ask the organizers the questions in `docs/ideation/comparision.md`, section 6. | Owner decision by the project rules. |
| B9 | Get real users. Invite a Logos Circle and the lambda-prize chat. Seed boards with real topics. Log dates and post counts from other people. Never make up posts. | Needs people and time. |
| B10 | Volunteer history node during judging: decide yes or no. If yes, disclose it. | A server that users do not run needs your yes. |
| B11 | Fill the owner fields in `FURPS.md`. State the rights to the code that comes from Pukaar. Open the pull request to `lambda-prize`. | Legal statement. |
| B12 | Plan the submissions. The prize allows 3, one for each week. | Owner decision. |

Order for the owner: B1, B2, B3, B4, B8 on day one. After B4 passes, start B9. B5, B6 and B11 come after the agents finish Part A.

---

## Part C: optional, last

Do not start these before Part A is done and B1 to B4 pass.

### C1. Images through Storage (D10, optional)

- Blocked by: A9. If Storage downloads do not pass, drop this.
- Slices: (1) add an `attach` list to `Body` in `event.rs` (CID and sha256), 20 minutes. (2) upload and download in `store_blob.rs`, 20 minutes, needs testnet. (3) picker and image view in QML, 20 minutes, needs UX. (4) strip image metadata before upload, 15 minutes.
- Reuse: the image rules in Logos Forum (`src/image_pipeline.cpp`) and Forumer (`src/image_prep.cpp`): re-encode, strip metadata, check the sha256 on download.
- Check: two nodes, one image, the second node shows it.

### C2. Chat direct messages (D11, optional)

- Slices: (1) an Opus agent compares the options and the Chat module API, 20 minutes, scratchpad only. (2) a spike: two nodes exchange one Chat message, 20 minutes, needs testnet. (3) a "Message the author" action, 20 minutes, needs UX.
- Note: Chat gets a new address on each launch (architecture decision D10). A reply key must carry a Chat address for this to work. That weakens anonymity. Offer it for the uid mode only.
- Check: two Basecamp profiles exchange one direct message.

---

## Testnet 0.4 readiness

State on 2026-11-13:

- Delivery module: latest tag `v0.3.3` (2026-10-14). No 0.4 tag. The Logos catalog serves `delivery_module-v0.3.3`.
- Basecamp: latest stable 0.3.2. Pre-release builds up to 2026-11-06.
- Storage module: `v3.0.2`. Module builder: `0.3.3`.
- Logos docs: no "testnet 0.4" text found. The last testnet change (2026-11-10) points to LEZ v0.3.2.
- Result: testnet 0.4 is not available. Cairn runs on the newest released pins.
- Sign: the Delivery main branch now holds an RLN preset table and RLN fleet tests (2026-11-12). It is possible that the 0.4 presets turn RLN on.

The re-pin, case 1 (the 0.4 preset has no RLN):

1. Change the Delivery rows in `docs/pins.md`: `core/metadata.json` and `core/flake.nix`. Update `core/flake.lock`.
2. If a new builder is out, change the builder tag in both flakes.
3. If the preset name is new, change it in `core/rust-lib/logic/src/lib.rs`. Check the six Store peers in `logic/src/store.rs` against the new fleet.
4. Fix what the new Delivery API breaks in `core/rust-lib/src/link.rs`. This is the unknown part.
5. Run `scripts/repin-check.sh` (A8), then `scripts/real-run.sh`.
6. Commit the dated output. Update the README and `FURPS.md`.

Time: 2 to 4 slices of 20 minutes.

The re-pin, case 2 (the 0.4 preset has RLN on):

- All of case 1, plus A14.
- A clean install needs an RLN membership. Cairn must not run its own funded gifter (D2). So the membership must come from a Logos faucet or gifter. Ask the organizers (B8).
- If no public gifter exists, no app can meet "clean environment" and "no central server" at the same time. Say so in the submission.

Watch for the release: `gh api repos/logos-co/logos-delivery-module/tags --jq '.[0].name'`. Run it each day.
