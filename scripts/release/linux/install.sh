#!/bin/sh
# Installs Velorbit on Linux from a terminal (R343):
#
#   curl -fsSL https://yumima.github.io/velorbit/install.sh | sh
#
# It downloads the latest release's AppImage for this computer, checks it against the release's
# SHA256SUMS.txt, and has it install itself, as Install does when the downloaded AppImage is
# opened: ~/Applications/Velorbit.AppImage, a menu entry with its icon, a desktop shortcut, a
# dock favourite on GNOME and a `velorbit` command. On a terminal a rider rolls along while it
# downloads and installs (R353). No root. Run again, it updates the installed one.
# Uninstall from Velorbit (Settings → About), or: velorbit --uninstall [--remove-data]
#
# It adds one to the count of downloads by country on https://yumima.github.io/ (R424): the
# country and nothing else is kept. DO_NOT_TRACK=1 or VELORBIT_NO_COUNT=1 in the environment
# turns that off; automated runs (CI) are not counted.
#
# (All of it is inside main, called on the last line: a download of this script cut short runs
# nothing.)

set -u

RELEASES="${VELORBIT_RELEASES:-https://github.com/yumima/velorbit/releases/latest/download}"

say() { printf '%s\n' "$*"; }
die() { printf 'Velorbit install: %s\n' "$*" >&2; exit 1; }

cleanup() {
    [ -z "$job" ] || kill "$job" 2>/dev/null
    [ "$animate" -eq 0 ] || printf '\033[?25h' >&2
    rm -rf "$tmp"
}

cancelled() {
    case "$stage" in
        download) printf '\nCancelled: nothing was installed.\n' >&2 ;;
        install) printf '\nCancelled while installing; run this again to finish.\n' >&2 ;;
    esac
    exit 130
}

fetch() { # url [file]: to the file, else to stdout
    if command -v curl >/dev/null 2>&1; then
        if [ $# -eq 2 ]; then curl -fsSL -o "$2" "$1"; else curl -fsSL "$1"; fi
    elif [ $# -eq 2 ]; then
        wget -q -O "$2" "$1"
    else
        wget -q -O - "$1"
    fi
}

# One more download, for the map: in the background, so the install neither waits for it nor
# minds when it fails. Not when the releases come from elsewhere (a test).
count() {
    [ -z "${CI:-}${VELORBIT_NO_COUNT:-}${VELORBIT_RELEASES:-}" ] || return 0
    case "${DO_NOT_TRACK:-0}" in 0) ;; *) return 0 ;; esac
    say "(Counted by country only, for the map on yumima.github.io; DO_NOT_TRACK=1 turns that off.)"
    to="https://yumima-downloads.yumima.workers.dev/hit?p=velorbit"
    if command -v curl >/dev/null 2>&1; then
        curl -fsS -m 10 -X POST "$to"
    else
        wget -q -T 10 -t 1 -O /dev/null --post-data= "$to"
    fi >/dev/null 2>&1 </dev/null &
}

size_of() { # url: its size in bytes after redirects, 0 when the server does not say
    if command -v curl >/dev/null 2>&1; then
        curl -fsSIL "$1" 2>/dev/null
    else
        wget -q -S --spider "$1" 2>&1
    fi | tr -d '\r' | awk 'tolower($1) == "content-length:" { n = $2 } END { print n + 0 }'
}

# The progress display, on a terminal: a rider rolling along a road, its wheels turning. It
# shows that something is happening; a bar that seemed stuck had riders press Ctrl+C.
job=
animate=0
if [ -t 2 ] && [ "${TERM:-dumb}" != dumb ]; then animate=1; fi

ride_start() {
    cols="$(stty size </dev/tty 2>/dev/null | cut -d' ' -f2)"
    case "$cols" in '' | *[!0-9]*) cols=80 ;; esac
    [ "$cols" -le 100 ] || cols=100
    track=$((cols - 32)) # the road beyond the rider; the status needs the rest
    [ "$track" -ge 10 ] || track=10
    frame=0
    drawn=0
    printf '\033[?25l' >&2
}

repeat() { # count char
    [ "$1" -gt 0 ] || return 0
    printf "%${1}s" '' | tr ' ' "$2"
}

ride() { # position (0..track) status [road done, 0..track; the position otherwise]: one frame
    case $((frame % 4)) in 0) w='|' ;; 1) w='/' ;; 2) w='-' ;; *) w='\' ;; esac
    frame=$((frame + 1))
    pad="$(repeat "$1" ' ')"
    [ "$drawn" -eq 0 ] || printf '\033[4A' >&2
    drawn=1
    printf '\r\033[K  %s   __o\n' "$pad" >&2
    printf '\r\033[K  %s _ \\<,_\n' "$pad" >&2
    printf '\r\033[K  %s(%s)/ (%s)\n' "$pad" "$w" "$w" >&2
    printf '\r\033[K  %s%s  %s\n' "$(repeat $((${3:-$1} + 8)) '=')" "$(repeat $((track - ${3:-$1})) '-')" "$2" >&2
}

