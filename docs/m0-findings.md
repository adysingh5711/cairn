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
- The node key is not set. The log says `No node key provided, generated a new one; identity will not persist across restarts`. The peer identity changes at each start. The `last-online` row stays.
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

`store_query` lives in `cairn_core` (`link.rs`). The rules are in `logic/src/store.rs`: the request, the page parser, the 48 h cap on `since`, and a paging loop with at most 100 messages per page, 5 pages and 500 messages. It tries the six `logos.dev` entry nodes in order until one answers. Results go through `State::receive`, so they dedupe by hash against live and backfill messages.

## Answers
- **Which Store peers answered?** All six `logos.dev` entry nodes (`delivery-01` and `delivery-02` in do-ams3, gc-us-central1-a and ac-cn-hongkong-c) answered `statusCode 200` for the same topic and each returned the same 6 messages. The check itself used `delivery-01.do-ams3`. No failures.
- **Does Edge mode work for queries?** Yes. Cairn's node is `mode: Edge`, with the store client mounted (`store=false` means no Store server on our node). `storeQuery` needs only the node to be created and started.
- **Max page size?** Not found. A `paginationLimit` of 1000 got no error and no clamp, but only 6 messages existed, so a cap is not visible. Cairn asks for at most 100 per page, as the architecture says. Test again on a busy topic.
- **How long do messages stay?** Not known. A query with `timeStart` 7 days back works, and returns the oldest messages we sent, which are hours old. That is a lower bound of a few hours. Re-run the probe on another day to measure the real retention.
- **Backfill versus Store.** On the default topic, Delivery's own backfill delivered A's messages to a fresh B as `source: history` before `store_query` ran, even with no `last-online` row. Use a separate topic when you test the Store path alone.
- **Reply shape.** The module returns `StoreQueryResponseHex`: `statusCode`, `messages[].messageHash` (0x hex) and `message.payload` (base64), `paginationCursor`. A `value` can be an object or a JSON string, so the glue accepts both.
- **Time limits.** One `logoscore call store_query` can run long if peers are slow: each query has a 10 s timeout and the whole call stops starting queries after 40 s.
