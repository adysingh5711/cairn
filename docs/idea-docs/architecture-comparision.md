# Architecture comparison: four LP-0026 forums

Date: 2026-11-13.

This file compares four forum apps that target the prize LP-0026.

| Short name | Repo | Prize PR | Version read |
|---|---|---|---|
| Logos Forum | `edenbd1/lp-0026-forum` | lambda-prize 168 (open, last comment 2026-10-13) | 0.4.0 in `metadata.json` |
| Forumer | `bristinWild/forumer` | lambda-prize 179 (open, last comment 2026-10-26) | 0.2.5 in `metadata.json` |
| Agora | `stevancarlon/logos-agora` | lambda-prize 186 (open, validation passed 2026-10-30) | 0.3.8 in `native/forum/module.json` |
| Cairn | this repo | none yet | 0.0.1 in `core/metadata.json` |

The reference is `jzaki/forum-sample-app`. Its README has a FURPS list and an "Arch/components" part: Forum UI, App Backend, Forum Comms module (wraps Delivery), msg codec, Forum Storage module, and a planned Sync Store module (wraps Logos Storage). Each app below follows that same order: layers, modules, data flow, wire format, topics, then each function.

How we know. We read the code of all four repos on disk. The three rival clones are in `/Users/aditya/Dev/Hackathons/logos-works/lp-0026/`. We did not build or run a rival app. So a rival fact means "read in code". "Claimed" means that only its docs say so. Paths in a rival section are relative to that rival repo.

---

## 1. Logos Forum (edenbd1)

### 1.1 Layers

```
QML view            src/qml/Main.qml (1008 lines) + 12 files
   | Qt Remote Objects (src/logos_forum.rep)
Backend plugin      src/logos_forum_backend.cpp (1929 lines)
(C++/Qt, ui_qml)    src/media_backend.cpp, src/delivery_transport.cpp
   | typed wrappers: delivery_module ~0.3.0, storage_module ~3.0.0
   | raw client calls: liblogos_rln_module, rln_gifter_module (logos.test only)
Core library        core/ (C++20, libsodium, SQLite, nlohmann-json)
                    Engine, Store, Post, Intake, Group, Moderation, Search
                    talks to the network through a 3-method Transport interface
                    (core/include/forum/engine.h)
```

One Basecamp module of type `ui_qml`. The rules are in `core/`, which has no Qt and no Logos dependency.

### 1.2 Data flow

1. The user writes a post. The core signs it and stores it in the SQLite `outbox`.
2. The backend sends it on the forum topic through `delivery_module`.
3. The entry leaves the outbox only on a Delivery result event.
4. A receiver checks size, signature and intake budgets, then stores the post.
5. History comes from the Store nodes, then from peers, then (opt-in) from a Storage snapshot.

### 1.3 Wire format

- Compact JSON, written by `encode` in `core/src/post.cpp`.
- Fixed fields: `v`, `kind`, `forum`, `body`, `mode`, `ts`, `author`, `sig`.
- Optional fields: `title`, `topic`, `alias`, `att`.
- Ed25519 signature over length-prefixed bytes with the domain string `logos-forum:post:v1`. The post id is the SHA-256 of those bytes.
- Limits: title 200 B, body 20000 B, alias 40 B (`post.h`). A payload over 160 KiB is dropped before parsing.
- Control messages share the topic: `logos-forum-want`, `-snapshot`, `-snapshot-at`, `-reaction`, `-image-want`, `-image-at` (`core/src/engine.cpp:34-39`).

### 1.4 Topics

- One content topic for each forum: `/logos-forum/1/<slug>-<first 4 bytes of sha256(name)>/json`. The default is `/logos-forum/1/logos-forum-934410ad/json`.
- Threads are not topics. A reply carries the topic id inside the post.
- Private forums: `/logos-forum/1/g-<hex>/sealed` (`core/src/group.cpp:94`).
- Pubsub: autosharding, cluster 3 on `logos.dev`, cluster 2 on `logos.test` (`src/delivery_transport.h`).

### 1.5 Functions

