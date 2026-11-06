# Cairn: a private forum for Logos

A cairn is a pile of stones travellers add to without signing them. Posts are stones, the author is optional, a latecomer can read the whole pile.

A decentralized, privacy-first forum on the Logos stack, shipped as a Basecamp app (LP-0026).

Work in progress.

## History nodes

Cairn saves one snapshot of each board for each day (at most 128 KiB, stored as small parts) in Logos Storage, so a new user can try to read old posts. Storage snapshots are best effort: a snapshot is available only while the publishing node or a node that fetched it is online and Storage downloads can stall; Cairn's guaranteed catch-up is Delivery backfill, Store query and peer digest sync. The app works without any snapshot and shows no error when none is available (the Network page says "snapshot: not available yet"). Some volunteers can run a history node, a node that downloads and keeps every snapshot, but that is not proven: on logos.dev with Storage 3.0.2, in the retest of 2026-11-07 (also after splitting snapshots into parts of 8 KiB), no second node finished a download of a snapshot, even with the publisher online, so a history node serving a snapshot after the publisher left was not shown to work. See `docs/history-node.md`.
