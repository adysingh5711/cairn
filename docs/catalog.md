# Catalog install chain

Status: checked locally on 2026-11-06 (macOS arm64). Nothing is published. The catalog repo is not on GitHub yet.

A catalog is a repo that lists packages. Basecamp reads its `logos-repo.json`, then its `index.json`, then downloads each `.lgx` file. `cairn_ui` needs `cairn_core`. `cairn_core` needs `delivery_module`, which comes from the official catalog.

## What passed

| Step | Result |
|---|---|
| `nix build ./core#lgx-portable` | Pass. 4.4 MB. |
| `nix build ./ui#lgx-portable --override-input cairn_core path:./core` | Pass. 2.6 KB (QML only). |
| `scripts/check-lgx-manifest.py` on both | Pass. Every field in `metadata.json` is in the manifest. |
| `otool -L` on the `cairn_core` libraries | No `/nix/store` path. The libraries are portable. |
| Local catalog with `index.json` and both packages at 0.0.1 | Pass. `index.py validate` accepted it. The sha256 of the served file matches the index. |
| `lgpm install --file` of both packages into empty directories | Pass. `lgpm deps cairn_ui -r` lists `cairn_core` and `delivery_module`. |

The crates.io 403 error (see `logos-module-builder#159`) did not appear. The Rust crates were already in the Nix store. If it appears on a clean machine or in CI, use the patched fetcher in `lez-faucet/faucet-module/flake.nix` (`fetchCargoVendorPatched`). Keep it scoped to our Rust crate. See `lez-faucet/docs/releasing.md`.

## Delivery 0.4.1 and the RLN chain

Since Delivery 0.4.x, installing `delivery_module` is not enough. It needs `rln_module` 0.20.0, which needs `rln_lez_module` 6.3.0 and `membership_allocation_client_module` 0.3.3. Without them the host does not load Delivery, so `cairn_core` does not load either. All three are in the official catalog. The exact sources and revisions are in `docs/pins.md`, "Delivery 0.4.1 dependencies". The headless scripts install the chain with `install_delivery` (`scripts/lib-host.sh`). `scripts/real-run.sh` installs the chain's `.lgx` files into each Basecamp profile.

Still to check: a person installs `cairn_ui` in Basecamp, and Basecamp resolves the chain from the official catalog.

## Build the packages

```sh
nix build ./core#lgx-portable --out-link result-core
nix build ./ui#lgx-portable --override-input cairn_core path:./core --out-link result-ui
python3 scripts/check-lgx-manifest.py result-core/*.lgx core/metadata.json
python3 scripts/check-lgx-manifest.py result-ui/*.lgx ui/metadata.json
```

A local build holds only the host variant (`darwin-arm64`). Only CI builds all variants. A local build does not cover Linux. Do not publish it as a Linux build.

If you add a key to a `metadata.json` file, the check fails with "unclassified key". Add the key to `ROUND_TRIP` or `BUILD_ONLY` in the script.

## Build the local test catalog

The catalog lives outside this repo: `/Users/aditya/Dev/Hackathons/logos-works/logos-modules-release-base`, branch `cairn-local`. It is a clone of `logos-co/logos-modules-release-base`.

Basecamp accepts `https://` repository URLs only. A `file://` URL does not work. So the test catalog uses a local HTTPS server with a self-signed certificate.

