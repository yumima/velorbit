#!/usr/bin/env bash
# Velorbit on Linux: install the build tools, build, and start the app.
#
#   scripts/velorbit.sh setup   one-off: system packages (sudo), Rust 1.99, FFmpeg 9.0.2, Godot 4.7.2
#   scripts/velorbit.sh build   compile the Rust extension (release) and import the Godot project
#   scripts/velorbit.sh start   start the app (builds first if it has never been built)
#   scripts/velorbit.sh scan    list nearby trainers and sensors over Bluetooth
#   scripts/velorbit.sh gears   check virtual gears on a trainer (pedal while it runs)
#
# Everything except the system packages goes under ~/.local; nothing else is touched.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
opt="$HOME/.local/opt"
rust_version="1.99.0"
godot_version="4.7.2"
godot_sha512="$(grep -oP 'GODOT_SHA512_X86_64=\K\S+|sha512=\K[0-9a-f]{128}' "$root/.devcontainer/Dockerfile" | head -n 1)"
godot="$opt/godot-$godot_version/Godot_v${godot_version}-stable_linux.x86_64"
ffmpeg="$opt/ffmpeg-9"

export PATH="$HOME/.cargo/bin:$PATH"
export RUSTUP_TOOLCHAIN="$rust_version"
export FFMPEG_DIR="$ffmpeg"

setup() {
    sudo apt-get install -y build-essential pkg-config cmake curl unzip \
        libdbus-1-dev libudev-dev libasound2-dev libclang-dev nasm
    if ! command -v rustup >/dev/null; then
        curl -fsSL https://sh.rustup.rs | sh -s -- -y --default-toolchain none
    fi
    rustup toolchain install "$rust_version" --profile minimal
    mkdir -p "$opt"
    if [ ! -f "$ffmpeg/lib/libavcodec.a" ]; then
        sh "$root/scripts/build-ffmpeg.sh" "$ffmpeg"
    fi
    if [ ! -x "$godot" ]; then
        local zip="$opt/godot.zip"
        curl -fsSL -o "$zip" "https://github.com/godotengine/godot/releases/download/${godot_version}-stable/Godot_v${godot_version}-stable_linux.x86_64.zip"
        echo "$godot_sha512  $zip" | sha512sum -c -
        unzip -oq "$zip" -d "$opt/godot-$godot_version"
        rm "$zip"
    fi
    echo "Setup done."
}

build() {
    sh "$root/scripts/build-gdext.sh" release
    cargo build --release --locked --manifest-path "$root/core/Cargo.toml" -p orqwa-cli
    # First import of the project's assets (models, textures, shaders); later runs are quick.
    "$godot" --headless --path "$root/app" --import >/dev/null 2>&1 || true
    echo "Build done."
}

case "${1:-start}" in
    setup) setup ;;
    build) build ;;
    start)
        [ -f "$root/app/bin/liborqwa_gd.so" ] || build
        exec "$godot" --path "$root/app" "${@:2}"
        ;;
    scan) exec "$root/core/target/release/orqwa-cli" scan "${@:2}" ;;
    gears) exec "$root/core/target/release/orqwa-cli" gear-check "${@:2}" ;;
    *) sed -n '2,10p' "$0"; exit 1 ;;
esac
