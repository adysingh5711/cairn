# Pins

A pin is a version that Cairn asks for by name. This page lists every pin, where it is set, and how to change it. Check this page again each time you change a pin.

## Why exact versions

The Delivery module 0.4.0 was published to the Logos catalog. Earlier, a 0.4.0 was withdrawn and came back as 0.3.3. Now 0.4.0 and 0.4.1 are both in the catalog: 0.4.1 is the same code, signed with the new Logos key. A range such as `>=0.3.0` can pick a different build on a different day. An exact version cannot. So Cairn asks for exact versions where the tools allow it.

## The pins

| Pin | Value | Set in | Notes |
|---|---|---|---|
| Delivery module (runtime) | `=0.4.1` | `core/metadata.json`, `dependencies` | When Basecamp installs `cairn_core`, it resolves this version. The `.lgx` manifest keeps the constraint. |
| Delivery module (build) | tag `v0.4.1` | `core/flake.nix`, input `delivery_module`. The revision is in `core/flake.lock`. | Builds the typed client wrapper only. Keep it equal to the runtime pin. |
| Module builder | tag `0.4.0` | `core/flake.nix` and `ui/flake.nix`. The revisions are in both `flake.lock` files. | Both flakes must use the same builder. |
| Rust toolchain | `1.89.0` | `core/metadata.json`, `nix.rust.toolchain` | Builder 0.4.0 supports this key. It uses the `rust-overlay` input. The CI jobs use the same version. |
| Rust SDK source | from builder `0.4.0` | `core/rust-lib/Cargo.toml` path `../logos-rust-sdk-src` | The builder stages this folder. It is not in git. To make it: `nix build github:logos-co/logos-module-builder/0.4.0#rust-sdk-src --out-link core/logos-rust-sdk-src`. |
| Qt for the QML tests | 6.9.2 | the nixpkgs in builder `0.4.0` (unchanged from 0.3.3) | `scripts/qmltest.sh` and the `qml` CI job use it. |
| Rust crates | `Cargo.lock` | `core/rust-lib/Cargo.lock`, `core/rust-lib/logic/Cargo.lock`, ranges in `core/rust-lib/logic/Cargo.toml` | Commit the lock files. Latest stable as of 2026-12: argon2 0.6, base64 0.23, chacha20poly1305 0.11, hkdf 0.13, sha2 0.11, ed25519-dalek 3, getrandom 0.4, postcard 1.2 (not 2.0 rc), serde 1.0.230, serde_json 1.0.157, zeroize 1.9.2. All build and test on Rust 1.89.0. `core/rust-lib/logic/tests/golden.rs` pins the event, key, backup, lock-file and base64 formats: if a bump fails it, revert the bump, never edit the vectors. |
| Storage module (runtime) | `=3.1.0` | `core/metadata.json`, `optional_dependencies` | Optional on purpose: the loader never requires or loads it. With no Storage, `cairn_core` loads and Delivery works. Basecamp 0.4.x bundles 3.1.0. 3.1.1 is not in the catalog yet. Something else must load it (Basecamp, or `load-module storage_module` in `scripts/storage-two-node.sh`). |
| Storage module (build) | tag `v3.1.0` | `core/flake.nix`, input `storage_module`. The revision is in `core/flake.lock`. | Builds the typed client wrapper only. Keep it equal to the runtime pin. |
| Basecamp | `0.4.1` (target) | not set | The stable release that we test against. Basecamp is not part of the package. |

## How the version text works

The resolver reads these forms: `=0.3.3` (exact), `0.3.3` (also exact), `~0.3.0` (any 0.3.x), `^0.3.0` (the same as `~0.3.0` while the major number is 0), `>=0.3.0` (this or newer). The metadata object form is `{ "name": "delivery_module", "version": "=0.3.3" }`. A bare name, `"delivery_module"`, has no constraint.

## Change a pin

1. Change every place in the table row. Do not change only one.
2. Run `nix build ./core#lgx-portable --out-link result-core`. Run `nix build ./ui#lgx-portable --override-input cairn_core path:./core --out-link result-ui`.
3. Run `python3 scripts/check-lgx-manifest.py result-core/*.lgx core/metadata.json`.
4. Run `cargo test` in `core/rust-lib` and `core/rust-lib/logic`. Run `scripts/qmltest.sh`.
5. If you changed Delivery, run `scripts/two-node.sh`. Then run `scripts/late-joiner.sh`. If you changed Storage, run `scripts/storage-two-node.sh`.
6. Update this page.

To run steps 2 to 5 in one go, run `scripts/repin-check.sh`. It stops at the first failure. Set `SKIP_E2E=1` to skip the two network scripts.

The testnet 0.4 re-pin (decision D5) is one change of the Delivery rows and a check run.

## Delivery 0.4.1 dependencies (the RLN chain)

Delivery 0.4.1 declares `"dependencies": ["rln_module"]` in its own metadata, even on `logos.dev` where RLN is off. The host refuses to load `delivery_module` unless the whole chain is installed. The chain is loaded but never started on `logos.dev`.

| Module | Version | Source (rev from Delivery v0.4.1 `flake.lock`, tag `rln-0.4.0`) | Needs |
|---|---|---|---|
| `delivery_module` | 0.4.1 | `github:logos-co/logos-delivery-module/v0.4.1` | `rln_module` |
| `rln_module` | 0.20.0 | `github:logos-co/logos-rln-module/3ecb3ee35697700d90d9b1d004cfd5c2e2064358` | `rln_lez_module`, `membership_allocation_client_module` |
| `rln_lez_module` | 6.3.0 | `github:logos-co/logos-rln-lez-module/215be96b8b115741c332d53fa03f6d6f31207044` | none |
| `membership_allocation_client_module` | 0.3.3 | `github:logos-co/logos-membership-allocation-client-module/e9cef12455b577088a485142e41e65a564047f15` | none |

The same versions are in the catalog (`logos-co/logos-modules-release`: `rln_module-v0.20.0`, `rln_lez_module-v6.3.0`, `membership_allocation_client_module-v0.3.3`).

Set in: `scripts/delivery-pins.sh` (one list). `scripts/lib-host.sh` `install_delivery` builds the `#install` (dev) outputs for the headless scripts. `scripts/real-run.sh` builds the `#lgx-portable` outputs for Basecamp. Change all four rows together with the Delivery rows above.

`core/metadata.json` lists only `delivery_module`. It does not list the RLN chain: Cairn does not call RLN, and the chain is Delivery's own dependency. We expect a catalog install to resolve the chain from Delivery's manifest. That part is not yet tested with a real catalog install (see `docs/catalog.md`).
