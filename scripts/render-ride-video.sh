#!/usr/bin/env sh
# Records the website's ride video and the README's animation of it on this computer's GPU:
# friends riding two saved courses (app/tools/record_ride.gd). Needs the portable Godot editor,
# the extension in app/bin/ and ffmpeg.
# GODOT=/path/to/Godot COURSES=<folder of .oqc files> OUT_DIR=<folder> scripts/render-ride-video.sh
# Writes ride.mp4 and ride-poster.jpg (the website's) and ride.webp (docs/images/readme/).
# CLIPS: "<course file>=<clip>" lines, a clip as in record_ride.gd.
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
out="${OUT_DIR:-$root/screenshots/ride-video}"
courses="${COURSES:-$HOME/.local/share/velorbit/courses}"
clips="${CLIPS:-twann-chasseral.oqc=chasseral:17560:14.7
col-de-la-madone-peille.oqc=madone:9380:14.7:rider=male}"
home="$out/home"
case "$(uname -s)" in
    Darwin) caches="$HOME/Library/Caches/velorbit" ; isolated="$home/Library/Caches/velorbit" ;;
    *) caches="${XDG_CACHE_HOME:-$HOME/.cache}/velorbit" ; isolated="$home/.cache/velorbit" ;;
esac
mkdir -p "$isolated"
for cache in osm terrain imagery worlds; do
    if [ -d "$caches/$cache" ]; then
        ln -sfn "$caches/$cache" "$isolated/$cache"
    fi
done
# The rider's own profile and settings stay out of the picture.
export HOME="$home" XDG_CACHE_HOME="$home/.cache" XDG_DATA_HOME="$home/.local/share"
export OUT_DIR="$out" QUALITY="${QUALITY:-ultra}"
"$GODOT" --headless --path "$root/app" --import >/dev/null 2>&1 || true
rm -rf "$out/frames"
: >"$out/clips.txt"
echo "$clips" | while IFS= read -r line; do
    clip="${line#*=}"
    name="${clip%%:*}"
    ROUTE="$courses/${line%%=*}" CLIP="$clip" OUT_DIR="$out/frames" "$GODOT" --path "$root/app" \
        --resolution 1600x900 --fixed-fps 30 -s res://tools/record_ride.gd </dev/null 2>&1 |
        grep -E "^recorded|SCRIPT ERROR|SHADER ERROR|Cannot|at: " || true
    ffmpeg -v error -y -framerate 30 -i "$out/frames/$name/%04d.jpg" -c:v libx264 -crf 26 \
        -preset slow -pix_fmt yuv420p "$out/$name.mp4" </dev/null
    echo "file '$out/$name.mp4'" >>"$out/clips.txt"
done
ffmpeg -v error -y -f concat -safe 0 -i "$out/clips.txt" -c copy -movflags +faststart "$out/ride.mp4"
first="$(head -1 "$out/clips.txt" | cut -d"'" -f2)"
ffmpeg -v error -y -i "$first" -frames:v 1 -q:v 3 "$out/ride-poster.jpg"
ffmpeg -v error -y -i "$out/ride.mp4" -vf "fps=12,scale=800:-1:flags=lanczos" \
    -c:v libwebp_anim -quality 55 -loop 0 "$out/ride.webp"