| Function | What the code does |
|---|---|
| Accounts | Many accounts. Each is one Ed25519 key pair in SQLite (mode 0600). A passphrase seals keys with Argon2id and XChaCha20-Poly1305 (`core/src/keystore.cpp`). 24-word backup (`recovery.cpp`). |
| Reply modes | Identity: the account key. Alias: the same key plus a signed name, so an alias always links to the account. Anonymous: a new key for each post, wiped after signing (`identity.cpp`, `author_anonymously`). |
| Rotation | Manual, or automatic after N posts or D days (`RotationPolicy`, checked at `logos_forum_backend.cpp:1137`). Nothing links the old key to the new key. |
| Topics and replies | Forums hold topics. Replies are flat. Extras: reactions, a Markdown subset, FTS5 search, mentions, private forums. |
| Edit or retract | Not present. The submission says that a signed post is immutable. |
| Moderation | Local only: mute a key, hide a post (`core/src/moderation.cpp`). No moderator role. |
| Catch-up | (a) `storeQueryAsync` against six fixed fleet nodes in turn, with pages. (b) A `want` request to peers. One peer answers after a random wait of 0 to 3 s. Caps: 1000 posts and 256 KB for each answer, 1 MB for each hour. (c) Opt-in Storage snapshot (`fetchSnapshots`, default off). |
| Outbox | SQLite. Back-off 2 s to 5 min. After 120 s with no Delivery result, the post is sent again. It survives a restart. |
| Flood control | Send: token bucket, burst 5, 20 for each minute. Receive: budgets for each key (20 topics and 120 replies in an hour), 60 for all unknown keys together, 1000 live posts in total. No proof of work. RLN only on `logos.test`. |
| Storage | Opt-in history snapshots (`uploadInit`, `uploadChunk`, `uploadFinalize`, `downloadManifest`, `downloadChunks`) and up to 4 images for each post (`media_backend.cpp`). Only the uploader serves a blob. |
| Chat | Not present. |
| UI | Topic list plus thread pane. One pane below 720 px. Labels "sending" and "waiting for the network, will retry". A count of waiting posts in the header. |
| Packaging | Portable `.lgx` for linux-amd64, darwin-arm64 and windows-x86_64 (Windows is cross-built and never run). Own catalog repo `edenbd1/logos-forum-catalog`. Default preset `logos.dev`. |
| CI | `ci.yml`: core tests on Ubuntu and macOS, image tests, module build for 3 targets, gifter build, package merge. No e2e, no QML tests, no sanitizer runs in CI. |
| Tests | About 134 core tests, 9 image tests. Scripts for 2 and 5 nodes on the real network, with recorded output in `docs/e2e/` (24 of 24 checks). |

### 1.6 Strengths

- A clean core behind a 3-method transport. The rules run in tests with no node.
- With no peer online, a new user still gets history from the Store nodes. Peers come second.
- The one-answerer rule for history requests keeps peers from all answering.
- The best evidence of the rivals: a 5-node script with committed output, and a narrated video.
- Keys sealed with a passphrase.

### 1.7 Overcomings (what it solves that others do not)

- Passphrase vault plus a 24-word backup.
- Private sealed forums over Delivery.
- A threat model (`docs/security.md`) that ties each limit to a named test.
- Three platform packages from CI.

### 1.8 Gaps against LP-0026

| LP-0026 line | Gap |
|---|---|
| Organic conversations | About 25 posts in 7 topics on its own node (its own count). Not shown as organic. |
| No central server | The `logos.test` path needs a sponsor on the author's own Mac (`gifter/`). It is not funded. The default `logos.dev` path has no such need. |
| Logos stack | Delivery yes. Storage is opt-in, and its Mix download run ends in FAIL (`docs/e2e/e2e-snapshot-mix-0.3.2.out`). Chat no. |
| Testnet 0.4 | Not shown. It uses Delivery `~0.3.0`. |
| Alias "alongside optional uid" | The uid is not optional. An alias always carries the account key. |
| Rotation | Present. No link between old and new key, which is fine for privacy. |
| Catalog | Present, but the catalog served 0.3.7 while main is 0.4.0 (PR 168 text). |
| Edit, retract, moderation | Not an LP line. Not present. |
| Flood | An attacker with many new keys can use up the shared unknown-key budget on `logos.dev`. The submission says so. |
| Supportability | A 1929-line backend file. CI is green. |

---

## 2. Forumer (bristinWild)

### 2.1 Layers

