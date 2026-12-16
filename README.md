<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/velorbit-wordmark-dark.svg">
    <img src="docs/brand/velorbit-wordmark-light.svg" alt="velo^orbit" height="64">
  </picture>
</h1>

**Open-source indoor cycling.** Real routes in 3D on your smart trainer. Free, no account.
Windows, macOS, Linux, Android.

**[Download](#install)** ·
[All packages and changes](https://github.com/yumima/velorbit/releases) ·
[Guide](docs/guide/README.md)

[![Group rides on the Chasseral and the Furka pass, the gear changing on the screen as the road eases](docs/images/readme/ride.webp)](https://yumima.github.io/velorbit/)

Group rides on the Chasseral and the Furka pass, Switzerland

## Features

| | |
|---|---|
| **Trainers** | FTMS and Tacx FE-C over Bluetooth. Virtual gears. |
| **Sensors** | Heart rate, power, cadence. |
| **Shifters** | Zwift Ride, Zwift Click, Shimano Di2, keyboard, phone. |
| **Routes** | Ride with GPS, GPX, TCX, FIT. Public route library. |
| **3D world** | OpenStreetMap roads, buildings and terrain. Weather, seasons, time of day. |
| **Rides** | FIT recording. Upload to Strava, Ride with GPS, intervals.icu. |
| **Training** | Workouts, FTP tests, ghosts, pacers, video rides, ride analysis. |
| **Group rides** | Peer to peer, with voice. |
| **Physics** | Your own bikes, exact virtual gears, trainer calibration. [How it works (PDF)](https://yumima.github.io/velorbit/assets/velorbit-physics.pdf). |

## Install

| System | Package | Install |
|---|---|---|
| [Windows 10/11 x86-64](https://github.com/yumima/velorbit/releases/latest) | `.msi` | Run it. SmartScreen: **More info → Run anyway**. |
| [macOS 11+ (arm64, x86-64)](https://github.com/yumima/velorbit/releases/latest) | `.dmg` | Copy to Applications. First start: **System Settings → Privacy & Security → Open Anyway**. |
| [Linux x86-64, arm64](https://github.com/yumima/velorbit/releases/latest) | `.AppImage` | `chmod +x`, run, choose **Install**. Or from a terminal: `curl -fsSL https://yumima.github.io/velorbit/install.sh \| sh` |
| [Android 10+, 64-bit tablet (phones at Low)](https://github.com/yumima/velorbit/releases/latest) | `.apk` | Open it on the device and allow your browser to **install unknown apps**, then **Install**. Play Protect: **More details → Install anyway**. |

| | |
|---|---|
| **Bluetooth** | Low Energy (LE). |
| **GPU** | Vulkan or Metal. |
| **Storage** | 3 GB of disk. |
| **Memory** | On Android, 3 GB of RAM. |
| **Update** | Linux: by itself, ready at the next start.<br>Windows: by itself when you quit; allow it when Windows asks.<br>Android: **Settings → About → Check for updates → Update now**, allow the install, open velo^orbit again.<br>macOS: download the new `.dmg` and replace the app in Applications. |
| **Uninstall** | **Settings → About**. |

[Build from source](docs/development.md#native-build-on-linux) · [Contributing](CONTRIBUTING.md) ·
[Report a problem](https://github.com/yumima/velorbit/issues)

---

[GPL-3.0](LICENSE). Derived from [ORQWA](https://github.com/ORQWA/ORQWA) ([NOTICE](NOTICE),
[credits](docs/CREDITS.md)). Not affiliated with Ride with GPS, Strava, Zwift, Wahoo or Elite. Map
data © OpenStreetMap contributors; terrain: Mapterhorn. Written with AI assistance; no warranty.
