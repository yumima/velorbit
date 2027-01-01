# Ride history

Find saved rides on **History**. Open one to review its figures, charts and records.
For trends across several rides, see [Analysis](Analysis.md).

## Quick summary

The summary opens at the finish, or when you choose **Finish ride & save** in Ride settings.
It shows your time, distance, climbing and available power, heart-rate and cadence readings.
It also shows your
times and average power on completed
[segments](Courses.md#segments). A **★** marks a power record
or a best segment time. A **Simulated ride** label means its segment times appear in the
summary and are excluded from records.

![The finish summary](../images/app/summary-quick.png)

- Press the pencil to name the ride.
- **Done** keeps it, returns to the start page and starts any automatic uploads you enabled.
  It also does what is ticked, and your ticks are remembered:
  - **Save the pictures to Downloads on Done** saves the ride's pictures, for you to post: from
    behind you, through your eyes, from the drone, and a card with your figures. A ride without the
    3D world has only the card.
  - **Upload to Strava on Done** opens Strava's upload page with the ride ready to add. It shows
    when your Strava account is not [connected](Uploading-rides.md#connecting-strava).
  - **Add the pictures on Strava after the upload** shows instead when your account uploads rides
    automatically. It opens the ride on Strava and the folder with its pictures.
- **View details** opens charts, export and upload controls.
- **Discard ride** asks before deleting it.

Closing the summary with **Esc** or its close button keeps the saved ride but does not start
automatic uploads or save the pictures.

After a group ride, the summary opens over the group's lobby. If the organizer starts the next ride
before you press **Done**, the ride is kept and its ticked pictures are saved.

## Full details

Open a ride from **History**, or choose **View details** on its finish summary. You can see:

- Ride figures, including average and maximum power, heart rate, cadence and climbing.
- A chart of power, heart rate and cadence along the route. Click a label in the legend to
  hide or show that line.
- Your [anaerobic reserve and hard efforts](#anaerobic-reserve-and-hard-efforts).
- Time in your power and heart-rate zones.
- Your completed segments and climbs under **Times**.
- Your best power over different durations, compared with your all-time best.

![A ride's details](../images/app/history.png)

| Button beside the title | Action |
|---|---|
| Pencil | Rename the ride |
| Up arrow, **Upload** | Send it to a [connected account](Uploading-rides.md) |
| Down arrow, **Export FIT file** | Save a copy for backup or another training app |
| Bin, **Delete ride** | Delete the ride |

## Anaerobic reserve and hard efforts

Your anaerobic reserve (W′) is the work you can do above the power you can hold for long. It
empties while you ride above that power and refills below it. The chart shows how much you had
left; point at or tap it to read a moment.

velo^orbit takes your reserve from your best efforts of the last 90 days. Until you have ridden
several hard efforts of 2 to 20 minutes, or while they do not match your FTP, it assumes 20 kJ
above your FTP. If the page says you did more than that allows, your FTP may be set too low.

The table lists the ride's hard efforts, shaded in the chart: 30 seconds or more near your FTP
or above, and sprints of 10 seconds or more.

![Anaerobic reserve and hard efforts](../images/app/ride-effort.png)

## Climbs and records

During a climb, the panel below the elevation profile shows its category, remaining ascent,
distance to the summit and average gradient in one line. A **★** at the summit marks a
personal record. Records belong to the selected rider and course.

A ride with **Drafting** or **Keep together** enabled is marked **Assisted group ride**.
It counts for training and power records. Its course, climb and segment times are excluded
from speed records, even if you leave the group during the ride.
Sped-up or jumped rides with the fake trainer are excluded from records. So are rides whose
speed came from cadence and gear while the trainer could not brake the gear for more than a
twentieth of the time: the summary says **Trainer could not brake the gear**.

## Where the rides live

Use **Export FIT file** to save an individual ride. For a full backup or another device,
see [Syncing between devices](Syncing-between-devices.md).
