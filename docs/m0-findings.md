# M0 findings: two nodes exchange a message

Date: 2026-11-06. Network: `logos.dev`. Delivery module: 0.3.3. Host: `logoscore` (dev build, macOS arm64).
Check: `scripts/two-node.sh`. Result: PASS.

## What the check does
1. It builds `cairn_core` and `delivery_module` (`nix build .#install`).
2. It starts two `logoscore` daemons. Each has its own config dir and its own data dir.
3. It loads both modules in each daemon and calls `start`. It then calls `poll` until the link is `Ready`.
4. A calls `send_test`. B calls `poll` until the text arrives (limit 120 s).

## Answers
- **Did `createNode` accept the config?** Yes. `{"mode":"Edge","preset":"logos.dev","entryLayer":"messaging","messagingOverrides":{"anonymityLevel":"Preferred"}}` worked at the first try. The Delivery log shows `anonymityLevel=Preferred`. We did not need to try `Core`.
- **What is the real `send` reply?** `{"ok":true,"request_id":"<20 hex characters>"}`. This equals what `link.rs` returns. `link.rs` did not change. The send state in `poll` goes to `"sent"` within 4 s.
- **Time to Ready?** 6 to 7 s from `start` to `Ready` on both nodes (three runs). Delivery reports `Connected`.
- **Did B get the message?** Yes. B got A's text 2 to 7 s after `send_test` (two runs). The message has `"source":"live"` and the topic `/cairn/1/b0/proto`. A node also receives its own messages. The check uses text that A sends and B reads, from two separate processes.
- **Does Delivery's data dir persist?** Yes. The path is `<persistence-path>/delivery_module/<instance-id>/data/messaging.db` (with `-wal` and `-shm` files). With `logoscore`, `--persistence-path` sets the base. The file holds one table, `kv`. After a restart of A, the row `recv.backfill.v1` / `last-online` is there and has a new value. The log shows `recv service backfilling missed messages after coming back online` after each start. There are no separate backfill files.

## Limits and risks
- The node key is not set. The log says `No node key provided, generated a new one`, and that the identity will not persist across restarts. The peer identity changes at each start. The `last-online` row stays.
- The `<instance-id>` folder name is stable across a restart of one daemon in a run. It was a new value in each new run, because the script wipes the work dir. Check that Basecamp keeps the same id across its own restarts.
- After the restart, A's `poll` showed no old messages. Backfill did not replay the earlier test message. Cairn must keep its own copy of posts.
- Delivery picks random ports. Two nodes on one machine do not clash.
- `delivery_module` lists two optional modules, `libp2p_module` and `liblogos_rln_module`. Neither was installed. The `logos.dev` path worked without them.
- The portable build (`.#install-portable`, `.#lgx-portable`) loads only in Basecamp. The `logoscore` in the Nix store only accepts the dev variant (`darwin-arm64-dev`). The script builds the dev variant.
- The script finds `logoscore` in `$LOGOSCORE`, in `PATH`, or as `/nix/store/*-logos-logoscore-cli/bin/logoscore`. We did not install any software. `logoscore` is not on `PATH` on this Mac. Basecamp is installed, and we did not use it.

# M0-e: late joiner catches up through Store

Date: 2026-11-06. Check: `scripts/late-joiner.sh`. Result: PASS (two runs). Unit tests: `cd core/rust-lib/logic && cargo test` (CI prints the current count).

## What the check does
1. A sends 3 messages on a topic of its own (`/cairn/1/late-<id>/proto`). Nobody subscribes to it, so Delivery's backfill and live path cannot deliver it. Only the Store can.
2. A waits until all 3 sends are `sent`, waits 10 s more, and stops. B has not run until now.
3. B starts on a fresh data dir, reaches `Ready` (7 s), and calls `store_query(topic, since = A's first send, 100)`.
4. B's `poll` returns all 3 with `"source":"store"` (limit 120 s). It took under 1 s after `Ready`.

`store_query` lives in `cairn_core` (`link.rs`). The rules are in `logic/src/store.rs`: the request, the page parser, the 71 h cap on `since` (measured, see M0-j), and a paging loop with at most 100 messages per page, 5 pages and 500 messages. It tries the six `logos.dev` entry nodes in order until one answers. Results go through `State::receive`, so they dedupe by hash against live and backfill messages.

