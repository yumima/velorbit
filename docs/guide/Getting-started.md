# Getting started

## Install

Download velo^orbit from the [latest release](https://github.com/yumima/velorbit/releases/latest).
No GitHub account is needed. Choose the file for your device; `<version>` is the release number.

| Device | Download and open |
|---|---|
| macOS 11 or newer (Apple silicon or Intel) | `Velorbit-<version>-macos-universal.dmg`; open it and drag velo^orbit to **Applications** |
| Windows 10 or 11 | `Velorbit-<version>-windows-x86_64.msi`; open it to install velo^orbit |
| Linux (x86_64 or arm64) | `Velorbit-<version>-linux-<arch>.AppImage`; make it executable, open it and choose **Install** |
| Android tablet | `Velorbit-<version>-android-arm64.apk`; open it on the tablet |

On Linux you can also install from a terminal:

```sh
curl -fsSL https://yumima.github.io/velorbit/install.sh | sh
```

It installs velo^orbit to `~/Applications/Velorbit.AppImage` with a menu entry and a desktop
shortcut, and adds a `velorbit` command. No administrator password is needed.

Requirements: Bluetooth LE, a graphics card with Vulkan or Metal, about 3 GB of disk space, and
an internet connection while a new route is prepared. Android needs a 64-bit tablet with
Android 10 or newer. Intel Macs without an AMD graphics card draw a slightly plainer 3D world.

Windows and Linux install new releases by themselves; see
[updates](Settings.md#updates). Installing, updating or
uninstalling keeps your rider data.

### Opening it the first time

macOS and Windows may block the download when you open it, including after an update:

- **macOS:** close the warning with **Done**. Open **System Settings → Privacy & Security**,
  find the message about velo^orbit under **Security**, and choose **Open Anyway**. Confirm with
  your password or Touch ID, then choose **Open Anyway** again.
- **Windows:** on "Windows protected your PC", choose **More info → Run anyway**.
  If Smart App Control blocks it without that option, velo^orbit can only run with Smart App
  Control turned off under **Windows Security → App & browser control**.

### On an Android tablet

When opening the download, allow your browser or file manager to **install unknown apps**,
then return and choose **Install**. If Play Protect warns, choose **More details → Install
anyway**. On a managed tablet, ask the administrator if installation is blocked.

If **Advanced Protection** blocks installation, turn it off under Android's **Security &
privacy** settings, install velo^orbit, then turn it back on.

Allow these permissions when asked:

- **Nearby devices** to connect trainers and sensors. Before Android 12 this is called
  **Location**; velo^orbit does not read your location.
- **Photos and videos** for synced course videos on Android 16 or newer: press
  **Allow videos** on the course page and choose **Allow all**.

In the few countries where Google already enforces developer verification, velo^orbit installs only
on devices its developer has authorised: ask by
[opening an issue](https://github.com/yumima/velorbit/issues).

Open a newer `.apk` to update manually, or use
[Update now](Settings.md#updates) in velo^orbit.
Before uninstalling on Android, export rides you want to keep and stop any data syncing:
uninstalling deletes velo^orbit's data on the tablet.

### Uninstalling

Choose **Settings → About → Uninstall velo^orbit…**, or use your system's own uninstaller. On Linux,
`velorbit --uninstall` does it from a terminal. Your rides and settings are kept unless you choose
to remove them; on Android they are deleted with the app.

## Your first ride

1. Turn on Bluetooth. Wake your trainer by pedaling and close other apps connected to it.
2. Open **Devices**, press **Trainer**, then **Search**, and wait for **Connected**.
   Connect your heart-rate strap or shifter the same way, if you use one.
3. Open **Profile** and press the pencil. Enter your weight, FTP and maximum heart rate.
   If your trainer has a cassette, open **Devices → Trainer** and choose **Cassette: shift on
   the bike** under **Drivetrain**.
4. Open **Courses → Twann – Chasseral**. Wait until it is ready, then press **Ride**.
5. Pedal to ride. Press **P** or space to pause or resume. Use the gear button or **S** to open **Ride settings**.
6. In **Ride settings**, choose **Finish ride & save**, then **Done** on the summary. Find the saved ride on **History**.

To try velo^orbit without hardware, enable **Fake trainer** under **Devices**.
See [Devices and riding](Devices-and-riding.md) for controls
and help with connections.

## The start page

| Tab | Use it to |
|---|---|
| **Courses** | Choose or import a route or video |
| **Workouts** | Start a workout or FTP test |
| **Group Rides** | Invite friends or join their ride |
| **History** | Review, export or upload a ride |
| **Analysis** | Follow your power and training over time |
| **Profile** | Choose a rider and change their settings, zones, accounts or HUD |
| **Devices** | Connect your trainer, sensors, shifter or phone remote |

The cog at the top right opens [App settings](Settings.md).
Use the arrow keys and **Enter** to navigate, or use the
[phone remote](Devices-and-riding.md#remote).
**Esc** goes back; in full screen, it first returns to a window.

![The Courses tab](../images/app/courses.png)

## A course page

Open a course card to see its map, climbs, estimated time and your best times. Choose your
ride options, then press **Ride** when preparation finishes. If it fails, the page shows an
error above the button.

After **Ride**, the ride starts once the 3D world around your start is built. The rest is
built while you ride. If you ride alone and catch up with it, for example on a fast descent
on a slow computer, the ride pauses, clock included, and goes on by itself once the world
ahead is there.

On Android, riding a course needs free storage for its 3D world, up to 25 MB per kilometre,
unless its world is kept ready to ride. If there is too little, the error says how much the
course needs. Free some up, for example under
[Kept worlds](Settings.md#courses), and press **Ride** again.

If Android reports that it could not store the 3D world, check that storage is available,
then return to the course gallery and open the course again. If this happens during a ride,
your ride pauses and stays paused. Use **Finish ride & save** in Ride settings to keep what you
have ridden before reopening the course. The error pauses only your ride. If you are the organizer,
**Finish ride & save** also ends the shared activity.

Android also checks the available memory before preparing a 3D ride. If there is too little,
the error shows the estimated additional need, what is available after a reserve for Android,
and that reserve, all in **GB**. Close other apps, reduce
[View distance](Settings.md#graphics-details), or choose a
smaller course, then return to the gallery and reopen the course. Kept courses still need
memory to ride. If memory runs short during preparation or riding, your ride pauses and stays
paused. Use **Finish ride & save** in Ride settings before reopening the course. If the memory
check itself fails, reopen velo^orbit and try again.

The pencil beside the name renames the course or adds a video. The bin deletes it; your
recorded rides are kept. To start repeat rides faster, enable
[Keep courses ready to ride](Settings.md#courses).

![A course page](../images/app/course.png)

## When velo^orbit needs the internet

Solo riding, Bluetooth devices, saved workouts, history and analysis work offline.
Import and prepare courses while online before taking them elsewhere. The sample course and
imported `.oqc` files are ready for offline use.

An internet connection is used for:

- Downloading maps and terrain when you import routes, and the maps on course and library cards
  as you browse them.
- Importing a Ride with GPS link, and the public route library.
- Preparing a video course for its first ride in 3D. The video itself can be ridden offline.
- Downloading regions when you enable **Download map detail**.
- Connecting accounts, uploading rides and fetching today's intervals.icu workouts.
- Checking for updates and downloading them.
- Group rides between homes, including voice chat. For one local network, choose **Same
  home Wi-Fi** when creating the group.

An offline GPX import can lack map detail. For the best result, import it online.
Map and terrain requests reveal the route's area. velo^orbit has no account or tracking service
of its own.

<details>
<summary>Servers and firewall settings</summary>

These are the servers velo^orbit contacts:

| Server | Used for |
|---|---|
| `tiles.openfreemap.org` | Maps |
| `yumima-downloads.yumima.workers.dev` | Only the Linux install command, not the app: adds one to the public count of downloads by country. Only the country is kept. To install without being counted, put `DO_NOT_TRACK=1` before `sh`: `curl -fsSL https://yumima.github.io/velorbit/install.sh \| DO_NOT_TRACK=1 sh` |
| `tiles.mapterhorn.com` | Terrain heights |
| `s3.amazonaws.com` | Additional terrain heights |
| `ridewithgps.com` | Public route links and library routes you add; your routes and uploads once connected |
| `raw.githubusercontent.com` | The route library's list of routes, once you have opened the library, then daily |
| `intervals.icu` | Uploads and today's planned workouts, once connected |
| `www.strava.com` | Account login and uploads, once connected; its upload page when you use **Upload to Strava** |
| `download.geofabrik.de` | Regions you add under **Settings → Courses** |
| `api.github.com` | Checking for a newer velo^orbit version |
| `github.com`, `release-assets.githubusercontent.com` | Downloading updates; opening guides, release pages and the route library's suggestion form in your browser |
| `stun.l.google.com:19302`, `stun.cloudflare.com:3478` (UDP) | Finding your internet address for group rides and command-line network checks |
| Other riders' addresses (UDP, ports 1024–65535) | Direct group connections and voice chat |
| Your local network only (UDP, port 47423 and ports 1024–65535) | [Copying a rider](Syncing-between-devices.md#copy-a-rider-to-another-device) to your other device, while that page is open |

For group rides, allow velo^orbit's incoming and outgoing **UDP** traffic. **Same home Wi-Fi**
skips internet-address lookup. You can also turn it off or choose your own **STUN servers**
under **More connection options** when creating a ride.

The phone remote uses incoming connections on your local network at port **8571**, or the
port you choose. Allow that port if your firewall asks. It contacts no external server.

During Strava login, velo^orbit briefly receives the browser's reply at `127.0.0.1`, on your own
computer only.

</details>
