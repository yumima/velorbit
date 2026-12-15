<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/velorbit-wordmark-dark.svg">
    <img src="docs/brand/velorbit-wordmark-light.svg" alt="Velorbit" height="64">
  </picture>
</h1>

Indoor cycling application for Bluetooth LE smart trainers. Converts a route (Ride with GPS
link, GPX, TCX or FIT) into a 3D scene from OpenStreetMap and terrain data, sends the route
gradient to the trainer and records the ride as FIT. Runs locally; no account or server.
Windows, macOS, Linux. GPL-3.0-or-later.

<p>
  <img src="docs/images/readme/twann-chasseral-climb.jpg" alt="Climb from Twann towards the Chasseral, with power, speed, map and elevation profile on screen" width="100%">
</p>

## Features

| Area | Support |
|---|---|
| Trainers | FTMS, Tacx FE-C over BLE. Gradient simulation for your weight and gear, set up once per trainer for every rider; speed from cadence and gear, checked against the trainer's power. On a single cog (Zwift Cog), virtual gears shift through your bike's own chainrings and cassette. |
| Bikes | Several per rider, each drawn in its colour: type, weight, tyres, riding position, chainrings and cassette set how it rides and shifts. |
| Sensors | Heart rate, cycling power, speed and cadence (standard GATT profiles). |
| Shift inputs | Zwift Ride, Zwift Click and Click v2, Shimano Di2 (D-Fly), keyboard, phone on the local network. |
| Routes | Ride with GPS links (public routes without account), Ride with GPS account routes and collections, GPX/TCX/FIT files. Elevation corrected from a terrain model. |
| Route library | Public catalogue beside the rider's own routes. Search by name, place, creator; filter by length, climbing, terrain, country; group by collection, such as a trip's rides. Updated daily; submissions reviewed via GitHub. |
| 3D scene | Terrain, roads, buildings, vegetation from OpenStreetMap and Mapterhorn. Time of day, weather, seasons. First-person, chase, drone cameras. |
| Recording | FIT at 1 Hz: position, altitude, grade, distance, speed, power, cadence, heart rate. Two pictures per ride to post with it: a shot of the 3D world from the top of the route's biggest climb, and a summary card with the map, figures and profile. |
| Uploads | Ride with GPS, intervals.icu, Strava with the rider's own credentials, retried on failure. Strava without a subscription: Upload to Strava saves the ride and opens Strava's upload page with its path ready to paste. |
| Other | Structured workouts, FTP tests, video rides, ghosts, pacers, peer-to-peer group rides with voice, ride history and analysis. Dark or light appearance. |

## Architecture

| Part | Technology |
|---|---|
| Core (`core/`): physics, devices, routes, world generation, storage, uploads | Rust, tokio |
| App (`app/`): presentation only | Godot 4.7, GDScript, GDExtension |
| Data | TOML settings, JSON metadata, FIT activities, local files |

Details: [docs/development.md](docs/development.md), [docs/adr/](docs/adr/).

## Status

| Item | Status |
|---|---|
| Windows x86-64, macOS universal, Linux x86-64 and arm64 packages | Built by CI per release |
| KICKR CORE 2, Elite Suito-T with Zwift Cog | Not yet tested on hardware |
| Zwift Ride controllers | Implemented from community protocol notes; not yet tested on hardware |
| Code signing | Not implemented |

## Install

