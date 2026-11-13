#!/usr/bin/env bash
# Two isolated logoscore hosts with cairn_core + storage_module. A uploads a blob, B (fresh data dir, never saw A)
# downloads it by CID and the sha256 must match. Prints PASS or FAIL. 120 s limit per phase.
# Usage: scripts/storage-two-node.sh
#   OFFLINE=1   stop A after the upload and before B fetches (does the fleet keep the blob?)
#   SIZES="1024 8192 ..."  sweep: A uploads one random text blob per size (bytes), then for each size a fresh B (new data dir)
#                          fetches it, 120 s limit each; prints "size N: PASS|FAIL s". Needs no other mode.
#   HOLDER=1       A9: B calls storage_module `connect` to A (peer id and addrs read from A) before each download
#   CFG_A / CFG_B   JSON for CAIRN_STORAGE_CFG of a node (e.g. {"bootstrap-node":["spr:..."],"nat":"extip:127.0.0.1"})
# Work dir: $CAIRN_STORAGE_DIR (default /tmp/cairn-storage-two-node), wiped at start. Each node gets its own HOME,
# because storage_module `init` writes $HOME/.logos_storage/config.json.
# Needs: nix, jq, shasum, and a logoscore binary ($LOGOSCORE, PATH, or a logos-logoscore-cli path in /nix/store).
set -uo pipefail
NIX="${NIX:-nix}"; command -v "$NIX" >/dev/null 2>&1 || NIX=/nix/var/nix/profiles/default/bin/nix
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
W="${CAIRN_STORAGE_DIR:-/tmp/cairn-storage-two-node}"
TEXT="storage-two-node-$(date +%s)-$RANDOM"
WANT="$(printf %s "$TEXT" | shasum -a 256 | cut -d' ' -f1)"
. "$(dirname "$0")/lib-host.sh"
[ -z "${CAIRN_TEE:-}" ] && { O="$(cd "$(dirname "$0")/.." && pwd)/docs/e2e"; mkdir -p "$O"; CAIRN_TEE=1 "$0" "$@" 2>&1 | tee "$O/$(basename "$0" .sh)-$(date +%F).out"; exit "${PIPESTATUS[0]}"; }
command -v jq >/dev/null || { echo "FAIL: jq missing" >&2; exit 2; }

[ -d "$W" ] && chmod -R u+w "$W" && rm -rf "$W"
mkdir -p "$W/mods"
echo "build: cairn_core, delivery_module, storage_module"
"$NIX" build --accept-flake-config "$ROOT/core#install" -o "$W/core-inst" || { echo "FAIL: build"; exit 1; }
"$NIX" build --accept-flake-config github:logos-co/logos-delivery-module/v0.3.3#install -o "$W/deliv-inst" || { echo "FAIL: build delivery"; exit 1; }
"$NIX" build --accept-flake-config github:logos-co/logos-storage-module/v3.0.2#install -o "$W/stor-inst" || { echo "FAIL: build storage"; exit 1; }
cp -RL "$W/core-inst/modules/cairn_core" "$W/deliv-inst/modules/delivery_module" "$W/stor-inst/modules/storage_module" "$W/mods/"
chmod -R u+w "$W/mods"

ctl() { local n=$1; shift; HOME="$W/$n/home" LOGOSCORE_CONFIG_DIR="$W/$n/cfg" "$LS" "$@"; }
call() { local n=$1; shift; ctl "$n" call cairn_core "$@" | jq -r '.result'; }
up() {
  local n=$1 cfg=${2:-}; mkdir -p "$W/$n/home"
  HOME="$W/$n/home" CAIRN_STORAGE_CFG="$cfg" CAIRN_STORAGE_HOLDER="${HOLDER_JSON:-}" LOGOSCORE_CONFIG_DIR="$W/$n/cfg" "$LS" -D -m "$W/mods" --persistence-path "$W/$n/data" >>"$W/$n/log" 2>&1 &
  echo $! >"$W/$n/pid"
  for _ in $(seq 60); do ctl "$n" status >/dev/null 2>&1 && break; sleep 1; done
  ctl "$n" load-module delivery_module >/dev/null
  ctl "$n" load-module storage_module >/dev/null
  ctl "$n" load-module cairn_core >/dev/null
}
down() { ctl "$1" stop >/dev/null 2>&1 || true; kill "$(cat "$W/$1/pid" 2>/dev/null)" 2>/dev/null || true; sleep 1; }
trap 'down a; down b' EXIT
fail() { echo "$*"; echo FAIL; exit 1; }

# holder: with HOLDER=1, put A's peer id and announced addrs in HOLDER_JSON, which B's node reads (store_blob.rs dial_holder).
holder() {
  [ "${HOLDER:-0}" = 1 ] || return 0
  local d id
  d="$(ctl a call storage_module debug | jq -c '.result.value | if type == "string" then fromjson else . end')"
  id="$(jq -r '.id // empty' <<<"$d")"; [ -n "$id" ] || id="$(ctl a call storage_module peerId | jq -r '.result.value // .result')"
  HOLDER_JSON="$(jq -nc --arg p "$id" --argjson a "$(jq -c '.addrs // []' <<<"$d")" '{peer:$p,addrs:$a}')"
  echo "holder: $HOLDER_JSON"
}