```
QML                 src/qml/*.qml (40+ files), ForumStore.qml holds the screen state
   | Qt Remote Objects (src/forumer.rep, about 40 slots)
ForumerBackend      src/forumer_backend.cpp (4136 lines, C++/Qt, ui_qml)
   |-- DeliveryModuleTransport --> delivery_module ~0.4.0
   |-- storage_module ~3.0.0 (images only)
forumer_core        lib/forumer_core (C++ with no Qt, libsodium, SQLite)
                    identity, post, sync, flood, forums, post_store, vault
```

One `ui_qml` module. The flake builds against Delivery v0.3.0 while `metadata.json` asks for `~0.4.0` at run time. Delivery 0.4.0 was withdrawn from the Logos catalog, so that range does not resolve today.

### 2.2 Data flow

1. The core builds a signed envelope with proof of work.
2. The backend sends it on the one forum topic.
3. A peer digest that lists the post turns the outbox row to Sent.
4. Peers exchange digests every 180 s and send what the other side lacks.
5. A history walk and Store queries fill older posts.

### 2.3 Wire format

- JSON. Outer message `{"v":1,"t":"post|digest|range|mask|mhere|mprev",...}` (`lib/forumer_core/.../sync.h`).
- The envelope is canonical JSON (sorted keys, no spaces). Ed25519 signature over `canonical || nonce`. The id is BLAKE2b-128 of `canonical || nonce || sig`.
- Limits: title 200 B, body 10000 B, alias 32 B, envelope 16 KiB, payload 24 KiB, at most 4 media references.

### 2.4 Topics

- `/forumer/3/public/proto` for the public forum. One topic carries posts, digests and range requests.
- `/forumer/3/pf-<id>/proto` for a private forum.
- Domains (tags) and threads are fields in the envelope, not topics.

### 2.5 Functions

| Function | What the code does |
|---|---|
| Accounts | Many accounts. One 32-byte master secret for each. Personas come from a KDF with an index (`identity.h`). 24-word phrase. The vault uses Argon2id. |
| Reply modes | Persona: shown as a fingerprint `fr:XXXX-XXXX`. Alias: same key, a chosen name, and the fingerprint is optional (`Post.showFingerprint`). Anonymous: a one-time Ed25519 key and proof of work raised to 20 bits. Aliases that look like a fingerprint or like "Anonymous" are refused (`aliasProblem`). |
| Rotation | Keep, Manual, or Auto (a new persona for every post). Personas do not link without the master secret. |
| Topics and replies | Topics have 1 to 3 domains. Replies have `root` and `parent`. Depth is capped at 2. |
| Edit or retract | Not present. |
| Moderation | Local mute of a persona only. Anonymous posts cannot be muted. |
| Catch-up | (a) Digests of short ids over 48 h, every 180 s. (b) A range walk in 7-day windows with a "load older" action. (c) Store queries from 6 s after launch, 30-day look-back, pages of 100. (d) Fetch around a day for deep links. |
| Outbox | Back-off 15 s to 5 min. Kept inside the encrypted account blob. A peer digest that shows the post marks it Sent. |
| Flood control | Proof of work: 16 bits, 20 for anonymous. Quotas for each persona (10 topics and 60 replies in an hour). Token buckets for new keys, resends and digest scans (`flood.h`). No RLN. |
| Storage | Images only. Re-encoded to strip metadata. The post carries CID, MIME, size and sha256. Re-hosting by readers is on by default. |
| Chat | Not present. `ChatsScreen.qml` is a placeholder. |
| UI | Home, Thread, Replies, Missed (outbox), My posts, Profile, Settings, Backup, Onboarding. State tags "sending" and "sent". |
| Packaging | Release workflow for Linux x86_64, macOS arm64 and Windows. Own catalog repo `bristinWild/forumer-catalog`. Default preset `logos.dev`. |
| CI | `ci.yml`: core tests, JS tests, image tests, Nix build on Ubuntu and macOS. `e3-ui.yml`: headless QML smoke test. The two-node tests are manual. |
| Tests | About 130 core test cases in 17 files. Two-node and three-node Python tests against the live network, run by hand. |

### 2.6 Strengths

- The identity design is the closest to ours: derived personas, one-time anonymous keys, an optional fingerprint on an alias.
- Catch-up has four ways and looks back 30 days on the Store nodes.
- Proof of work plus quotas, with no RLN and no server.
- "Sent" means that a peer has the post, which is the strongest meaning of the four apps.
- A second app (Reelcut, by a Logos reviewer) writes Forumer posts with `forumer_core`. That is proof of reuse by a third party (`docs/e3/reelcut-integration.md`).

