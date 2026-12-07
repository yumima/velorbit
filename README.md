<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/velorbit-wordmark-dark.svg">
    <img src="docs/brand/velorbit-wordmark-light.svg" alt="Velorbit" height="64">
  </picture>
</h1>

Velorbit is an indoor cycling app for Bluetooth smart trainers. It turns a route (a Ride with
GPS link, or a GPX, TCX or FIT file) into a 3D world built from OpenStreetMap and terrain data,
sends the road's gradient to the trainer, records the ride as a FIT file and, once Strava is
connected, uploads it there. It runs entirely on the local machine: no Velorbit account or
server.

<p>
  <a href="https://yumima.github.io/velorbit/#twann-chasseral-climb"><img src="docs/images/readme/twann-chasseral-climb.jpg" alt="A rider climbing from Twann above Lake Biel towards the Chasseral, with power, speed, map and elevation profile on screen" width="100%"></a>
</p>
<p>
  <a href="https://yumima.github.io/velorbit/#chasseral-drone-evening"><img src="docs/images/readme/chasseral-drone-evening.jpg" alt="Drone view of the road over the Chasseral's high pastures at sunset" width="49%"></a>
  <a href="https://yumima.github.io/velorbit/#page-mill-climb"><img src="docs/images/readme/page-mill-climb.jpg" alt="A rider climbing Page Mill Road between oaks in the Santa Cruz Mountains" width="49%"></a>
</p>

<sub>Twann to the Chasseral, Switzerland, and Page Mill Road, California (a public Ride with GPS
route opened from its link), rendered from OpenStreetMap and terrain data. Click a picture to
see it large.</sub>

> [!NOTE]
> Written by AI. Free to use, at your own risk.

## Features

- **Trainers and sensors (Bluetooth LE):** FTMS and Tacx FE-C trainers (target trainers: Wahoo
  KICKR CORE 2, Elite Suito-T); heart-rate, power-meter and cadence sensors over their standard
  GATT profiles. **Devices** scans when opened and lists each device with its kind, signal and
  state; one button connects it, switches to it from another of its kind, disconnects it, or
  tries again.
- **Shifters:** Zwift Ride smart frame controllers, Zwift Click and Click v2, Shimano Di2
  (D-Fly), the keyboard, or a phone over the local network. Buttons are assignable.
- **Resistance:** slope simulation from the route's gradient, scaled by a trainer difficulty
  setting; speed follows the real gradient. 24 virtual gears over standard FTMS for a single
  Zwift Cog.
- **Routes:** a Ride with GPS route link (public routes need no account); a connected Ride with
  GPS account's routes and collections; GPX, TCX and FIT files by import or drag and drop.
  Missing or noisy elevation is replaced from a terrain model.
- **3D world:** terrain, roads, buildings and vegetation from OpenStreetMap and Mapterhorn
  terrain, with time of day, weather and seasons; first-person, chase and drone cameras.
- **Recording:** one FIT record per second with time, position, altitude, grade, distance, speed,
  power, cadence and heart rate.
- **Uploads:** Strava, Ride with GPS and intervals.icu, each with the rider's own account or API
  keys; failed uploads are retried.
- **Also:** structured workouts and FTP tests, video rides, ghosts and pacers, peer-to-peer group
  rides with voice chat, ride history and training analysis.

## Architecture

| Part | Technology |
|---|---|
| Core: physics, devices, routes, world generation, storage, uploads (`core/`) | Rust, tokio |
| App: presentation only (`app/`) | Godot 4.7, GDScript, bound to the core through GDExtension |
| Data | TOML settings, JSON metadata, FIT rides, local files only |

Details: [docs/development.md](docs/development.md), [docs/adr/](docs/adr/).

## Status

| Item | Status |
|---|---|
| Windows (x86-64), macOS (universal: Apple silicon and Intel), Linux (x86-64, arm64) packages | Built by CI for each release |
| KICKR CORE 2 and Elite Suito-T with Zwift Cog | Not yet ridden on the hardware |
| Zwift Ride smart frame controllers | From community protocol notes; not yet ridden on the hardware |
| Whole-route overview camera | Planned |
| Signed installers | Planned |

## Install

