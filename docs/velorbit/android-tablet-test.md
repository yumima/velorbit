# Android tablet test (task 26, R360)

What to check on a real tablet before ticking task 26. The emulator covers everything that does
not need a real GPU or real Bluetooth (see [ADR 0024](../adr/0024-android.md), "Tried in the
emulator"); this checklist is the rest, plus a repeat of the basics on real hardware.

## Device

- A tablet with a **working Vulkan driver** (Velorbit uses the Forward+ renderer; without Vulkan
  Godot falls back to OpenGL ES 3.0 and the realistic look is lost). Check Settings or
  `adb shell pm list features | grep vulkan`.
- **3 GB RAM or more.** The pre-3D memory check (R255) wants about 1.55 GB free after Android's
  own reservation; a 2 GB device is marginal.
- Android 10 (API 29) or newer — the app's minimum.
- Reference target: Samsung Galaxy Tab S7 (ORQWA ran smoothly on it; on Android that is the
  **Mobile** renderer by default, not Forward+ — see the [renderer assessment](android-renderer.md)).

Install: `adb install -r dist/Velorbit-android-arm64.apk`, then read the log with
`adb logcat -s ORQWA godot`.

## Rendering and performance — only a real GPU shows these

- [ ] The 3D world renders with its **real materials, lighting and sky** (not the flat fallback
      look the emulator shows): roads, terrain, buildings, trees, the rider and bike.
- [ ] The Vulkan path (the **Mobile** renderer) is in use, not the OpenGL fallback: `adb logcat`
      shows the Vulkan driver at start-up, not `OpenGL API OpenGL ES`.
- [ ] Frame rate holds at a rideable level on a long, scenery-heavy course (the HUD clock and the
      world move smoothly; no long stalls).
- [ ] Each graphics quality preset (Low → Ultra) renders and changes the load as expected.
- [ ] Season, weather and time-of-day each look right (summer/winter, clear/rain, midday/dusk).
- [ ] The minimap, climb card and gradient-coloured elevation profile draw correctly.

- [ ] **Renderer A/B** (see the [assessment](android-renderer.md)): the default is the Mobile
      renderer, which drops SSAO, SSR and subsurface scattering. Measure the frame rate at each
      quality preset on Mobile, then again with `rendering_method.mobile="forward_plus"`, and
      compare the look side by side. Confirm foliage `BACKLIGHT` and the custom shaders render
      correctly on Mobile. Record both so the maintainer can settle the renderer.

## Bluetooth — the emulator has no real radio

- [ ] A smart trainer connects (Devices tab); its own power and cadence show as connected (R357).
- [ ] **Trainer resistance follows the route**: grade up stiffens, downhill eases; trainer
      difficulty changes the strength.
- [ ] A heart-rate strap connects and its reading shows on the HUD.
- [ ] Virtual gears / a Zwift Ride frame's shifters change the gear (if available).
- [ ] A dropped device reconnects on its own after the signal returns.
- [ ] The **Nearby devices** permission prompt appears once and the scan finds real devices.

## Storage and data — confirm on real Android storage (the TMPDIR fix)

- [ ] A finished ride's `.fit` and `.json` land in
      `Android/media/io.github.yumima.velorbit/Velorbit/.../rides/`, reachable by a file manager
      or sync app.
- [ ] After **force-stopping and reopening** the app: the ride is still in History, imported
      courses are still listed, and tablet settings are kept (the history index and settings live
      in the app's private cache now, not `/data/local/tmp`).
- [ ] **Allow videos** grants the folder and a video course plays (R149).
- [ ] The storage check before a 3D world warns when space is low (R254).

## Flows on hardware

- [ ] Import a course from a GPX file and from Ride with GPS; build and ride it. Include a file
      from a sync/cloud provider (Drive, Dropbox) that may report no size, and two imports with the
      same file name, to confirm both copy and import (the `picked_file.gd` content:// edge cases).
- [ ] A workout on a course holds the target power while riding through the world.
- [ ] End ride → summary → Upload; an upload to a connected service goes through.
- [ ] The **picture-in-picture** overlay shows the HUD over another app, scaled, world not drawn.
- [ ] The phone remote (R86) controls the ride.
- [ ] Choosing a **large video** for a course from a content:// source does not freeze the UI
      while it copies (both dialogs copy on a thread), and leaves no copy in the app's `picked`
      folder once the course has its own: after an import, after **Edit course → Add video**
      (within a few seconds of the course's copy), and after cancelling either.
- [ ] **Group voice**: granting the microphone on first use is picked up without a retry
      (`group_voice_controls.microphone_allowed` reports the request, not yet the grant — follow-up).
- [ ] Touch: a tap on a slider sets it; a swipe that starts on a slider scrolls the page (R361);
      the build progress stays in sight above **Ride** while a world builds (R362).

## Updates

- [ ] With no APK in releases yet (R360), the update check on the tablet offers nothing.
- [ ] `velorbit.log` is written to the app's cache; read it with
      `adb shell run-as io.github.yumima.velorbit cat cache/orqwa/velorbit.log`.

## Notes

Record the tablet model, Android version, GPU, RAM, the world-build time for a known course and
the frame rate, so later runs compare. File anything that fails as its own issue before ticking
task 26.
