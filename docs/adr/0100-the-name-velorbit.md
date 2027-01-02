# ADR 0100 — The name Velorbit

- Status: accepted
- Date: 2026-12-07

Velorbit numbers its own ADRs from 100, so that upstream ORQWA's never collide with them.

## Context

Velorbit is a fork of ORQWA 0.7.0 with features of its own (Ride with GPS routes, connected
apps, the Zwift Ride). It is released on its own, so it needs a name, logo and identity that
riders can tell from ORQWA's, while still opening every course and world ORQWA makes, and while
upstream changes keep merging cleanly.

## Decision

The app is **Velorbit**, velo and orbit (R338):

- **Spelling.** Velorbit, capital V, wherever a name shows or names a product file: the window,
  About, docs, `Velorbit.exe`, `Velorbit.app`, `Velorbit-<version>-<platform>` release files.
- **Code keeps ORQWA's names.** The crates `orqwa-*`, `OrqwaApp`, `ORQWA_*` variables and the
  translation template `orqwa.pot` stay, so upstream changes merge without renames.
- **Formats keep ORQWA's names.** `.oqc` courses, `.oqx` worlds, "ORQWA courses" and "ORQWA
  worlds" in file dialogs, and the glTF extras (`ORQWA_section`, …) are ORQWA's formats, which
  Velorbit reads and writes unchanged (CLAUDE.md, ADR 0042).
- **Brand.** `scripts/brand/velorbit.py` draws everything from one geometry: the wordmark, with
  the two "o"s a bicycle's wheels and its frame in the app's blue; the mark, that bicycle on a
  rounded tile (`app/icon.svg`); the mark without a tile for the app; and the loading spinner's
  drawing in `app/ui/logo_spinner.gd`, whose spokes turn. The boot splash is rendered from the
  wordmark (`scripts/render-splash.sh`). ORQWA's brand files are removed.
- **Repository.** `hanlexon/velorbit` on GitHub: the update check, the source offered under the
  GPL, and the address in the user agent servers see.
- **Riders' data.** `Velorbit` on macOS and Windows and `velorbit` on Linux; the cache folder is
  `velorbit`. New ride files are `velorbit-<date>-<time>.fit`. Apart from ORQWA's folders, so
  the two apps run side by side; nothing is migrated: no Velorbit was released before, and builds from
  before the rename kept their data in the same folders as ORQWA itself, so copying them would
  bring ORQWA's rides and accounts into Velorbit.
- **Identifiers.** The macOS bundle and the Android package are `io.github.yumima.velorbit`,
  and Velorbit's folder in Android's shared storage is `Velorbit`. The Windows installer has an
  UpgradeCode of its own, never to change. CI still builds the APK, but releases leave it out
  until Android is a Velorbit target with a release key of its own.
  (Amended 2026-12-07, R351: Velorbit has no Android app at all; CI builds no APK. See
  ADR 0024's last amendment.) (Amended again 2026-12-07, R360: Android is back; full CI runs
  build a development APK, and releases leave it out until Velorbit's release key is registered
  with Google's developer verification.)
- **Help links.** Group rides' help links and the README send riders to ORQWA's wiki for what
  Velorbit inherits unchanged; Velorbit has no wiki of its own yet.
- **Credit.** About says Velorbit is built from ORQWA, with ORQWA's source address.

## Consequences

- Riders can tell the two apps apart and keep both.
- Upstream changes merge with few conflicts; user-facing strings that name the app conflict, and
  are resolved to Velorbit.
- Velorbit's release files differ in name from ORQWA's, so neither app's updater picks up the
  other's releases.

## Amendment 2026-12-13: the guides live in the repository

Help links no longer go to ORQWA's wiki: Velorbit's own guides are in `docs/guide/`
([ADR 0108](0108-guides-in-the-repository.md)), written with the brand name velo^orbit, and say
what comes from ORQWA without change.

## Amendment 2026-12-18: group rides are velo^orbit's own

Group codes and connections no longer use ORQWA's names (R420). Invitations and replies begin with
`velorbit:`, the QUIC connections name `velorbit-group/<n>`, the pinned certificate's name is
`velorbit` and planned handovers sign under `velorbit planned handover v1`. The two apps' group
protocols have drifted apart since the fork, so a mixed group could pass the handshake and then
fail. Now each app refuses the other's codes before connecting, and each app's connections are
refused by the other during the handshake. Crate and type names stay ORQWA's, as decided above.
Group rides never contacted ORQWA's servers: the only outside servers are the STUN address lookups.

## Amendment 2026-12-18: velo^orbit in the app, velorbit for programs

Riders now read **velo^orbit** wherever the app names itself (R421), as the guides already did.
The `^` stays out of every name a program or file system reads, where it would need escaping
(URLs, Windows `cmd`, shells) or is not allowed (bundle and package identifiers):

- **Unchanged `Velorbit`:** the data folders, release file names, the Windows installer and
  registry key, the AppImage and its desktop file name, `StartupWMClass`, the user agent, the
  FIT `product_name`, the course `generator` and the log line prefix.
- **`velorbit`:** the Android log tag, exported workouts' `<author>`, group codes (R420) and the
  developer variables, now `VELORBIT_*` (formerly `ORQWA_*`).
- **ORQWA's still:** crate and type names, `.oqc`/`.oqx` and their "ORQWA courses/worlds"
  labels, world signatures, the GPX written inside courses (which keys a course, so it must not
  change), activity `external_id`s (which uploads match on) and the built-in workouts' author.
