<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/velorbit-wordmark-dark.svg">
    <img src="docs/brand/velorbit-wordmark-light.svg" alt="velo^orbit" height="64">
  </picture>
</h1>

Open-source indoor cycling. Real routes in 3D on your smart trainer. Free, no account.
Windows, macOS, Linux, Android.

[![Group rides on the Chasseral and the Furka pass, the gear changing on the screen as the road eases](docs/images/readme/ride.webp)](https://yumima.github.io/velorbit/)

**[Download](https://yumima.github.io/velorbit/#install)** ·
[Guide](docs/guide/README.md) ·
[Releases](https://github.com/yumima/velorbit/releases)

♥ Free to use. If you find it useful, you can [help keep its development going](https://github.com/sponsors/yumima).

## Your routes

- Sources: Ride with GPS links, routes and collections; GPX, TCX and FIT files.
- [Public library](library/routes.json): routes by trip, with map, length, climbing and steepest grade.
- 3D world: OpenStreetMap roads and buildings, terrain model, weather, seasons, time of day.

## Your bike

- Trainers: FTMS and Tacx FE-C over Bluetooth.
- Setup: chainrings, cassette, crank length, tyres, weight.
- Virtual gears: speed from cadence and gear; the trainer brakes to the grade.
- Shifters: Zwift Ride, Zwift Click, Shimano Di2, keyboard, phone.
- Calibration: one minute of steady pedalling.
- Physics: [how it works (PDF)](https://yumima.github.io/velorbit/assets/velorbit-physics.pdf).

## Your rides

- Recording: FIT files on your computer.
- Upload: Strava, Ride with GPS, intervals.icu.
- Training: workouts, FTP tests, ghosts, pacers, analysis.
- Group rides: peer to peer, with voice.
- Network: no velo^orbit server; [hosts contacted](docs/guide/Getting-started.md#when-veloorbit-needs-the-internet).

## Get it

- Packages: [Windows, macOS, Linux, Android](https://yumima.github.io/velorbit/#install).
- Linux, from a terminal: `curl -fsSL https://yumima.github.io/velorbit/install.sh | sh`
- System: Bluetooth LE, Vulkan or Metal GPU, 3 GB of disk; on Android 3 GB of RAM.
- Update: **Settings → About → Check for updates**.
- Uninstall: **Settings → About → Uninstall**.
- Problems: [issues](https://github.com/yumima/velorbit/issues).

## Work on it

Rust core in `core/`, Godot app in `app/`. To build on Ubuntu:

```sh
git clone https://github.com/yumima/velorbit.git && cd velorbit
scripts/velorbit.sh setup    # once; installs system packages with sudo
scripts/velorbit.sh build
scripts/velorbit.sh start
```

[Plan](docs/velorbit/PLAN.md) · [Contributing](CONTRIBUTING.md)

## License and trademarks

[GPL-3.0](LICENSE). Derived from [ORQWA](https://github.com/ORQWA/ORQWA). Not affiliated with Ride
with GPS, Strava, Zwift, Wahoo or Elite. Map data © OpenStreetMap contributors; terrain:
Mapterhorn. Written with AI assistance; no warranty.
