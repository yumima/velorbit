#!/usr/bin/env sh
# Packs an exported Linux build into Velorbit's AppImage (R343): one file a rider downloads and
# opens, which then offers to install itself into the desktop.
#
#   scripts/release/linux/appimage.sh <export folder> <x86_64|arm64> <output .AppImage>
#
# The export folder holds Velorbit.<arch> (the pack embedded) and its libraries. appimagetool
# and the AppImage runtime are downloaded at pinned releases and checked against their SHA-256;
# the runtime needs no FUSE 2 (it uses fusermount3, else unpacks itself).
set -eu

[ $# -eq 3 ] || { echo "usage: $0 <export folder> <x86_64|arm64> <output .AppImage>" >&2; exit 2; }
build="$1"
arch="$2"
out="$3"
here="$(cd "$(dirname "$0")" && pwd)"

# Pinned: appimagetool 1.9.1, type2-runtime 20251108.
tool_version=1.9.1
runtime_version=20251108
case "$arch" in
    x86_64)
        tool_arch=x86_64
        tool_sha=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
        runtime_sha=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
        ;;
    arm64)
        tool_arch=aarch64
        tool_sha=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
        runtime_sha=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
        ;;
    *) echo "unknown architecture: $arch" >&2; exit 2 ;;
esac

program="Velorbit.$arch"
[ -x "$build/$program" ] || { echo "no $build/$program" >&2; exit 1; }

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fetch() { # url, sha256, file
    curl -fsSL -o "$3" "$1"
    echo "$2  $3" | sha256sum -c - >/dev/null
}
fetch "https://github.com/AppImage/appimagetool/releases/download/$tool_version/appimagetool-$tool_arch.AppImage" \
    "$tool_sha" "$work/appimagetool"
fetch "https://github.com/AppImage/type2-runtime/releases/download/$runtime_version/runtime-$tool_arch" \
    "$runtime_sha" "$work/runtime"
chmod +x "$work/appimagetool"

app="$work/Velorbit.AppDir"
mkdir -p "$app"
cp -a "$build/." "$app/"
cp "$here/velorbit.png" "$app/velorbit.png"
cp "$here/velorbit.png" "$app/.DirIcon"
# The entry appimagetool and AppImage integrators read; Velorbit's own menu entry is written by
# its install (orqwa-update's desktop module), with the installed path.
cat >"$app/velorbit.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Velorbit
GenericName=Indoor cycling
Comment=Ride real routes on your smart trainer
Exec=AppRun
Icon=velorbit
Terminal=false
Categories=Game;SportsGame;
StartupWMClass=Velorbit
EOF
# Installing and uninstalling need no window: the app runs headless for them, given after `--`
# as Godot passes a program's own arguments. The engine's own messages are kept out of the
# rider's terminal unless the command failed.
cat >"$app/AppRun" <<EOF
#!/bin/sh
here="\$(dirname "\$(readlink -f "\$0")")"
case "\${1:-}" in
    --install | --uninstall)
        log="\$(mktemp)" || log=/dev/null
        out="\$("\$here/$program" --headless -- "\$@" 2>"\$log")"
        status=\$?
        # Only the answer: its JSON line for the one-line installer, and a sentence (a failure's
        # is on stderr, with the engine's messages that may tell why).
        if [ "\$status" -eq 0 ]; then
            printf '%s\\n' "\$out" | sed -n '/^[{]/{p;n;p;}'
        else
            printf '%s\\n' "\$out" | sed -n '/^[{]/p'
            cat "\$log" >&2
        fi
        [ "\$log" = /dev/null ] || rm -f "\$log"
        exit "\$status"
        ;;
esac
exec "\$here/$program" "\$@"
EOF
chmod +x "$app/AppRun"

# appimagetool is an AppImage itself; unpacked for this run, a build machine needs no FUSE.
ARCH="$tool_arch" APPIMAGE_EXTRACT_AND_RUN=1 "$work/appimagetool" --no-appstream \
    --runtime-file "$work/runtime" "$app" "$out" >/dev/null
chmod +x "$out"
echo "$out"
