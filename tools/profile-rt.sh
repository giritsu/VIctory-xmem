#!/bin/bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
exec env EXE="$root/target/x86_64-pc-windows-msvc/diag/victory.exe" \
  "$root/run.sh" play \
  VICTORY_BVH_BUILDER=1 \
  VICTORY_RT_STAMPS=1 \
  VICTORY_CARD_SPANS=1 \
  VICTORY_PORT_TIMES=1 \
  "$@"
