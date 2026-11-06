#!/usr/bin/env bash
# Snapshot layer end to end on logos.dev, isolated logoscore hosts (cairn_core + delivery_module + storage_module each).
# Per run:
#   1. A (index topic only, so it publishes only its own board) creates a board and a thread, then uploads a snapshot and announces it on /cairn/1/idx/proto.
#      A stays up: it is the holder.
#   2. B starts fresh in snapshot-only mode (CAIRN_SNAPSHOT_ONLY=1: it follows the index topic and nothing else,
#      so it has no Delivery history) and must recover the board and the thread from the snapshot alone.
#   3. History-node run: C (history_node on, snapshot-only so it holds the blob only through Storage) fetches the
#      snapshot, then A is stopped, then D (fresh, snapshot-only) must recover from C.
# Usage: scripts/snapshot-e2e.sh      RUNS=3 (default)  HOLDER=0 skips step 3.
# Prints PASS or FAIL per step and timings. Work dir: $CAIRN_SNAP_DIR (default /tmp/cairn-snapshot-e2e), wiped at start.
# Needs: nix, jq, and a logoscore binary ($LOGOSCORE, PATH, or /nix/store). Each node has its own HOME (storage init writes there).
set -uo pipefail
NIX="${NIX:-nix}"; command -v "$NIX" >/dev/null 2>&1 || NIX=/nix/var/nix/profiles/default/bin/nix
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
W="${CAIRN_SNAP_DIR:-/tmp/cairn-snapshot-e2e}"
RUNS="${RUNS:-3}"; HOLDER="${HOLDER:-1}"
LS="${LOGOSCORE:-$(command -v logoscore || true)}"
[ -n "$LS" ] || LS="$(ls /nix/store/*-logos-logoscore-cli/bin/logoscore 2>/dev/null | head -1 || true)"
[ -x "$LS" ] || { echo "FAIL: no logoscore binary. Set LOGOSCORE=/path/to/logoscore" >&2; exit 2; }
command -v jq >/dev/null || { echo "FAIL: jq missing" >&2; exit 2; }
UID_MODE='{"mode":"uid","name":"","show_uid":false}'

[ -d "$W" ] && chmod -R u+w "$W" && rm -rf "$W"
mkdir -p "$W/mods"
echo "build: cairn_core, delivery_module, storage_module"
"$NIX" build --accept-flake-config "$ROOT/core#install" -o "$W/core-inst" || { echo "FAIL: build"; exit 1; }
"$NIX" build --accept-flake-config github:logos-co/logos-delivery-module/v0.3.3#install -o "$W/deliv-inst" || { echo "FAIL: build delivery"; exit 1; }
"$NIX" build --accept-flake-config github:logos-co/logos-storage-module/v3.0.2#install -o "$W/stor-inst" || { echo "FAIL: build storage"; exit 1; }
cp -RL "$W/core-inst/modules/cairn_core" "$W/deliv-inst/modules/delivery_module" "$W/stor-inst/modules/storage_module" "$W/mods/"
chmod -R u+w "$W/mods"

NODES=""
ctl() { local n=$1; shift; HOME="$W/$n/home" LOGOSCORE_CONFIG_DIR="$W/$n/cfg" "$LS" "$@"; }
call() { local n=$1; shift; ctl "$n" call cairn_core "$@" | jq -r '.result'; }
# up <node> [ENV=value ...]
up() {
  local n=$1; shift; mkdir -p "$W/$n/home"; NODES="$NODES $n"
  env HOME="$W/$n/home" LOGOSCORE_CONFIG_DIR="$W/$n/cfg" "$@" "$LS" -D -m "$W/mods" --persistence-path "$W/$n/data" >>"$W/$n/log" 2>&1 &
  echo $! >"$W/$n/pid"
  for _ in $(seq 60); do ctl "$n" status >/dev/null 2>&1 && break; sleep 1; done
  ctl "$n" load-module delivery_module >/dev/null
  ctl "$n" load-module storage_module >/dev/null
  ctl "$n" load-module cairn_core >/dev/null
}
down() { ctl "$1" stop >/dev/null 2>&1 || true; kill "$(cat "$W/$1/pid" 2>/dev/null)" 2>/dev/null || true; sleep 1; }
cleanup() { for n in $NODES; do down "$n"; done; }
trap cleanup EXIT

