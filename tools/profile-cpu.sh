#!/bin/bash
set -euo pipefail
root=$(dirname "$(dirname "$(readlink -f "$0")")")
export EXE="$root/target/x86_64-pc-windows-msvc/diag/victory.exe"
exec "$root/run.sh" play VICTORY_PORT_TIMES=1 VICTORY_RT_STAMPS=1 "$@"
