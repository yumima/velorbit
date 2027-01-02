# Velorbit plan

Velorbit is a free indoor cycling app for smart trainers, forked from ORQWA 0.7.0. This plan
covers what Velorbit adds on top of ORQWA. ORQWA's own roadmap stays in [../PLAN.md](../PLAN.md).

## Principles

- **Everything runs on the rider's computer.** No Velorbit server, no third-party service in
  between. Sign-ins to other services are the rider's own and stay on their computer.
- **Velorbit connects, the rider decides.** What a service asks of the rider's account
  (a plan, an API client) is between the rider and that service; Velorbit makes the
  connection easy and says plainly when a service refuses.
- **Fewest steps.** Once connected, things happen by themselves: rides upload, routes are
  there to pick.
- **No new dependencies** without the maintainer's agreement.

## Hardware first supported

| Hardware | Role |
|---|---|
| Wahoo KICKR CORE 2 with Zwift Cog | Trainer: grade over FTMS, virtual gears in the app |
| Elite Suito-T with Zwift Cog | Trainer, the same way |
| Zwift Ride smart frame (on a KICKR CORE 2) | Shifters, steering and buttons over Bluetooth |

## Design

### Routes from Ride with GPS (R323, R324, R325, R335)

Ride with GPS serves no route without a signed-in user, and its OAuth needs a client secret an
open-source app cannot keep. Three ways in, from no setup to most automatic:

1. **Route files** (R323): GPX, TCX and FIT, as Ride with GPS, Strava, Komoot and Garmin
   Connect export them, recognised by content and kept as GPX. Pick with **Import**, or drop
   the file on the window.
2. **Find on Ride with GPS** (R324): opens ridewithgps.com in the rider's own browser, where
   they are signed in already. The route they export is picked up from their Downloads folder
   as soon as the download finishes and prepared as a course. No save dialog, no import step.
3. **Ride with GPS as a connected app** (R325, R335): with the rider's own API key and a
   one-time sign-in (only the token is kept), rides upload as trips, and their routes and
   collections are listed in Courses.

### Connected apps (R336)

intervals.icu, Strava and Ride with GPS share one place, **Connected apps**, on the rider's
card. Each connected app does what its service supports: upload rides, hold routes, hold the
training plan. Credentials live in the rider's `accounts.toml` (owner-only on Linux and macOS).

- A newly connected app that takes rides uploads them automatically; the rider can turn it off.
  Ride with GPS starts with uploads off, as riders connect it for routes.
- An upload that fails for a passing reason (offline, a service error) waits in the rider's
  `upload-queue.json` and is tried again on the next ride kept, the next start and when the app
  is connected again. A refused sign-in marks the app to reconnect; its uploads wait for that.
- With Ride with GPS connected, **Courses → Ride with GPS** lists the rider's routes and
  collections, searches them, and takes a pasted link. A route picked again opens the course
  made from it. Not connected, the button falls back to the Downloads pickup (R324).

### Zwift Ride controllers (R337)

The Ride's controllers speak the Click v2's protocol: the same service, handshake and button
map, with device types 7 and 8 and four more buttons (the shift-down paddles, the side buttons).
They are a shifter model of their own, `zwift_ride`, with fourteen buttons and their own
assignments; the halves pair into one device like the Click v2's pods.

### Brand (R338)

The app, window, installers and docs say Velorbit (ADR 0100). The wordmark draws the two "o"s
of velorbit as a bicycle's wheels joined by its frame; the bicycle alone is the icon, and the
loading spinner turns its wheels' spokes. Code and file formats keep ORQWA's names.

### Contributing (R339)

Contributors accept [CLA.md](../../CLA.md) by commenting its sentence on a pull request; the
`CLA` workflow checks every commit's author and sets the status main requires (ADR 0101).
Every pull request gets a Copilot review and the maintainer's approval as code owner.

## Tasks

Each task is one PR: build, review, fix and test, a visual check, then merge.

- [x] 1. Route files: GPX, TCX and FIT import; drop a file on the window (R323)
- [x] 2. Ride with GPS connected app: sign-in and trip uploads (R325); routes, collections,
      links and route download in the core, for task 4
- [x] 3. Find on Ride with GPS: the Downloads pickup (R324)
- [x] 4. Connected apps: the screen, Ride with GPS routes in Courses, automatic uploads by
      default, retries (R336, R335)