## Answers
- **Which Store peers answered?** All six `logos.dev` entry nodes (`delivery-01` and `delivery-02` in do-ams3, gc-us-central1-a and ac-cn-hongkong-c) answered `statusCode 200` for the same topic and each returned the same 6 messages. The check itself used `delivery-01.do-ams3`. No failures.
- **Does Edge mode work for queries?** Yes. Cairn's node is `mode: Edge`, with the store client mounted (`store=false` means no Store server on our node). `storeQuery` needs only the node to be created and started.
- **Max page size?** Not found. A `paginationLimit` of 1000 got no error and no clamp, but only 6 messages existed, so a cap is not visible. Cairn asks for at most 100 per page, as the architecture says. Test again on a busy topic.
- **How long do messages stay?** Not known. A query with `timeStart` 7 days back works, and returns the oldest messages we sent, which are hours old. That is a lower bound of a few hours. Re-run the probe on another day to measure the real retention.
- **Backfill versus Store.** On the default topic, Delivery's own backfill delivered A's messages to a fresh B as `source: history` before `store_query` ran, even with no `last-online` row. Use a separate topic when you test the Store path alone.
- **Reply shape.** The module returns `StoreQueryResponseHex`: `statusCode`, `messages[].messageHash` (0x hex) and `message.payload` (base64), `paginationCursor`. A `value` can be an object or a JSON string, so the glue accepts both.
- **Time limits.** One `logoscore call store_query` can run long if peers are slow: each query has a 10 s timeout and the whole call stops starting queries after 40 s.

# M0-f: Storage spike (late-joiner snapshot layer)

Date: 2026-11-06. Check: `scripts/storage-two-node.sh`. Result: PASS three times on the real network (`logos.test` Storage network, default config). Unit tests: `cd core/rust-lib && cargo test`.

## What was built
- `core/rust-lib/src/store_blob.rs`: adapted from Pukaar's `storage.rs`. `Blobs::upload(bytes) -> cid` and `Blobs::download(cid, Option<sha256>) -> bytes`. Upload is 1 byte to 8 MiB (`MAX_BLOB`). A download is size-checked before it is read and checked against the sha256 when the caller has one (a `SnapshotRef` has). Not ported: `reseed`.
- Trait methods `storage_status()`, `storage_put_test(text)`, `storage_get_test(cid)`. The put and get answer `{"ok":true,"job":N}` at once and a worker thread does the Storage call. `storage_status` never calls Storage, so a missing or slow Storage cannot stall a module call. The job result (cid, sha256, bytes, text, elapsed_ms) shows in `storage_status.jobs`. `storage_get_test` returns the sha256 of the bytes, the script compares it with its own.
- `storage_module` is in `optional_dependencies` (`=3.0.2`). As a hard `dependencies` entry, `cairn_core` did not load when `storage_module` was absent ("Missing dependencies detected", `scripts/forum-e2e.sh` FAIL at "A reaches Ready"). As optional, `scripts/forum-e2e.sh` PASSes without `storage_module` in the module dir.

## Answers
- **Bootstrap and discovery that worked.** Nothing manual. The default config (`loadConfigOrDefault`) bootstraps from the `logos.test` entry nodes (about 7 answered, TCP 8070 and 8091). Both nodes found the DHT in 1 to 2 s. No `bootstrap-node`, no SPR copy, no `nat` override was needed. The module's config must get its own `data-dir` and `listen-port` 0, as in Pukaar.
- **A needs a reachable address first.** A fresh node announces no address (`debug.addrs` is empty). About 35 s after start it gets relay (`p2p-circuit`) addresses through the entry nodes (35, 35, 36, 36 s in four runs). A download started before that fails with "Failed to start download" (the manifest cannot be found). The advertiser then needs some more seconds to publish the record.
- **Time to first upload.** 2 to 3 s from the first call, node start included (`init`, `start`, upload of 33 bytes). The node itself is up in under 2 s on 3.0.2.
- **Time to first download.** B (fresh data dir, node started after A's upload and A's address) needed 16 s, 54 s and 78 s wall from B's first call to the verified bytes. The first try failed in two of three runs (`Failed to start download` after 32 s, or our 60 s event wait), the second took 3 to 19 s. So the caller must retry. The test retries for up to 120 s.
- **Size limits seen.** Only 33-byte blobs were tried here. The 8 MiB cap is ours. The node default quota is 20 GiB per node, `block-ttl` 30 d. Test a 1 MiB snapshot before relying on it.
- **Does the fleet keep a blob when A goes offline?** No. With `OFFLINE=1` (A stopped after it announced an address, B starts afterwards) B failed four times in 134 s with "Failed to start download", and the script printed FAIL. Replication is organic: a blob lives only while a node that holds it is up. A second node must have fetched it first. This is what the volunteer history node of D3 is for. The entry nodes do not store it.
- **Failures seen.** (1) The first call with the empty `CAIRN_STORAGE_CFG` variable was parsed as JSON. Fixed: an empty value counts as unset. (2) `downloadToUrl` itself can wait longer than 10 s for a provider (seen: 12 s, then a timeout error). The call limit is now 60 s. (3) After a stop, the Storage process needed a forced kill ("did not terminate gracefully"). (4) `cargo test` cannot link the SDK (no module host), so `store_blob.rs` swaps the proxy for an empty stand-in under test, as `link.rs` does for Delivery.
- **Delivery does not depend on Storage.** The Storage bring-up runs only on worker threads. `scripts/forum-e2e.sh` PASS with `storage_module` absent. `storage_module` is loaded in the Storage script only.

