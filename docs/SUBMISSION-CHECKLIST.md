# Submission checklist for LP-0026

State on 2026-11-07. "Done" means that the repo holds evidence. "Not done" names what is missing. Only the owner can do the actions in the last section.

## Success criteria

| Line | State | Evidence or gap |
|---|---|---|
| Realistic topics and organic conversations | Not done | No public catalog, no real users. Never fake posts. Owner action. |
| No centralised server or service | Done | Full replica on each client. `logos.dev` needs no membership. Owner: ask the organizers whether the public `logos.dev` entry nodes count. |
| Use the Logos stack: Delivery | Done | `docs/m0-findings.md`, `docs/real-run.md` |
| Use the Logos stack: Storage | Not done as proven | The code and the tests exist. No second node finished a download on the real network (`docs/m0-findings.md` M0-g to M0-i). |
| Use the Logos stack: Chat | Not done | `docs/decisions.md` D11 (optional, last). |
| Testnet 0.4, deployed and end to end | Not done | The network has not launched. Switch plan: `docs/pins.md`, D5. |
| One or more accounts | Done | Accounts page, `keys.rs`, `backup.rs` |
| Create topics and reply | Done | `docs/real-run.md` (A posts, B replies) |
| Reply by uid, alias or no id | Done | `Who` in `event.rs`, `ModePicker.qml` |
| Identity rotation | Done | `Policy` in `keys.rs`, `PolicyPicker.qml` |
| Basecamp GUI with local build steps, loadable | Done, with a limit | `README.md`. Loaded in Basecamp 0.3.2 with a test driver (2026-11-06). Pins now target Basecamp 0.4.1. No human mouse and keyboard run yet. |
| Pre-built in a Logos module catalog | Not done | Local test catalog only (`docs/catalog.md`). |
| Usable by a non-expert | Partly | Pending, failed and empty states exist. No hallway test. |
| Reusable components | Done | `logic` crate with no IO, `ui/src/components/` |
| Offline: a means to get past messages | Done for a fresh joiner | `scripts/late-joiner.sh`, `docs/real-run.md`. Not tested for hours offline. |
| Failed send keeps the text | Done | `outbox.rs`, Outbox page |
| Does not flood the network | Done in code | `budget.rs`, `pow.rs`. No load test. |
| Sound architecture | Done | `docs/decisions.md`, `README.md` (layout) |
| CI green on the default branch | Not done | `ci.yml` has never run. |
| README with deployment, addresses, Basecamp steps | Done | `README.md`. Catalog URL is a TODO. No program addresses exist. |
| Recorded video demo | Not done | Owner records it. |

## Submission requirements

| Line | State | Evidence or gap |
|---|---|---|
| Narrated video: setup, all major scenarios, visible output | Not done | Owner. See the scene list below. |
| Video shows Logos stack use | Not done | Show Delivery. Say that Storage is best effort and Chat is not used. |
| Video shows error handling and reliability | Not done | Show an offline post, the outbox, Retry, and catch-up. |
| Video shows design choices and metrics | Not done | Show the cairn motif, rotation, proof of work, and the Network page. |
| FURPS self-assessment | Done, draft | `FURPS.md`. Owner fills the TODO fields. |
| Solution file in `lambda-prize` | Not done | `FURPS.md` follows the template. Owner copies it to `solutions/` in a pull request. |
| Evaluators can clone and run from a clean environment | Not done | Never built off this Mac. Needs a clean Mac user and a Linux VM. |
| Dual license MIT and Apache-2.0 | Done | `LICENSE-MIT`, `LICENSE-APACHE`, `THIRD_PARTY_LICENSES` |
| Original work, rights to all code | Owner | State the rights to code reused from Pukaar. |
| Blockchain module | Done | Out of scope. Not used. |

## Suggested video scenes

The full script, with exact words and clicks and a map from each LP-0026 line to a scene, is in `docs/video-script.md`. Use it to record.

1. Install from the catalog and open Cairn (needs the public catalog).
2. First run and account backup.
3. Create a board. Post a thread and a reply in each of the three modes.
4. Change the rotation policy. Show the identity preview.
5. Go offline. Post. Show the outbox, then go online and show it sent. Show a failed post with Retry.
6. Close one profile. Post from the other. Open the first and show catch-up.
7. Show the Network page and its counters.
8. Say plainly what is not proven: Storage snapshots, the network policy after 0.4 (D13), mix routing is Preferred.

## Owner-only actions

1. Make the repository public. Check that `.gitignore` keeps `docs/ideation/`, `docs/superpowers/`, `design/`, `Grant.md` and `bug-report/` out. Then push.
2. Watch the first CI run. Fix what fails. Keep the default branch green. Then you can claim it.
3. Create the catalog repository (a fork of `logos-modules-release-base`). Set the `indexUrl`. Run the release workflows, core first, then UI. Put the real URL in the TODO in `README.md`. Test the install in stock Basecamp on a clean Mac and a clean Linux machine.
4. Click through one full flow with the mouse and keyboard in Basecamp (`docs/real-run.md`, "Needs a human").
5. Record the narrated video. Add the link to `README.md` and `FURPS.md`.
6. Get real users. Invite Logos Circles or the lambda-prize chat. Seed boards with real topics. Log dates and post counts from other people. Never fabricate.
7. Ask the organizers three things. When does testnet 0.4 launch, and which preset does it use? Is `logos.dev` with proof of work accepted without RLN? Do public entry nodes count as a service?
8. Put your name, the repository URL and the terms statement into `FURPS.md`. Open the pull request to `lambda-prize`.
9. The pins are on 0.4 (done 2026-12-11, D5). If the user picks `logos.test` (D13), change the preset, re-run `scripts/two-node.sh`, `scripts/late-joiner.sh`, `scripts/forum-e2e.sh` and `scripts/real-run.sh`, and commit the dated results.
10. Plan the number of submissions. The prize allows 3, one for each week. Do not spend one on an incomplete entry.
