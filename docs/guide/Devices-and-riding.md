# Devices and riding

## Devices

1. Wake your trainer by pedaling. Put on your heart-rate strap if you use one.
2. Open **Devices** and press **Trainer** (or the sensor or shifter) in the list.
3. Press **Search**, or choose it from the list beside **Search**.
4. Wait for **Connected** and check that readings appear.

The list on the left shows each device at a glance: a green dot when it's connected, and its
state in words when it isn't. Press one to see its details: its choice on top, then a sketch of
the device beside its settings. Hover over or tap a marked part or button in the sketch to see
what it is or does. Battery levels are written under the sketch, for each side of a Zwift Ride
or Click v2. On a small screen, and in **Ride settings**, the details open over the list; press
**Done** to go back.

velo^orbit remembers your devices for each rider and reconnects them automatically. Choose **None**
to disconnect one.

If a device is **Not found** or **Failed**, wake it, close other apps connected to it and
press **Scan for devices**: it reconnects your devices, then looks for others nearby. Devices
it finds that you're not using are listed under it; **Connect** or **Use instead** switches to
one. To try a ride without hardware, choose **Fake trainer**.

![Connecting devices](../images/app/devices.png)

### Tested devices

| Device | Used for |
|---|---|
| Wahoo KICKR CORE 2 | Trainer, power and cadence |
| Tacx NEO 2 Smart | Trainer, power and cadence |
| Elite Direto X | Trainer, power and cadence |
| Zwift Click (original) | Virtual shifting |
| Zwift Click v2 | Shifting and buttons; see the left-pod setup below |

Other compatible Bluetooth trainers and sensors may work too. Trainers connect through
Bluetooth FTMS or Tacx FE-C over Bluetooth. An ANT+ dongle is not needed.

### Power meter

Connect a Bluetooth power meter alongside your trainer to use its readings for speed, ride
figures, recording and analysis. If it disconnects, velo^orbit uses the trainer's power until it
returns. Select the meter after searching.

In ERG workouts, the trainer uses its own power reading to control resistance. Your meter
may show a slightly different value.

### Cadence

Under **Cadence**, select **Automatic**, **Trainer**, **Power meter**, or a cadence sensor.
**Automatic** uses a connected cadence sensor first, then the power meter, then the trainer.
If the selected source stops sending readings, velo^orbit uses another available source.

## Trainer setup

Press **Trainer** under **Devices**. Beside the trainer's sketch, **Trainer setup** holds how
your trainer is set up. It belongs to the trainer: every rider on it shares it. Changes apply
at once, during a ride too.

| Setting | Use it for |
|---|---|
| Drivetrain | **Single cog: virtual gears** for a single cog such as the Zwift Cog (the default), or **Cassette: shift on the bike** |
| Real gear | How far your trainer rolls per pedal turn. velo^orbit measures it in your first minute of steady pedalling, or exactly when you calibrate. Until then, enter your chainring and cog |
| Speed | **From cadence and gear** (the default): your legs drive the bike through the gear, as on a bike. **From power, as on the road**: your watts move the bike; the fake trainer starts on this |
| Difficulty | With speed from power: how much of a climb the trainer brakes |

With speed from cadence and gear, the trainer brakes the whole climb for your weight and gear,
so holding a cadence in a big gear on a climb takes the power the road would. If the trainer
can't brake your gear that hard, velo^orbit says **Trainer can't brake this gear fully — shift
down or calibrate it**, and your speed follows your power until it can.

The **Calibrate** button is amber until you calibrate and reads **Calibrated** in green after.
Calibrating takes a minute of steady pedalling and measures how far the trainer rolls and how
hard it brakes. If velo^orbit has had to adjust the trainer's braking to match the road, Trainer
setup says by how much; calibrating measures it exactly.

## Virtual gears

With a single cog, use **↑** and **↓** to shift through your bike's gears. **Page Up** and
**Page Down** shift the chainring, or the cassette on a bike with one chainring. ERG workouts
hold their target power in any gear.

### Your bike's gears

Set up your bike under **Profile**: its chainrings, cassette and cranks. Pick
them from the lists. If yours aren't listed, choose **Custom…** at the bottom of the list and
type them in the box beside it, such as `53/39` for chainrings,
`11-13-15-17-19-21-24-28-33-39-45-51` for a cassette, or `168` for crank length in mm.

**Front shifting** works as on electronic groupsets such as Shimano Di2 and SRAM AXS:

- **Synchronized** (default): the right paddles of a Zwift Ride reach every gear. The front
  changes chainring by itself near the end of the cassette, and the rear moves two cogs to even
  the step, such as from 50 × 24 to 34 × 19.
- **Compensating**: you change chainring with the left paddles, and the rear moves two cogs.
- **By hand**: each paddle moves only its own derailleur.

**↑** and **↓** always shift as Synchronized does. A ride starts on the outer chainring.

To assign a shifter's buttons, press the pencil beside it under **Devices**. Choose actions
for a press or hold, such as shifting, pausing, changing camera or adjusting workout intensity.
Assignments are saved for each rider and shifter type.

