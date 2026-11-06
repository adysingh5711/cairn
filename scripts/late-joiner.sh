#!/usr/bin/env bash
# Late joiner: A sends 3 messages while B is NOT running. Then B starts and calls store_query
# since A's first send. B must receive all 3 from the Store peers. Prints PASS or FAIL.
# Usage: scripts/late-joiner.sh     Work dir: $CAIRN_LATE_DIR (default /tmp/cairn-late-joiner), wiped at start.
# Needs: nix, jq, and a logoscore binary ($LOGOSCORE, PATH, or a logos-logoscore-cli path in /nix/store).
# Builds the dev variant (.#install), because the logoscore in the Nix store is a dev host. Release uses .#lgx-portable.
set -euo pipefail
NIX="${NIX:-nix}"; command -v "$NIX" >/dev/null 2>&1 || NIX=/nix/var/nix/profiles/default/bin/nix
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
W="${CAIRN_LATE_DIR:-/tmp/cairn-late-joiner}"
TAG="late-$(date +%s)-$RANDOM"; N=3
# A topic of its own: nobody subscribes to it, so Delivery's backfill and live path cannot deliver it. Only the Store can.
TOPIC="/cairn/1/$TAG/proto"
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

up a
ready a || { echo FAIL; exit 1; }
T0=$(( $(date +%s) * 1000 - 1000 ))   # since A's first send (1 s slack)
for i in $(seq $N); do
  echo "A send $i: $(call a send_test "$TOPIC" "$TAG-$i")"; sleep 1
done
# Let A report the sends as sent, then give the Store peers a moment to keep them.
t0=$SECONDS; while [ $((SECONDS - t0)) -lt 30 ]; do call a poll >>"$W/a/polls"; grep -c '"state":"sent"' "$W/a/polls" | grep -qx "$N" && break; sleep 1; done
echo "A sends: $(grep -o '"state":"[a-z]*"' "$W/a/polls" | sort | uniq -c | tr '\n' ' ')"
sleep 10
down a   # B is the only node from here on; A is gone, so only the Store can serve the messages

up b
ready b || { echo FAIL; exit 1; }
t0=$SECONDS; last=-100; : >"$W/b/got"
while [ $((SECONDS - t0)) -lt 120 ]; do
  if [ $((SECONDS - last)) -ge 20 ]; then
    last=$SECONDS
    echo "B store_query since $T0 ($((SECONDS - t0)) s): $(call b store_query "$TOPIC" "$T0" 100)"
  fi
  call b poll | jq -r --arg t "$TAG" '.messages[] | select(.text | startswith($t)) | "\(.text) \(.source)"' >>"$W/b/got"
  [ "$(cut -d' ' -f1 "$W/b/got" | sort -u | wc -l | tr -d ' ')" = "$N" ] && {
    echo "B received $N of $N after $((SECONDS - t0)) s: $(sort -u "$W/b/got" | tr '\n' ',')"
    echo PASS; exit 0; }
  sleep 2
done
echo "B got $(cut -d' ' -f1 "$W/b/got" | sort -u | wc -l | tr -d ' ') of $N within 120 s"; echo FAIL; exit 1
