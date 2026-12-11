#!/usr/bin/env bash
# First real run: Cairn UI + core in two isolated Logos Basecamp profiles on logos.dev. Screenshots go to docs/screenshots/real-*.png.
# Usage: scripts/real-run.sh [--manual]
#   default   installs a test driver (scripts/real-run/Driver.qml) into a COPY of cairn_ui in each profile. The driver presses the real
#             buttons, because macOS gives scripts no click access without Accessibility. The shipped UI files are not changed.
#   --manual  installs the plain packages, starts both profiles, opens Cairn in each, and stops. You click.
# Needs: nix, macOS, /Applications/LogosBasecamp.app, and the Terminal/IDE allowed to record the screen (screencapture).
# Profiles: $CAIRN_BC_DIR/real-a and real-b (default ~/.local/share/cairn-basecamp). Only those two are wiped. Your own profile is not touched.
# Env: SKIP_BUILD=1 reuse result-core/result-ui, LGPM=/path/to/lgpm, KEEP=1 leave Basecamp running at the end, LIMIT=seconds (default 1500).
set -euo pipefail
NIX="${NIX:-nix}"; command -v "$NIX" >/dev/null 2>&1 || NIX=/nix/var/nix/profiles/default/bin/nix
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="${BASECAMP_APP:-/Applications/LogosBasecamp.app}/Contents/MacOS/LogosBasecamp"
BASE="${CAIRN_BC_DIR:-$HOME/.local/share/cairn-basecamp}"
SHOTS="$ROOT/docs/screenshots"
W="${TMPDIR:-/tmp}/cairn-real-run"; mkdir -p "$W" "$SHOTS" "$BASE"
MANUAL=0; [ "${1:-}" = "--manual" ] && MANUAL=1
[ -x "$APP" ] || { echo "FAIL: no Basecamp at $APP" >&2; exit 2; }

# 1. packages
if [ -z "${SKIP_BUILD:-}" ]; then
  "$NIX" build --accept-flake-config "$ROOT/core#lgx-portable" --out-link "$ROOT/result-core"
  "$NIX" build --accept-flake-config "$ROOT/ui#lgx-portable" --override-input cairn_core "path:$ROOT/core" --out-link "$ROOT/result-ui"
fi
. "$ROOT/scripts/delivery-pins.sh"
rm -f "$W"/delivery-lgx*; "$NIX" build --accept-flake-config "${DELIVERY_FLAKES[@]/%/#lgx-portable}" --out-link "$W/delivery-lgx"
LGPM="${LGPM:-$(ls /Users/aditya/Dev/Hackathons/logos-works/cairn-catalog-test/lgpm-portable/bin/lgpm 2>/dev/null || true)}"
[ -x "$LGPM" ] || { "$NIX" build --accept-flake-config github:logos-co/logos-package-manager#cli-portable --out-link "$W/lgpm-portable"; LGPM="$W/lgpm-portable/bin/lgpm"; }
swiftc -O "$ROOT/scripts/real-run/wins.swift" -o "$W/wins" 2>/dev/null || true

# 2. two profiles
for p in a b; do
  D="$BASE/real-$p"; rm -rf -- "$D"; mkdir -p "$D/modules" "$D/plugins"
  for f in "$W"/delivery-lgx*/*.lgx "$ROOT"/result-core/*.lgx "$ROOT"/result-ui/*.lgx; do
    "$LGPM" --modules-dir "$D/modules" --ui-plugins-dir "$D/plugins" install --file "$f" --allow-unsigned >/dev/null
  done
  if [ $MANUAL = 0 ]; then
    S="$D/plugins/cairn_ui/src"
    mv "$S/Main.qml" "$S/CairnMain.qml"
    sed "s/@ROLE@/$p/" "$ROOT/scripts/real-run/Driver.qml" > "$S/Main.qml"
  fi
  echo "profile $p: $(ls "$D/modules" | tr '\n' ' ')/ $(ls "$D/plugins")"
done

# 3. launch
launch() { # launch <a|b>: start the profile, wait for its window, open Cairn in it
  local p=$1 D="$BASE/real-$1"
  : > "$W/$p.log"
  "$APP" --user-dir "$D" >"$W/$p.log" 2>&1 &
  for _ in $(seq 60); do pid=$(pgrep -f "LogosBasecamp.bin --user-dir $D" | head -1 || true); [ -n "$pid" ] && "$W/wins" "$pid" | grep -q . && break; sleep 1; done
  echo "$pid" > "$W/$p.pid"; sleep 8
  "$APP" --user-dir "$D" --uri basecamp://app/cairn_ui >/dev/null 2>&1 || true
}
shot() { # shot <a|b> <name>
  local id; id=$("$W/wins" "$(cat "$W/$1.pid")")
  screencapture -x -o -l "$id" "$SHOTS/real-$1-$2.png" && echo "  shot real-$1-$2.png"
}
stop() { for p in a b; do [ -f "$W/$p.pid" ] && kill "$(cat "$W/$p.pid")" 2>/dev/null || true; done; }

launch a
if [ $MANUAL = 1 ]; then
  launch b
  echo "Both profiles are open on logos.dev with Cairn. Click through the steps in docs/real-run.md. Stop them with: kill $(cat "$W/a.pid") $(cat "$W/b.pid")"
  exit 0
fi
[ -n "${KEEP:-}" ] || trap stop EXIT

# 4. drive: read the driver's "CAIRNRR ..." log lines, take a screenshot at every "CAIRNRR shot", start B once A has posted its thread
seen_a=0; seen_b=0; started_b=0; done_a=0; done_b=0; t0=$(date +%s)
while [ $((done_a + done_b)) -lt 2 ] && [ $(( $(date +%s) - t0 )) -lt "${LIMIT:-1500}" ]; do
  for p in a b; do
    [ "$p" = b ] && [ $started_b = 0 ] && continue
    n=$(wc -l < "$W/$p.log"); cur=$([ $p = a ] && echo $seen_a || echo $seen_b)
    if [ "$n" -gt "$cur" ]; then
      tail -n +$((cur + 1)) "$W/$p.log" | grep --line-buffered "CAIRNRR " | while IFS= read -r l; do
        echo "[$p] ${l#*CAIRNRR }"; echo "$l" >> "$W/rr-$p.txt"
        case "$l" in *"CAIRNRR shot "*) shot "$p" "${l##*CAIRNRR shot }" ;; esac
      done || true
      if [ $p = a ]; then seen_a=$n; else seen_b=$n; fi
    fi
  done
  grep -q "CAIRNRR DONE" "$W/a.log" && done_a=1
  [ $started_b = 1 ] && grep -q "CAIRNRR DONE" "$W/b.log" && done_b=1
  if [ $started_b = 0 ] && grep -q "CAIRNRR shot thread-sent" "$W/a.log"; then started_b=1; echo "== A has posted. Starting B (a new person, so B must catch up)"; launch b; fi
  grep -q "Failed to compile ui_qml\|Failed to load UI module" "$W/a.log" "$W/b.log" 2>/dev/null && { echo "Basecamp could not load the driver or Cairn, see $W/*.log"; break; }
  grep -q "CAIRNRR TIMEOUT\|CAIRNRR ERROR" "$W/a.log" "$W/b.log" 2>/dev/null && { echo "driver reported a failure, see $W/*.log"; sleep 5; break; }
  sleep 0.5
done
echo "logs: $W/a.log $W/b.log  driver lines: $W/rr-a.txt $W/rr-b.txt  screenshots: $SHOTS/real-*.png"
