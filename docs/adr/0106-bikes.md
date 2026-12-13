# ADR 0106 — Bikes

- Status: accepted
- Date: 2026-12-12

## Context

The profile kept one bike weight and, from R373, a riding position; the virtual gears were a
fixed table of 24 ratios from 0.75 to 5.5 (ADR 0003). Riders own several bikes and expect to
ride theirs: its gearing to shift through, its tyres to roll, its weight to climb with.

## Decision

- **A bike is a domain type** (`orqwa_domain::bike::Bike`): name, make, type, colour, weight,
  wheel circumference, riding position, chainrings and cassette. `Bike::sane` mends what a form
  or a later file may give: teeth in reach, in order, one to three chainrings, one to thirteen
  cogs, a position its type offers.
- **Bikes are kept per rider** in `profiles/<id>/bikes.toml` with the one ridden; unknown types
  and positions read as the defaults, so later releases' bikes still ride. The profile stops
  keeping the bike's weight: the first bike takes it before the profile is next saved.
- **The physics takes the bike** (`RiderSetup::on_bike`): mass, rolling resistance by type, drag by
  position, the wheel.
- **Virtual gears are the bike's gears** (`VirtualGears::new(bike, rollout)`): every
  chainring-cog combination sorted by ratio, the smaller chainring first on equal ratios. The
  trainer brakes gear `g` with `r = development(g) / rollout`, the bike's metres per crank turn
  over the trainer's, into ADR 0105's exact mapping. The trainer's rollout comes from its
  calibration or its teeth on the trainer's assumed wheel.
- **Shifting stays sequential** through the sorted gears in this step; shifting front and rear
  apart follows.

## Consequences

- The default bike (50/34, 11–34 twelve-speed, 8 kg, 700×25c, hoods) rides exactly as the
  default rider did; its gears span 1.0 to 4.55, narrower than the old 0.75–5.5 table.
- A bike's gears may repeat a ratio on two chainrings, as the bike itself does.
- Rides, records and ghosts already recorded stay as they were (R375).
