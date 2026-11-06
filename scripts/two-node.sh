#!/usr/bin/env bash
# Two isolated logoscore hosts, each with cairn_core + delivery_module. A sends, B must receive.
# Usage: scripts/two-node.sh        Prints PASS or FAIL. Work dir: $CAIRN_TWO_NODE_DIR (default /tmp/cairn-two-node), wiped at start.
# Needs: nix, jq, and a logoscore binary ($LOGOSCORE, PATH, or a logos-logoscore-cli path in /nix/store).
# Builds the dev variant (.#install), because the logoscore in the Nix store is a dev host. Release uses .#lgx-portable.
set -euo pipefail
NIX="${NIX:-nix}"; command -v "$NIX" >/dev/null 2>&1 || NIX=/nix/var/nix/profiles/default/bin/nix
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
W="${CAIRN_TWO_NODE_DIR:-/tmp/cairn-two-node}"
TOPIC=/cairn/1/b0/proto
TEXT="two-node-$(date +%s)-$RANDOM"
LS="${LOGOSCORE:-$(command -v logoscore || true)}"
[ -n "$LS" ] || LS="$(ls /nix/store/*-logos-logoscore-cli/bin/logoscore 2>/dev/null | head -1 || true)"
[ -x "$LS" ] || { echo "FAIL: no logoscore binary. Set LOGOSCORE=/path/to/logoscore" >&2; exit 2; }
command -v jq >/dev/null || { echo "FAIL: jq missing" >&2; exit 2; }

[ -d "$W" ] && chmod -R u+w "$W" && rm -rf "$W"
mkdir -p "$W/mods"
echo "build: cairn_core and delivery_module"
"$NIX" build --accept-flake-config "$ROOT/core#install" -o "$W/core-inst"
"$NIX" build --accept-flake-config github:logos-co/logos-delivery-module/v0.3.3#install -o "$W/deliv-inst"
cp -RL "$W/core-inst/modules/cairn_core" "$W/deliv-inst/modules/delivery_module" "$W/mods/"
chmod -R u+w "$W/mods"

# ctl <node> <args>: run logoscore against one node's daemon. Each node has its own config dir and data dir.
ctl() { local n=$1; shift; LOGOSCORE_CONFIG_DIR="$W/$n/cfg" "$LS" "$@"; }
call() { local n=$1; shift; ctl "$n" call cairn_core "$@" | jq -r '.result'; }
up() {
  local n=$1; mkdir -p "$W/$n"
  LOGOSCORE_CONFIG_DIR="$W/$n/cfg" "$LS" -D -m "$W/mods" --persistence-path "$W/$n/data" >>"$W/$n/log" 2>&1 &
  echo $! >"$W/$n/pid"
  for _ in $(seq 60); do ctl "$n" status >/dev/null 2>&1 && break; sleep 1; done
  ctl "$n" load-module delivery_module >/dev/null
  ctl "$n" load-module cairn_core >/dev/null
}
down() { ctl "$1" stop >/dev/null 2>&1 || true; kill "$(cat "$W/$1/pid")" 2>/dev/null || true; sleep 1; }
trap 'down a; down b' EXIT

# ready <node>: call start, poll every second, print seconds to Ready. Returns 1 on timeout.
ready() {
  local n=$1 t0=$SECONDS
  call "$n" start "" >/dev/null
  while [ $((SECONDS - t0)) -lt 120 ]; do
    [ "$(call "$n" poll | jq -r .link)" = Ready ] && { echo "node $n Ready in $((SECONDS - t0)) s"; return 0; }
    sleep 1
  done
  echo "node $n not Ready: $(call "$n" poll)"; return 1
}

up a; up b
ready a || { echo FAIL; exit 1; }
ready b || { echo FAIL; exit 1; }

echo "A send_test: $(call a send_test "$TOPIC" "$TEXT")"
t0=$SECONDS
while [ $((SECONDS - t0)) -lt 120 ]; do
  if call b poll | jq -e --arg t "$TEXT" '.messages[] | select(.text == $t)' >/dev/null; then
    echo "B received \"$TEXT\" after $((SECONDS - t0)) s"
    echo PASS; PASS=1; break
  fi
  sleep 1
done
[ "${PASS:-0}" = 1 ] || { echo "B did not receive within 120 s"; echo FAIL; exit 1; }

# Persistence: restart A on the same data dir and look at what Delivery kept.
down a; up a
echo "A data dir after restart:"; (cd "$W/a/data" && find delivery_module -type f | sort)
ready a || true; sleep 3
grep -i "backfilling" "$W/a/log" | tail -1 | sed 's/^.*\] //' | cut -c1-160
db="$(ls "$W"/a/data/delivery_module/*/data/messaging.db)"
command -v sqlite3 >/dev/null && echo "kept in $db: $(sqlite3 "$db" "select cast(category as text), cast(substr(key,2) as text) from kv")"
