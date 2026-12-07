#!/usr/bin/env sh
# Called only after the tagged commit's checks and every platform build succeed.
set -eu

: "${RELEASE_TAG:?Set RELEASE_TAG to an existing tag}"
: "${GH_REPO:?Set GH_REPO to the release repository}"

# The builds, as the app's name and the platform, each published with the version between them
# (Velorbit-0.5.2-windows-x86_64.msi), so downloads of different releases stay apart (#322).
built="
    Velorbit windows-x86_64.msi
    Velorbit macos-universal.dmg
    Velorbit linux-x86_64.AppImage
    Velorbit linux-arm64.AppImage
    orqwa-cli windows-x86_64.zip
    orqwa-cli macos-universal.tar.gz
    orqwa-cli linux-x86_64.tar.gz
    orqwa-cli linux-arm64.tar.gz
"
version="${RELEASE_TAG##*/}"
version="${version#v}"

# A missing upload must not turn a successful build into an incomplete release.
while read -r app platform; do
    [ -n "$app" ] || continue
    if [ ! -s "dist/$app-$platform" ]; then
        echo "Missing or empty release asset: dist/$app-$platform" >&2
        exit 1
    fi
done <<EOF_BUILT
$built
EOF_BUILT

set --
while read -r app platform; do
    [ -n "$app" ] || continue
    cp "dist/$app-$platform" "dist/$app-$version-$platform"
    set -- "$@" "dist/$app-$version-$platform"
done <<EOF_BUILT
$built
EOF_BUILT

# The checksums the Linux one-line installer checks its download against (R343).
(cd dist && for file in "$@"; do sha256sum "${file#dist/}"; done) >dist/SHA256SUMS.txt
set -- "$@" dist/SHA256SUMS.txt

# What riders read first: which file is theirs. GitHub's list of changes follows.
base="https://github.com/$GH_REPO/releases/download/$RELEASE_TAG"
cat >dist/release-notes.md <<EOF_NOTES
## Download

| Computer | Download | Then |
|---|---|---|
| Windows 10 or 11 | [Velorbit-$version-windows-x86_64.msi]($base/Velorbit-$version-windows-x86_64.msi) | Open it. If Windows says it protected your PC: **More info → Run anyway**. |
| Mac (Apple silicon or Intel) | [Velorbit-$version-macos-universal.dmg]($base/Velorbit-$version-macos-universal.dmg) | Open it and drag Velorbit to Applications. The first time: **System Settings → Privacy & Security → Open Anyway**. |
| Linux (most PCs) | [Velorbit-$version-linux-x86_64.AppImage]($base/Velorbit-$version-linux-x86_64.AppImage) | Allow it to run as a program (file properties, or \`chmod +x\`), open it, choose **Install**. Or in a terminal: \`curl -fsSL https://yumima.github.io/velorbit/install.sh \| sh\` |
| Linux on ARM | [Velorbit-$version-linux-arm64.AppImage]($base/Velorbit-$version-linux-arm64.AppImage) | As above. |

Already have Velorbit? It updates itself when you agree (on a Mac it opens this page). Your rides and settings stay.
The \`orqwa-cli\` files are a command-line tool for testing trainers; most riders don't need them.

EOF_NOTES

if draft="$(gh release view "$RELEASE_TAG" --json isDraft --jq .isDraft)"; then
    if [ "$draft" = false ]; then
        echo "Release $RELEASE_TAG is already published; keeping its assets."
        exit 0
    fi
else
    gh release create "$RELEASE_TAG" --verify-tag --generate-notes --draft \
        --notes-file dist/release-notes.md --title "Velorbit $version"
fi

# Upload failures leave a draft. Rerunning the failed job completes that same draft.
gh release upload "$RELEASE_TAG" "$@" --clobber
gh release edit "$RELEASE_TAG" --draft=false
