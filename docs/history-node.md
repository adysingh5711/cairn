# History node

## What it is

A history node is a Cairn node that keeps old posts for other people. It runs the same software as the app. It has one setting turned on: `history_node`.

Cairn saves one snapshot of each board for each day. A snapshot is a file with the signed posts of that board and that day. It holds at most 1 MiB. The file lives in Logos Storage. Storage keeps a file only while some node that holds it is online. A history node downloads each snapshot and keeps it. So people can still get the file when the first uploader is offline.

## What the app does without it

The app works without a history node. A returning user gets missed posts from Delivery, from the Store peers and from the digest sync with other users. A new user gets recent posts the same way. A new user with no peers around gets older posts only if a node that holds the snapshots is online. That node can be an ordinary user node. A history node makes this more likely.

Storage snapshots are best effort: a snapshot is available only while the publishing node or a node that fetched it is online and Storage downloads can stall; Cairn's guaranteed catch-up is Delivery backfill, Store query and peer digest sync.

If no such node is online, a new user sees no old posts from snapshots and the app shows no error. The Network page says "snapshot: not available yet".

## What it can and cannot do

- It cannot change a post. Every post carries a signature and proof-of-work. Each node checks them again when it reads a snapshot, so a node that serves a bad snapshot is ignored.
- It cannot hide that you ran it. Other nodes see its Storage traffic.
- It can see all public posts. All posts are public already.
- It does not make a post fast to send. Delivery sends posts. Snapshots only fill in history.

The README says that history nodes exist. The README says that the app does not need one.

## How to run one

1. Install Nix, `jq` and a `logoscore` binary.
2. Run `scripts/history-node.sh` from the repository.
3. Leave it running. Press Ctrl-C to stop it.

The script builds `cairn_core`, `delivery_module` and `storage_module`. It starts a headless host. It sets `history_node` to true with `prefs_set`. Every 20 seconds it prints a line from `network_status`. Look at `snapshot_state` and at `snapshots.imported_refs`.

The data stays in `~/.cairn-history-node`. Set `CAIRN_HISTORY_DIR` to use another folder. The node needs about 1 MiB for each board and each day.

You can also turn the setting on in a running app. Call `prefs_set` with `{"history_node":true}`.

## How it works

1. A node that holds the posts of a day waits a random time from 30 seconds to 5 minutes. It listens on the index topic `/cairn/1/idx/proto` during this time.
2. If nobody announced a snapshot for that board and day, the node uploads one. It sends a `SnapshotRef` on the index topic. The `SnapshotRef` has the board, the day, the Storage CID, the sha256, the number of posts and the size.
3. A node with `history_node` on downloads each snapshot that it hears about. It checks the size and the sha256. It sends every post through the normal check. It announces nothing extra.
4. A new node with an empty store does the same for every snapshot it finds. It finds them on the index topic and in the Store peers.
5. After a download passes the sha256 check, the node reads the blob back from its own store. If that read fails, it uploads the same bytes again, so that it holds the data block and not only the manifest. A download gets 60 seconds. A failed or cancelled download is tried again. The wait grows from 15 seconds to 10 minutes.

## Known limit

Not proven. On 2026-11-07 the last retest (60 s download limit, one run, uploader online) had no second node finish a download. B and C both failed after 420 s with `timed out waiting for Storage`, and D (only C online) did not recover. So we have not shown that a history node serves a blob after the first uploader goes offline, and the re-upload step has never run end to end. On 2026-11-06 one run did finish downloads (B in 263 s, C in 265 s), so a download can work but it can also stall.

Storage 3.0.2 answers `exists` and `getAdvertise` for the manifest alone. A node with a cancelled download looks like a holder and is not. See `docs/m0-findings.md`.

A node publishes at most one snapshot for each board and each day, and at most 12 each hour.

## Checks

- `cargo test` in `core/rust-lib` and in `core/rust-lib/logic` covers the format, the publish rules, the retry rules and a bad snapshot.
- `scripts/snapshot-e2e.sh` runs two real nodes on `logos.dev`. The second node has no Delivery history. It must get the posts from a snapshot. A third run stops the first node and uses a history node as the only holder. `docs/m0-findings.md` has the timings.
