# Analysis

Open **Analysis** to follow your power and training across the selected rider's saved rides.
Choose a period at the top, and point at or tap a chart to read values. **Per kilogram** shows
power relative to your weight, in W/kg.

The figures at the top add up the period. **▲** and **▼** show the change from the same
number of days before it.

## Power curve and profile

The blue **power curve** shows your best power over different durations. Compare it with
your all-time best or the previous period in grey. The figures below stand under their
durations; where the comparison differs, it follows in grey.

The dashed line is a model fitted to your best efforts. Where your curve lies below it, you
have probably not gone all out for that long. It needs several hard efforts of 2 to
20 minutes.

The **power profile** shows your strengths and weaknesses: your best 5-second, 1-minute,
5-minute and 20-minute efforts in W/kg, as a share of those of a typical keen cyclist (dashed,
100 %). A corner further out is a strength. A duration you never rode all out shows as a
weakness. Set your sex under [Rider settings](Riders.md#profile) to be compared with women or
men; without it, the comparison lies between the two.

![Power curve and profile](../images/app/analysis.png)

## Power of each ride

Each bar is a ride's average power, the dot its **normalized power**, which counts hard
stretches more, and the dashed line your FTP at the time. Point at or tap a ride for its figures:

| Figure | Shows |
|---|---|
| **Variability** | Normalized over average power: 1.00 is perfectly steady, higher is more uneven |
| **Intensity** | Normalized power as a share of your FTP at the time |
| **Training stress** | The ride's training load (TSS) |
| **Heart rate**, **Cadence** | The ride's averages |
| **Heart-rate drift** | See [Aerobic efficiency](#aerobic-efficiency) |

Rides under 10 minutes are left out.

![Power of each ride](../images/app/analysis-rides.png)

## Fitness, fatigue and form

| Line | Shows |
|---|---|
| **Fitness**, blue | Training load over about six weeks |
| **Fatigue**, red | Training load over about one week |
| **Form**, amber | The balance between the two: positive is fresher, negative is more tired |

**Fitness change** is how much your fitness rose or fell over the last 7 days.

These charts start from your first recorded ride and become more useful after several weeks.

![Fitness, fatigue and form](../images/app/analysis-fitness.png)

## Training intensity

See how much of your riding was easy, moderate or hard, and the time in each power zone. The
split follows your current [zones](Riders.md#zones).

![Training intensity and weekly time in zones](../images/app/analysis-weekly.png)

## Weekly

Choose riding time, distance, climbing, training stress (TSS), ride count or time in zones
to compare weeks.

## Progress

Track your best 1-, 5- and 20-minute efforts alongside FTP and test results.
velo^orbit also estimates FTP from recent rides. Choose **Use … W** to apply the estimate;
it is not applied automatically. To test your FTP, take an
[FTP test](Workouts.md#ftp-test).

![Power and FTP progress](../images/app/analysis-progress.png)

## Aerobic efficiency

Follow your watts per heartbeat on endurance rides. Only rides of at least 30 minutes at an
easy to moderate intensity count, and you need a heart-rate monitor.

**Heart-rate drift** is how much those watts per heartbeat fell from the first half of the ride
to the second, after 10 minutes of warm-up. Up to 5 % shows good endurance for that length.
It needs a steady ride of at least 40 minutes.

![Aerobic efficiency and heart-rate drift](../images/app/analysis-heart.png)

## Heart rate and cadence

With a heart-rate monitor, **Highest heart rate** shows the highest you held for each length of
time, beside the period you compare with.

With a cadence sensor, or a trainer that sends cadence, **Cadence and power** shows where you
pedal: cadence along, power up, and the stronger the color, the longer you rode there. The
dashed line is your FTP. Below are your average cadences riding easy, moderate and hard.

![Highest heart rate, and cadence and power](../images/app/analysis-sensors.png)

Simulated rides with the fake trainer are excluded from analysis.
