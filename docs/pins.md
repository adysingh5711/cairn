# Pins

A pin is a version that Cairn asks for by name. This page lists every pin, where it is set, and how to change it. Check this page again each time you change a pin.

## Why exact versions

The Delivery module 0.4.0 was published to the Logos catalog, then withdrawn. The same code came back as 0.3.3. A range such as `>=0.3.0` can pick a different build on a different day. An exact version cannot. So Cairn asks for exact versions where the tools allow it.

## The pins

| Pin | Value | Set in | Notes |
|---|---|---|---|
| Delivery module (runtime) | `=0.3.3` | `core/metadata.json`, `dependencies` | When Basecamp installs `cairn_core`, it resolves this version. The `.lgx` manifest keeps the constraint. |
| Delivery module (build) | tag `v0.3.3` | `core/flake.nix`, input `delivery_module`. The revision is in `core/flake.lock`. | Builds the typed client wrapper only. Keep it equal to the runtime pin. |
| Module builder | tag `0.3.3` | `core/flake.nix` and `ui/flake.nix`. The revisions are in both `flake.lock` files. | Both flakes must use the same builder. |
| Rust toolchain | `1.89.0` | `core/metadata.json`, `nix.rust.toolchain` | Builder 0.3.3 supports this key. It uses the `rust-overlay` input. The CI jobs use the same version. |
| Rust SDK source | from builder `0.3.3` | `core/rust-lib/Cargo.toml` path `../logos-rust-sdk-src` | The builder stages this folder. It is not in git. To make it: `nix build github:logos-co/logos-module-builder/0.3.3#rust-sdk-src --out-link core/logos-rust-sdk-src`. |
| Qt for the QML tests | 6.9.2 | the nixpkgs in builder `0.3.3` | `scripts/qmltest.sh` and the `qml` CI job use it. |
| Rust crates | `Cargo.lock` | `core/rust-lib/Cargo.lock`, `core/rust-lib/logic/Cargo.lock` | Commit the lock files. |
| Storage module (runtime) | `=3.0.2` | `core/metadata.json`, `optional_dependencies` | Optional on purpose: the loader never requires or loads it, so `cairn_core` loads and Delivery works when Storage is absent. Basecamp 0.3.2 bundles 3.0.2 (the latest tag). Something else must load it (Basecamp, or `load-module storage_module` in `scripts/storage-two-node.sh`). |
| Storage module (build) | tag `v3.0.2` | `core/flake.nix`, input `storage_module`. The revision is in `core/flake.lock`. | Builds the typed client wrapper only. Keep it equal to the runtime pin. |
| Basecamp | `0.3.2` (target) | not set | The stable release that we test against. Basecamp is not part of the package. |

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