### Shimano Di2

1. In Shimano E-TUBE, assign the hood buttons to D-Fly channels.
2. Search for and select the shifter in velo^orbit's **Devices** tab.
3. Press its pencil to assign each channel's press, hold or double press.

### Zwift Click

For the original Click, wake it and select it under **Devices**. **+** shifts up and **−**
shifts down. Close Zwift and Zwift Companion before connecting it to velo^orbit.

For **Click v2**, wake both pods, then select **Zwift Click v2**. **+** and **−** shift by
default; all ten buttons can be assigned a press and hold action.

The v2 **left pod** needs unlocking through Zwift about every 24 hours to work reliably.
If **−** and the arrows stop working while the device still says **Connected**:

1. Close velo^orbit and any command-line trainer test.
2. Open the Zwift app and log in. A free account is enough.
3. Connect your trainer and Click v2 on Zwift's connection screen. Leave them connected for
   10–30 seconds and try a button.
4. Quit Zwift, reopen velo^orbit and reconnect the Click v2.

To use virtual shifting without Zwift, keep **+ → Shift up** and assign the right pod's
**B → Shift down** under the shifter's pencil. The right pod works without unlocking.

### Zwift Ride

Wake both controllers, then select **Zwift Ride** under **Devices**. The paddles shift as on a
bike:

| Paddle | Bike with two chainrings | Bike with one chainring |
|---|---|---|
| Left up | Outer chainring (harder) | Smaller cog (harder) |
| Left down | Inner chainring (easier) | Larger cog (easier) |
| Right up | Larger cog (easier) | Larger cog (easier) |
| Right down | Smaller cog (harder) | Smaller cog (harder) |

Press **Shifter** under **Devices** to see your shifter with each button in the colour of
what it does on the bike you ride: orange for the chainring, blue for the cassette. Hover over
or tap a button to see its action. What each button does is listed beside the sketch, where
you can change it.

While you ride, a dot under the chainrings in the gear figure shows whether the shifter's left
buttons work, and a dot under the cassette its right buttons: green when they work, red when
they don't. If the left dot is red, the left controller was asleep when velo^orbit connected:
press any button on it. velo^orbit adds it within a few seconds, without dropping the right one.
Both controllers' battery levels show under the shifter's sketch once both are connected.

Zwift Play is not supported.

## During a ride

Your ride figures and workout targets are on the left. The map, elevation, active climb and
**Riders** are on the right, fitting without scrolling at 1280 × 720. The controls are at
the bottom left. The chevron hides or shows them. The small buttons just above them switch the
camera, move it round you to the left or right, and bring it nearer or take it further away.
In first person they turn your head instead.

![The riding screen](../images/app/ride.jpg)

When you stop pedalling for a few seconds, the ride pauses, and it goes on as soon as you pedal
again. Coasting down a descent doesn't pause it, and group rides never pause by themselves. If
you'd rather pause only by hand, set **Pause** to **Only when you pause** in your profile. A
pause you make yourself, with **P**, space or a mapped shifter button, stays on until you
resume it.

If a device drops during the ride, velo^orbit reconnects it the moment it is back. For a Zwift
Ride or Click whose light has gone out or turned green, press a button on it to wake it.

| Key | Action |
|---|---|
| **P** or space | Pause or resume |
| **C** | Change camera: chase, first person, drone |
| **Shift + ←** / **Shift + →** | Move the camera round you to the left / right, in eight steps; in first person, look left / right |
| **Shift + ↑** / **Shift + ↓** | Camera nearer / further away; in first person, look up / down |
| **S** | Ride settings |
| **O** | [Overlay](Overlay.md) |
| **↑** / **↓** | Shift virtual gears |
| **H** / **E** | Trainer difficulty 10 % harder / easier |
| **I** / **L** | Workout intensity 5 % higher / lower |
| **N** | Next workout step |
| **M** / **.** / **,** | Music play/pause, next, previous |
| **F11** or **Alt + Enter** | Full screen |
| **Esc** | Close a dialog or leave full screen |

Pausing releases trainer resistance and stops the ride clock. The yellow **Paused** banner
stays at the top until you resume. Use the play button, **P** or space to resume.

![Paused workout](../images/app/ride-paused-banner.png)

Use the gear button in the control bar or press **S** to open **Ride settings** while riding
or paused. Change the camera, weather, season, workout, devices or
[HUD](Ride-HUD.md). Changes apply as you make them.
Choose **Back to ride** to close settings. A paused ride stays paused until you resume.

Use **Profile** to change rider settings during a ride. **Devices** has everything the start
page's Devices tab has: choose or search for a trainer, sensor or shifter, set up the shifter's
buttons, and see each device's state. A device you choose connects at once and
serves the ride under way. **Scan for devices** reconnects any that dropped, then looks for
others. Choose **Finish & save** in Ride settings to end the ride and open the summary. If you stop a solo course early, velo^orbit first asks whether
you'd like to [continue another day](Courses.md#continue-another-day).
To end without saving, choose **Abort without saving** in Ride settings, then confirm.