## Needed for the snapshot layer
- Upload a snapshot only after the node announces an address (poll the module's `debug`, or wait about 45 s after start), and treat the first fetch of a new joiner as a retry loop with the 60 s fallback to `Have`-driven re-sends from 6.2.
- A snapshot is fetchable only while its uploader, or a node that fetched it, is online. Re-upload refreshes the 30 d expiry. Run at least one volunteer node that fetches each new `SnapshotRef`.
- The script gives each node its own `HOME`, because `init` writes `$HOME/.logos_storage/config.json`. The wrapper restores that file after `init`, but a second Basecamp profile can still race it.

# M0-g: Snapshot layer (daily snapshots and the history node)

Date: 2026-11-06. Check: `scripts/snapshot-e2e.sh` (RUNS=1 so far), unit tests in `core/rust-lib` (39) and `core/rust-lib/logic` (118).

## What was built
- `logic/src/snapshot.rs`: a snapshot is the signed event bytes of one board and one UTC day, plus the board's `BoardCreate`, in one postcard bundle of at most 1 MiB (newest first, deterministic, sha256). `open` refuses oversize input, a wrong sha256 or size, trailing bytes, duplicates, a wrong count and bomb lengths. The caller then sends every event through `Replica::insert` (signature, proof-of-work, caps) and drops an event that is not from that board and day.
- `net.rs`: one snapshot for each board and day (`budget.rs`: `try_snapshot`, 12 an hour, ref intake limit). A node waits 30 s to 5 min, hears no ref for that day, uploads on a worker thread (`store_blob::submit_put`) and announces `SnapshotRef` on `/cairn/1/idx/proto`. A node with an empty replica at start (or `history_node` on) downloads every ref it hears, one at a time, with retry from 15 s up to 10 min. A node with history checks a ref only when its own wait is over, so a bogus ref cannot silence it for good. `network_status` has `snapshot_state`, `snapshot_error` and `snapshots`.
- Test flags: `CAIRN_SNAPSHOT_ONLY=1` (index topic only: no Delivery history), `CAIRN_SNAPSHOT_DELAY_MS`.

## Real run (logos.dev, one run, 2026-11-06)
- A: Ready in 7 s, board and thread sent, snapshot uploaded and announced 42 s after start (Storage cold start), Storage address after 72 s.
- B (fresh, snapshot only, A online): recovered the board and the thread from the snapshot alone in 263 s from its start. PASS. Most of the time went to refs of other boards and of the earlier test run whose holders were gone: each failed download waits up to 60 s. Fix made after the run: fewest failures first (`Fetch the refs with fewest failures first`). Not run again.
- C (history node, snapshot only): fetched the snapshot in 265 s. PASS.
- D (fresh, snapshot only) with A and B stopped and only C online: FAIL. `downloadToUrl: Failed to start download` for 420 s (the manifest was not found). So C did not serve the blob that it had downloaded.

## Open problem
- `downloadToUrl` to a file probably does not keep the blocks in the node store, so a downloaded blob is not re-advertised. The storage_module has `fetch(cid, bool, bool)` and `exists(cid)`. The history node probably must call `fetch`. Not tried: out of time. Until then, only the node that uploaded a snapshot is a proven holder. The spike finding "a second node must have fetched it first" is not yet proven.
- Runs 2 and 3 of `scripts/snapshot-e2e.sh` were not done.
- Refs: fixed (`b052930`). They persist in `snapshot_refs.json`, at most 8 per board (refs are unsigned and Delivery names no sender, so the board stands in for the announcer) and 64 in all, ranked by (verified import, day, fewest failures).

## Diagnostic run, 2026-11-06 (storage only, A uploads, C downloads, A stops, D downloads)
Plain `storage_put_test` / `storage_get_test` on three logoscore hosts, then `storage_module exists`, `getAdvertise`, `manifests`, `space`, `debug` on each.
- Our `downloadToUrl` call already passes `advertise=true` (`[cid, path, local=false, 65536, isPrivate=false, advertise=true]`). So "the history node does not advertise" is not the cause by itself.
- A after upload: `exists` true, `getAdvertise` true, `space.totalBlocks` 2 (manifest + data block), 65660 bytes used. Relay address after 33-34 s.
- C: the download job timed out at 60 s (`Failed to STREAM: Read stream failed` in the Storage log after our `downloadCancel`). Afterwards C has `exists` true and `getAdvertise` true, but `space.totalBlocks` 1 and 124 bytes used: only the manifest. Same 30 s later.
- D (A stopped, C online): `timed out waiting for Storage` after 76 s, not `Failed to start download`. So D found the manifest (C advertises and serves it) and then had no source for the data block.
- Finding: `exists(cid)` and `getAdvertise` answer for the manifest only. A node with a cancelled or partial download keeps the manifest, announces it, and looks like a holder. A check of "C holds the blob" must use `space`/`manifests` plus a local read (`downloadToUrl` with `local=true`), not `exists`.
- Not yet proven: whether a C whose download completed (the M0-g case) holds the data block. In M0-g, D got `Failed to start download` (no manifest at all), which this run did not reproduce. `fetch` was not tested: the fetch variant of the script called `storage_module` before cairn had started the node ("Storage context not initialized").
- Done in `921b59e` (next step of this run): in `store_blob::download`, after a successful download, read the blob back with `local=true`. If that fails, `upload` the verified bytes again (same bytes, same file name, so the same CID). Then rerun `scripts/snapshot-e2e.sh` with the C-only step twice.

## Run of the fix, 2026-11-07 (`HOLDER=1 RUNS=2 scripts/snapshot-e2e.sh`, stopped in run 2)
Code: `921b59e`. A download now gets 120 s (was 60 s). After a checked download the node reads the blob back with `local=true`, and uploads the bytes again if that read fails. A failed or cancelled download was already retried (15 s, doubling, at most 10 min).
- `scripts/forum-e2e.sh`: 12 PASS, 0 FAIL.
- Snapshot run 1: A steps 4 PASS (snapshot announced 44 s after start, Storage address after 74 s). B recovers with A online: FAIL after 420 s. C fetches the snapshot with A online: FAIL after 420 s. D recovers with only C online: FAIL after 420 s.
- Snapshot run 2: A board PASS, A thread FAIL (not sent in 60 s), snapshot announced PASS (75 s), address PASS (103 s), B recovers with A online: FAIL after 420 s. Stopped by hand here (about 50 min of the 60 min budget), so C and D of run 2 did not run.
- Total: 8 PASS, 5 FAIL for the snapshot script, plus 12 PASS for the forum script. The steps that matter, B, C and D, are 0 of 4.
- Cause seen in the logs: the download of A's blob stalls with A online. Node A has both blocks (`space` shows 2 blocks) and a blockexc connection to the fetching node opens. The data block does not arrive, our 120 s limit cancels the session, and the Storage log says `Failed to STREAM: Read stream failed`. The same happened for B and for C. So no second node ever finished a download, and the read-back and re-upload code never ran.
- Same script on 2026-11-06 (M0-g): B recovered in 263 s with a 60 s limit. A guess, not proven: a stalled stream is cut sooner by the shorter limit and the retry opens a new stream that works. A 120 s limit gave about two tries of A's blob in 420 s. The fixer saw downloads of 16 to 78 s that did finish.
- Not proven: that a history node can serve a blob after the first uploader goes offline. Not proven: that it cannot. Do not claim "Storage 3.0.2 cannot make a second node a provider": this run never reached that question.
- Next: rerun with the limit at 60 s and the retry as is, to test the guess. Then rerun the C-only step. Try `fetch(cid, ...)` only if the re-upload fails after a completed download.

## Retest with the 60 s limit, 2026-11-07 (`RUNS=1 HOLDER=1 scripts/snapshot-e2e.sh`, last Storage attempt)
Code: `921b59e` with `DOWNLOAD` back at 60 s (retry, backoff, read-back and re-upload unchanged). One run, 25 min, finished by itself.
- A: board PASS, thread PASS, snapshot announced PASS (45 s after start), Storage address PASS (76 s).
- B (fresh, snapshot only, A online): FAIL after 420 s, `timed out waiting for Storage`, state `downloading`, 0 imported.
- C (history node, A online): FAIL after 420 s, same error. Address PASS.
- D (A and B stopped, only C): FAIL after 420 s, same error.
- Result: 4 PASS, 3 FAIL. No second node finished a download. The 2026-11-06 recovery (B in 263 s at 60 s) did not repeat, so the 60 s limit is not the cause of the stalls. The read-back and re-upload code never ran.
- Proven limit: Storage snapshots are best effort. A snapshot is available only while the publishing node or a node that fetched it is online, and Storage downloads can stall. A history node serving a snapshot after the publisher left is NOT proven. Cairn's guaranteed catch-up is Delivery backfill, Store query and peer digest sync.
- App with no snapshot: the Network page shows "Snapshot: not available yet" (a row that is never an error). `snapshot_error` is not in the error list, and `store_error` comes from Store queries only, so no banner appears. Covered by `test_network_counters_dropped_and_errors`.
- No more Storage attempts planned.

# M0-h: Storage transfer by blob size (2026-11-07)
Check: `SIZES="1024 8192 16384 32768 49152 66560" scripts/storage-two-node.sh` (one run). A uploads one random alphanumeric text blob per size. Then, for each size, a fresh B (new data dir, new node start) fetches it by CID. B retries until 120 s are used. The blobs were never fetched before. A stayed online. Time includes the B node start.

| Size (bytes) | Result | Seconds |
|---|---|---|
| 1024 (1 KiB) | PASS | 110 |
| 8192 (8 KiB) | PASS | 28 |
| 16384 (16 KiB) | FAIL | 123 |
| 32768 (32 KiB) | FAIL | 123 |
| 49152 (48 KiB) | FAIL | 123 |
| 66560 (65 KiB) | FAIL | 123 |

- Result: the largest passing size is 8 KiB. From 16 KiB up, B did not get the data in 120 s with A online. This fits the earlier snapshot stalls (about 65 KB). It is one run, so treat the limit as "between 8 and 16 KiB", not as exact. The 1 KiB run took 110 s, so a pass can also be slow (retries before the first provider was found).
- Not tested: sizes between 8 and 16 KiB, a second run, and a node that already has a connection to A.

# M0-i: Chunked snapshots, live run (2026-11-07)
Built from the M0-h design: the bundle is cut into parts of 8 KiB, each its own Storage blob, plus a manifest blob (part CID, sha256, size, and the sha256 of the whole). `SnapshotRef.cid` is the manifest CID. Its `sha256` and `bytes` are those of the whole bundle. The cap is now 128 KiB (16 parts). Upload is one part at a time with 2 s pauses. Download: manifest (one try), then parts one at a time (the Storage node lock allows one transfer), three tries per part (waits 5 s, 15 s), progress in `network_status` (`snapshots.parts_done`, `parts_total`), verified parts kept on disk so a retry or restart skips them, `join` checks every part and the whole against the pointer, then `open` and the normal replica insert. A history node still reads each fetched blob back and re-uploads it if the read fails (parts and manifest).

Check: `RUNS=1 HOLDER=1 scripts/snapshot-e2e.sh` (one run, stopped by hand at 40 minutes, node D never started). The snapshot in this run is one thread: 1 part plus the manifest, so a multi-part transfer on the live network was not tried.

| Node | Result | Detail |
|---|---|---|
| A (publisher) | PASS | board and thread sent, part and manifest uploaded and announced 77 s after start, Storage address announced 107 s after start |
| B (fresh, A online) | FAIL | no thread after 420 s, `manifest: downloadToUrl: Failed to start download` |
| C (history node, A online) | FAIL | same error after 420 s |
| D (fresh, only C online) | not run | stopped at the time limit |

- An earlier attempt of the same run (before the manifest got a single try, so each stale ref cost three tries) failed at B the same way, and I stopped it after B.
- B and C each tried A's manifest CID once in the passes that were logged (a 1 KB blob, about 30 s per try) and got "failed to get manifest". The index topic also carried 7 refs of earlier runs whose holders are gone, so a fresh node spent most of 420 s on those, about 30 s each.
- What this shows: with parts of 8 KiB or less the transfer did not become reliable on logos.dev. The first block, the manifest, did not come from an online uploader in 420 s. The stall is before the data moves, so smaller parts do not fix it. The M0-h 1 KiB result (110 s) pointed the same way.
- What is proven: the format, the checks and the resume logic in `cargo test` (fake Storage), the Network page text in `scripts/qmltest.sh`, and the upload side on the real node (A). Not proven: any download on the live network, a history node serving a part, a snapshot of more than one part.

# M0-j: Store retention on logos.dev (2026-11-13)
Check: `scripts/store-retention.sh`. It runs one host with `delivery_module` only, then asks each of the six fleet Store nodes (the list in `logic/src/store.rs`) for the oldest message since now minus 1 h, 6 h, 24 h, 48 h, 7 d and 30 d. It sets no topic filter, so traffic of any app counts. I did not need to publish a test message: the nodes already hold traffic from other apps.

- Result: all six nodes gave the same answers. The oldest message was 71 h 39 min old (257947 s) for the 7 d span and for the 30 d span. For 48 h it was 47 h 34 min. A span that grows past 72 h does not reach further back, so the fleet keeps about 72 hours (71.6 h measured).
- Limits of this run: one run at 18:13 UTC, message ages come from the sender's clock, and the nodes may change their retention later. The 71 h cap leaves a margin of 39 minutes.
- Change: `SPAN_MAX_MS` is now 71 hours (was 48). The README text and `docs/security.md` say 71 hours. Forumer asks for 30 days, but the fleet cannot answer that far back. Older history needs peers or Storage snapshots.

# M0-k: Storage download with a `connect` to the holder (2026-11-14)
One idea, from slice A9: call `connect` on `storage_module` to the holder before the download, as Forumer does. Nothing else was tried.

What changed (test hook only): `store_blob.rs` has `dial_holder`. If the env var `CAIRN_STORAGE_HOLDER` (`{"peer":"<peer id>","addrs":[...]}`) is set, `download` calls `connect(peer, addrs)` and waits 3 s before `downloadToUrl`. `scripts/storage-two-node.sh` got `HOLDER=1`: it reads A's peer id and announced addresses from A and gives them to B. The Cairn announcement does not carry a holder address yet.

Check: `HOLDER=1 SIZES="16384" scripts/storage-two-node.sh`, two runs in a row, fresh B each time, A online.

| Run | Result | Detail |
|---|---|---|
| 1 | PASS, 91 s | B log shows `connect` twice (answer null). The first try stalled, the retry passed. File: `docs/e2e/storage-two-node-connect-run1-2026-11-14.out`, B log `storage-two-node-connect-run1-b.log` |
| 2 | PASS, 45 s | One `connect`, one try. File: `docs/e2e/storage-two-node-connect-run2-2026-11-14.out`, B log `storage-two-node-connect-run2-b.log` |

- Result: 16 KiB passed two times in a row. In M0-h the same size failed in one run (123 s).
- Honest limit: I did not run a control (the same check without `connect`) on the same day. The network was different between M0-h and now, and run 1 still needed a retry. So this is not proof that `connect` is the cause. The listed addresses are relay addresses, not direct ones.
- Snapshot check: `RUNS=1 HOLDER=0 scripts/snapshot-e2e.sh` (file `docs/e2e/snapshot-e2e-2026-11-14.out`) FAILED. A uploaded and announced the snapshot (46 s). B, fresh, had no thread after 420 s: `manifest: timed out waiting for Storage`. This script does not pass a holder address to B, because the announcement has none, so it did not use `connect`. The snapshot path is therefore unchanged and still not proven.
- Next, if the user wants it: put the holder peer id and addresses in the snapshot announcement, have the fetch call `connect` first, and run a control. That changes the wire format, so it needs a decision.
- Agora needed patches to Storage and libp2p for public downloads. We cannot ship a patched Storage module.
