<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/velorbit-wordmark-dark.svg">
    <img src="docs/brand/velorbit-wordmark-light.svg" alt="Velorbit" height="64">
  </picture>
</h1>

**Ride real routes on your smart trainer. Everything runs on your own computer: no cloud, no sign-up,
no subscription.**

Velorbit is a free indoor cycling app for smart trainers. Paste a route's link from Ride with GPS, or
open any GPX, TCX or FIT file, and ride it through a 3D world built from real terrain and
OpenStreetMap: climbs get harder on the trainer, descents get easier, and the camera goes from the
rider's own view down on the road to a drone view high above the route.

<p>
  <img src="docs/images/readme/twann-chasseral-climb.jpg" alt="A rider climbing from Twann above Lake Biel towards the Chasseral, with power, speed, map and elevation profile on screen" width="100%">
</p>
<p>
  <img src="docs/images/readme/chasseral-drone-evening.jpg" alt="Drone view of the road over the Chasseral's high pastures at sunset" width="49%">
  <img src="docs/images/readme/chasseral-plateau.jpg" alt="A rider on the open plateau road between farms and pastures" width="49%">
</p>

<sub>Twann to the Chasseral, Switzerland.</sub>

<p>
  <img src="docs/images/readme/page-mill-climb.jpg" alt="A rider climbing Page Mill Road between oaks in the Santa Cruz Mountains" width="49%">
  <img src="docs/images/readme/skyline-drone-evening.jpg" alt="Drone view of a rider descending Skyline Boulevard at dusk, the bay in the haze below" width="49%">
</p>

<sub>Page Mill Road and Skyline Boulevard, California: a public Ride with GPS route, opened from
its link without an account. Every picture is a real route, rendered from OpenStreetMap and
terrain data on an ordinary GPU.</sub>

> [!WARNING]
> **Early development, ridden at your own risk.** Velorbit and the code it started from are largely
> written by AI. It comes with no warranty of any kind and no liability for injury or for damage to your
> trainer, bike or other gear (sections 15 and 16 of the [GPL-3.0](LICENSE)).

## Yours, on your computer

- **No Velorbit account, no cloud, no SaaS.** There is no Velorbit server: the app, the 3D world,
  the physics and your trainer's connection all run on your machine, and work offline once a
  course is built.
- **Your data stays with you.** Rides, courses and settings are files in your own folders
  (FIT for rides). Rides go nowhere else unless you connect an app: the ones you keep then go up
  to it by themselves.
- **Your own accounts, only if you want them.** Strava, Ride with GPS and intervals.icu connect
  with your own account and API keys, straight from your computer, and the sign-in stays there.
  Velorbit ships no shared keys and sees none of it.
- **Free and open source** (GPL-3.0): no subscription, no paywall, no ads.

