#!/bin/sh
# Installs Velorbit on Linux from a terminal (R343):
#
#   curl -fsSL https://yumima.github.io/velorbit/install.sh | sh
#
# It downloads the latest release's AppImage for this computer, checks it against the release's
# SHA256SUMS.txt, and has it install itself, as Install does when the downloaded AppImage is
# opened: ~/Applications/Velorbit.AppImage, a menu entry with its icon, a dock favourite on
# GNOME and a `velorbit` command. No root. Run again, it updates the installed one.
# Uninstall from Velorbit (Settings → About), or: velorbit --uninstall [--remove-data]
#
# (All of it is inside main, called on the last line: a download of this script cut short runs
# nothing.)

set -u

RELEASES="${VELORBIT_RELEASES:-https://github.com/yumima/velorbit/releases/latest/download}"

say() { printf '%s\n' "$*"; }
die() { printf 'Velorbit install: %s\n' "$*" >&2; exit 1; }

fetch() { # url [file]: to the file, else to stdout
    if command -v curl >/dev/null 2>&1; then
        if [ $# -eq 2 ]; then
            if [ -t 2 ]; then curl -fL --progress-bar -o "$2" "$1"; else curl -fsSL -o "$2" "$1"; fi
        else
            curl -fsSL "$1"
        fi
    elif [ $# -eq 2 ]; then
        wget -q --show-progress -O "$2" "$1" 2>/dev/null || wget -nv -O "$2" "$1"
    else
        wget -nv -O - "$1"
    fi
}

main() {
    if [ "$(id -u)" -eq 0 ] && [ -n "${SUDO_USER:-}" ] && [ "${SUDO_USER}" != root ]; then
        die "run this without sudo: Velorbit installs into your own home folder."
    fi
    [ "$(uname -s)" = Linux ] ||
        die "this is for Linux; Windows and macOS downloads are at https://yumima.github.io/velorbit/"
    case "$(uname -m)" in
        x86_64 | amd64) arch=x86_64 ;;
        aarch64 | arm64) arch=arm64 ;;
        *) die "Velorbit for Linux is built for x86-64 and arm64 (this is $(uname -m))" ;;
    esac
    command -v curl >/dev/null 2>&1 || command -v wget >/dev/null 2>&1 || die "curl or wget is needed"
    command -v sha256sum >/dev/null 2>&1 || die "sha256sum is needed (package: coreutils)"
    [ -n "${HOME:-}" ] && [ -d "$HOME" ] || die "no home folder to install into"

    sums="$(fetch "$RELEASES/SHA256SUMS.txt")" || die "cannot reach the latest release: $RELEASES"
    line="$(printf '%s\n' "$sums" | grep -E "  Velorbit-[0-9]+\.[0-9]+\.[0-9]+-linux-$arch\.AppImage\$" | head -n 1)"
    [ -n "$line" ] || die "the latest release has no Linux $arch AppImage"
    sum="${line%%  *}"
    name="${line#*  }"
    version="$(printf '%s' "$name" | sed -E 's/^Velorbit-([0-9.]+)-.*/\1/')"
    printf '%s' "$sum" | grep -Eq '^[0-9a-f]{64}$' || die "the release lists no checksum for $name"

    cache="${XDG_CACHE_HOME:-$HOME/.cache}"
    mkdir -p "$cache" || die "cannot create $cache"
    tmp="$(mktemp -d "$cache/velorbit-install.XXXXXX")" || die "cannot create a folder in $cache"
    trap 'rm -rf "$tmp"' EXIT
    trap 'exit 130' HUP INT TERM
    image="$tmp/$name"

    say "Downloading Velorbit $version..."
    fetch "$RELEASES/$name" "$image" || die "the download failed"
    got="$(sha256sum "$image" | cut -d' ' -f1)"
    [ "$got" = "$sum" ] || die "the download does not match its checksum; nothing was installed"
    chmod +x "$image"

    if [ -e "$HOME/Applications/Velorbit.AppImage" ]; then update=1; else update=0; fi
    say "Installing..."
    # Unpacked for this run: FUSE may be missing (a container), and no window is needed.
    APPIMAGE_EXTRACT_AND_RUN=1 "$image" --install >"$tmp/out" 2>"$tmp/err"
    status=$?
    answer="$(grep '"ok"' "$tmp/out" | tail -n 1)"
    case "$status:$answer" in
        0:*'"ok":true'*) ;;
        *)
            # The reason Velorbit gave, else the last of what it printed.
            reason="$(printf '%s' "$answer" | sed -n 's/.*"error":"\([^"]*\)".*/\1/p')"
            [ -n "$reason" ] || reason="$(tail -n 3 "$tmp/err")"
            die "Velorbit could not install itself: $reason"
            ;;
    esac

    say ""
    if [ "$update" -eq 1 ]; then
        say "Velorbit is updated to $version. If it is open, quit and start it again."
    else
        say "Velorbit $version is installed. Start it from your applications menu or dock, or run: velorbit"
    fi
    case ":$PATH:" in
        *":$HOME/.local/bin:"*) ;;
        *) say "($HOME/.local/bin is not on your PATH yet: log out and in to use the velorbit command.)" ;;
    esac
    if ! command -v fusermount3 >/dev/null 2>&1 && ! command -v fusermount >/dev/null 2>&1; then
        say "FUSE is not installed, so Velorbit unpacks itself at each start, which is slower."
        say "Ubuntu/Debian: sudo apt install fuse3"
    fi
}

main "$@"
