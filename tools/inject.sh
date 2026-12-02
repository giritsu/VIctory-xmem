#!/bin/bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
if [ ! -f "$root/trainer/GTA6Injector.exe" ] || [ ! -f "$root/trainer/GTA6.dll" ]; then
  echo "GTA6Injector.exe dan GTA6.dll harus ada di $root/trainer/" >&2
  exit 1
fi
mkdir -p "$root/local/run"
touch "$root/local/run/.inject"
echo "Sinyal inject dikirim ke sesi VIctory yang sedang berjalan."
