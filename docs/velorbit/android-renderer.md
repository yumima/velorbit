# Android renderer: Forward+, Mobile or Compatibility

An assessment for task 26 (R360): which Godot renderer Velorbit uses on Android, what that
costs the look, and whether to change it. One small code change follows from it (the presets now
apply SSAO and SSR only on a renderer that draws them); the renderer *choice* itself is not
decided here — only a measurement on a real tablet settles that, with the maintainer.

## What Velorbit uses today (verified)

`app/project.godot` sets no `rendering/renderer/rendering_method`, so every platform takes
Godot 4.7's built-in default (queried from the engine):

| Feature tag | Default | Platform |
|---|---|---|
| base | `forward_plus` | desktop (Windows, macOS, Linux) |
| `.mobile` | `mobile` | **Android** |
| `.web` | `gl_compatibility` | web (unused) |

`rendering/rendering_device/fallback_to_opengl3` is `true`, so any device without a working
Vulkan driver drops to the Compatibility (OpenGL ES 3) renderer. So:

- **Desktop → Forward+.**
- **Android with Vulkan → Mobile** (the real tablets riders would use).
- **Android without Vulkan → Compatibility** (the emulator with Vulkan disabled, and old devices
  like the Nexus 7).

This is the key point: Android is **already on the Mobile renderer**, not Forward+. ORQWA, on the
same engine, defaulted the same way unless it set an override.

## What the world asks for

The `app/scenes/world.gd` quality presets and the shaders in `app/shaders/` use:

- **Post / environment:** SSAO (Medium and up), SSR (High and up), glow (Medium and up),
  MSAA 2×, FXAA (Low), cascaded and soft shadows, AgX tone mapping.
- **Materials:** subsurface scattering and `BACKLIGHT` in the foliage, vegetation and plant
  shaders; `opaque.gdshader` is written around Forward+'s "alpha channel carries subsurface
  scattering" behaviour.

## Renderer feature support (Godot 4.7 docs)

| Feature Velorbit uses | Compatibility | Mobile | Forward+ |
|---|---|---|---|
| SSAO | ✔ | ✖ | ✔ |
| SSR (screen-space reflections) | ✖ | ✖ | ✔ |
| Subsurface scattering | ✖ | ✖ | ✔ |
| Volumetric fog | ✖ | ✖ | ✔ |
| Glow | ✔ | ✔ | ✔ |
| MSAA 3D | ✔ | ✔ | ✔ |
| FXAA | ✖ | ✔ | ✔ |
| Depth of field | ✖ | ✔ | ✔ |
| Screen / depth texture in shaders | ✔ | ✔ | ✔ |
| Normal/roughness buffer | ✖ | ✖ | ✔ |

`BACKLIGHT` is not in Godot's table — unverified on Mobile; check it on-device.

Rendering cost (docs): Compatibility — low base, high scaling; Mobile — medium, medium;
Forward+ — highest base, low scaling. Godot calls Forward+ "suited for desktop platforms only"
and, on mobile, "supported, but poorly optimized. Use Mobile or Compatibility instead."

## Consequences on Android today (Mobile)

- **No SSAO, no SSR, no subsurface scattering, no volumetric fog.** Directional soft shadows
  (PCSS, the sun's `light_angular_distance`) are Forward+-only too, so the sun's shadows are
  hard-edged on Android. The look is flatter than desktop's.
- **The Low → Ultra step is still large on Android** — just not through post. `world.gd` now gates
  SSAO and SSR to a renderer that draws them (keeping SSAO on the Compatibility fallback), so the
  presets no longer ask Mobile for effects it would drop. What still scales across Low → Ultra on
  the Mobile-supported levers: grass off vs. drawn far, roughly 8× the trees, ~5× the view and
  shadow distance, a sharper shadow atlas (2048 → 8192), full vs. upscaled resolution, MSAA, glow
  and building interiors. So the presets are a real choice on a tablet; they lack only the ambient
  occlusion and reflections that deepen the desktop high end.
- **`BACKLIGHT` and the custom shaders are a risk.** The shaders were authored and render-reviewed
  on Forward+ (desktop); the emulator's Compatibility fallback at least compiles them, but Mobile
  is a third backend and some constructs (alpha-as-SSS, buffer reads) may differ. Verify on-device.
- **What Android keeps:** glow, FXAA, MSAA, shadows and depth of field — most of the look.

## Options

Each is one project-setting line, per-platform; **desktop stays Forward+ regardless**, because it
reads the base `rendering_method`.

1. **Keep Mobile** (today's default). Mobile-appropriate, the fastest Vulkan path, but no
   SSAO/SSR/SSS.
2. **Force Forward+ on Android** — `rendering/renderer/rendering_method.mobile = "forward_plus"`.
   Full parity with desktop's look, but Godot warns it is poorly optimized on mobile; tablet frame
   rate is the risk, and a weak tablet may be unrideable even at Low.
3. **Force Compatibility** — `…rendering_method.mobile = "gl_compatibility"`. Runs with no Vulkan
   at all (so on the Nexus 7 too), brings SSAO back but still no SSR/SSS, and has a high scaling
   cost on dense scenes.

## Recommendation

- **Keep the Mobile renderer on Android for now.** It is the mobile-appropriate default, Forward+
  on mobile is explicitly discouraged, and Android is a development-build target (R360) — not worth
  risking frame rate on a secondary platform to regain post effects that desktop riders get.
- **Decide with data, not pre-emptively.** In the task-26 tablet test, A/B the two on a Tab S7-class
  device: the default (Mobile) against `rendering_method.mobile="forward_plus"`, comparing frame
  rate at each quality preset and the look side by side. Record both.
- **Preset mismatch — fixed.** `world.gd` now applies SSAO and SSR only on a renderer that draws
  them, so on Android the presets no longer enable post the tablet would drop, and the Low → Ultra
  gradient rests on the Mobile-supported levers it already scales (density, distance, shadows,
  grass, resolution, MSAA, building detail). If the on-device test finds the Mobile high end too
  flat, the lever to push (render scale, MSAA, shadows) is decided there with a render review.
- **Verify `BACKLIGHT` and the custom shaders** render correctly on Mobile on the device; file any
  that don't as their own issue.
- Any actual change touches the art direction ([orqwa-look](../../.claude/skills/orqwa-look)), so it
  needs the maintainer's agreement and a real-device render review.

## How to change it, if the test says to

Add the per-platform override to `app/project.godot` (it only affects mobile exports; desktop and
web are untouched):

```ini
[rendering]
renderer/rendering_method.mobile="forward_plus"   ; or "gl_compatibility"
```

Alternatively set it Android-build-only in `android/stage.py`, so the committed project stays on the
engine defaults. The base `renderer/rendering_method` is left unset, keeping desktop on Forward+.
