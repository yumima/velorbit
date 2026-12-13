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