Packages: [latest release](https://github.com/yumima/velorbit/releases/latest).
Requirements: Bluetooth LE, Vulkan or Metal GPU, ~3 GB disk, internet access while a new route
is prepared.

| System | Package | Install |
|---|---|---|
| Windows 10/11 x86-64 | `Velorbit-<version>-windows-x86_64.msi` | Run it. Unsigned: SmartScreen → **More info → Run anyway**. |
| macOS 11+ (arm64, x86-64) | `Velorbit-<version>-macos-universal.dmg` | Copy to Applications. Unsigned: **System Settings → Privacy & Security → Open Anyway**. Intel Macs without an AMD graphics card draw a slightly plainer 3D world, on OpenGL. |
| Linux x86-64, arm64 | `Velorbit-<version>-linux-<arch>.AppImage` | `chmod +x`, run, choose **Install**. No root. |
| Android 10+ 64-bit tablet (phones run it at the Low preset) | `Velorbit-<version>-android-arm64.apk` | Open it on the device, allow your browser or Files to **install unknown apps**, then **Install**. If Play Protect asks: **More details → Install anyway**. |

Linux, scripted:

```sh
curl -fsSL https://yumima.github.io/velorbit/install.sh | sh
```

Installs to `~/Applications/Velorbit.AppImage` with a menu entry, a desktop shortcut, a dock
favourite (GNOME) and a `velorbit` command, then prints how to start and uninstall it.
Without FUSE (`fuse3`) the AppImage extracts itself on each start.

Android: in the few countries where Google already enforces developer verification (2027
everywhere), Velorbit installs only on devices its developer has authorised; ask on the
[issues](https://github.com/yumima/velorbit/issues) page. Elsewhere it installs on any device.

Updates: Windows and Linux install new releases in the background, effective on next start
(Windows: on quit); off under **Settings → About → Install updates automatically**. Android
downloads the new APK; allow Velorbit to **install unknown apps** the first time, and Android
installs it and closes Velorbit: open it again. macOS links to the release.

Uninstall: **Settings → About → Uninstall Velorbit…**, the OS uninstaller, or
`velorbit --uninstall [--remove-data]` (Linux). User data is kept unless removal is selected.
On Android, uninstalling deletes the data folder too: copy the rides off first.

| Data | Windows | macOS | Linux | Android |
|---|---|---|---|---|
| Rides, courses, settings | `%APPDATA%\Velorbit` | `~/Library/Application Support/Velorbit` | `~/.local/share/velorbit` | `Android/media/io.github.yumima.velorbit/Velorbit` |
| Generated worlds, map downloads | `%LOCALAPPDATA%\velorbit` | `~/Library/Caches/velorbit` | `~/.cache/velorbit` | the app's private cache |
| Devices, uploads and other core messages (`velorbit.log`, the last run's `velorbit.log.1`): attach to bug reports | `%LOCALAPPDATA%\velorbit` | `~/Library/Caches/velorbit` | `~/.cache/velorbit` | the app's private cache; `adb logcat -s ORQWA` |
| Logs, shader cache | `%APPDATA%\Godot\app_userdata\Velorbit` | `~/Library/Application Support/Godot/app_userdata/Velorbit` | `~/.local/share/godot/app_userdata/Velorbit` | the app's private folder |

### Build from source (Linux)

Tested on Ubuntu 26.04 x86-64.

```sh
git clone https://github.com/yumima/velorbit.git
cd velorbit
scripts/velorbit.sh setup   # once: system packages (sudo), Rust, FFmpeg, Godot under ~/.local
scripts/velorbit.sh build
scripts/velorbit.sh start
```

`scripts/velorbit.sh scan` lists BLE devices; `scripts/velorbit.sh gears` tests a trainer's
virtual gears.

## Quick start

1. Disconnect the trainer from other apps (most accept one BLE connection).
2. **Devices:** connect trainer and sensors.
3. **Profile:** single cog → drivetrain **Single cog: virtual gears**.
4. **Courses:** paste a Ride with GPS link, **Import** a file, or **Public library → Add to My
   routes**.
5. While riding: **↑ / ↓** shift; Shift + arrows or the camera button change camera. On a single
   cog the figures end with your gear: a cassette with your cog lit, the gear (19 / 24) and how
   many are left harder and easier; it flashes the end you press against at the hardest or
   easiest gear.
6. Music from a shifter button or the phone remote: on Linux install `playerctl`
   (`sudo apt install playerctl`) and play something in Spotify, a browser or any media player;
   on macOS it controls Spotify, else Apple Music.

Issues: [GitHub](https://github.com/yumima/velorbit/issues); include the trainer model. Usage
guide: [docs/guide](docs/guide/README.md), also linked from each release.

## Network access

Riding, devices, workouts, history and analysis work offline. Map and terrain requests reveal a
route's area.

| Host | Purpose |
|---|---|
| `tiles.openfreemap.org` | Map tiles, when a route is prepared |
| `tiles.mapterhorn.com`, `s3.amazonaws.com` | Terrain tiles, when a route is prepared |
| `ridewithgps.com` | Pasted route links and library routes added to My routes; sign-in, routes and uploads once connected |
| `www.strava.com` | Sign-in and uploads, once connected; its upload page opens in the browser for Upload to Strava |
| `intervals.icu` | Uploads and planned workouts, once connected |
| `download.geofabrik.de` | Map regions added under **Settings → Courses** |
| `api.github.com`, `github.com`, `release-assets.githubusercontent.com` | Update check at start and every 6 h (**Settings → About**), downloads |
| `raw.githubusercontent.com` | Route library catalogue, at most daily, after the library is first opened |
| `stun.l.google.com:19302`, `stun.cloudflare.com:3478` (UDP), peer addresses | Group rides and voice |

Local listeners: `127.0.0.1` (Strava OAuth callback), port 8571 on the LAN (phone remote).

## Development

Native builds: `scripts/velorbit.sh`. Full checks in the dev container:
`scripts/dev.sh scripts/check.sh` (Docker). Conventions: [CLAUDE.md](CLAUDE.md).
Contributions: [CONTRIBUTING.md](CONTRIBUTING.md); PRs require the [CLA](CLA.md), a Copilot
review and maintainer approval.

## Licence and origin

[GPL-3.0-or-later](LICENSE). Derived from [ORQWA](https://github.com/ORQWA/ORQWA) (same
licence): trainer connection, physics, 3D world. See [NOTICE](NOTICE). Data directories are
separate from ORQWA's; both can be installed side by side, and Velorbit opens ORQWA courses and
worlds. Third-party assets and data: [docs/CREDITS.md](docs/CREDITS.md).

Not affiliated with or endorsed by ORQWA, Ride with GPS, Strava, Zwift, Wahoo, Elite, Shimano,
Tacx or any other company or product named here. Trademarks belong to their owners. Written
with AI assistance; no warranty.
