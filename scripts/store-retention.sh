#!/usr/bin/env bash
# Store retention on logos.dev: how far back do the six fleet Store nodes answer?
# For each node and each span (1 h ... 30 d) it asks for the OLDEST message since now-span (no topic filter,
# so any app's traffic counts) and prints that message's age. If the oldest age stays about the same when the
# span grows, that age is the retention. Message ages come from the sender's clock (small error is normal).
# Usage: scripts/store-retention.sh    Work dir: $CAIRN_RET_DIR (default /tmp/cairn-store-retention), wiped at start.
# Needs: nix, jq, and a logoscore or logosctl binary. Runs one host with delivery_module only.
set -uo pipefail
NIX="${NIX:-nix}"; command -v "$NIX" >/dev/null 2>&1 || NIX=/nix/var/nix/profiles/default/bin/nix
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
W="${CAIRN_RET_DIR:-/tmp/cairn-store-retention}"
. "$(dirname "$0")/lib-host.sh"
command -v jq >/dev/null || { echo "FAIL: jq missing" >&2; exit 2; }
# The peer list is the one in the core (logic/src/store.rs), so the two cannot drift apart.
PEERS=$(grep -o '"/dns4/[^"]*"' "$ROOT/core/rust-lib/logic/src/store.rs" | tr -d '"')

[ -d "$W" ] && chmod -R u+w "$W" && rm -rf "$W"
mkdir -p "$W/mods"
"$NIX" build --accept-flake-config github:logos-co/logos-delivery-module/v0.3.3#install -o "$W/deliv-inst" || { echo "FAIL: build"; exit 1; }
cp -RL "$W/deliv-inst/modules/delivery_module" "$W/mods/"; chmod -R u+w "$W/mods"
ctl() { LOGOSCORE_CONFIG_DIR="$W/cfg" "$LS" "$@"; }
LOGOSCORE_CONFIG_DIR="$W/cfg" "$LS" -D -m "$W/mods" --persistence-path "$W/data" >"$W/log" 2>&1 &
trap 'ctl stop >/dev/null 2>&1; kill $! 2>/dev/null' EXIT
for _ in $(seq 60); do ctl status >/dev/null 2>&1 && break; sleep 1; done
ctl load-module delivery_module >/dev/null
CFG='{"mode":"Edge","preset":"logos.dev","entryLayer":"messaging","messagingOverrides":{"anonymityLevel":"Preferred"}}'
ctl call delivery_module createNode "$CFG" >/dev/null; ctl call delivery_module start >/dev/null
sleep 15

NOW=$(date +%s)
echo "now: $(date -u +%FT%TZ)"
printf '%-34s %-6s %s\n' node span "oldest message age (or none / error)"
answered=0
for p in $PEERS; do
  name=$(echo "$p" | sed 's#^/dns4/delivery-\([0-9]*\)\.\([^.]*\)\..*#\2-\1#')
  for sp in 1:3600 6:21600 24:86400 48:172800 168:604800 720:2592000; do
    label="${sp%%:*}h"; secs=${sp##*:}
    q=$(jq -nc --argjson t $(( (NOW - secs) * 1000000000 )) '{requestId:"ret",includeData:true,paginationForward:true,timeStart:$t,paginationLimit:1}')
    r=$(ctl call delivery_module storeQuery "$q" "$p" 20000 | jq -r '.result.value // empty')
    if [ -z "$r" ]; then out="error: no reply"
    elif [ "$(echo "$r" | jq -r .statusCode)" != 200 ]; then out="error: $(echo "$r" | jq -r .statusDesc)"
    else
      ts=$(echo "$r" | jq -r '.messages[0].message.timestamp // empty')
      if [ -z "$ts" ]; then out=none
      else age=$(( NOW - ts / 1000000000 )); out="${age} s ($(( age / 3600 )) h $(( age % 3600 / 60 )) min)"; answered=$((answered + 1)); fi
    fi
    printf '%-34s %-6s %s\n' "$name" "$label" "$out"
  done
done
[ "$answered" -gt 0 ] && echo "DONE: $answered answers with a message" || { echo "FAIL: no node returned a message"; exit 1; }