### 2.7 Overcomings

- Alias look-alike rules.
- An outbox that is encrypted at rest.
- Deep links that fetch history around a day.
- Readers re-host images, so an image outlives its uploader.

### 2.8 Gaps against LP-0026

| LP-0026 line | Gap |
|---|---|
| Organic conversations | Not shown in the repo. |
| Logos stack | Delivery yes. Storage for images only, so no post history on Storage. Chat no. |
| Testnet 0.4 | Not shown. The `~0.4.0` Delivery range does not resolve from the official catalog. |
| Catalog | Its README says the catalog serves 0.2.3 while the code is 0.2.5 (claimed). |
| Clean clone | The build pin (v0.3.0) and the run-time range (`~0.4.0`) disagree. |
| Edit, retract, moderation | Not an LP line. Not present. |
| Supportability | A 4136-line backend file. Live tests are manual. |
| Reply modes, rotation, outbox, catch-up, flood | No gap found in code. |

---

## 3. Agora (stevancarlon)

### 3.1 Layers

```
QML UI              native/forum/qml/Main.qml (2267 lines)
                    ForumController.qml (648 lines): outbox pump, subscribe, retry
   | logos.module("agora_forum").dispatch(JSON)
C++/Qt plugin       native/backend/ForumBackend.cpp (1029 lines)
(ui_qml)            SQLite (QtSql), OpenSSL Ed25519
   | called from QML: delivery_module (createNode, start, subscribe, send, storeQuery, rlnState)
   | called from QML: liblogos_rln_module.get_membership_state (not a declared dependency)
Storage             native/backend/StorageTransfer.cpp: loopback HTTP to a separate
                    Storage node. It is not the storage_module.
Media               native/backend/VideoSession.cpp, native/media-renderer/
```

One `ui_qml` module. The network logic is in QML. Validation, signing and SQLite are in C++.

### 3.2 Data flow

1. The backend signs a post and stores it in SQLite with status `queued`.
2. A QML pump runs every 5 s and sends one post at a time. Sending waits for an RLN membership.
3. A receiver checks size, a token bucket, the id and the signature.
4. History is a manual Store query. The user types a Store peer address.

### 3.3 Wire format

- JSON `{id, payload{v, nonce, thread, board, title, body, mode, author, pub, created, attachments}, signature}`.
- The canonical form is Qt compact JSON. The id is its SHA-256. The signature is Ed25519 over the same bytes. `docs/PROTOCOL.md` says this form is specific to Qt.
- Limits: 64 KiB on the wire, body 12000 and title 160 UTF-16 units.

### 3.4 Topics

- One content topic for the whole app: `/logos-forum/1/commons/json` (`ForumController.qml`, line 178).
- Boards are a payload field with a fixed list: general, privacy, building, circles, governance. A user cannot create a board.

### 3.5 Functions

| Function | What the code does |
|---|---|
| Accounts | Many identities. Raw Ed25519 secrets in SQLite (mode 0600). No passphrase. |
| Reply modes | One global setting: uid, alias, or anonymous. An alias post always carries the public key. An anonymous post has empty author, key and signature, so anyone can forge one. Aliases that look like "anonymous" or like 8 or more hex digits are refused (`ForumBackend.cpp`, line 67). |
| Rotation | Manual switch. Optional: a new identity after each new thread (`settings.rotate`). |
| Topics and replies | Flat threads. Quotes by id prefix. Search, bookmarks, drafts. |
| Edit or retract | Not present. |
| Moderation | Not present. |
| Catch-up | Manual Store query with pages of 50 and a saved cursor. No default Store peer. No peer sync. No Storage history. |
| Outbox | SQLite. One send in flight. A 90 s watchdog. Back-off 5 s to 1 h. Retry one or all. |
| Flood control | Receive: token bucket (240 burst, 4 for each second), 64 KiB cap, dedup. Send: 5 s pacing. The rest is left to RLN in Delivery. No proof of work. |
| Storage | Attachments only (images, video, PDF, up to 64 MiB). It needs a separate Storage node built with the patches in `patches/`. |
| Chat | Not present. |
| UI | Feed, thread, composer, identity and connection dialogs. A status icon for each post. "Retry sending". Dark and light themes. |
| Packaging | Own catalog files in the repo (`index.json`, `logos-repo.json`). linux-amd64 only. Preset `logos.test` (RLN on). Mix set to "Required". |
| CI | 11 workflows: native build and tests, macOS, Intel Mac, Windows, and Storage probes against the live fleet. |
| Tests | 29 backend tests, 61 QML test functions, 8 Python tests. Loopback checks with several Basecamp processes. Its own artifacts say `crossMachineVerified:false` and `mixRoutingVerified:false`. |