desktop_dir() { # the rider's desktop folder, as the app finds it (user-dirs.dirs)
    dirs="${XDG_CONFIG_HOME:-$HOME/.config}/user-dirs.dirs"
    if [ -f "$dirs" ]; then
        line="$(grep '^XDG_DESKTOP_DIR=' "$dirs" | tail -n 1 | sed 's/^XDG_DESKTOP_DIR=//; s/^"//; s/"$//')"
        case "$line" in '$HOME'/*) printf '%s\n' "$HOME/${line#\$HOME/}"; return ;; /*) printf '%s\n' "$line"; return ;; esac
    fi
    printf '%s\n' "$HOME/Desktop"
}

mb() { echo $((($1 + 524288) / 1048576)); }

# Runs a command in the background, drawing frames until it ends; returns its status.
# The position follows the file's size when a total is given, else the rider keeps rolling.
rolling() { # file total status-word command...
    file="$1" total="$2" word="$3"
    shift 3
    "$@" &
    job=$!
    while kill -0 "$job" 2>/dev/null; do
        if [ "$total" -gt 0 ]; then
            got=$(($(wc -c <"$file" 2>/dev/null || echo 0) + 0))
            [ "$got" -le "$total" ] || got="$total"
            ride $((got * track / total)) "$((got * 100 / total))%  $(mb "$got") of $(mb "$total") MB"
        else
            ride $((frame % (track + 1))) "$word" "$track" # the download is done
        fi
        sleep 0.2
    done
    wait "$job"
    status=$?
    job=
    return "$status"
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
    stage=download
    trap 'cleanup' EXIT
    trap 'cancelled' HUP INT TERM
    image="$tmp/$name"
    if [ -e "$HOME/Applications/Velorbit.AppImage" ]; then update=1; else update=0; fi

    if [ "$animate" -eq 1 ]; then
        total="$(size_of "$RELEASES/$name")"
        if [ "$total" -gt 0 ]; then
            say "Downloading Velorbit $version ($(mb "$total") MB)..."
        else
            say "Downloading Velorbit $version..."
        fi
        ride_start
        rolling "$image" "$total" "downloading" fetch "$RELEASES/$name" "$image" ||
            die "the download failed"
    else
        say "Downloading Velorbit $version..."
        fetch "$RELEASES/$name" "$image" || die "the download failed"
    fi
    got="$(sha256sum "$image" | cut -d' ' -f1)"
    [ "$got" = "$sum" ] || die "the download does not match its checksum; nothing was installed"
    count
    chmod +x "$image"

    # Unpacked for this run: FUSE may be missing (a container), and no window is needed.
    install_image() { APPIMAGE_EXTRACT_AND_RUN=1 "$image" --install >"$tmp/out" 2>"$tmp/err"; }
    stage=install
    if [ "$animate" -eq 1 ]; then
        rolling "" 0 "installing..." install_image
        status=$?
        ride "$track" "done"
    else
        say "Installing..."
        install_image
        status=$?
    fi
    stage=done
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
        say "Velorbit $version is installed."
    fi
    command="velorbit"
    case ":$PATH:" in
        *":$HOME/.local/bin:"*) ;;
        *) command="$HOME/.local/bin/velorbit" ;; # until the next login puts it on the PATH
    esac
    desktop="$(desktop_dir)"
    say ""
    say "  Start:      the Velorbit icon in your applications menu or dock$([ -n "$desktop" ] && [ -e "$desktop/Velorbit.desktop" ] && printf ', or on your desktop'),"
    say "              or run: $command"
    say "  Installed:  $HOME/Applications/Velorbit.AppImage"
    say "  Your data:  ${XDG_DATA_HOME:-$HOME/.local/share}/velorbit (rides, courses, settings)"
    say "  Updates:    install themselves in the background (Settings → About)"
    say "  Uninstall:  Settings → About → Uninstall Velorbit…, or run: $command --uninstall"
    say "              (add --remove-data to delete your rides, courses and settings too)"
    if ! command -v fusermount3 >/dev/null 2>&1 && ! command -v fusermount >/dev/null 2>&1; then
        say "FUSE is not installed, so Velorbit unpacks itself at each start, which is slower."
        say "Ubuntu/Debian: sudo apt install fuse3"
    fi
}

main "$@"
