# ADR 0107 — Speed from cadence and gear

- Status: accepted
- Date: 2026-12-12

## Context

On virtual gears the trainer brakes, for each gear, exactly the road's force at the virtual
speed `u = r·v` times the gear's leverage (ADR 0105). In steady riding, then, the power the
trainer measures and the speed the physics makes of it agree with `u = cadence × development`.
They part where the model and the hardware differ: the drivetrain efficiency (0.975) taken off a
power the trainer may already measure behind the chain, a trainer brake that follows FTMS's law
only roughly, a calibration not run. Riders who see the bike's speed on a real bike's gear chart
asked for the speed to follow cadence and gear instead (R380).

## Decision

- An option per rider, off by default: `speed_from_gears` in the profile; the ride's
  `RideConfig::speed_from_gears`, followed during the ride.
- While the rider pedals (cadence ≥ 20 rpm with power), the bike is driven through the gear:
  `v_next = max(v_coast, min(v_pedals, v + a_max·dt))`, with `v_pedals = cadence/60 × development`,
  `v_coast` the speed one step of the physics reaches with no power, and `a_max = 2 m/s²`.
  This is a chain with a freewheel: the legs cannot slow the bike (the freewheel slips) and the
  bike cannot outrun gravity's pull on the pedals' account.
- Not pedalling, in workouts holding the power (ERG), and while group drafting or keep-together
  assist the rider (they act through the power over the road), the speed is the power's.
  Pedalling needs a power reading above zero: a cadence lingers after the cranks stop.
- Such rides are `assisted` (speed records excluded, power real) and keep `speed_from_gears` in
  their metadata for the summary's note.

## Consequences

- The speed follows the gear chart exactly in steady riding, whatever the power meter's offset
  or the trainer's brake law; the effort, braked as in any ride, is the same.
- Speed is no longer bound to the power: a trainer that brakes too little lets the rider go fast
  for little power, which is why such rides set no speed records.
- The 2 m/s² bound makes a shift take seconds to reach its speed, where the physics would take
  the time the power needs; it is a kinematic model, not a dynamic one.

## Amendment (2026-12-12): the whole road (R382)

The trainer difficulty (R14) breaks the agreement above. At 50 % the trainer brakes half the
gradient, so the legs turn faster on a climb and the bike goes with them: ridden in a closed
loop up Bédoin–Mont Ventoux at 200 W (route grade, trainer power and cadence, shifts through
the ride), the gear mode reached the top in 1:09 against the power's 1:57. While the legs drive
the bike, the trainer now brakes the whole road whatever the difficulty
(`Ride::difficulty_held`); the speed then agrees with the power's within 0.1 % at every
difficulty. The rider's difficulty comes back as soon as the power decides the speed again
(ERG, group assistance, the option turned off).

## Amendment (2026-12-14): the default, cassettes, and the trainer kept honest (R403–R405)

Speed from cadence and gear is now the default, set with the trainer (ADR 0109). A rider at
80 rpm in 52 × 32 read about 4 mph from 180 W on a 12 % climb: right for that power over that
road, but that gear at that cadence rolls 10.2 mph, which takes 476 W there. The trainer had
been asked for 2.7 % instead of 8.3 %: half the climb (the 50 % difficulty), on a real gear of
7.5 m a turn taken from the profile where the trainer rolled 4.9 m. The model was right; its
inputs were not.

- **The free speed this ADR accepted is closed instead.** The trainer brakes the road's force at
  the gear's speed, so a cadence in a gear takes the road's power, and a brake trim (R405)
  checks that it does and scales what the trainer is asked until it does. A trainer that still
  cannot brake the gear leaves the speed to the power meanwhile, and the rider is told (R404).
  Speed records therefore count again, unless the trainer fell short for more than 5 % of the
  pedalling.
- **Cassettes**: the trainer's own speed is the real gear's at the cadence, so the speed is that
  on the bike's wheel. A trainer that tells no speed leaves it to the power.
