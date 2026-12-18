# Releasing the Android app (R360)

How Velorbit's releases came to carry an APK that tablets install and update from, and the
owner's steps should the key or the account ever need setting up again. Everything else is already in place: CI builds the APK with Godot's
release export, signs it in `android-sign` (the only job the key reaches, ADR 0024), and
`publish.sh` adds `Velorbit-<version>-android-arm64.apk` to the release, its checksum and a row
in the release notes. The tablet's update check offers a release only when it has that APK.

## Test builds

A full CI run that is not a release (`gh workflow run ci.yml --ref main -f full=true`) builds
`Velorbit-android-arm64.apk`, signed with a development key. Install it with
`adb install -r Velorbit-android-arm64.apk`: installs over `adb` need no developer verification.
Opening the APK on the tablet works as well, though certified devices in regions where Google
enforces verification may ask for its advanced flow.

## Status

Done on 2026-12-09: the key exists outside the repository, both secrets are set, the package is
registered in a **limited distribution** account (free, up to 50 authorised devices; in review),
and `ANDROID_RELEASE` is on. Devices are authorised in the console's **Devices** page: the
console's invite link is opened on the device, which shows an authorisation code to enter back in
the console. Public distribution beyond 50 devices needs a full-distribution account (USD 25) and
the package moved to it.

## Owner steps (done once; kept for setting up again)

1. **Keep the release key safe.** Velorbit's release keystore exists outside the repository
   (ADR 0024). It must hold exactly one signing key. Back it up: every rider's update needs it,
   and Android refuses an update signed with another key.
2. **Verify your identity and register the app** in Google's
   [Android Developer Console](https://developer.android.com/developer-verification), since
   Velorbit is not on Google Play: register the package name `io.github.yumima.velorbit` with the
   release key's certificate. Google asks for an APK signed with that key to prove the link;
   sign one locally with `scripts/sign-android.sh` and `VELORBIT_RELEASE_KEYSTORE` set.
3. **Add two repository secrets** (Settings → Secrets and variables → Actions):
   - `ANDROID_KEYSTORE`: the keystore, base64-encoded (`base64 -w0 release.keystore`);
   - `ANDROID_KEYSTORE_PASSWORD`: its password.
4. **Add a repository variable** `ANDROID_RELEASE` with the value `true` (same page, Variables).
   It turns the APK on in release runs; without the secrets a release then stops with a message
   rather than publishing without the APK. Remove it to release without the APK again.

The next `scripts/release/release.sh <version>` then publishes the APK, and expects it among the
release's files. That first release is also the first run of Godot's *release* export for
Android (test builds use the debug export): if the `android` or `android-sign` job fails, the
other platforms wait. Delete the variable and run the same command again to release without the
APK, then fix the export. Tablets with a
development build installed must uninstall it first (its key differs), which deletes its shared
folder: copy the rides off first.
