# ADR 0034 — Graphics calibration from rendered frames

- Status: accepted
- Date: 2026-10-26

## Context

Choosing a graphics preset by hand requires trial rides (#353, R151). Device names cannot
reliably predict performance across GPUs, rendering backends, screen resolutions and power
modes. A calibration must work before a rider imports a course, without network requests,
and preserve their course, devices, ride history and settings on cancellation.

## Decision

Settings → Graphics offers **Benchmark graphics**. A separate viewport draws a deterministic
offline road, village, dense forest, grass and water using `RideWorld`, the production mesh
conversion, instance selection, model loaders, shaders and quality presets. Its 3D target is
the main window's current render resolution. It owns its world and environment; the loaded
course is never replaced. The fixture is built in Rust and adds no downloads or assets.

Every preset from Low to Ultra has three seconds of shader warm-up followed by three seconds
of frame samples. Uploads and background ground simplification finish before timing starts.
Wall time is measured between `RenderingServer.frame_post_draw` signals, so it includes CPU
and rendering costs rather than a smoothed FPS counter. A repeating camera pan covers the
same views for each preset. The frame cap and V-Sync are temporarily disabled.

The Rust application layer chooses the highest preset whose 95th-percentile frame time is
within the 60 fps budget with 5% scheduling tolerance. Repeated stutters therefore fail even
when average FPS is high. If none meets the target, Low is selected and the rider is told it
was below target. Only a complete run can yield a result. Applying it atomically saves the
preset and clears every detail override in `computer.toml`, including the frame cap and
V-Sync overrides, so the next ride uses what was measured with the usual 60 fps cap.

Cancel, Escape, closing the preview, application focus loss, resizing the main window or a
two-minute timeout discards the run. Completion and cancellation restore the previous live
frame cap, V-Sync and global shadow-atlas size before closing the preview. Headless rendering
cannot calibrate hardware. No ride is started, recorded or uploaded.

## Consequences

The result is a starting preset for this resolution and power mode, not a promise that
every course holds 60 fps: dense cities, weather and thermal throttling can differ from the
bounded workload. Riders can rerun after changing display or power mode, and choose manually.
No generator or stored-world version changes, dependencies or network endpoints are needed.

Rust tests cover warm-up, preset selection, stutters, incomplete and invalid samples and
atomic settings updates. The Godot smoke test covers the binding, application and cancelled
settings, and can exercise the actual preview under software Vulkan. Software-renderer FPS
is not evidence for native GPU performance; native runs remain the way to check calibration
on macOS, Windows, Linux and Android hardware.

## Amendment 2026-10-27 — Physical pixels and an isolated preview

On an M5 Pro, the 2722 × 1710 pixel window reported a 5444 × 3420 texture size at a UI
scale of 2. Godot's window texture metadata includes its stretch transform
([upstream issue](https://github.com/godotengine/godot/issues/110922)); reading the actual
framebuffer image confirmed 2722 × 1710. Calibration had therefore drawn four times the
pixels a ride would draw. The preview now takes the physical `Window.size`, independent of
the interface scale, and reports those dimensions with its result.

The main viewport's 3D is suspended while the separate preview runs. A hidden ride still
owns its camera and post-processing, which otherwise add a second 3D workload even though
its geometry is hidden. Its original `disable_3d` value is restored alongside the other
rendering settings. Settings is hidden before the exclusive preview opens, then shown with
the result (or cancellation): two exclusive children of the root window conflicted on macOS.
The rendered regression opens Settings first and exercises a non-unit interface scale.
The preview shows rolling live FPS; completion shows measured FPS and physical dimensions,
and each preset's mean FPS and p95 are logged for diagnosis. The native
[M5 Pro comparison](../benchmarks/graphics-calibration.md) selected Ultra at 81.5 fps after
these fixes, with the selection budget unchanged.

## Amendment 2026-12-31: graphics too weak for 3D (R426)

A ride can leave the 3D world out, and riders with weak graphics are told so. What counts as weak
follows this ADR: it is measured, not read from the device's name. Below 30 fps at the lowest
quality the world is too slow to ride with; between that and 60 fps the rider decides. The
benchmark measures its chosen preset's 95th percentile. A ride at Low measures the mean of the
first ten seconds in a row spent over the 60 fps budget, unless the rider limited the frame rate. The
result is kept in `computer.toml` with the adapter's name, so another graphics card starts
unmeasured. The one case known without measuring is a renderer on the processor (Vulkan's CPU
device type, or llvmpipe, SwiftShader and Microsoft's Basic Render Driver by name).

With 3D off, `RideScreen` moves the map and profile panels to the middle, and the root viewport's
`disable_3d` is set with `RideWorld` hidden. With 3D on in the settings the world is
still built, so that it can come back during the ride, but nothing of it is uploaded meanwhile, and the ride does not stop if
it fails (`App::ride_without_world`). Back in 3D, a rider riding alone waits for the surroundings as
after a jump. With 3D off in the settings no
world is built at all (`App::ready_world`), alone or in a group, which saves tablets the memory and
the preparation; such a ride has no 3D to turn on, whatever is set meanwhile.

The see-through map (R428) lets the window through as the overlay does, and lets the map draw its
land faintly. The map's panel stops clipping meanwhile, as its clip mask would take the route's
opacity as well. Without 3D, `Main` halves the frame limit unless the rider set one.

## Amendment 2027-01-01: Android leaves 3D out by itself (R433)

A tablet at the handlebars is a poor place for a question, and a weak one may not get through a
3D ride, so there the suggestion becomes the default. `App::skip_weak_3d` turns 3D off for the
session when the start page opens, before a course or a group's lobby builds a world. It is not
saved as the rider's choice until a ride has told them, so a faster benchmark before that turns 3D
on again. A rider's own choice always wins.

An Android device without working Vulkan falls back to Godot's Compatibility renderer. That counts
as weak unmeasured, like drawing on the processor: it is the renderer in use, not the device's
name. A device wrongly judged needs one tick in the settings.

As a slow ride now costs the rider 3D, rides leave out a warm-up of 15 seconds after the world
comes up, when shaders compile and the world uploads (`FrameWatch`).
