#!/usr/bin/env bash
# Forum end to end on logos.dev, two isolated logoscore hosts (cairn_core + delivery_module each).
#   1. A creates a board and a thread.                    2. B starts later and sees both (catch-up).
#   3. B replies, A sees the reply (live or digest).      4. A is offline, posts: the post waits in the outbox.
#   5. A comes back: the post is delivered with the same id, and B sees it.
# Usage: scripts/forum-e2e.sh      Prints PASS or FAIL per step, then the result. Work dir: $CAIRN_E2E_DIR
# (default /tmp/cairn-forum-e2e), wiped at start. Needs: nix, jq, and a logoscore binary ($LOGOSCORE, PATH, or /nix/store).
# Mining is slow in the dev build (a board takes about 70 s), so the "sent" waits are 300 s.
# Builds the dev variant (.#install), because the logoscore in the Nix store is a dev host.
set -uo pipefail
NIX="${NIX:-nix}"; command -v "$NIX" >/dev/null 2>&1 || NIX=/nix/var/nix/profiles/default/bin/nix
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
W="${CAIRN_E2E_DIR:-/tmp/cairn-forum-e2e}"
TAG="e2e-$(date +%s)"
. "$(dirname "$0")/lib-host.sh"
[ -z "${CAIRN_TEE:-}" ] && { O="$(cd "$(dirname "$0")/.." && pwd)/docs/e2e"; mkdir -p "$O"; CAIRN_TEE=1 "$0" "$@" 2>&1 | tee "$O/$(basename "$0" .sh)-$(date +%F).out"; exit "${PIPESTATUS[0]}"; }
command -v jq >/dev/null || { echo "FAIL: jq missing" >&2; exit 2; }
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
BK=$(call a board_create "$ACCT_A" "General-$TAG" "e2e board" | jq -r .local_id)
until_ok 300 sent a "$BK"; step "A board is sent" $?
BOARD=$(call a boards_list | jq -r '.boards[0].id')
TK=$(call a thread_create "$ACCT_A" "$BOARD" "Hello $TAG" "first post" "$UID_MODE" "" | jq -r .local_id)
until_ok 300 sent a "$TK"; step "A thread is sent" $?
THREAD=$(call a board_view "$BOARD" | jq -r '.threads[0].id')
echo "  board $BOARD thread $THREAD"
echo "  A network: $(call a network_status | jq -c '{link,topics:(.topics|length),counters:.counters|{sent,received}}')"
sleep 10   # let the Store peers keep A's messages

echo "== B starts later and catches up"
up b; ready b || { step "B reaches Ready" 1; exit 1; }
until_ok 90 has_board b; step "2a B sees the board (directory catch-up)" $?
until_ok 90 has_thread b "$THREAD"; step "2b B sees the thread (board catch-up)" $?
echo "  B network: $(call b network_status | jq -c '{topics:(.topics|length),counters:.counters|{received,received_store}}')"

echo "== B replies, A sees it"
ACCT_B=$(call b account_create "Bo" per_board | jq -r .account.id)
RK=$(call b reply_create "$ACCT_B" "$BOARD" "$THREAD" "" "reply from B $TAG" "$UID_MODE" "" | jq -r .local_id)
until_ok 300 sent b "$RK"; step "3a B reply is sent" $?
until_ok 120 has_reply a "reply from B $TAG"; step "3b A sees the reply" $?

echo "== A offline: restart A's host and do not start its link, then post"
down a; up a
OK=$(call a thread_create "$ACCT_A" "$BOARD" "Offline $TAG" "typed while offline" "$UID_MODE" "" | jq -r .local_id)
queued() { [ "$(outbox_state a "$OK")" = queued ]; }
until_ok 300 queued
step "4a the post waits in the outbox as queued" $?
sleep 5
OID=$(call a outbox_list | jq -r --arg k "$OK" '.entries[] | select(.key==$k) | .id')
[ "$(outbox_state a "$OK")" = queued ] && [ -n "$OID" ] && [ "$OID" != null ]; step "4b it is still queued after 5 s, with an id ($OID)" $?

echo "== A comes back"
ready a || step "A is Ready again" 1
until_ok 90 sent a "$OK"; step "5a the post is delivered (state sent)" $?
OID2=$(call a outbox_list | jq -r --arg k "$OK" '.entries[] | select(.key==$k) | .id')
[ "$OID" = "$OID2" ]; step "5b the id is unchanged" $?
until_ok 120 has_thread b "$OID"; step "5c B sees it with the same id" $?
echo "  A network: $(call a network_status | jq -c '{link,outbox_pending,last_seen,counters}')"

[ "$FAILED" = 0 ] && { echo PASS; exit 0; } || { echo FAIL; exit 1; }
