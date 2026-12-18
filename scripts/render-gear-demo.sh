#!/usr/bin/env sh
# Records the gear cassette's demo clips (R363) for the release notes: a real ride on the bundled
# sample course with the fake trainer, in the ride screen and in the overlay, rendered with
# software Vulkan (lavapipe) on a virtual display at a fixed frame rate, and joined into
# animated WebPs. Rider data goes to throwaway folders, never the rider's own.
# Output: docs/images/gear-cassette/gear-cassette-ride.webp and gear-cassette-overlay.webp, or under
# DEMO_OUT.
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
out="${DEMO_OUT:-$root/docs/images/gear-cassette}"
fps=8
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$work/data" "$work/cache" "$work/config" "$work/frames"

godot --headless --path "$root/app" --import >/dev/null 2>&1 || true
output="$(DEMO_DIR="$work/frames" VELORBIT_RENDER_SOFTWARE=1 \
    VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json \
    XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache" XDG_CONFIG_HOME="$work/config" \
    timeout 1200 xvfb-run -a -s "-screen 0 1280x720x24" \
    godot --path "$root/app" --rendering-driver vulkan --audio-driver Dummy \
    --resolution 1280x720 --fixed-fps "$fps" -s res://tests/gear_demo.gd 2>&1)" \
    || { echo "$output" >&2; exit 1; }
if ! echo "$output" | grep -q "DEMO RECORDED"; then
    echo "$output" >&2
    exit 1
fi
for part in ride overlay; do
    python3 -I "$root/scripts/release/animate_webp.py" "$out/gear-cassette-$part.webp" \
        "$work/frames/$part"/*.webp --fps "$fps"
done
