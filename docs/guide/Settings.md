# Settings

Press the cog at the top right of the start page to open **Settings**. Changes are saved as
you make them; **Done** closes the window.

For your weight, zones, language and ride figures, use
[Rider settings](Riders.md). During a ride, the control bar's
cog opens [ride settings](Devices-and-riding.md#during-a-ride).

## Graphics and full screen

Choose **Benchmark graphics** to find a suitable quality level for this computer. Keep velo^orbit
in front while it runs, for about 30 seconds. It works offline without a trainer or course.
The result applies from your next ride.

Run the test at the window size and power mode you normally use. **Cancel**, **Esc**, switching
apps or resizing the window cancels the test and keeps your previous settings.

![Testing graphics performance](../images/graphics-benchmark/preview.jpg)

You can also choose **Quality** yourself: **Low**, **Medium**, **High** or **Ultra**. If riding
is slow or jerky, choose a lower level and leave the details on **Auto**. If Low is still
slow, try a smaller window.

### Riding without 3D

Turn **Ride in 3D** off if this device is too slow for the 3D world. Rides then show the map,
elevation, power and heart rate, which needs far less graphics
power and memory, and they start sooner. If velo^orbit finds the
graphics too weak, it suggests this before a ride. On Android it turns 3D off by itself and tells
you; turn **Ride in 3D** on to use 3D anyway. You can also
[turn 3D off for one ride](Devices-and-riding.md#riding-without-3d).

### Graphics details

Leave details on **Auto** to follow the quality preset. Use **All details as the preset** to
reset any adjustments. Changes apply from the next ride.

| Setting | What it changes |
|---|---|
| Shadows | Their sharpness and distance |
| Ambient occlusion | Soft shading in corners |
| Reflections on water | Reflections of the surrounding land |
| Bloom | Glow around bright light |
| View distance | How far you can see scenery |
| Tree density | How many trees are shown |
| Grass | How far grass is shown |
| Anti-aliasing | Smoothness of edges |
| Render scale | Lower it for better performance at a softer picture |
| Frame rate limit | Maximum frames per second; Auto is 60 |
| V-Sync | Prevents visible splits in the picture as it moves |

Use **Full screen**, **F11** / **Alt + Enter**, or the full-screen icon in the ride controls
to fill the display. **Esc** returns to a window. Graphics and full-screen choices stay with
this computer. To make text and buttons larger, change your system's display scaling.

![Graphics settings](../images/app/settings-graphics.png)

## Courses

**Keep courses ready to ride** is on until you turn it off, so repeat rides start at once
instead of building the world again. A world takes about **1 GB per 100 km**; the tab shows
the total space used. Saved worlds take at most 10 GB (5 GB on Android) unless you choose
another limit: when they need more, those ridden longest ago are removed first, and the course
you rode last always stays. A course's world
is saved once all of it is built, which goes on while you ride it the first time. If you
leave that ride early, building goes on while velo^orbit stays open, and opening the course again
picks it up. Riding another course stops it; riding this course again while velo^orbit is still
open carries on from where it stopped.

- Under **Kept worlds**, press a course's bin to free its space. The course stays in your
  library, but its next ride takes longer to prepare.
- When **Regenerate world** appears on a course page, press it to update that saved world.
  You can keep riding the saved version until you choose to update it.
- Turning **Keep courses ready to ride** off removes saved worlds. Course files and rides
  are kept.

### Map detail

Map detail adds what map tiles leave out: cobbled and unpaved roads, which way traffic goes
round roundabouts, what buildings are, such as garages, barns, carports and churches, and
the shapes and colours of their roofs and walls where the map has them.

To download extra detail for the places you ride:

1. Enable **Download map detail**.
2. Press **Add a region…** and choose a country or part of one. Check the download size,
   then press **Download**.
3. Wait until the region shows a date under **Regions**.
4. Open or import a course in that region to apply the detail.

Downloads can use several gigabytes. The stop button pauses a download; adding the region
again resumes it. Beside a region, the download button checks for an update and the bin
deletes it. Turning **Download map detail** off deletes all downloaded regions after confirmation.

Before sharing or syncing a course, open it once to include the downloaded detail in its
`.oqc` file. The other device can then ride it offline.

When an velo^orbit update adds to map detail, velo^orbit prepares your downloaded regions again in the
background after starting. A region's detail is used again once it shows a date. Courses
you prepared earlier get the added detail the next time you open them.

![Course settings](../images/app/settings-courses.png)

## Sound

**Play a chime with the ride's moments** switches milestone sounds on or off for this device.
**Play the chime** previews the sound. Setting your rider's **Voice** to **Off** also silences it.

**Wind sound** and **Bicycle sound** set the volumes every ride starts with. Set both to 0 if you
never want these sounds. To change them for one ride, use the course options or
**Settings → Ride** during the ride; the next ride starts from these defaults again. The video's
sound stays in the course options.

## About

Find your velo^orbit version and licences under **About**. When reporting a problem, press **Copy**
and paste the version details into your [bug report](https://github.com/hanlexon/velorbit/issues).
Attach the log of the run that went wrong too, `velorbit.log`, or `velorbit.log.1` if you have
started velo^orbit again since:

| Device | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%\velorbit` |
| macOS | `~/Library/Caches/velorbit` |
| Linux | `~/.cache/velorbit` |

### Updates

velo^orbit checks for updates when it starts and tells you outside a ride.

| Device | How to update |
|---|---|
| Windows | Choose **Update now** and allow the installer to make changes. velo^orbit restarts afterwards |
| Android | Choose **Update now**, allow installation if asked, then open velo^orbit again |
| Linux | Choose **Update now**. velo^orbit replaces its folder with the new version and restarts |
| macOS | Choose **Open the release page**, download the new version and replace your copy |

Updates keep your rides and settings. If Android blocks installation, see
[Android setup](Getting-started.md#on-an-android-tablet).

On Linux, the update replaces the whole folder you extracted velo^orbit into. Don't keep files of
your own in that folder: they are removed with the old version. If velo^orbit only offers the
release page, its folder cannot be changed: move the folder somewhere you can write to, such
as your home folder, or download the new version from the release page. Versions released
before Linux updates existed open the release page: download the next version once by hand.

**What's new** opens release notes. **Later** postpones the reminder until the next start.
Turn off **Look for updates when velo^orbit starts** to disable automatic checks on this computer,
or press **Check for updates** to check now.
