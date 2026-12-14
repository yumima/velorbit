# Ride HUD

The HUD is the collection of ride figures on the left of the screen. Choose the figures you
want and arrange them under **Profile → Rider settings → HUD**.

1. Choose **Ride HUD** or **Workout HUD**.
2. Drag a figure into the preview, or press **+** to add it at the end.
3. Drag figures to reorder them, or back to the list to remove them.
4. Press **Save**.

The first figure is shown large. You can add up to 13; scroll the list or preview if needed.
velo^orbit uses your workout layout whenever a workout is selected, including group rides and
the [overlay](Overlay.md).

During a ride, **Settings → HUD** edits the layout currently in use and saves changes immediately.

The right-hand panels show the map, full-course elevation, active climb, active or upcoming
segment and **Riders**, in that order. The map and profile adjust to the window so the climb
and all seven friends fit without scrolling at 1280 × 720. Workout targets sit below your
figures on the left.
A large set of HUD figures uses extra columns when needed to fit above the controls.

![Arranging workout figures](../images/hud-layouts/workout-en.png)

## Segments

Your [segments](Courses.md#segments) appear in light blue on
the map and elevation profile. The segment panel appears within 500 m of the start. A card
chimes and shows the distance to the start about 15 seconds before you reach it at your
current speed.

During the segment, the panel shows your elapsed time, average power so far and distance left.
If you have a best time, the panel shows it with its average power and compares your progress
with an even pace for that time. Green means you are ahead and red means you are behind.

![Riding a segment two seconds ahead of the best time](../images/app/ride-segment.png)

## Figures

| Figure | Meaning |
|---|---|
| Power, Power 3 s, Power 10 s | Current power, or averaged over 3 or 10 seconds |
| Avg power | Average power for the ride so far |
| Normalized power | A power measure that gives more weight to harder efforts |
| W/kg, Power % FTP, Power zone | Power compared with your weight or FTP |
| Heart rate, Heart rate % max, Heart-rate zone | Your pulse and how it compares with your maximum |
| Cadence | Pedal revolutions per minute |
| Gear | Virtual gear, from 1 to 24 |
| Speed, Avg speed | Current and average speed on the course |
| Distance, To go | Distance ridden and distance to the finish |
| Time, Time to go | Riding time without pauses, and estimated time remaining |
| Elevation, Climbed, Ascent to go | Height, climbing completed and climbing remaining |
| VAM | Average climbing speed over the whole ride, in m/h or ft/h |
| Grade, Next 500 m | Gradient now and over the next 500 metres |
| Intensity | Effort compared with your FTP |
| TSS | Training stress score: the ride's training load |
| Work | Energy measured at the pedals, in kilojoules |
| Calories | Estimated energy used by your body, in kcal |

Colored bars show the [power and heart-rate zones](Riders.md#zones).
Set your FTP and maximum heart rate in Rider settings to use them.

## Calories

Add **Calories** to your HUD to see an estimate for the ride.

- **With power readings:** no extra setup is needed.
- **With heart rate but no power:** enter **Age** and **Sex** under **Rider settings → Profile**.
  The heart-rate estimate is for adults. Age advances each New Year; correct it when needed,
  or enter 0 to clear it. These inputs are separate from your rider's appearance.
- **Without either:** choose an effort level under **Calories** for a rough estimate, or
  leave **No estimate** selected. Pause when you stop, as this option counts riding time
  even without pedaling.

Point at Calories to see which readings were used and any periods that could not be estimated.
`--` means there is not enough information. Pauses add no calories. Estimates can differ
from your watch or another app.

![Calorie settings](../images/calories/profile-en.png)