### 3.6 Strengths

- The only app that runs on the RLN network (`logos.test`). If testnet 0.4 means RLN, Agora is closest on that one point.
- Evidence discipline: dated JSON receipts, and plain statements of what is not verified.
- The outbox says what "sent" means in a tooltip.
- It found why public Storage downloads fail and wrote patches: provider addresses are not merged, and relay circuits expire (`patches/README.md`).

### 3.7 Overcomings

- RLN membership state drives the outbox.
- Video and PDF attachments.
- CI on four platforms.
- Mix routing set to "Required", not "Preferred" (not verified by its own artifacts).

### 3.8 Gaps against LP-0026

| LP-0026 line | Gap |
|---|---|
| Organic conversations | The author labels the screenshots "Sample discussions". |
| No central server | No server. A first post needs an RLN membership, a patched Storage node and a media companion. |
| Logos stack | Delivery yes. Storage is reached by HTTP on a patched node, not by the Basecamp module. Chat no. |
| Testnet 0.4 | Its own docs say not verified. |
| Create new topics | A user can start a thread. A user cannot create a board. |
| Reply without revealing any id | Present, but unsigned. Any peer can inject or alter such a post. |
| Alias with optional uid | Either alias or uid. The key is always in the envelope. |
| Rotation | Only after a new thread. |
| Catalog | linux-amd64 only. |
| Non-expert use | High install cost. History needs a typed peer address. |
| Offline catch-up | Manual. |
| Flood | Rests on RLN. |
| Supportability | 2267-line `Main.qml`. Network logic in QML. |

---

## 4. Cairn (this repo)

### 4.1 Layers

```
cairn_ui (ui_qml)   ui/src/Main.qml, pages/ (10), components/ (38), theme/Tokens.qml
                    Store.qml polls one cheap call: changes(since)
   | Basecamp module call (JSON strings)
cairn_core (core,   core/rust-lib/src/forum.rs   the module API
Rust cdylib)        core/rust-lib/src/net.rs     the network loop
                    core/rust-lib/src/link.rs    Delivery bring-up and Store queries
                    core/rust-lib/src/store_blob.rs  Storage (optional)
   | delivery_module =0.3.3 (required), storage_module =3.0.2 (optional)
cairn_logic         core/rust-lib/logic/ (Rust, no IO, no Logos SDK)
                    event, keys, reducer, replica, outbox, budget, pow, sync,
                    snapshot, search, unread, backup, persist
```

Two Basecamp modules. All rules are in `cairn_logic`. Time and randomness are passed in, so tests drive them.

### 4.2 Data flow

1. The UI calls `thread_create` or `reply_create`. The core picks the signing key from the mode and the rotation policy (`forum.rs`, `signer`).
2. A worker thread mines the proof of work. The post enters the saved outbox.
3. The network loop sends it on the board topic, inside the send budget. Anonymous posts wait a random time of up to 20 s.
4. Two signals mark the post Sent: a Delivery send event, and our own event that comes back from the network.
5. A receiver checks intake limits, then the signature, then proof of work, then field caps. The reducer builds boards and threads from the event set.
6. Catch-up runs in four layers (4.5).

### 4.3 Wire format

```
bytes   = sig(64) || pubkey(32) || payload
payload = "logos:cairn:event:1\0" || postcard(Unsigned)
id      = sha256(payload)
Unsigned = { v, board, hlc, pow_nonce, body }
Body    = BoardCreate | Thread | Reply | Edit | Retract | ModHide | Link
Who     = Uid | Alias{name, show_uid} | Anonymous
```

- Binary (postcard), Ed25519. The signature is checked on the received bytes before decoding (`logic/src/event.rs`).
- Limits: event 8 KiB, title 200, text 6000, alias 40.
- The `hlc` field is a hybrid logical clock: 48 bits of time and a 16-bit counter.

### 4.4 Topics