# job <node> <method> <arg>: start a Storage job, poll storage_status each second, print the job JSON. Limit 120 s.
job() {
  local n=$1 id t0=$SECONDS j lim=${LIMIT:-120}
  id="$(call "$n" "$2" "$3" | jq -r '.job // empty')"; [ -n "$id" ] || { echo "no job id" >&2; return 1; }
  while [ $((SECONDS - t0)) -lt "$lim" ]; do
    j="$(call "$n" storage_status | jq -c --argjson id "$id" '.jobs[] | select(.id == $id)')"
    case "$(jq -r .state <<<"$j")" in done) echo "$j"; return 0;; error) echo "$j"; return 1;; esac
    sleep 1
  done
  echo "timeout after 120 s: $j"; return 1
}

if [ -n "${SIZES:-}" ]; then
  up a "${CFG_A:-}"
  declare -a C; i=0
  for sz in $SIZES; do
    TXT="$(head -c $((sz * 2)) /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c "$sz")"
    printf %s "$TXT" >"$W/blob-$sz"
    J="$(job a storage_put_test "$TXT")" || { echo "size $sz: A upload FAILED: $J"; continue; }
    C[$i]="$(jq -r .result.cid <<<"$J")"; echo "size $sz: A uploaded, cid ${C[$i]}"; i=$((i + 1))
  done
  t=$SECONDS
  until [ "$(ctl a call storage_module debug | jq -r '.result.value | if type == "string" then fromjson else . end | .addrs | length' 2>/dev/null || echo 0)" -gt 0 ] 2>/dev/null; do
    [ $((SECONDS - t)) -lt 120 ] || { echo "A announced no address"; break; }; sleep 2
  done
  holder
  i=0
  for sz in $SIZES; do
    cid="${C[$i]:-}"; i=$((i + 1)); [ -n "$cid" ] || { echo "size $sz: SKIP (no cid)"; continue; }
    rm -rf "$W/b"; T1=$SECONDS; ok=FAIL; up b "${CFG_B:-}"
    while [ $((SECONDS - T1)) -lt 120 ]; do   # retry until 120 s in all, like the single mode
      LIMIT=$((120 - (SECONDS - T1))); J="$(job b storage_get_test "$cid")" && {
        [ "$(jq -r '.result.sha256' <<<"$J")" = "$(shasum -a 256 <"$W/blob-$sz" | cut -d' ' -f1)" ] && ok=PASS; break; }
      sleep 3
    done
    echo "size $sz: $ok $((SECONDS - T1)) s (incl. node start)"; down b
  done
  exit 0
fi

up a "${CFG_A:-}"
echo "A storage_status: $(call a storage_status | jq -c '.node')"
T0=$SECONDS
J="$(job a storage_put_test "$TEXT")" || fail "A upload failed: $J"
CID="$(jq -r .result.cid <<<"$J")"
echo "A uploaded in $((SECONDS - T0)) s wall (job $(jq -r .elapsed_ms <<<"$J") ms, node start included): cid $CID"
[ "$(jq -r .result.sha256 <<<"$J")" = "$WANT" ] || fail "A sha256 differs from the local one"

# A can only be found once it announces an address (a relay one; a fresh node has none for about 40 s).
t=$SECONDS
until [ "$(ctl a call storage_module debug | jq -r '.result.value | if type == "string" then fromjson else . end | .addrs | length' 2>/dev/null || echo 0)" -gt 0 ] 2>/dev/null; do
  [ $((SECONDS - t)) -lt 120 ] || fail "A announced no address within 120 s"; sleep 2
done
echo "A announces an address after $((SECONDS - T0)) s from the upload ($((SECONDS - t)) s waited)"
holder
if [ "${OFFLINE:-0}" = 1 ]; then down a; echo "A stopped before B fetches"; fi
up b "${CFG_B:-}"
# B asks again until it works, 120 s in all (the DHT may not hold A's record yet).
T1=$SECONDS
until J="$(job b storage_get_test "$CID")"; do
  echo "B try failed after $((SECONDS - T1)) s: $(jq -r .error <<<"$J" | cut -c1-120)"
  [ $((SECONDS - T1)) -lt 120 ] || fail "B download failed: $J"; sleep 3
done
echo "B downloaded in $((SECONDS - T1)) s wall (job $(jq -r .elapsed_ms <<<"$J") ms, node start included)"
[ "$(jq -r .result.sha256 <<<"$J")" = "$WANT" ] && [ "$(jq -r .result.text <<<"$J")" = "$TEXT" ] || fail "B bytes differ: $J"
echo "B storage_status: $(call b storage_status | jq -c '.node')"
echo PASS
