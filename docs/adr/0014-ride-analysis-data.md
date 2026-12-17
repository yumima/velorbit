# ADR 0014 — Ride analysis data beside each ride

- Status: accepted
- Date: 2026-10-12

## Context

The Analysis tab (R61) looks at a rider's power across all their rides. The first analysis,
the power curve (R62), needs each ride's best power over every duration, and later ones need
more per ride (time in zones, #217). Computing it from the FIT files every time means decoding
every ride whenever the tab opens, which is too slow for a season of rides.

Each ride already has a JSON summary beside its FIT file (ADR 0002). That summary has a
`format` number, and a ORQWA that finds a newer number treats the summary as missing and
rebuilds it from the FIT file. A rebuild loses what only the summary knows: the ride's name,
its course and its climb times. In a data directory synced between two machines with
different ORQWA versions, bumping the format would make the older version erase them.

Options considered:

- **Compute from the FIT files on demand**: no stored data, but slow, and slower each week.
- **A cache outside the data directory** (the SQLite index of ADR 0002): fast, but a second
  store to keep in step and a new dependency; each machine would compute everything again.
- **Store it in the ride's JSON summary under a new format number**: simple, but older
  versions would rebuild the summaries and lose names and times.
- **Store it in the JSON summary as an optional `analysis` object with its own version.**

## Decision

- Each ride's JSON summary gets an optional **`analysis`** object holding what the analysis
  across rides keeps of the ride, with its own **`version`** (`ANALYSIS_VERSION`, now 1). The
  summary's `format` stays 2, so older versions still read the file and ignore the object.
- Later versions of the object **only add fields**, so a newer object still reads as an older
  one. An object older than the running version, or none, is computed again from the FIT file
  the next time the history is read, and saved with every other field kept.
- Facts that cannot be recomputed live beside it, outside the object: the rider's weight on
  the ride (`rider_mass_kg`, for W/kg) and whether the ride was simulated (`simulated`).
- **Version 1** holds the power curve, `power_curve_w`: the best average power in watts, to a
  tenth of a watt, over 36 durations spaced evenly on a logarithmic scale from 1 s to 8 h,
  keyed by seconds. It includes 5 s, 1, 5, 20 and 60 min, the durations whose bests are records.
- Power is put on a **1 s grid** before the curve is computed, so activities recorded at
  another rate or only on changes give the same curve: samples within a second are averaged,
  and gaps of up to 10 s are held at the power before them. A longer gap is a pause, and no
  effort spans it. Seconds without power count as 0 W, as they do for normalized power.

## Consequences

- The Analysis tab and the records read the summaries only, as the history does.
- After an update, the first read of the history goes through every older ride's FIT file
  once; the summaries then carry the analysis to other machines through the sync.
- An older ORQWA that saves a summary (e.g. renaming a ride) drops fields it does not know; a
  newer one computes them again on its next read.
- Rides saved before ORQWA kept the rider's weight use today's weight for W/kg.

## Amendment — 2026-10-12: histograms and days (R64)

- **Version 2** of the `analysis` object adds `power_histogram_s` and `heart_rate_histogram_s`:
  the seconds the ride spent at each whole watt and each whole beat per minute, counted like
  the summary's time in zones (each interval between samples for the value at its end). The
  weekly time in zones is counted from them with the rider's zones of today, so it matches the
  summary's and follows a changed FTP or zones without reading the FIT files. Rides analysed by
  version 1 are analysed again once.
- Fitness, fatigue and form and the weekly totals count rides by **local day**. Rust has no
  time-zone data here and no dependency is added for it: the interface passes its current
  offset from UTC, so a ride near midnight on the other side of a change to or from summer
  time may land on the day beside it.

## Amendment — 2026-10-12: the FTP estimate (R65)

- The Analysis tab offers an FTP estimated from the **best efforts of the last 90 days**, the
  window intervals.icu uses, and never applies it by itself.
- It is the **critical power of Morton's three-parameter model**, `P(t) = CP + W′ / (t − k)`,
  fitted to the best efforts of 2 to 20 minutes: for each `k` from −0.5 s to −300 s in half
  seconds, `CP` and `W′` follow from a linear least-squares fit, and the `k` with the smallest
  error is kept. No library is needed for it. As in GoldenCheetah, critical power stands for
  FTP.
- Only efforts that **look maximal** are fitted: those on the upper hull of work over time.
  A best 10 minutes from rides that never went hard for 10 minutes lies under the line between
  harder shorter and longer efforts; fitted, such efforts pulled a test rider's estimate from
  250 W down to 212 W. At least three maximal efforts are needed.
- The fit is only taken if critical power lies between 50 and 600 W, `W′` between 3 and 40 kJ
  and critical power below the best 20 minutes; otherwise, or with fewer efforts, the estimate
  is 95 % of the best 20 minutes (the 20-minute test's rule). Without 20 minutes there is none.

## Amendment — 2026-12-16: the period at a glance (R411–R413)

The Analysis tab was compared with intervals.icu. What it lacked and the stored data already
allows was added; the `analysis` object stays at version 2 and no ride is analysed again.

- **The model on the curve** is the fit of R65 over the chosen period, drawn from 2 minutes, the
  shortest effort it is fitted to, to an hour. Its maximal power is an extrapolation and not shown.
- **Intensity** groups the seven power zones into easy (1–2), moderate (3–4) and hard (5–7). The
  largest group being moderate makes it *threshold*, hard *high intensity*. Mostly easy riding is
  *pyramidal* with more moderate than hard, and *polarized* with a polarization index,
  `log10(easy / moderate · hard · 100)`, above 2.0
  ([Treff et al. 2019](https://www.frontiersin.org/articles/10.3389/fphys.2019.00707/full)), else
  *mixed*. From 95 % easy it is *base*: ORQWA's own limit, as the index says little there.
  intervals.icu does not publish its rules, so the names may differ from its.
- **Efficiency** divides the ride's normalized power by its average heart rate, both from the
  summary.

Not possible from the summaries, and left for a version 3 of the object, which would read every
FIT file once: power-to-heart-rate decoupling, W′ balance and detected intervals (since done, see
below).

## Amendment — 2026-12-16: the power profile's reference (R414) and each ride's power (R415)

R63 set the period against the rider's own best, which needs no reference table but says nothing
until there are older rides: every spoke read 100 %. The profile now compares with other riders.

- **Reference:** the median best efforts of
  [Cycling Analytics' users (2018)](https://www.cyclinganalytics.com/blog/2018/06/how-does-your-cycling-power-output-compare)
  in W/kg, for women and men. They are efforts people did ride, from thousands of riders with
  power meters; the source calls them "serious cyclists", the app "keen". Coggan's power profile
  was not used: its table is in a book under copyright, and no text of it could be checked.
- **Four spokes:** the source has 5 s, 1, 5 and 20 minutes, and none for an hour.
- **A share of the median, not a percentile:** the published percentiles start at 5, below which
  many new riders lie. A share works for everyone.
- **Sex** comes from the optional calorie setting (ADR 0038); without it, the mean of both medians.
- **Strongest and weakest** are named from a difference of 15 %, ORQWA's own limit.
- **Each ride's power** comes from the summaries; nothing is analysed again.

## Amendment — 2026-12-16: heart rate, cadence and the single ride (R416–R418), version 3

- **The `analysis` object is at version 3.** It adds `heart_rate_curve_bpm` (as the power curve),
  `cadence_power_s` (seconds per step of 5 rpm and, in it, of 20 W) and `heart_rate_drift`. Rides
  analysed before are analysed again once from their FIT files.
- **The history index is rebuilt with it.** It knows a ride by its files' sizes and times, which an
  update leaves as they were, so it went on giving old rides without the new data. The analysis
  version is now part of the index's schema number.
- **An older analysis stays until the new one is made.** A FIT file a sync client has not fetched
  yet cannot be read; the ride keeps the curve it had, stays out of the index and is tried again
  in the next session.
- **The drift** leaves out 10 minutes of warm-up and rides whose halves differ by over 10 % in
  normalized power. A two-hour ride with a tempo block in its first half otherwise showed 7 %
  without any drift. Both limits are ORQWA's own.
- **The reserve** follows the differential equation GoldenCheetah offers,
  `dW/dt = (CP − P) · (W′ − W) / W′` below critical power, solved exactly over each interval so that
  a pause of any length is safe. It needs no time constant fitted to other riders.
- **Nothing of the reserve or the efforts is stored.** They depend on the FTP and the model, which
  change, and reading one FIT file when its page opens is quick.
- **An assumed W′ of 20 kJ** stands in where the best efforts show none: riders who never go all out
  would otherwise get a model of their easy riding, and an empty reserve on every steady ride.
  For the same reason a model's W′ below 8 kJ is not taken: an hour of steady climbing as the best
  effort gave 5.2 kJ, and a reserve that ran out on it.
