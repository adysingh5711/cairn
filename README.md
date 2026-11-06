# Cairn: a private forum for Logos

A cairn is a pile of stones travellers add to without signing them. Posts are stones, the author is optional, a latecomer can read the whole pile.

A decentralized, privacy-first forum on the Logos stack, shipped as a Basecamp app (LP-0026).

Work in progress.

## History nodes

Cairn saves one snapshot of each board for each day in Logos Storage, so a new user can read old posts. Storage keeps a file only while a node that holds it is online. Some volunteers run a history node: a node that downloads and keeps every snapshot. The app works without any history node. Without one, a new user may see no old posts until a node that holds them is online. See `docs/history-node.md`.
