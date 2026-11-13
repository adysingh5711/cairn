#!/usr/bin/env bash
# Returning user on logos.dev: B was online, goes offline for OFFLINE_MIN minutes, and must catch up on return.
#   1. A and B exchange a post.   2. B stops.   3. A sends 3 replies, then A stops.
#   4. B waits OFFLINE_MIN minutes (default 10), then starts the same profile again.   5. B must show the 3 replies.
# Only the network (Delivery backfill, Store) can serve the 3 replies: A is gone while B is back.
# Usage: scripts/returning-user.sh   OFFLINE_MIN=10 by default. Prints PASS or FAIL with the reason.
# Output also goes to docs/e2e/returning-user-<date>.out. Work dir: $CAIRN_RU_DIR (default /tmp/cairn-returning-user), wiped at start.
# Needs: nix, jq, and a logoscore binary ($LOGOSCORE, PATH, or /nix/store). Builds the dev variant (.#install).
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OFFLINE_MIN="${OFFLINE_MIN:-10}"
NIX="${NIX:-nix}"; command -v "$NIX" >/dev/null 2>&1 || NIX=/nix/var/nix/profiles/default/bin/nix
W="${CAIRN_RU_DIR:-/tmp/cairn-returning-user}"
TAG="ru-$(date +%s)"
LS="${LOGOSCORE:-$(command -v logoscore || true)}"
[ -n "$LS" ] || LS="$(ls /nix/store/*-logos-logoscore-cli/bin/logoscore 2>/dev/null | head -1 || true)"
[ -x "$LS" ] || { echo "FAIL: no logoscore binary. Set LOGOSCORE=/path/to/logoscore" >&2; exit 2; }
command -v jq >/dev/null || { echo "FAIL: jq missing" >&2; exit 2; }

# Tee the whole run into docs/e2e once the guards above have passed.
if [ -z "${RU_TEE:-}" ]; then
  OUT="$ROOT/docs/e2e/returning-user-$(date +%Y-%m-%d).out"; mkdir -p "$ROOT/docs/e2e"
  RU_TEE=1 "$0" "$@" 2>&1 | tee "$OUT"; exit "${PIPESTATUS[0]}"
fi
UID_MODE='{"mode":"uid","name":"","show_uid":false}'

[ -d "$W" ] && chmod -R u+w "$W" && rm -rf "$W"
mkdir -p "$W/mods"
echo "build: cairn_core and delivery_module"
"$NIX" build --accept-flake-config "$ROOT/core#install" -o "$W/core-inst" || { echo "FAIL: build"; exit 1; }
"$NIX" build --accept-flake-config github:logos-co/logos-delivery-module/v0.3.3#install -o "$W/deliv-inst" || { echo "FAIL: build delivery"; exit 1; }
cp -RL "$W/core-inst/modules/cairn_core" "$W/deliv-inst/modules/delivery_module" "$W/mods/"
chmod -R u+w "$W/mods"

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
down() { ctl "$1" stop >/dev/null 2>&1 || true; kill "$(cat "$W/$1/pid" 2>/dev/null)" 2>/dev/null || true; sleep 1; }
trap 'down a; down b' EXIT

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
step() { # step <name> <ok:0|1> ; prints PASS/FAIL
  if [ "$2" = 0 ]; then echo "PASS  $1"; else echo "FAIL  $1"; FAILED=1; fi
}
# until <timeout s> <command...>: poll once a second until the command succeeds.
until_ok() { local t=$1 t0=$SECONDS; shift; while [ $((SECONDS - t0)) -lt "$t" ]; do "$@" && return 0; sleep 1; done; return 1; }
outbox_state() { call "$1" outbox_list | jq -r --arg k "$2" '.entries[] | select(.key==$k) | .state'; }
sent() { [ "$(outbox_state "$1" "$2")" = sent ]; }
has_board() { call "$1" boards_list | jq -e --arg b "$BOARD" '.boards[] | select(.id==$b)' >/dev/null; }
has_thread() { call "$1" board_view "$BOARD" | jq -e --arg t "$2" '.threads[] | select(.id==$t)' >/dev/null; }
has_reply() { call "$1" thread_view "$THREAD" | jq -e --arg t "$2" '.replies[] | select(.post.text==$t)' >/dev/null; }

echo "== A up, creates a board and a thread"
up a; ready a || { step "A reaches Ready" 1; exit 1; }
ACCT_A=$(call a account_create "Asha" per_board | jq -r .account.id)
BK=$(call a board_create "$ACCT_A" "Returning-$TAG" "returning-user board" | jq -r .local_id)
until_ok 60 sent a "$BK"; step "A board is sent" $?
BOARD=$(call a boards_list | jq -r '.boards[0].id')
TK=$(call a thread_create "$ACCT_A" "$BOARD" "Hello $TAG" "first post" "$UID_MODE" "" | jq -r .local_id)
until_ok 60 sent a "$TK"; step "A thread is sent" $?
THREAD=$(call a board_view "$BOARD" | jq -r '.threads[0].id')
echo "  board $BOARD thread $THREAD"
sleep 10

echo "== B up, sees the thread, replies, A sees the reply (the exchange)"
up b; ready b || { step "B reaches Ready" 1; exit 1; }
until_ok 90 has_thread b "$THREAD"; step "1a B sees the thread" $?
ACCT_B=$(call b account_create "Bo" per_board | jq -r .account.id)
RK=$(call b reply_create "$ACCT_B" "$BOARD" "$THREAD" "" "reply from B $TAG" "$UID_MODE" "" | jq -r .local_id)
until_ok 60 sent b "$RK"; step "1b B reply is sent" $?
until_ok 120 has_reply a "reply from B $TAG"; step "1c A sees the reply" $?
[ "$FAILED" = 0 ] || { echo "FAIL: the exchange did not work, so the offline test does not start"; exit 1; }

echo "== B stops. A sends 3 replies, then A stops"
down b
T_B_DOWN=$(date +%s)
for i in 1 2 3; do
  K=$(call a reply_create "$ACCT_A" "$BOARD" "$THREAD" "" "while-away-$i $TAG" "$UID_MODE" "" | jq -r .local_id)
  until_ok 60 sent a "$K"; step "2.$i A reply $i is sent" $?
done
[ "$FAILED" = 0 ] || { echo "FAIL: A could not send, so the offline test does not start"; exit 1; }
sleep 10   # let the Store peers keep the replies
down a

echo "== B stays offline for $OFFLINE_MIN minutes (from $(date +%H:%M:%S))"
while [ $(( $(date +%s) - T_B_DOWN )) -lt $((OFFLINE_MIN * 60)) ]; do
  echo "  offline $(( ($(date +%s) - T_B_DOWN) / 60 )) of $OFFLINE_MIN min"; sleep 60
done

echo "== B starts again (same profile, A is gone)"
up b; ready b || { step "B reaches Ready after the wait" 1; echo "FAIL: B did not reach Ready"; exit 1; }
for i in 1 2 3; do
  until_ok 180 has_reply b "while-away-$i $TAG"; step "3.$i B shows reply $i" $?
done
echo "  B network: $(call b network_status | jq -c '{link,topics:(.topics|length),counters:.counters|{received,received_store}}')"
echo "  B log, catch-up lines:"; grep -i -E "backfill|store" "$W/b/log" | tail -6 | sed 's/^/    /'

if [ "$FAILED" = 0 ]; then echo "PASS: B showed all 3 replies after $OFFLINE_MIN min offline"; exit 0; fi
echo "FAIL: B did not show every reply after $OFFLINE_MIN min offline (see FAIL lines above and received_store)"; exit 1
