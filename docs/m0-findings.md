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
