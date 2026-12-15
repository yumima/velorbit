# ADR 0109 — The trainer's setup is the trainer's

- Status: accepted
- Date: 2026-12-14

## Context

The rider profile held the trainer's drivetrain, its real gear, where the speed comes from and
the trainer difficulty (R9, R14, R380); calibrating a trainer (R374) was kept per rider and per
trainer. A trainer at home is ridden by several riders, and each had to set it up again. Worse,
the real gear was taken from teeth the rider typed, while the trainer rolled something else
(R402): one rider's virtual gears braked about two thirds as hard as the road, and with the 50 %
difficulty a third.

## Decision

- `orqwa_domain::trainer::TrainerSetup` holds what is mounted (`Drivetrain`), the speed's source
  (`SpeedSource`), the difficulty, the calibration, the rollout learned while riding and the
  brake trim (R405). `orqwa_storage::trainers` keeps one per trainer in `trainers.toml` in the
  data directory, shared by every rider.
- A trainer is the unit with its Bluetooth identifier; the fake trainer, without one, goes by
  name. A trainer known only by name (the identifier differs on another computer, or another
  unit of the model) takes the setup but not the measurements, which fit one unit.
- The defaults are those a single-cog trainer needs to ride right at once: virtual gears, speed
  from cadence and gear, the whole road. The real gear the teeth name stands in only until the
  first minute of riding measures it, and what is measured is kept. The fake trainer, which
  tells a set power whatever it is asked to brake, starts on speed from power
  (`TrainerSetup::new_for`).
- The app asks the setup of the trainer connected, else the one the rider connected last.
  Changes apply to a ride under way. The rider's profile keeps the rider's figures and
  preferences only.
- **Carrying riders over** (`trainers::carry_over`): the first time `trainers.toml` is wanted,
  each rider's calibration, drivetrain and difficulty go onto the trainer they used, so the
  rider who used it last decides. What was only the old default is
  put right: speed from cadence and gear, and 50 % difficulty becomes 100 %. Profiles keep the
  old fields only to be read for this, and `profiles::save` carries over first, so no rider's
  choice is lost by saving their profile. `App::new` carries over at start, and saving a rider's
  devices does too, so a trainer reconnecting before any profile is saved keeps its
  calibration. A rider without devices of their own rode the trainer the settings remembered
  for every rider before R82: the carry-over reads it there, and runs before those settings
  reach riders' devices files. Such riders used the trainer before any rider's own devices, the
  one active then last; file times rank only riders' own devices files. Difficulty stepped
  during a workout is the workout's: it rides the whole road and does not change the trainer's.
- The app keeps the setup in memory once read, as the ride asks for it with every telemetry
  packet. A `trainers.toml` that cannot be read is an error, never taken as empty: written back
  with one trainer, it would lose every other's. The trainer then rides its defaults and the
  file is left for the rider to mend.

## Consequences

- One setup per trainer: riders sharing it ride the same gears and difficulty. A rider who wants
  climbs lighter changes it for everyone on that trainer; with speed from cadence and gear the
  difficulty does nothing anyway (R382).
- Earlier releases read the drivetrain from the profile; opening a data directory after this
  release, they fall back to their defaults for it.