ready() {
  local n=$1 t0=$SECONDS
  call "$n" start "" >/dev/null
  while [ $((SECONDS - t0)) -lt 120 ]; do
    [ "$(call "$n" poll | jq -r .link)" = Ready ] && { echo "  node $n Ready in $((SECONDS - t0)) s"; return 0; }
    sleep 1
  done
  echo "  node $n not Ready: $(call "$n" poll)"; return 1
}
FAILED=0
step() { if [ "$2" = 0 ]; then echo "PASS  $1"; else echo "FAIL  $1"; FAILED=1; fi; }
until_ok() { local t=$1 t0=$SECONDS; shift; while [ $((SECONDS - t0)) -lt "$t" ]; do "$@" && return 0; sleep 2; done; return 1; }
snap() { call "$1" network_status | jq -r ".snapshots.$2"; }
published() { [ "$(snap "$1" published)" -ge 1 ] 2>/dev/null; }
imported() { [ "$(snap "$1" imported_refs)" -ge 1 ] 2>/dev/null; }
sent() { [ "$(call "$1" outbox_list | jq -r --arg k "$2" '.entries[] | select(.key==$k) | .state')" = sent ]; }
has_board() { call "$1" boards_list | jq -e --arg b "$BOARD" '.boards[] | select(.id==$b)' >/dev/null; }
has_thread() { call "$1" board_view "$BOARD" | jq -e --arg t "$THREAD" '.threads[] | select(.id==$t)' >/dev/null; }
# A Storage node announces an address (a relay one) about 35 s after start. Before that nobody can fetch from it.
has_addr() { [ "$(ctl "$1" call storage_module debug | jq -r '.result.value | if type == "string" then fromjson else . end | .addrs | length' 2>/dev/null || echo 0)" -gt 0 ] 2>/dev/null; }
# recover <node> <label>: the node must hold the board and the thread through a snapshot. Prints the seconds it took.
recover() {
  local n=$1 t0=$SECONDS
  ready "$n" || return 1
  # The index topic also holds refs of other boards (and of old runs whose holders are gone), so the node may fetch
  # those first, one download at a time. Wait for our own thread, not for the first import.
  until_ok 420 has_thread "$n" || { echo "  $2: thread missing after 420 s: $(call "$n" network_status | jq -c '{snapshot_state,snapshot_error,snapshots}')"; return 1; }
  has_board "$n" || { echo "  $2: board missing"; return 1; }
  echo "  $2 recovered the board and thread from a snapshot in $((SECONDS - t0)) s from its start: $(call "$n" network_status | jq -c '{snapshot_state,counters:.counters.received,snapshots}')"
}

for R in $(seq "$RUNS"); do
  TAG="snap-$(date +%s)-$R"; A="r${R}a"; B="r${R}b"; C="r${R}c"; D="r${R}d"
  echo "== run $R: A creates a board and a thread and publishes a snapshot"
  T0=$SECONDS
  up "$A" CAIRN_SNAPSHOT_DELAY_MS=0 CAIRN_SNAPSHOT_ONLY=1   # only our own board: nothing else is imported or published
  ready "$A" || { step "run $R A reaches Ready" 1; continue; }
  ACCT=$(call "$A" account_create "Asha" per_board | jq -r .account.id)
  BK=$(call "$A" board_create "$ACCT" "Snap-$TAG" "snapshot e2e" | jq -r .local_id)
  until_ok 60 sent "$A" "$BK"; step "run $R A board is sent" $?
  BOARD=$(call "$A" boards_list | jq -r '.boards[0].id')
  TK=$(call "$A" thread_create "$ACCT" "$BOARD" "Hello $TAG" "first post" "$UID_MODE" "" | jq -r .local_id)
  until_ok 60 sent "$A" "$TK"; step "run $R A thread is sent" $?
  THREAD=$(call "$A" board_view "$BOARD" | jq -r '.threads[0].id')
  until_ok 240 published "$A"; step "run $R A uploaded and announced the snapshot ($((SECONDS - T0)) s after start)" $?
  echo "  A: $(call "$A" network_status | jq -c '{snapshot_state,snapshot_error,snapshots}')"
  until_ok 120 has_addr "$A"; step "run $R A Storage announces an address ($((SECONDS - T0)) s after start)" $?
  sleep 10   # let the Store peers keep the announcement

  echo "== run $R: B starts fresh, snapshot only, A is the holder"
  up "$B" CAIRN_SNAPSHOT_ONLY=1
  recover "$B" B; step "run $R B recovers from the snapshot, A online" $?

  if [ "$HOLDER" = 1 ]; then
    echo "== run $R: history node C holds the blob, A stops, D recovers from C"
    up "$C" CAIRN_SNAPSHOT_ONLY=1
    call "$C" prefs_set '{"history_node":true}' >/dev/null
    recover "$C" C; step "run $R history node C fetches the snapshot" $?
    until_ok 120 has_addr "$C"; step "run $R C Storage announces an address" $?
    sleep 10
    down "$A"; down "$B"; echo "  A and B stopped"
    up "$D" CAIRN_SNAPSHOT_ONLY=1
    recover "$D" D; step "run $R D recovers from the snapshot, only C holds it" $?
    down "$C"; down "$D"
  else
    down "$A"; down "$B"
  fi
done
[ "$FAILED" = 0 ] && echo PASS || echo FAIL
exit "$FAILED"