- `/cairn/1/dir/proto`: board announcements (`BoardCreate`).
- `/cairn/1/<board id hex>/proto`: one topic for each board. Posts, digests and Have messages.
- `/cairn/1/idx/proto`: pointers to Storage snapshots (`SnapshotRef`).
- A node subscribes only to the boards that it follows (`logic/src/sync.rs`).

### 4.5 Functions

| Function | What the code does |
|---|---|
| Accounts | Many accounts. One 32-byte seed for each, in a file (mode 0600). Encrypted backup with Argon2 and ChaCha20-Poly1305 (`logic/src/backup.rs`). No passphrase lock on the live seed file. |
| Reply modes | Chosen for each post. Uid: the persona key. Alias with `show_uid` true: the persona key plus a name. Alias with `show_uid` false: a separate alias key, so the event holds no uid bytes. Anonymous: a one-time key. No rule yet against look-alike aliases. |
| Rotation | A policy for each account: Never, per board (default), per thread, or every N days (`Policy` in `logic/src/keys.rs`). "Rotate now" starts a new epoch. An optional signed `Link` event joins an old key to a new key. The composer shows the key that readers will see (`identity_preview`). |
| Topics and replies | Any user creates a board (23-bit proof of work). Threads and replies with a `parent` field. |
| Edit or retract | `Edit` and `Retract` events, signed by the same key as the target. |
| Moderation | `ModHide` by a moderator key named in the board (at most 8). Local mute and unmute. |
| Catch-up | (1) Delivery backfill. (2) Store query over six fleet nodes, at most 48 h back (`logic/src/store.rs`). (3) Digest sync: a count and an XOR for each of the last 45 days, then `Have` lists. One peer answers after a random wait. (4) Storage snapshots, one for each board and day, at most 128 KiB in 8 KiB parts. Layer 4 is not proven. |
| Outbox | Saved to disk. Queued, Sending, Sent or Failed. Waits 10 s, 30 s, 2 min, 10 min, 30 min. Failed after 6 tries, with Retry, Edit and Discard. Drafts are saved. |
| Flood control | Proof of work: 18 bits, 21 for anonymous, 23 for a board, 14 for an edit (`logic/src/pow.rs`). Send budget: burst 3, then one every 5 s, 20 in 10 min, 60 in 10 min for all sends. A separate budget for sends that peers ask for. Intake limits run before any work (`logic/src/budget.rs`). No RLN on `logos.dev`. |
| Storage | Daily board snapshots. `uploadUrl`, `downloadToUrl`, `exists` (`store_blob.rs`). A volunteer history node keeps them (`docs/history-node.md`). On 2026-11-07 no second node finished a download (`docs/m0-findings.md`, M0-g to M0-i). |
| Chat | Not present (decision D11). |
| UI | Onboarding, Boards, Board, Thread, Outbox, Accounts, Network, Settings, Search. Unread chips. Sent chip, "Preparing", "Catching up", empty states. A cairn motif. |
| Packaging | Two portable `.lgx` packages. Exact pins (`docs/pins.md`). A local test catalog only (`docs/catalog.md`). Preset `logos.dev`. Mix "Preferred". |
| CI | `.github/workflows/ci.yml` with jobs `logic`, `core`, `qml`, `build`. It has never run, because there is no remote. The `build` job is Linux only. |
| Tests | 123 logic, 46 core, 137 QML (README, run on 2026-11-07 on one Mac). Real-network scripts: `two-node.sh`, `forum-e2e.sh`, `late-joiner.sh`, `real-run.sh`. |

### 4.6 Strengths

- The reply modes match the LP text exactly, and the mode is chosen for each post.
- An alias without uid uses a separate key. The three rivals put the account key in every alias post.
- Rotation is a policy with four choices, plus an optional signed link.
- The only app with edit, retract and a moderator hide.
- The only app with a topic for each board. A node carries only the boards that it follows.
- Proof of work on every event, so flood control does not need RLN or a server.
- Two sources for "Sent".
- Rust rules with no IO, and the smallest wire format (binary, 8 KiB).

### 4.7 Overcomings

- User-created boards with their own topic and their own minimum proof of work.
- Edit and retract that still work for anonymous posts (the device keeps the one-time key).
- Intake limits that run before any signature work, with a separate budget for requests from peers.
- A core that does not abort the Basecamp host on a panic (`catch_unwind` on every method).

### 4.8 Gaps against LP-0026

