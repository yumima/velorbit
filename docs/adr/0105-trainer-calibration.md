# ADR 0105 — Trainer calibration and exact slope simulation

- Status: accepted
- Date: 2026-12-12

## Context

Virtual gears (ADR 0003) scale the road sent to the trainer by `r`, the virtual gear over the real
one. The real gear came from the drivetrain in the profile: 50 × 14 unless the rider changed it.
On a Zwift Ride (one chainring, reported as 42T) over an Elite Zwift Cog (18T), the real gear is
2.33, not 3.57, so every gear felt about a third too light on grades and two thirds too light in
the wind. The trainer's speed also depends on the wheel it assumes, which no trainer tells.

FTMS slope simulation sends grade, rolling resistance, wind coefficient and wind speed, but no
rider weight. A trainer brakes climbs for a mass of its own; for a 98 kg rider on a trainer that
assumes 75 kg, every climb felt about a quarter too light.

The scaling was also linear in the grade, which is exact only for small angles, and left the
wind speed unscaled.

## Decision

- **Model the trainer as FTMS trainers brake:** `F = m_t·g·(grade + Crr) + Cw·(v + wind)²` at
  flywheel speed `v`, `m_t` the trainer's own mass.
- **Send exactly the road's force** (`orqwa_physics::trainer_parameters`): for the road's
  `m·g·(sin θ + Crr·cos θ) + Cw·(v + wind)²`, a gear `r` and `s = m / m_t`, send grade
  `r·s·sin θ`, Crr `r·s·Crr·cos θ`, Cw `r³·Cw` and wind `wind / r`. The two forces are then equal
  at every speed, up to the Crr and Cw caps FTMS imposes.
- **Measure what no trainer tells** (R374, `orqwa_session::calibration`):
  - the **rollout**, metres per crank turn, as the median of `speed / cadence` on the flat;
    `r` becomes the virtual gear times the virtual wheel (2.105 m) over the rollout;
  - the **mass** `m_t`, as the median of `(P/v − Cw·v²) / (g·(grade + Crr))` on a 2 % climb.
  Each step waits 10 s for the trainer and rider to settle, then samples 20 s of pedalling at
  50 rpm or more. Spread over 6 % (middle 80 % of the samples), no speed, or a rollout outside
  1–12 m keep nothing. A mass outside 30–250 kg is taken as none.
- Take the cadence from the rider's cadence source (R72), as a ride does; restart a step when the
  trainer drops out or reconnects.
- Keep the result per rider with the trainer it belongs to (`devices.toml`), matched by the
  trainer's identifier: a calibration fits one unit with its cog and bike, not its model.
- Resend slope parameters when Crr or Cw change by half of FTMS's resolution (0.0001, 0.01 kg/m)
  or the grade by 0.1 %: the coefficients now follow the grade's cosine and the weight a little.

## Consequences

- Gears and climbs feel as the road would for the rider's own weight, on any FTMS trainer that
  reports speed, without counting teeth.
- Grades sent differ from the road's by the sine (−1.9996 % for −2 %), and are scaled by the mass
  ratio once calibrated; tests compare against the mapping, not the road grade.
- Trainers whose model differs from FTMS's (a different speed–force law) still get the best
  match the four parameters allow; the calibration's mass then absorbs part of the difference.
- Without speed (the fake trainer, some older trainers) there is no calibration; gears follow
  the drivetrain's teeth as before.

## Amendment (2026-12-14): kept with the trainer, and checked while riding (R403, R405)

A calibration is now the trainer's, for every rider on it (ADR 0109), and the rollout R402 learns
while riding is kept with it too. Between calibrations a brake trim (R405) compares the power the
trainer measures with the road's at the bike's speed and scales what it is asked, the mass term
and the wind coefficient alike, within 0.67–1.5; calibrating starts the trim afresh.