- [x] 5. Zwift Ride smart frame controllers (R337)
- [x] 6. Logo and Velorbit name in the app, installers and docs (R338)
- [x] 7. Contributing: CLA, code owners, Copilot review, owner approval (R339)
- [x] 8. Packages: Linux AppImage that installs itself into the menu and dock, a one-line
      installer, uninstalling from Settings → About everywhere (R343, replacing R340's tarball),
      Windows MSI, one macOS disk image for Apple silicon and Intel (R344); first release, 0.8.0
      (2026-12-07). CI checks that each new Windows installer upgrades the last release in place.
- [x] 9. Website: hanlexon.github.io/velorbit, with the one-line Linux installer
- [x] 10. Ride with GPS routes by a pasted link, without an account (R341)
- [x] 11. Devices: auto scan on opening, one list of devices found and connected, each with its kind,
  signal and one button: Connect, Use instead, Disconnect or Try again (R342)
- [x] 12. Automatic updates on Windows and Linux, on unless turned off; checked every 6 hours,
  verified by SHA-256 (R345)
- [x] 13. Public route library beside My routes: searched and filtered like courses, updated
  daily, contributed through GitHub, seeded from the maintainer's collection (R346, ADR 0102)
- [x] 14. Route lines on cards coloured by gradient (R347)
- [x] 15. Elevation profile coloured by gradient by default (R349)
- [x] 16. Light and dark appearance, chosen in Settings (R348)
- [x] 17. CI on demand; a release is one command, built from main and tagged once it built
  (ADR 0103)
- [x] 18. Laptops and desktops only: no Android app, APK or Android-only checks (R351)
- [x] 19. Route lines crisp and thin, on a distance grid where a card has no map (R352)
- [x] 20. Linux install: a rider rolling as progress, a desktop shortcut, how to start and
  uninstall it when done (R353)
- [x] 21. Strava without a subscription: Upload to Strava opens its upload page with the ride
  ready to paste; connecting stays for subscribers' automatic uploads (R354)
- [x] 22. Uploads named after the route, without the date, and a Velorbit link in the
  description (R356)
- [x] 23. A smart trainer's own power and cadence show as connected on the Devices tab (R357)
- [x] 24. Labelled Pause and End ride in the ride bar; Upload on the summary right after a ride
  (R358)
- [x] 25. The core's log kept in `velorbit.log` for bug reports (R359)
- [ ] 26. Android tablets again, as development builds from full CI runs; an APK in releases
  waits for Velorbit's release key and Google's developer verification (R360). Real-tablet
  test: [android-tablet-test.md](android-tablet-test.md)
- [x] 27. A swipe that starts on a slider scrolls the page instead of moving the slider
  (R361)
- [x] 28. A world's build progress stays in sight above Ride on short or crowded pages (R362)
- [x] 29. Gear display (R363): on virtual gears the HUD's panel, in the ride view and the
  overlay, ends with the gear: a cassette with the current cog lit, the gear (19 / 24) and how
  many are left harder and easier. A shift swells the number; a press past the hardest or
  easiest gear flashes that end (the core counts such presses). Dimmed with "ERG" in ERG
  workouts, hidden on a real cassette. Replaces the "Gear N of 24" toast. Works with every
  shifter: the gears are the app's own (ADR 0003), no shifter reports one
- [x] 30. A demo clip of the gear cassette, in the ride view and the overlay: a real ride on the
  sample course recorded at a fixed frame rate with lavapipe
  (`scripts/render-gear-demo.sh`), joined into animated WebPs by a standard-library
  script (`scripts/release/animate_webp.py`; WebP, as animated PNG came to about seven times
  the size), committed under `docs/images/gear-cassette/`; a version's highlights
  (`docs/releases/<version>.md`) go above the packages in its release notes, the clips in
  0.9.4's
- [x] 31. Zwift Ride: ridden on 2026-12-09, it connected (right half first, the left as its
  partner, R337) and both halves' paddles shifted; the left half failed once
  (`le-connection-abort-by-local`) and joined on the retry. A half locked by Zwift is told
  beside the device and in the HUD, and the right side shifts alone meanwhile (R407, ridden
  2026-12-14)
- [ ] 32. Optional, after 29 is ridden: read the trainer's supported grade range (FTMS
  `0x2AD5`) and shade the gears that would only meet the trainer's limit on the climb ahead
- [ ] 33. Long courses start sooner: a ride already starts once the start's surroundings are
  built and builds the rest while riding (R240, ADR 0040), but the whole-route preparation
  before it (map and terrain for the whole corridor, the road index, the urban network,
  tunnels) grows with the course. Measure where a long course's wait goes, then prepare the
  slow part for the first stretch only and the rest while riding
- [x] 34. Uploads say what the ride was ridden on: the trainer by make and model, the shifter,
  then the Velorbit link; an untitled ride's name says Vel🚲rbit (R364)
- [x] 35. Pictures to post with a ride: a shot of the 3D world without the HUD, taken on top of
  the route's biggest climb (else halfway, else where the ride ends), and a summary card with
  the map, figures and profile; in the summary with Save pictures, and beside the FIT file for
  Strava's upload page (R366)
- [x] 36. For 0.9.5: the ride's card keeps where the rider lives private, as Strava's privacy
  zones do for the activity but not for its pictures: it leaves out the route
  for at least 500 m round its start and finish, with no markers there, on a map drawn and
  framed without them (R367)
- [x] 37. Public library collections: whole Ride with GPS collections taken in and grouped by
  name in Courses, leaving out what is no bike ride (R368)