| LP-0026 line | Gap |
|---|---|
| Organic conversations | None. Nothing is public. |
| No central server | No gap in design. The six fleet Store nodes are public Logos nodes. |
| Logos stack | Delivery yes. Storage is built but not proven. Chat no. |
| Testnet 0.4 | Not run. Not available yet (section 7). |
| Accounts, topics, replies, modes, rotation | No gap in code. Alias look-alike rule is missing. |
| Basecamp GUI, loadable | Loads in Basecamp 0.3.2 with a test driver. No human click-through. |
| Catalog | Not public. |
| Non-expert use | No test with a real non-expert. |
| Offline catch-up | Works for a fresh joiner inside 48 h. Not tested after hours offline. History older than the Store window depends on peers or on unproven snapshots. |
| Failed send keeps text | No gap. |
| Flood | No gap in code. No load test. |
| CI green | Never run. |
| README | The catalog URL is a TODO. |
| Video | Not recorded. |
| Clean clone | Never built off one Mac. No macOS package from CI. |

---

## 5. Comparison matrix against LP-0026

Words: "yes" means the code does it. "part" means it does some of it. "no" means not present. "unproven" means built but not shown to work.

| LP-0026 line | Logos Forum | Forumer | Agora | Cairn |
|---|---|---|---|---|
| Organic conversations | no (own posts) | no | no (samples) | no |
| No central server or service | yes on `logos.dev`, no on `logos.test` (own sponsor) | yes | yes, with a heavy install | yes |
| Delivery | yes | yes | yes | yes |
| Storage | part: images yes, snapshots opt-in and failing over Mix | part: images only | part: attachments by HTTP on a patched node | unproven: snapshots |
| Chat | no | no (stub) | no | no |
| Testnet 0.4 | no | no | no (says unverified) | no |
| One or more accounts | yes | yes | yes | yes |
| Create topics and reply | yes | yes | part: fixed boards | yes |
| Reply by uid | yes | yes | yes | yes |
| Reply by alias, uid optional | part: uid always there | yes in display, same key | part: either one | yes: separate key |
| Reply with no id | yes: one-time key | yes: one-time key | part: unsigned | yes: one-time key |
| Identity rotation | yes: manual, N posts, D days | yes: keep, manual, each post | part: after a new thread | yes: 4 policies and rotate now |
| Basecamp GUI, build steps | yes | yes | yes | yes, driver run only |
| Pre-built in a catalog | yes (3 platforms, version lag) | yes (version lag) | part: Linux only | no (local only) |
| Usable by a non-expert | not run by us (states exist in QML) | not run by us (states exist in QML) | part: heavy install, manual history | part: no human test |
| Reusable components | yes: core library | yes: core library, reused by Reelcut | part | yes: logic crate, QML components |
| Offline: get past messages | yes: Store, peers | yes: Store 30 days, digests, range walk | part: manual | yes: Store 48 h, digests |
| Failed send keeps text | yes | yes | yes | yes |
| Does not flood | part: budgets, no cost for new keys | yes: proof of work and quotas | part: rests on RLN | yes: proof of work and budgets |
| Sound architecture | yes | part: 4136-line backend | part: logic in QML | yes |
| CI green on default branch | yes (seen through `gh` on 2026-11-06) | workflows exist, run state not checked | yes (seen through `gh` on 2026-11-06) | no: never run |
| README end to end | yes | yes | yes | part: catalog URL missing |
| Video demo | yes | not checked | yes, older version | no |
| FURPS self-assessment | yes | not checked | yes | draft |
| Edit or retract (extra) | no | no | no | yes |
| Shared moderation (extra) | no | no | no | yes |
| Private forums (extra) | yes | yes | no | no |
| Images (extra) | yes | yes | yes, plus video | no |
| Search (extra) | yes | not checked | yes | yes |
| Keys sealed at rest (extra) | yes | yes | no | no |

Reading of the matrix. No app meets "testnet 0.4", "organic conversations" or "Chat". The rivals lead Cairn on shipping: public repo, green CI, public catalog, video. Cairn leads on the forum functions that the LP lists by name: reply modes, rotation, flood control, and on design.

---

## 6. The best architecture for LP-0026

The Cairn design is the right one. Do not change its shape. The missing parts are proof and shipping, not design. Each item below names the reuse source first.

### Keep