1. Add Cairn as a submodule: `git submodule add <cairn repo url> submodules/cairn`. The test used the local path of this repo.
2. Write one workflow for each package. Set `module_path: submodules/cairn/core` and `module_path: submodules/cairn/ui`. The files are `release-cairn-core.yml` and `release-cairn-ui.yml`.
3. Edit `logos-repo.json`. Set `indexUrl` to `https://127.0.0.1:8453/index.json`.
4. Copy the two `.lgx` files into `local-www/` as `cairn_core-0.0.1.lgx` and `cairn_ui-0.0.1.lgx`.
5. Make a certificate: `openssl req -x509 -newkey rsa:2048 -nodes -keyout localhost.key -out localhost.crt -days 30 -subj /CN=127.0.0.1 -addext "subjectAltName=IP:127.0.0.1"`.
6. Make the index. You need the `lgx` tool: `nix build github:logos-co/logos-package#lgx -o lgx`, then put `lgx/bin` on `PATH`.
   ```sh
   SSL_CERT_FILE=$PWD/localhost.crt python3 ../scripts/index.py build urls.txt --no-icons --name cairn-local \
     --with-local https://127.0.0.1:8453/cairn_core-0.0.1.lgx $PWD/cairn_core-0.0.1.lgx \
     --with-local https://127.0.0.1:8453/cairn_ui-0.0.1.lgx $PWD/cairn_ui-0.0.1.lgx -o index.json
   ```
   `urls.txt` has the two `https://127.0.0.1:8453/...lgx` URLs, one for each line.
7. Start the server: `python3 scripts/serve-local.py`. It serves `local-www/` on port 8453.

## Install check without the GUI

`lgpm` is the package manager that Basecamp uses. It installs from files. It does not read a catalog. Use the portable build: `nix build github:logos-co/logos-package-manager#cli-portable -o lgpm-portable`. The default `lgpm` build wants a `-dev` variant and rejects our packages.

```sh
mkdir -p inst/modules inst/ui
lgpm-portable/bin/lgpm --modules-dir $PWD/inst/modules --ui-plugins-dir $PWD/inst/ui install --file cairn_core-0.0.1.lgx --allow-unsigned
lgpm-portable/bin/lgpm --modules-dir $PWD/inst/modules --ui-plugins-dir $PWD/inst/ui install --file cairn_ui-0.0.1.lgx --allow-unsigned
```

Put the `--modules-dir` and `--ui-plugins-dir` options before the command. In zsh, use an array for them. A single string variable makes `lgpm` fail with "unknown command".

## Load check

The `logoscore` in the Nix store loads only dev variants. It cannot load a portable package. Only Basecamp loads portable packages. The dev build of `cairn_core` loads in `logoscore` and talks to `delivery_module`: see `scripts/two-node.sh` and `docs/m0-findings.md`. A headless load of the portable build is not possible with these tools.

## What a person must do

I cannot click in the Basecamp window. A person finishes the check:

1. Start the server: `python3 scripts/serve-local.py` in the catalog repo.
2. Start a fresh profile that trusts the certificate:
   ```sh
   SSL_CERT_FILE=/Users/aditya/Dev/Hackathons/logos-works/logos-modules-release-base/local-www/localhost.crt \
     /Applications/LogosBasecamp.app/Contents/MacOS/LogosBasecamp --user-dir "$HOME/.local/share/cairn-basecamp/catalog-test"
   ```
   `SSL_CERT_FILE` replaces the trusted set. The built-in GitHub catalog does not load in this profile. That is expected. So `delivery_module` cannot resolve in this test. Install it from another profile, or use the "Install Local Package" step below for it.
3. Open Package Manager, then Add repository. Paste `https://127.0.0.1:8453/logos-repo.json`. Press Add.
4. Install `cairn_ui`. Check that `cairn_core` is installed with it.
5. Restart Basecamp. Open Cairn. The page loads.

## Still manual

- Publishing. The catalog repo needs a GitHub remote. The user adds it. Then set `indexUrl` to `https://github.com/<owner>/<catalog repo>/releases/download/index/index.json`. Run the release workflows in this order: core, then UI.
- The Basecamp window steps above.
- Cross-catalog resolution of `delivery_module` from the official catalog. This is still unproven. The test above cannot show it because of `SSL_CERT_FILE`.
- Signing. The catalog is unsigned (`trustedSigners` is empty).
- Linux and arm64 variants. Only CI builds them.

## Issue found

The "Release all modules" workflow reads `.gitmodules` and uses `submodules/cairn` as the module path. That folder has no `metadata.json`, because our modules are in `core/` and `ui/`. So "Release all modules" will fail for Cairn. Use `release-cairn-core.yml`, then `release-cairn-ui.yml`. Or change the umbrella workflow to list the two paths.
