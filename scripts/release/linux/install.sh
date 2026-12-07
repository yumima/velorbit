#!/bin/sh
# Installs Velorbit for you from the folder this script came in, with a menu entry, its icon and
# the command `velorbit`; nothing outside your home folder changes and no password is asked.
# Velorbit then updates itself in place (R268).
#
#   ./install.sh                         install, or reinstall over an installed Velorbit
#   ~/.local/opt/Velorbit/install.sh --uninstall
#                                        remove it again; your rides and settings stay
#   ~/.local/opt/Velorbit/install.sh --uninstall --remove-data
#                                        remove them too
set -eu

id=io.github.yumima.velorbit
data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
dest="$HOME/.local/opt/Velorbit"
bin="$HOME/.local/bin"
desktop="$data_home/applications/$id.desktop"
icon="$data_home/icons/hicolor/scalable/apps/$id.svg"
data="$data_home/velorbit"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/velorbit"
# Godot's own folder for the app: its log files and shader caches.
engine="$data_home/godot/app_userdata/Velorbit"
here="$(cd "$(dirname "$0")" && pwd)"
# Where an install put the menu entry and the rest, for an uninstall run with other XDG folders.
record="$dest/.installed"

refresh() {
    # The desktop notices new entries by itself too; this only makes it immediate. No icon cache
    # is written into the rider's own icon folder: other apps' icons there would go stale.
    update-desktop-database -q "$(dirname "$desktop")" 2>/dev/null || true
}

# Whether `path` is the command link an install made: one into the installed folder.
ours() {
    [ -L "$1" ] && case "$(readlink "$1")" in "$dest"/*) true ;; *) false ;; esac
}

uninstall() {
    remove_data="$1"
    if [ -f "$record" ]; then
        while IFS='=' read -r key value; do
            case "$key" in
                desktop) desktop="$value" ;;
                icon) icon="$value" ;;
                data) data="$value" ;;
                cache) cache="$value" ;;
                engine) engine="$value" ;;
            esac
        done <"$record"
    fi
    rm -rf "$dest" "$dest.new" "$HOME/.local/opt/.Velorbit-update" "$HOME/.local/opt/.Velorbit-old"
    rm -f "$desktop" "$icon"
    if ours "$bin/velorbit"; then
        rm -f "$bin/velorbit"
    fi
    refresh
    if [ "$remove_data" = yes ]; then
        rm -rf "$data" "$cache" "$engine"
        echo "Velorbit is uninstalled, with your rides, courses and settings."
    else
        echo "Velorbit is uninstalled. Your rides, courses and settings are still in $data;"
        echo "delete that folder, $cache and $engine to remove them too."
    fi
}

case "${1:-}" in
    --uninstall)
        case "${2:-}" in
            --remove-data) uninstall yes ;;
            "") uninstall no ;;
            *) echo "Unknown option: $2" >&2; exit 2 ;;
        esac
        exit 0
        ;;
    "") ;;
    -h | --help)
        sed -n '2,/^[^#]/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'
        exit 0
        ;;
    *) echo "Unknown option: $1 (try --help)" >&2; exit 2 ;;
esac

program=""
for candidate in "$here"/Velorbit.*; do
    case "$candidate" in
        *.x86_64 | *.arm64) program="$(basename "$candidate")" ;;
    esac
done
if [ -z "$program" ] || [ ! -f "$here/liborqwa_gd.so" ]; then
    echo "Run this script from the unpacked Velorbit folder." >&2
    exit 1
fi
case "$(uname -m)" in
    x86_64 | amd64) machine=x86_64 ;;
    aarch64 | arm64) machine=arm64 ;;
    *) machine="$(uname -m)" ;;
esac
if [ "$program" != "Velorbit.$machine" ]; then
    echo "This is Velorbit for ${program#Velorbit.}; this computer needs the $machine download." >&2
    exit 1
fi

if [ "$here" != "$dest" ]; then
    # Copied beside the old one first, so a failed copy leaves the installed Velorbit working.
    mkdir -p "$(dirname "$dest")"
    rm -rf "$dest.new"
    cp -R "$here" "$dest.new"
    rm -rf "$dest"
    mv "$dest.new" "$dest"
fi

mkdir -p "$(dirname "$desktop")" "$(dirname "$icon")" "$bin"
cp "$dest/velorbit.svg" "$icon"
# Exec is a string value, unescaped before its quoting: a quoted ", `, $ or \ takes a backslash
# that must itself be escaped, so \ is written as four backslashes; % is written as %%.
exec_path="$(printf '%s' "$dest/$program" \
    | sed -e 's/\\/\\\\\\\\/g' -e 's/["`$]/\\\\&/g' -e 's/%/%%/g')"
cat >"$desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Velorbit
GenericName=Indoor cycling
Comment=Ride real routes on your smart trainer
Exec="$exec_path"
Icon=$id
Terminal=false
Categories=Game;SportsGame;
Keywords=cycling;bike;trainer;zwift;ride;workout;
StartupNotify=true
StartupWMClass=Velorbit
DESKTOP
printf '%s\n' "desktop=$desktop" "icon=$icon" "data=$data" "cache=$cache" "engine=$engine" \
    >"$record"
if [ -e "$bin/velorbit" ] && ! ours "$bin/velorbit"; then
    echo "Left $bin/velorbit as it is: it is not Velorbit's. Start Velorbit from the menu."
else
    ln -sfn "$dest/$program" "$bin/velorbit"
fi
refresh

echo "Velorbit is installed: find it in your applications menu, or run velorbit."
case ":$PATH:" in
    *":$bin:"*) ;;
    *) echo "($bin is not on your PATH, so the velorbit command needs its full path there.)" ;;
esac
echo "To remove it: $dest/install.sh --uninstall"
