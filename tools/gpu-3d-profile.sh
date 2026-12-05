#!/usr/bin/env bash
# Temporarily switches the AMD GPU to AMD's official factory SMU preset
# `1 3D_FULL_SCREEN` (no overclock, no overvolt) for the duration of the
# wrapped command, and automatically restores `auto` on exit (even after a long
# session or Ctrl+C, via pipe EOF so sudo timeout never blocks restoration).
#
# Usage:
#   ./tools/gpu-3d-profile.sh game-performance ./run.sh play
set -u

if [ $# -eq 0 ]; then
    echo "Usage: $0 <command...>" >&2
    exit 1
fi

gpu_dev=""
for dev in /sys/class/drm/card*/device; do
    if [ -r "$dev/vendor" ] && [ "$(cat "$dev/vendor")" = "0x1002" ] \
        && [ -w "$dev/pp_power_profile_mode" -o -r "$dev/pp_power_profile_mode" ] \
        && [ -r "$dev/power_dpm_force_performance_level" ]; then
        gpu_dev="$dev"
        break
    fi
done

if [ -z "$gpu_dev" ]; then
    echo "[gpu-3d-profile] AMD GPU sysfs not found; running command as-is." >&2
    exec "$@"
fi

orig_level=$(cat "$gpu_dev/power_dpm_force_performance_level" 2>/dev/null || echo auto)
echo "[gpu-3d-profile] Activating AMD 3D_FULL_SCREEN profile on $gpu_dev (will auto-restore '$orig_level' on exit)..."

# Authenticate once if needed, then hold a tiny root helper open on fd 3.
# When this script exits for any reason, fd 3 closes (EOF) and the helper
# immediately restores the original performance level (`auto`).
if ! sudo -v; then
    echo "[gpu-3d-profile] sudo cancelled; running command without GPU profile change." >&2
    exec "$@"
fi

fifo=$(mktemp -u /tmp/victory-gpu-profile.XXXXXX)
mkfifo "$fifo"
sudo sh -c '
    dev="$1"
    orig="$2"
    fifo="$3"
    echo manual > "$dev/power_dpm_force_performance_level" && \
    echo 1 > "$dev/pp_power_profile_mode" && \
    echo "[gpu-3d-profile] Active: $(grep "\*" "$dev/pp_power_profile_mode" | tr -s " ")" >&2
    cat "$fifo" >/dev/null 2>&1
    echo "$orig" > "$dev/power_dpm_force_performance_level"
    echo "[gpu-3d-profile] Restored GPU power level to $orig." >&2
' _ "$gpu_dev" "$orig_level" "$fifo" &
helper_pid=$!

exec 3>"$fifo"
rm -f "$fifo"

cleanup() {
    exec 3>&- 2>/dev/null || true
    wait "$helper_pid" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

"$@"
status=$?
cleanup
trap - EXIT INT TERM
exit "$status"
