#!/usr/bin/env bash
# Logos host command for the test scripts. It takes the old logoscore arguments and also runs logosctl.
#   logoscore (old): LOGOSCORE_CONFIG_DIR=c logoscore -D -m MODS --persistence-path DATA | load-module N | stop
#   logosctl  (new): logosctl --config-dir c -D, modules in c/modules, data in c/data | module load N | daemon stop
# Sourced: picks the binary ($LOGOSCORE, then logoscore or logosctl on PATH, then the Nix store) and sets LS to this file.
# Run: passes its arguments to that binary, and maps them for logosctl.
if [ "${BASH_SOURCE[0]}" != "$0" ]; then
  LS_BIN="${LOGOSCORE:-$(command -v logoscore || command -v logosctl || true)}"
  [ -n "$LS_BIN" ] || LS_BIN="$(ls /nix/store/*-logos-logoscore-cli/bin/logoscore /nix/store/*-logos-logoscore-cli-ctl/bin/logosctl 2>/dev/null | head -1 || true)"
  [ -x "$LS_BIN" ] || { echo "FAIL: no logoscore or logosctl binary. Set LOGOSCORE=/path/to/logoscore" >&2; exit 2; }
  export LS_BIN
  LS="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/lib-host.sh"
  . "$(dirname "${BASH_SOURCE[0]}")/delivery-pins.sh"
  # install_delivery <work dir> <modules dir>: build Delivery and its RLN chain (dev variant) and copy them into <modules dir>.
  install_delivery() {
    "${NIX:-nix}" build --accept-flake-config "${DELIVERY_FLAKES[@]/%/#install}" -o "$1/deliv-inst" || return 1
    local d; for d in "$1"/deliv-inst*; do cp -RL "$d/modules/." "$2/"; done
    chmod -R u+w "$2"
  }
  return 0
fi

[ "$(basename "$LS_BIN")" = logosctl ] || exec "$LS_BIN" "$@"
cfg="${LOGOSCORE_CONFIG_DIR:?}"; a=(); mods=""; data=""
while [ $# -gt 0 ]; do case "$1" in
  -m) mods=$2; shift 2 ;;
  --persistence-path) data=$2; shift 2 ;;
  *) a+=("$1"); shift ;;
esac; done
case "${a[0]:-}" in
  load-module) a=(module load "${a[@]:1}") ;;
  stop) a=(daemon stop) ;;
esac
# logosctl finds modules only in <config-dir>/modules, and only when the daemon starts.
if [ -n "$mods" ]; then mkdir -p "$cfg/modules"; cp -R "$mods"/. "$cfg/modules/"; fi
if [ -n "$data" ]; then mkdir -p "$data" "$cfg"; [ -e "$cfg/data" ] || ln -s "$data" "$cfg/data"; fi
exec "$LS_BIN" --config-dir "$cfg" "${a[@]}"
