#!/usr/bin/env bash
# Re-pin check: one command for docs/pins.md "Change a pin", steps 2 to 5. Stops at the first failure.
# Usage: scripts/repin-check.sh            Set SKIP_E2E=1 to skip the two network steps (forum-e2e, late-joiner).
# Prints one PASS or FAIL line per step, then a summary. Full output of each step: $CAIRN_REPIN_DIR (default /tmp/cairn-repin-check).
# The network steps take about 15 minutes. The dev build mines slowly, and their waits are already 300 s.
# Needs: nix, cargo, jq, and a logoscore binary (see scripts/lib-host.sh).
#
# What to look for when testnet 0.4 turns RLN on (RLN is the rate limit for sends, with a membership):
#   - The Network page shows a membership state. A fresh install has no membership at first.
#   - Sends wait until the membership is ready. The two network steps will then fail or time out on a clean install.
#     That is a product finding, not a script fault. Do not raise the waits to hide it.
#   - A clean install needs a membership from a Logos faucet or gifter. Cairn runs no funded gifter of its own (decision D2).
#   - Then follow docs/idea-docs/remaining-work.md, "Testnet 0.4 readiness", case 2 (slice A14).
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
NIX="${NIX:-nix}"; command -v "$NIX" >/dev/null 2>&1 || NIX=/nix/var/nix/profiles/default/bin/nix
. "$ROOT/scripts/lib-host.sh"
L="${CAIRN_REPIN_DIR:-/tmp/cairn-repin-check}"; mkdir -p "$L"
n=0; done_steps=()
# step <name> <command...>: run it, log it, print one line. Stop the whole run on a failure.
step() {
  local name=$1; shift; n=$((n+1)); local log="$L/$n-${name// /-}.log"
  if "$@" >"$log" 2>&1; then
    echo "PASS step $n: $name"; done_steps+=("$name")
  else
    echo "FAIL step $n: $name (log: $log)"; tail -n 15 "$log" | sed 's/^/    /'
    echo "RESULT: FAIL after ${#done_steps[@]} passed step(s)"; exit 1
  fi
}

step "build core lgx" "$NIX" build --accept-flake-config ./core#lgx-portable --out-link result-core
step "build ui lgx" "$NIX" build --accept-flake-config ./ui#lgx-portable --override-input cairn_core path:./core --out-link result-ui
step "lgx manifest" bash -c 'python3 scripts/check-lgx-manifest.py result-core/*.lgx core/metadata.json'
step "cargo test logic" bash -c 'cd core/rust-lib/logic && cargo test'
step "cargo test core" bash -c 'cd core/rust-lib && cargo test'
step "qml tests" scripts/qmltest.sh
if [ -z "${SKIP_E2E:-}" ]; then
  step "forum-e2e" scripts/forum-e2e.sh
  step "late-joiner" scripts/late-joiner.sh
else
  echo "SKIP forum-e2e and late-joiner (SKIP_E2E=1)"
fi
echo "RESULT: PASS (${#done_steps[@]} steps)${SKIP_E2E:+, network steps skipped}"
