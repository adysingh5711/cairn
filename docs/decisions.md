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
- Revisit when: Testnet 0.4 modules are in the catalog and stable.

## D6 UI path

- Decision: `Main.qml` and `js/` live in `ui/src/`. The metadata sets the view to `src/Main.qml`.
- Why: Builder 0.3.3 copies only `Main.qml` from the project root. Pukaar does the same.
- Revisit when: A later builder copies the whole UI folder.

## D7 Catalog install chain

- Decision: No known issue. Proceed and verify in M0.
- Why: Nothing in the research shows a fault.
- Revisit when: The M0 install check fails.
