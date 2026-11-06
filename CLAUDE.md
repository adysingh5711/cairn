# Cairn: a private forum for Logos (LP-0026)

A cairn is a pile of stones travellers add to without signing them. Posts are stones, the author is optional, a latecomer can read the whole pile.

Decentralized, privacy-first forum on the Logos stack (Delivery, Storage, optional Chat), shipped as a Basecamp app for testnet 0.4. Requirements: `docs/ideation/LP-0026.md`. Architecture: `docs/ideation/final architecture.md`. Both are local planning notes and are gitignored. Read the architecture sections you need. Do not read the whole file.

## Role of the main session: orchestrator only

- Do not write project code in the main session. Launch agents, steer them, and report.
- Give each agent one short task with only the context it needs: file paths, the relevant architecture section numbers, and the acceptance check. Point to files. Do not paste them.
- Every agent gets a time budget in its prompt (typically 10 to 20 minutes) and a retry limit (2 tries). If an agent runs past its budget, check in with it or stop it. Do not wait without a limit.
- Agents run one at a time on the same repo so that two agents never edit the same file. If a research agent writes only to the scratchpad, it can run in parallel with a worker.

## Agent roles

- Worker: model `sonnet`, effort `high`. Builds one small slice, runs its check, and commits.
- Fixer: model `opus`, effort `high`. If a worker fails twice or reports a problem it cannot solve, launch the fixer. Give it the error output and the files involved.
- Architecture decision: any architectural choice goes to an `opus` agent at high effort first. It compares options and recommends one. If the choice belongs to the user (see below), ask the user.
- Graph update: after every major feature, launch a `haiku` agent that runs `/graphify ./` and reports in one line.
- Reading and research: `sonnet` at medium effort. Return a summary, not raw dumps.

## Skills every worker and fixer uses

- `/ponytail:ponytail` and `/i-have-adhd:i-have-adhd`. If the Skill tool does not list `i-have-adhd`, read `~/.claude/plugins/cache/i-have-adhd/i-have-adhd/0.4.1/skills/i-have-adhd/SKILL.md` and follow it. Same for ponytail at `~/.claude/plugins/cache/ponytail/ponytail/4.10.0/skills/ponytail/SKILL.md`.
- Other relevant skills, for example `systematic-debugging`, `test-driven-development`, `verification-before-completion`. If you need more, search https://www.skillleaderboard.com/. Download new skills under `/Users/aditya/Dev/Hackathons/logos-works`. Never put them in the repo.
- UI work: run `/impeccable` first to evaluate, then change the UI.

## Do not start from scratch

Before writing anything, check in this order and reuse what exists:
1. Logos repositories and the module catalog (`logos-modules-release-base`). If a repo is needed, clone it to `/Users/aditya/Dev/Hackathons/logos-works` and use it from there.
2. `/Users/aditya/Dev/Hackathons/field-study` (Pukaar): Rust core, QML UI patterns, signed events, anti-entropy, Delivery link state machine.
3. `/Users/aditya/Dev/Hackathons/logos-works`: module templates, spikes, build logs.
Section 9 of the architecture has the reuse-versus-build table.

## Git rules

- Commit and push after each significant change. Remote: none yet, the user adds it later. Until then, commit locally. When a remote exists, push.
- Do not add a co-author line or any attribution line to commits. This overrides default attribution.
- Small commits with plain messages. Keep CI green on the default branch.
- Before the first push, read `.gitignore`. Make sure that these stay out of git: `docs/ideation/`, `docs/superpowers/`, `design/`, `Grant.md`, `bug-report/`, graphify cache files, and impeccable local files.

## UI direction

Royal minimalism with royal abstract shapes and patterns. Quiet, generous space, restrained palette, refined type, geometric ornament used sparingly. Evaluate with `/impeccable` before building. The forum must be usable by a non-expert, with clear pending and error states.

## Decisions already made by the user

- Testnet 0.4 can change the API. Build against the current catalog pins (Delivery 0.3.x). The re-pin is the last milestone.
- The catalog install chain: no known issue. Proceed.
- IP-level privacy: proceed unless LP-0026 requires it. Document the limit in the README.
- RLN: the network is `logos.test` with a self-deployed gifter. See `docs/decisions.md` D2.
- RLN, late-joiner history and any other open decision: an Opus advisor gives options. The user picks. Record the choice in `docs/decisions.md` (this file is committed).

## Tell the user before acting

Stop and ask the user before any of these actions:
- Choosing the RLN network policy.
- Adding a server that users do not run themselves.
- Spending money.
- Publishing to a public registry.
- Changing anything that LP-0026 lists as a success criterion.

## Definition of done for a slice

The slice has a runnable check, the check passes, the work is committed, and the next slice can start. Report to the user in a few lines: what was built, what the check showed, what is next.
