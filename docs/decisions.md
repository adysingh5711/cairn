# Decisions

Date of all entries: 2026-11-06.

## D1 Name

- Decision: The app is Cairn. The modules are `cairn_core` and `cairn_ui`. The content topic prefix is `/cairn/1/`.
- Why: One name across code, topics, and docs keeps the project easy to find and to wire up.
- Revisit when: A name clash appears in the Logos catalog.

## D2 Network

- Decision: Cairn uses `logos.dev` (RLN off) as its network. Spam control is proof-of-work plus rate limits (architecture sections 4.2 and 5.6). The network preset is a one-line setting. `logos.test` can return if the organizers require it.
- Why: A self-run RLN gifter needs a funded LEZ testnet payer (about 183M units, about 10 hours for the bridge deposit) and an always-on host. No public gifter exists.
- Facts found: `delivery_module` 0.3.3 `createNode` has no gifter fields. RLN needs a separate call to `liblogos_rln_module.register_membership`. On a clean install, `liblogos_rln_module.start()` auto-provisions and waits at `awaiting_funding`. The full report is not in git.
- Revisit when: The organizers answer, or a public gifter appears.
- Superseded (2026-11-06): The earlier text chose `logos.test` with RLN on and our own gifter (logos-rln-gifter, LIP-158). `logos.dev` was only a fallback.

## D3 Late joiners

- Decision: Catch-up has four layers. First, Delivery restart backfill. Second, our own `storeQuery` from `last_seen`. Third, digest sync with peers. Fourth, daily Storage snapshots with an index pointer. An optional volunteer history node runs the same software. Anyone can run one. The README discloses it. The app works without it. Promise: guaranteed for returning users, best effort for brand-new users.
- Why: Layers cover each other when one fails. No server is required.
- Revisit when: Brand-new users miss history in tests, or Storage snapshots prove unreliable.

## D4 IP privacy

- Decision: LP-0026 does not require IP privacy. Use mix routing set to Preferred. Add send jitter for anonymous posts. The README lists what Cairn cannot hide.
- Why: This gives real protection at low cost and states the limits honestly.
- Revisit when: LP-0026 changes, or mix routing is not stable on the testnet.

## D5 Testnet 0.4

- Decision: Build on the current catalog pins (Delivery 0.3.3, builder 0.3.3). Re-pin to 0.4 in the last milestone.
- Why: The 0.4 API can change. Building on stable pins avoids rework during development.
- Status: DONE on 2026-12-11. The re-pin is finished. Delivery is 0.4.1. It needs the RLN chain as its own dependencies: `rln_module` 0.20.0, `rln_lez_module` 6.3.0 and `membership_allocation_client_module` 0.3.3. The builder is 0.4.0. Storage is 3.1.0 (3.1.1 is not in the catalog, and Basecamp 0.4.1 bundles 3.1.0). Basecamp is 0.4.1. LEZ is v0.4.1, and Cairn code does not use it. The network stays `logos.dev` with RLN off, as D2 says. The exact sources are in `docs/pins.md`. The check is `scripts/repin-check.sh`: 8 of 8 steps passed.
- Revisit when: The network choice changes. See D13.

## D6 UI path

- Decision: `Main.qml` and `js/` live in `ui/src/`. The metadata sets the view to `src/Main.qml`.
- Why: Builder 0.3.3 copies only `Main.qml` from the project root. Pukaar does the same.
- Revisit when: A later builder copies the whole UI folder.

## D7 Catalog install chain

- Decision: No known issue. Proceed and verify in M0.
- Why: Nothing in the research shows a fault.
- Revisit when: The M0 install check fails.

## D8 Storage snapshots and a volunteer history node

- Decision: Every board gets one Storage snapshot for each day (at most 1 MiB, signed posts only). A pointer (`SnapshotRef`) goes out on the index topic `/cairn/1/idx/proto`. A volunteer history node downloads and keeps every snapshot. Anyone can run one (`docs/history-node.md`). The README discloses it. The app works without it. The owner confirmed this.
- Honest limit: a blob is fetchable only while a holder is online. If no holder is online, a new user sees no old posts until one is.
- Why: Delivery and the Store peers keep only recent messages. Storage is the one Logos module that keeps files, and it needs no server that users do not run themselves.
- Status 2026-11-14: snapshots stay experimental. A `connect` to the holder let a 16 KiB blob pass two times, but the snapshot check still failed (`docs/m0-findings.md` M0-k). Agora needed patches to Storage and libp2p, which we cannot ship.
- Revisit when: Storage keeps blobs without a holder, or snapshots prove unreliable in tests (`docs/m0-findings.md`).

## D9 Extras after the must-haves

- Decision: Unread markers and search come after all must-have work. They are extras.
- Why: The must-haves decide LP-0026. The extras make daily use better.
- Revisit when: A must-have slips and needs the time.

## D10 Images through Storage

- Decision: Images go through Storage (up to 2 MiB). The event carries the CID and the sha256. Delivery does not carry image bytes.
- Why: Delivery is for small messages. Storage already holds the snapshots.
- Status 2026-11-14: images stay parked until Storage downloads are proven (`docs/m0-findings.md` M0-k).
- Revisit when: Storage proves too slow for images.

## D11 Chat direct messages

- Decision: Direct messages through Chat are optional and come last.
- Why: They are not part of the forum core. Chat is not a required module.
- Revisit when: All other work is done.

## D12 No holder address in the snapshot announcement

- Decision: The public snapshot announcement does not carry the Storage holder's peer id or addresses. Storage snapshots stay experimental. Images (D10) stay parked. The test hook `CAIRN_STORAGE_HOLDER` stays test only.
- Why: Slice A9 (commit d80910c, `docs/m0-findings.md` M0-k) showed that a 16 KiB download can pass when the downloader connects to the holder. The snapshot download still failed, because the manifest timed out at 420 s. A public post with holder addresses would show the holder's network address to everyone. That contradicts the privacy goal.
- Revisit when: Storage ships a way to find holders without addresses in posts.

## D13 Network policy after 0.4

- Status: OPEN. Owner: the user. Nothing has changed yet. Cairn still uses `logos.dev` with RLN off.
- Facts: Upstream now calls `logos.test` the recommended app network. It has RLN on, one membership for each user, and registries on LEZ v0.4.1. Upstream calls `logos.dev` a bleeding-edge fleet that it "redeploys freely".
- Option (a): Stay on `logos.dev` with RLN off. No change. The risk is that the fleet can be redeployed at any time.
- Option (b): Move to `logos.test`. Each user then needs an RLN membership. We have no funded gifter of our own, so this touches D2. It also touches the LP-0026 "clean environment" line.
- Decision: none yet. Do not change the network until the user picks.