- [x] 38. For 0.9.5: Intel Macs draw the 3D world instead of a black window: they start on
  OpenGL unless they have an AMD card, and the sky and colours look right there (R369, ADR
  0104). The fix in the shaders' textures is checked by count, not yet on a real Intel Mac
- [x] 39. A public route is ridden from its own window, and adding a course downloads it without
  building its 3D world, which waits for Ride (R370)
- [x] 40. Untitled rides are uploaded as "Velorbit - route", as Zwift names its own (R371)
- [x] 41. Rendered worlds are kept by default on computers, 10 GB at most: the limit, deleting
  those not ridden for long and deleting all are in the settings (R372)
- [x] 42. Untitled rides are uploaded as "velo^orbit - route", the bicycle for the "o" as the
  wordmark draws it (R383)
- [x] 43. More drivetrains on the bike's lists (Shimano 11-36, 10-45 and 10-51, SunRace 11-51,
  SRAM 10-30 and XPLR 10-44, Campagnolo Ekar 9-42, 43/30, 1× 46/38/36), teeth and crank length
  written in fields always shown, the lists following at "Custom…" (R384)
- [x] 44. A ride starts on the outer chainring, in the cog nearest the trainer's real gear, never
  cross-chained (R385)
- [x] 45. Synchronized, compensating or by-hand front shifting per bike, as Di2 and SRAM AXS
  shift, synchronized by default; one gear harder or easier shifts synchronized (R386)
- [x] 46. Custom teeth, crank length, make and wheel written beside their list, on its row,
  shown at "Custom…" or "Other…" only; the bike form fits without scrolling (R387)
- [x] 47. The riding position leaves the bike form: it is chosen while riding, in the ride's
  Profile tab (R388)
- [x] 48. A bike's drivetrain shown as "Chainring: 50/34, Cassette: 11-34, Crank Len: 172.5 mm"
  instead of its gear count and ends (R389)
- [x] 49. The whole Devices tab in the ride settings, the same tab lent for the ride: choose,
  search, reconnect and set up devices without ending the ride; the Devices page scrolls instead
  of pushing the tabs off the screen (R390)
- [x] 50. velo^orbit's own usage guides in the repository (`docs/guide/`), from the wiki at the
  fork, saying what comes from ORQWA; each release links its own (R391, ADR 0108)
- [x] 51. Each device once on the Devices tab: the list under the scan has only the other
  devices found, the rows say how theirs are doing (R392)
- [x] 52. Devices as a list with the one pressed in full beside it, or over it in a narrow
  tab; the bike under Profile only (R393)
- [x] 53. Line drawings of each kind of device in its details, with marked spots explaining
  the trainer's calibration and gears and each Zwift Ride, Click and Click v2 button (R394)
- [x] 54. Battery gauges in the list and the details; the guide's Devices pictures (R395)
- [x] 55. Android keeps built worlds by default, within 5 GB, so a ride on a tablet starts at
  once instead of building its world every time (R396)
- [x] 56. A Zwift Ride's or Click v2's half asleep at connect joins once it wakes, so both sides
  shift (R397)
- [x] 57. A device back after a drop reconnects at once; the ride pauses when the rider stops
  pedalling and goes on as they pedal (R398)
- [x] 58. Bright maps on the course cards, and maps on the Public library's cards, which had none;
  courses' dark pictures are redrawn as their cards are seen (R408)
- [x] 59. A course's hills come from its file where the terrain model is coarse, as in China: it
  climbed up to 3.8 times too much there (R409)
- [x] 60. No slopes impossible for a road where the terrain is coarse: gorge roads no longer climb
  the cliff beside them (R410)

## Needs the rider or the maintainer

- Velorbit 0.9.5 on an Intel Mac without an AMD card: whether the window, the sky, the ground and
  the roads draw, and how smoothly (R369).
- A ride on each trainer and the Zwift Ride frame: what the code can't check by itself.
- A ride on the rider's Mac (0.9.9) that never moves: trainer and shifter connected, the clock
  runs, no watts and no movement; other Macs ride. Needs `velorbit.log` from that run, the
  trainer model, and what Devices showed before Ride.
- The Zwift Ride that failed to connect: its firmware version (Zwift Companion) and
  `velorbit.log` from that attempt, for task 31.
- Code signing: an Apple Developer account for macOS, SignPath or similar for Windows. Until
  then, macOS asks to open the app with right-click → Open, and Windows SmartScreen warns once.
4. [x] The HUD's gear figure shows a green or red dot under the chainrings and the cassette for whether the shifter's left and right buttons work (R399).
5. [x] A trainer's power moves the bike without losing the chain's share twice; calibration uses the values as sent; the log notes the trainer's asked and measured figures (R400).
6. [x] Each battery on a device's sketch shows its level in percent under it (R401).
7. [x] An uncalibrated trainer's rollout is learned from its speed and cadence while riding (R402).