Packages are on the [latest release](https://github.com/yumima/velorbit/releases/latest).
Requirements: Bluetooth LE, a GPU with Vulkan or Metal, about 3 GB of disk, and internet access
while a new route is prepared.

| System | Package | Install |
|---|---|---|
| Windows 10 or 11 (x86-64) | `Velorbit-<version>-windows-x86_64.msi` | Open it. SmartScreen: **More info → Run anyway**. |
| macOS 11 or later (Apple silicon or Intel) | `Velorbit-<version>-macos-universal.dmg` | Drag Velorbit to Applications. First start: **System Settings → Privacy & Security → Open Anyway**. |
| Linux (x86-64, arm64) | `Velorbit-<version>-linux-<arch>.AppImage` | Allow it to run as a program, open it and choose **Install**. No root. |

On Linux, a terminal can do the same:

```sh
curl -fsSL https://yumima.github.io/velorbit/install.sh | sh
```

Installed on Linux, Velorbit lives in `~/Applications/Velorbit.AppImage`, with a menu entry, a
dock icon on GNOME and a `velorbit` command. Without FUSE (`fuse3`), it unpacks itself at each
start, which is slower.

To uninstall: **Settings → About → Uninstall Velorbit…**, which asks whether your rides go too.
Installed apps (Windows), the Trash (macOS) and `velorbit --uninstall [--remove-data]` (Linux)
work as well.

The packages are not signed yet, hence the Windows and macOS prompts. Windows and Linux builds
keep themselves up to date: a new version downloads in the background and opens the next time
you start Velorbit (on Windows it installs as you quit). Turn this off under **Settings → About
→ Install updates automatically**. macOS opens the release page.

| Data | Windows | macOS | Linux |
|---|---|---|---|
| Rides, courses, settings | `%APPDATA%\Velorbit` | `~/Library/Application Support/Velorbit` | `~/.local/share/velorbit` |
| Built worlds, map downloads | `%LOCALAPPDATA%\velorbit` | `~/Library/Caches/velorbit` | `~/.cache/velorbit` |
| Logs, shader cache | `%APPDATA%\Godot\app_userdata\Velorbit` | `~/Library/Application Support/Godot/app_userdata/Velorbit` | `~/.local/share/godot/app_userdata/Velorbit` |

Updating keeps these folders; uninstalling keeps them unless you ask otherwise.

### Build from source (Linux)

Tested on Ubuntu 26.04 (x86-64).

```sh
git clone https://github.com/yumima/velorbit.git
cd velorbit
scripts/velorbit.sh setup   # once: system packages (sudo), Rust, FFmpeg, Godot under ~/.local
scripts/velorbit.sh build
scripts/velorbit.sh start
```

`scripts/velorbit.sh scan` lists nearby Bluetooth devices; `scripts/velorbit.sh gears` checks a
trainer's virtual gears while pedalling steadily.

## First ride

1. Wake the trainer and close other apps connected to it (most trainers accept one Bluetooth
   connection).
2. **Devices:** connect the trainer and any sensors.
3. **Profile:** for a single cog, set the drivetrain to **Single cog: virtual gears**.
4. **Courses → Ride with GPS:** paste a route link; or **Import** a route file.
5. Riding: **↑ / ↓** shift; the camera button or Shift + arrows change the camera.

Report problems as a [GitHub issue](https://github.com/yumima/velorbit/issues) with the trainer
model. The usage guide for features shared with ORQWA is ORQWA's
[wiki](https://github.com/ORQWA/ORQWA/wiki).

## Network access

Riding, devices, workouts, history and analysis work offline. Map and terrain requests reveal a
route's area.

| Server | Used for |
|---|---|
| `tiles.openfreemap.org` | Maps, when a route is prepared |
| `tiles.mapterhorn.com`, `s3.amazonaws.com` | Terrain heights, when a route is prepared |
| `ridewithgps.com` | A pasted route link; sign-in, routes and uploads once connected |
| `www.strava.com` | Sign-in and uploads, once connected |
| `intervals.icu` | Uploads and planned workouts, once connected |
| `download.geofabrik.de` | Map regions added under **Settings → Courses** |
| `api.github.com`, `github.com`, `release-assets.githubusercontent.com` | Update check at start and every 6 hours (can be turned off under **Settings → About**) and downloads |
| `stun.l.google.com:19302`, `stun.cloudflare.com:3478` (UDP), other riders' addresses | Group rides and voice chat |

The Strava sign-in receives the browser's reply on `127.0.0.1`. The phone remote listens on the
local network, port 8571.

## Development

Native builds use `scripts/velorbit.sh`; the full check suite runs in the dev container
(`scripts/dev.sh scripts/check.sh`, needs Docker). Conventions: [CLAUDE.md](CLAUDE.md).
Contributions: [CONTRIBUTING.md](CONTRIBUTING.md); pull requests need the [CLA](CLA.md), a
Copilot review and the maintainer's approval.

## Licence and origin

Velorbit is free software under the [GNU General Public License, version 3 or later](LICENSE)
(GPL-3.0-or-later).

Velorbit started from the source of [ORQWA](https://github.com/ORQWA/ORQWA), an open-source
indoor cycling app under the same licence, and builds on its trainer connection, physics and 3D
world; ORQWA's history and contributors are in its own repository. See [NOTICE](NOTICE).
Velorbit keeps its data apart from ORQWA's, so both can be installed side by side, and opens the
courses and worlds ORQWA makes.

Third-party assets and data: [docs/CREDITS.md](docs/CREDITS.md).

Velorbit is an independent project, not affiliated with or endorsed by ORQWA, Ride with GPS,
Strava, Zwift, Wahoo, Elite, Shimano, Tacx or any other company or product named here. Names and trademarks belong to
their owners.
