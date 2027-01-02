#!/usr/bin/env sh
# Called only after the commit's checks and every platform build succeed; creates the tag
# RELEASE_TAG on RELEASE_COMMIT with the release.
set -eu

: "${RELEASE_TAG:?Set RELEASE_TAG to the release's tag, v<version>}"
: "${GH_REPO:?Set GH_REPO to the release repository}"
: "${RELEASE_COMMIT:?Set RELEASE_COMMIT to the commit that was built}"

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
# The Android app, once releases carry it (R360): ANDROID_RELEASE=true when Velorbit's release key
# is registered. Then it is required like every other build.
android=false
if [ "${ANDROID_RELEASE:-}" = true ]; then
    android=true
    built="$built
    Velorbit android-arm64.apk"
fi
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

# The release body: the version's highlights if it has any, one row per package, the guide as
# of this release (R391), then GitHub's generated list of changes. Highlights (docs/releases/<version>.md) show what riders notice;
# their pictures name {{repo}} and {{commit}}, so they link to the files as released.
base="https://github.com/$GH_REPO/releases/download/$RELEASE_TAG"
: >dist/release-notes.md
highlights="docs/releases/$version.md"
if [ -f "$highlights" ]; then
    sed -e "s#{{repo}}#$GH_REPO#g" -e "s#{{commit}}#$RELEASE_COMMIT#g" \
        -e "s#{{version}}#$version#g" "$highlights" >dist/release-notes.md
    printf '\n' >>dist/release-notes.md
fi
cat >>dist/release-notes.md <<EOF_NOTES
## Packages

| System | File | Install |
|---|---|---|
| Windows 10/11 x86-64 | [Velorbit-$version-windows-x86_64.msi]($base/Velorbit-$version-windows-x86_64.msi) | Run the MSI. Unsigned: SmartScreen → **More info → Run anyway**. |
| macOS 11+ (arm64, x86-64) | [Velorbit-$version-macos-universal.dmg]($base/Velorbit-$version-macos-universal.dmg) | Copy to Applications. Unsigned: **System Settings → Privacy & Security → Open Anyway**. |
| Linux x86-64 | [Velorbit-$version-linux-x86_64.AppImage]($base/Velorbit-$version-linux-x86_64.AppImage) | \`chmod +x\`, run, choose **Install**. Or: \`curl -fsSL https://hanlexon.github.io/velorbit/install.sh \| sh\` |
| Linux arm64 | [Velorbit-$version-linux-arm64.AppImage]($base/Velorbit-$version-linux-arm64.AppImage) | As x86-64. |
EOF_NOTES
if [ "$android" = true ]; then
    cat >>dist/release-notes.md <<EOF_NOTES
| Android 10+ tablet (arm64) | [Velorbit-$version-android-arm64.apk]($base/Velorbit-$version-android-arm64.apk) | Open it on the tablet and allow the install. A development build installed from CI must be uninstalled first: copy its rides off. |
EOF_NOTES
fi
cat >>dist/release-notes.md <<EOF_NOTES

\`SHA256SUMS.txt\`: checksums of all files. \`orqwa-cli-*\`: command-line tool for trainer diagnostics.
Existing installs update in place (Windows, Linux, Android) or link here (macOS); user data is kept.

How to install, ride and set it up: [the guide to velo^orbit $version](https://github.com/$GH_REPO/blob/$RELEASE_TAG/docs/guide/README.md).

EOF_NOTES

if draft="$(gh release view "$RELEASE_TAG" --json isDraft --jq .isDraft)"; then
    if [ "$draft" = false ]; then
        echo "Release $RELEASE_TAG is already published; keeping its assets."
        exit 0
    fi
    # A draft left by an earlier run: its tag, made on publication, goes on this run's commit.
    gh release edit "$RELEASE_TAG" --target "$RELEASE_COMMIT"
else
    gh release create "$RELEASE_TAG" --target "$RELEASE_COMMIT" --generate-notes --draft \
        --notes-file dist/release-notes.md --title "Velorbit $version"
fi

# Upload failures leave a draft. Rerunning the failed job completes that same draft.
gh release upload "$RELEASE_TAG" "$@" --clobber
gh release edit "$RELEASE_TAG" --draft=false
