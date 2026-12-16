<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/velorbit-wordmark-dark.svg">
    <img src="docs/brand/velorbit-wordmark-light.svg" alt="velo^orbit" height="64">
  </picture>
</h1>

Last summer's climb, on this winter's trainer. Paste a Ride with GPS link and velo^orbit builds
the road and the country around it in 3D. The trainer takes on its hills, and you shift through
the chainrings and cassette of the bike you ride outdoors.

[![The ride video: groups on the Chasseral and the Furka pass, the gear changing on the screen as the road eases](docs/images/readme/ride.webp)](https://yumima.github.io/velorbit/)

**[Download](https://yumima.github.io/velorbit/#download)** ·
[Guide](docs/guide/README.md) ·
[What's new](https://github.com/yumima/velorbit/releases)

## Your routes

A public Ride with GPS link is enough; you need no account there. Connect one, and your own routes
and collections are listed in the app. A GPX, TCX or FIT file works too: drop it on the window.

For somewhere new, open the **Public library**: routes in France, Girona, Mallorca, Japan, Hong
Kong and Yunnan, grouped by trip. Each card shows its route on a map, coloured by how steep it is.
The list is [one file in this repository](library/routes.json), and you can suggest a route from
the app.

![The public library: each route on a map, with its length, climbing and steepest grade](docs/images/readme/route-library.jpg)

## Your bike

A trainer with a single cog knows nothing about your gears, so you tell velo^orbit: chainrings,
cassette, crank length, tyres and weight. Then 34 × 27 on the trainer is meant to feel like
34 × 27 on the road.

- **Your legs set the speed.** It follows from cadence and gear, as on a bike, and the trainer
  brakes the climb to match. When it can't brake hard enough for the gear you are in, the app
  says so.
- **Shifting follows your groupset.** A Zwift Ride's paddles work the front and rear derailleurs
  by hand, or synchronized as on Di2 and AXS. A Zwift Click, Di2 hood buttons, the keyboard and
  your phone shift too.
- **One minute calibrates it.** Steady pedalling measures how far your trainer rolls and how hard
  it brakes.

The formulas and measurements are in [the physics paper](https://yumima.github.io/velorbit/assets/velorbit-physics.pdf) (PDF).

## Your rides

Each ride is a FIT file in a folder on your computer. velo^orbit can send it to Ride with GPS,
intervals.icu or Strava, with two pictures to post: the view from the biggest climb and a card
with the map and figures. Without a Strava subscription, it opens Strava's upload page with the
file's path ready to paste.

velo^orbit runs no server and has no accounts. It goes online for maps, updates and the services
you connect; the guide
[lists every server](docs/guide/Getting-started.md#when-veloorbit-needs-the-internet).

There is more to find in the [guide](docs/guide/README.md), from workouts to riding with friends.

## Get it

The [download page](https://yumima.github.io/velorbit/#download) picks the package for your
Windows, macOS, Linux or Android device. On Linux, one line does it:

```sh
curl -fsSL https://yumima.github.io/velorbit/install.sh | sh
```

You need a Bluetooth smart trainer, a computer with Bluetooth LE and a Vulkan or Metal graphics
card, and about 3 GB of disk. The packages are not signed, so Windows and macOS ask before the
first start; [here is what to press](docs/guide/Getting-started.md#opening-it-the-first-time).
No trainer yet? Switch on the **Fake trainer** under **Devices** and look around.

Something wrong? [Open an issue](https://github.com/yumima/velorbit/issues) and name your trainer.

## Work on it

On Ubuntu, this builds and starts the app:

```sh
git clone https://github.com/yumima/velorbit.git && cd velorbit
scripts/velorbit.sh setup    # once; asks for sudo to install system packages
scripts/velorbit.sh build
scripts/velorbit.sh start
```

Rust in `core/` does the thinking and Godot in `app/` draws it. What is planned and done is in
[the velo^orbit plan](docs/velorbit/PLAN.md); [CONTRIBUTING.md](CONTRIBUTING.md) says how to send
a change.

## Small print

velo^orbit is free software under the [GPL-3.0-or-later](LICENSE), written with AI assistance and
without warranty. It began in December 2026 as a fork of
[ORQWA](https://github.com/ORQWA/ORQWA) 0.7.0 and still builds on its code; [NOTICE](NOTICE) and
the [credits](docs/CREDITS.md) say what comes from whom. It is independent of ORQWA and of every
company named here, and their trademarks are theirs.