If you close velo^orbit on a computer during a recording, it asks before quitting. Choose
**Cancel** to return to the ride, then use **Finish & save** in Ride settings to keep it.

To change the trainer's difficulty or where your speed comes from during a ride, open
**Ride settings → Devices → Trainer**.

On the map, click **Close** to switch to the whole **Route**, and click again to follow your
position. For a pacer or a previous ride to race, see
[Ghosts and pacers](Ghosts-and-pacers.md).

### Wind and bicycle sound

Adjust **Wind sound** and **Bicycle sound** in the course options or under **S → Ride**.
Set a slider to **0 %** to mute it. In rainy weather, Wind sound also controls rain volume.
Video rides use the video's sound; workouts without a course have no riding sound.

### Moments

Milestones, records and completed workout efforts appear briefly at the top of the screen
with a chime. Choose **Voice** in your rider settings for cheering messages, plain facts or
**Off**. This changes the messages' style, not voice chat.

Turn the chime off under **Settings → Sound**. In the overlay, messages appear in its top bar.

![A climb record notification](../images/app/ride-moment.png)

### Music

Start playback in your music app, then return to velo^orbit and use **M**, **.** and **,**:

- **macOS:** use Spotify or Apple Music. Allow control when macOS asks. If permission was
  denied, enable it under **System Settings → Privacy & Security → Automation → velo^orbit**.
  If both players are open, velo^orbit controls Spotify.
- **Windows:** use a player or browser tab that responds to your keyboard's media keys.
- **Linux:** install `playerctl`, open a player such as Spotify or VLC and start a track.
- **Android:** use the music player's own controls.

<details>
<summary>Linux music setup and troubleshooting</summary>

Install `playerctl` with your distribution's package manager:

| Distribution | Command |
|---|---|
| Ubuntu, Debian, Mint | `sudo apt install playerctl` |
| Fedora | `sudo dnf install playerctl` |
| Arch, Manjaro | `sudo pacman -S playerctl` |

Keep the player and velo^orbit in the same desktop session. Load a track and start it; next and
previous also need tracks in the playlist.

- **No such file or directory** mentioning `playerctl`: install it with the command above.
- **No players found:** open a compatible player in this desktop session and start playback.
- **No player could handle this command:** load a track or try another player.

</details>

## Remote

Use a phone or tablet as a remote, with nothing to install:

1. Under **Devices → Remote**, enable **Phone or tablet**.
2. Connect the phone to the **same Wi-Fi** as the computer.
3. Scan velo^orbit's QR code with the phone's camera, or open the displayed address in its browser.
4. If your computer asks to allow incoming connections, allow velo^orbit.

![Connecting a phone remote](../images/app/devices-remote.png)

During a ride, use the remote's buttons to shift and control the ride. Press the pencil beside
**Remote** to assign or hide buttons for your rider. On a 3D ride, assign **Camera round to
the left**, **Camera round to the right**, **Camera nearer** or **Camera further away** to
move the camera from your phone. In first person, the round buttons turn your view in the
opposite direction. **Camera nearer** looks up and **Camera further away** looks down.

Between rides, use the arrows, **OK** and **Back** to choose and start a course or workout.

To end the ride, hold **Finish & save** for one second, until the red bar fills.

![The remote between rides and during a ride](../images/app/remote-pages.png)

Bookmark the remote page to use it again. It keeps the screen awake; on iPhone or iPad, touch
the page once to enable this. If the screen still locks, turn off auto-lock for the ride.

The **Remote** row shows **Connected** when the page is open. Use **Code** to show its address
again. **New address** stops phones with the old link from controlling the ride; scan the new
code on the phones you want to keep using.

Keep the link private and use a trusted home network. Mobile data and guest Wi-Fi that keeps
devices apart cannot reach the computer. If velo^orbit reports that its port is in use, change
**Port** beside the code; the default is **8571**.

## Linux Bluetooth

If **Search** reports **no Bluetooth adapter found**, check that Bluetooth is enabled in
your desktop settings and airplane mode is off. If you use a USB adapter, check that it is
plugged in.

If Bluetooth works in the desktop but not in velo^orbit, include your distribution, velo^orbit version
and [Technical details](Riders.md#language-and-error-details)
in a bug report.

<details>
<summary>Further Linux checks</summary>

In a terminal, `bluetoothctl list` shows detected adapters, `rfkill list` shows blocked radios,
and `systemctl status bluetooth` checks the Bluetooth service. Include these results in the
report if possible. A virtual machine or container also needs access to the adapter.

</details>

Pair audio headsets in your desktop settings. In velo^orbit, choose them under
[Group Rides audio settings](Group-rides.md#linux-audio-and-headsets).

## Trying courses with the fake trainer

Enable **Fake trainer** under **Devices** to try courses and workouts without hardware.
Use **+** / **−** or the bottom bar to change speed, and click the map or elevation profile
to jump along the course. After a jump, the ride waits, clock included, while velo^orbit prepares
the 3D scene around the new place, then goes on by itself. Sped-up or jumped rides do not count
towards records.
