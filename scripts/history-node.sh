#!/usr/bin/env bash
# Run a Cairn volunteer history node: a headless logoscore host that downloads and keeps every announced
# snapshot, so new users can fetch old posts while you are online. See docs/history-node.md.
# Usage: scripts/history-node.sh        Stop with Ctrl-C. Needs: nix, jq, and a logoscore binary
# ($LOGOSCORE, PATH, or /nix/store). Data dir: $CAIRN_HISTORY_DIR (default ~/.cairn-history-node), kept between runs.
set -uo pipefail
NIX="${NIX:-nix}"; command -v "$NIX" >/dev/null 2>&1 || NIX=/nix/var/nix/profiles/default/bin/nix
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
W="${CAIRN_HISTORY_DIR:-$HOME/.cairn-history-node}"
LS="${LOGOSCORE:-$(command -v logoscore || true)}"
[ -n "$LS" ] || LS="$(ls /nix/store/*-logos-logoscore-cli/bin/logoscore 2>/dev/null | head -1 || true)"
[ -x "$LS" ] || { echo "no logoscore binary. Set LOGOSCORE=/path/to/logoscore" >&2; exit 2; }
command -v jq >/dev/null || { echo "jq missing" >&2; exit 2; }

mkdir -p "$W/mods" "$W/home"
"$NIX" build --accept-flake-config "$ROOT/core#install" -o "$W/core-inst" || exit 1
"$NIX" build --accept-flake-config github:logos-co/logos-delivery-module/v0.3.3#install -o "$W/deliv-inst" || exit 1
"$NIX" build --accept-flake-config github:logos-co/logos-storage-module/v3.0.2#install -o "$W/stor-inst" || exit 1
rm -rf "$W/mods"; mkdir -p "$W/mods"
cp -RL "$W/core-inst/modules/cairn_core" "$W/deliv-inst/modules/delivery_module" "$W/stor-inst/modules/storage_module" "$W/mods/"
chmod -R u+w "$W/mods"

# Storage's init writes $HOME/.logos_storage, so this node gets its own HOME.
ctl() { HOME="$W/home" LOGOSCORE_CONFIG_DIR="$W/cfg" "$LS" "$@"; }
call() { ctl call cairn_core "$@" | jq -r '.result'; }
ctl -D -m "$W/mods" --persistence-path "$W/data" >>"$W/log" 2>&1 &
PID=$!
trap 'ctl stop >/dev/null 2>&1; kill "$PID" 2>/dev/null' EXIT INT TERM
for _ in $(seq 60); do ctl status >/dev/null 2>&1 && break; sleep 1; done
for m in delivery_module storage_module cairn_core; do ctl load-module "$m" >/dev/null; done
call start "" >/dev/null
call prefs_set '{"history_node":true}' >/dev/null
echo "history node running (log: $W/log). Ctrl-C stops it."
while kill -0 "$PID" 2>/dev/null; do
  # Each call also drives the node, so keep polling.
  call network_status | jq -c '{link, snapshot_state, snapshot_error, snapshots}'
  sleep 20
done