The [servers it contacts](#when-velorbit-needs-the-internet) are the open map and terrain
sources it builds worlds from, GitHub to look for a newer version when it starts (turn that off
under **Settings → About**), the apps you use yourself, and, for group rides, the other riders
and two public STUN servers that help connect to them.

## What it does

- **Smart trainers and sensors over Bluetooth (FTMS, Tacx FE-C):** Wahoo KICKR CORE 2, Elite Suito-T
  and other FTMS trainers; heart-rate straps (Garmin, Polar, Wahoo), power meters and cadence
  sensors. **Devices** looks for them as it opens and lists each one found, with what it is and
  how well it is heard. One click connects a device, switches to another of the same kind (the
  pedals' power meter instead of the trainer's own power, say), or tries again with one that
  did not wake. Their power, heart rate and cadence
  are recorded second by second with the route's position and gradient, so Strava shows them
  together.
- **Zwift Ride controllers:** the Ride smart frame's two controllers as one shifter, all fourteen
  buttons assignable under **Devices**; the Zwift Click and Click v2 and Shimano Di2 too.
- **Routes from Ride with GPS in one step, no account needed:** in **Courses → Ride with GPS**,
  paste the link of any route shared publicly on Ride with GPS and ride it. Connect your own
  account under **Profile → Connected apps** and the same button lists your routes and
  collections, private ones too: search, and pick one to ride.
- **Routes from anywhere:** GPX, TCX or FIT files exported from Ride with GPS, Strava, Komoot or Garmin
  Connect: pick with **Import** or drop the file on the window. Elevation comes from a terrain model
  where the file's own is missing or noisy.
- **Climbs you feel:** the road's gradient is sent to the trainer (slope simulation), with a trainer
  difficulty setting like Rouvy's reality level; your speed always follows the real gradient.
- **Virtual gears for a single Zwift Cog:** 24 gears worked out in the app over standard FTMS, shifted
  with the keyboard, a phone in the browser, or Shimano Di2.
- **3D world and cameras:** first person, chase and drone, near or far, from eight sides of the rider.
- **Connected apps:** Strava, Ride with GPS and intervals.icu, each connected once with your own
  account. Rides you keep go up by themselves (Ride with GPS: when you turn it on); one that cannot
  go up offline is sent again later, and an app whose sign-in has expired asks to be reconnected.
- **Also:** video rides, workouts and FTP tests, ghosts and pacers, group rides and ride history.

## Status

| Item | Status |
|---|---|
| Windows, macOS (Apple silicon) and Linux packages | Built and tested by CI for every release |
| KICKR CORE 2 with Zwift Cog | Not ridden yet: first ride test pending |
| Elite Suito-T with Zwift Cog | Not ridden yet: first ride test pending |
| Zwift Ride smart frame controllers | Built from the community's protocol notes: first ride test pending |
| Heart-rate straps, power meters, cadence sensors | Standard Bluetooth profiles, from ORQWA |
| Whole-route overview camera (zoom out to see the route and terrain) | Planned |
| Signed installers (no "unknown publisher" warning) | Planned |

How this project was chosen and what is planned: [docs/velorbit/research-report.md](docs/velorbit/research-report.md).

## Install

Download Velorbit for your computer from the [latest release](https://github.com/yumima/velorbit/releases/latest).
It needs a Bluetooth adapter, a GPU with Vulkan or Metal, about 3 GB of disk and an internet
connection for preparing new routes. Your rides, courses and settings stay when you update or
uninstall.

| Computer | Download | Install | Uninstall |
|---|---|---|---|
| Windows 10 or 11 (x86-64) | `Velorbit-<version>-windows-x86_64.msi` | Open it. Windows may say it protects your PC: choose **More info**, then **Run anyway**. Velorbit is then in the Start menu. | **Settings → Apps → Installed apps → Velorbit → Uninstall** |
| macOS 11 or later (Apple silicon) | `Velorbit-<version>-macos-arm64.dmg` | Open it and drag Velorbit onto Applications. The first time, macOS refuses to open it: open **System Settings → Privacy & Security** and choose **Open Anyway**. | Drag Velorbit from Applications to the Trash. |
| Linux (x86-64 or arm64) | `Velorbit-<version>-linux-<arch>.tar.gz` | Unpack it and run `Velorbit/install.sh`: Velorbit is then in your applications menu, and `velorbit` starts it. Nothing needs root. | `~/.local/opt/Velorbit/install.sh --uninstall` (add `--remove-data` to delete your rides too) |

Your rides, courses and settings are kept in `%APPDATA%\Velorbit` on Windows,
`~/Library/Application Support/Velorbit` on macOS and `~/.local/share/velorbit` on Linux; built
3D worlds and map downloads in `%LOCALAPPDATA%\velorbit`, `~/Library/Caches/velorbit` and
`~/.cache/velorbit`; logs and shader caches in Godot's `app_userdata/Velorbit` folder
(`%APPDATA%\Godot`, `~/Library/Application Support/Godot`, `~/.local/share/godot`). Delete
those folders to remove everything.

Windows and macOS ask first because the downloads are not signed with a paid certificate.
On Windows and Linux, Velorbit updates itself when you agree to a new version; on macOS it opens
the release page.

### Build from source on Linux

Tested on Ubuntu 26.04 (x86-64).

```sh
git clone https://github.com/yumima/velorbit.git
cd velorbit
scripts/velorbit.sh setup   # once: system packages (asks for sudo), Rust, FFmpeg, Godot under ~/.local
scripts/velorbit.sh build   # compile (a few minutes the first time)
scripts/velorbit.sh start   # start Velorbit
```

To update later: `git pull && scripts/velorbit.sh build`.

## First ride on a trainer

1. Wake the trainer by turning the pedals. Close Zwift, Rouvy or any phone app connected to it: the
   KICKR and Suito accept one Bluetooth app at a time.
2. Built from source on Linux, you can check the trainer first: `scripts/velorbit.sh scan` should
   list it, and `scripts/velorbit.sh gears` (the Zwift Cog test) steps through the gears while you
   pedal steadily, reporting what the trainer brakes in each gear against what it should.
3. Start Velorbit. In **Devices**, connect the trainer. In **Profile**, under the bike, choose
   **Single cog: virtual gears**. In **Courses**, choose **Ride with GPS** and paste the link
   of a route on Ride with GPS (copy it from your browser's address bar; no account needed for a
   public route), or pick one of your own routes once Ride with GPS is connected under
   **Profile → Connected apps**. Or choose **Import** for a route file you have.
4. While riding: **↑ / ↓** shift gear; the camera button (or Shift + arrows) changes camera, side and
   distance.

Report what happens (connection drops, resistance that does not follow the climbs, odd gears, low frame
rate) as a [GitHub issue](https://github.com/yumima/velorbit/issues), with the trainer model.

The usage guide for the features Velorbit inherits is ORQWA's [wiki](https://github.com/ORQWA/ORQWA/wiki).

## When Velorbit needs the internet

Riding, Bluetooth devices, saved workouts, history and analysis work offline. Velorbit has no
account or tracking service of its own; map and terrain requests reveal a route's area.

| Server | Used for |
|---|---|
| `tiles.openfreemap.org` | Maps, when a route is prepared |
| `tiles.mapterhorn.com`, `s3.amazonaws.com` | Terrain heights, when a route is prepared |
| `ridewithgps.com` | A route whose link you paste; sign-in, your routes and uploads, once connected |
| `www.strava.com` | Sign-in and uploads, once connected |
| `intervals.icu` | Uploads and today's planned workouts, once connected |
| `download.geofabrik.de` | Map detail for regions you add under **Settings → Courses** |
| `api.github.com`, `github.com`, `release-assets.githubusercontent.com` | Checking for and downloading Velorbit's updates |
| `stun.l.google.com:19302`, `stun.cloudflare.com:3478` (UDP), other riders' addresses | Group rides and voice chat |

During the Strava sign-in, Velorbit briefly receives the browser's reply at `127.0.0.1`, on
your own computer only. The phone remote listens on your local network at port 8571.

## Development

Conventions, checks and architecture come from ORQWA: [docs/development.md](docs/development.md),
[CLAUDE.md](CLAUDE.md), [docs/adr/](docs/adr/). Native builds use `scripts/velorbit.sh`; the full check
suite runs in the dev container (`scripts/dev.sh scripts/check.sh`, needs Docker). To contribute,
see [CONTRIBUTING.md](CONTRIBUTING.md): pull requests need the [CLA](CLA.md), a Copilot review and
the maintainer's approval.

## Licence and origin

Velorbit is free software under the [GNU General Public License, version 3 or later](LICENSE)
(GPL-3.0-or-later): you may use, study, share and change it, and what you share stays under the
same licence.

Velorbit started from the source of [ORQWA](https://github.com/ORQWA/ORQWA), an open-source
indoor cycling app under the same licence, and builds on its trainer connection, physics and 3D
world; ORQWA's history and contributors are in its own repository. See [NOTICE](NOTICE).
Velorbit keeps its data apart from ORQWA's, so the two can be installed side by side, and opens
the courses and worlds ORQWA makes.

Third-party assets and data: [docs/CREDITS.md](docs/CREDITS.md).

Velorbit is an independent project. It is not affiliated with or endorsed by ORQWA, Rouvy, Zwift, Wahoo,
Elite, Strava or any other company or product named here. All names and trademarks belong to their owners.