- Two modules: Rust `cairn_core` and QML `cairn_ui`. A logic crate with no IO.
- Signed binary events in a grow-only set. Typed bodies.
- A topic for each board, plus `dir` and `idx`.
- `Who` with a separate alias key. Rotation policies.
- Proof of work plus budgets. No RLN on keys.
- Catch-up layers 1 to 3 as the promise.
- The outbox with two "Sent" sources.
- Exact pins. `logos.dev` as the default preset.

### Change

1. Store look-back: 48 h to the real retention of the fleet. Forumer asks for 30 days (`src/forumer_backend.cpp`, lines 159 to 163). Measure first, then raise `SPAN_MAX_MS` in `logic/src/store.rs`. Slice A3 and A4 in `remaining-work.md`.
2. Storage snapshots: demote from "layer 4" to "experimental" in the README and the video until one download passes. Agora had to patch Storage and libp2p to make public downloads work (`patches/README.md` in its repo). We cannot ship a patched Storage module through a catalog. So do one bounded try (slice A9) and then stop.
3. The `build` CI job: add a macOS runner, so that a darwin-arm64 package comes from CI. Logos Forum and Forumer both do this.
4. The network preset. This change waits for an owner decision (section 7). If the owner picks an RLN network for testnet 0.4, make the preset a user setting. Add a pending state for the RLN membership. Agora shows the pattern: read `rlnState` and hold the outbox.

### Add

Each line is one slice in `remaining-work.md`.

1. Alias look-alike rule. Refuse an alias that reads as "Anonymous" or as a key fingerprint. Remove bidi and control characters. Source: Agora `ForumBackend.cpp` line 67, Forumer `aliasProblem`. Slice A1.
2. `docs/security.md`: each limit tied to a named test. Source: Logos Forum `docs/security.md`. Slice A2.
3. Committed run output for each real-network script, in `docs/e2e/`. Source: Logos Forum `docs/e2e/*.out`. Slice A5.
4. A returning-user script (offline for a set time, then back). No rival has one. Slice A3.
5. A passphrase lock for the seed file. Reuse our own `backup.rs` sealing. Source of the idea: Logos Forum `keystore.cpp`. Slice A10 and A11. This is not an LP line. A reviewer agent will still flag plain seeds in a privacy app.
6. A video script that shows "Alice and Bob offline, a fresh Charlie gets history". An evaluator asked exactly this on PR 168. Slice A7.

### Drop

- Private forums. Two rivals have them. The LP asks for a public forum.
- A 24-word phrase. The encrypted backup covers it.
- Video and PDF attachments.
- More Storage work after slice A9, unless that slice passes.
- The empty `docs/adr/` folder. `docs/decisions.md` is the record.
- SDS reliable channels and SQLite. Not needed.

### Optional and last

- Images through Storage (D10). All three rivals have images, so this is the most visible extra. It depends on Storage downloads, which do not work for us today.
- Chat direct messages (D11). No rival uses Chat. It is our one chance to use the third named module. The LP lists Chat as an example, not as a must.

---

## 7. Testnet 0.4 on 2026-11-13

- LP-0026 asks for testnet 0.4. That line came in on 2026-10-12 (lambda-prize PR 180).
- The latest Delivery module tag is `v0.3.3` (2026-10-14). The Logos catalog serves `delivery_module-v0.3.3`. There is no 0.4 tag. Delivery 0.4.0 was published and withdrawn before that.
- The latest stable Basecamp is 0.3.2 (2026-10-06). Pre-release builds exist up to 2026-11-06.
- The latest Storage module tag is `v3.0.2`. The latest module builder tag is `0.3.3`.
- The Logos docs changed on 2026-11-10 to "testnet endpoints to LEZ v0.3.2". A code search of the `logos-co` organisation for the exact text "testnet 0.4" gave no result.
- So testnet 0.4 is not available today. Our pins are the newest released versions.
- A sign of what comes next: the Delivery module main branch gained RLN work after `v0.3.3`: an RLN preset table (`src/rln_presets.h`), tests with RLN membership (2026-11-05), fleet tests with RLN (2026-11-12) and service discovery (2026-11-13). It is possible that the next Delivery release turns RLN on inside a preset. This is our reading of commit titles. It is not a statement by Logos.

What the re-pin involves is in `docs/pins.md` and in slice A8 of `remaining-work.md`. If the 0.4 preset has RLN on, the re-pin is no longer one line. Cairn then needs a membership state in the UI and a way for a clean install to get a membership. That is an owner decision (RLN network policy).
