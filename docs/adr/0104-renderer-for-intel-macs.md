# 0104 — Intel Macs draw with OpenGL

Status: accepted, 2026-12-09

## Context

On an Intel Mac with an Iris Plus 650 (macOS 13.7.8), Velorbit 0.9.4's window stayed black.
Godot draws on Intel Macs through MoltenVK, and the one in Godot 4.7 fails on Intel's and
NVIDIA's cards: black with Forward+ and Mobile alike
([godot#120897](https://github.com/godotengine/godot/issues/120897)), or a crash at the start
([#123421](https://github.com/godotengine/godot/issues/123421)). Godot does not fall back by
itself, as Vulkan seems to start. The Compatibility renderer works on that Mac; an AMD card was
reported to work with Forward+. Godot 4.8 brings a newer MoltenVK, but is not released, still
crashes for one reporter and has broken shadows on these Macs
([#124332](https://github.com/godotengine/godot/issues/124332)).

## Decision

- **The extension chooses as it is loaded.** Godot initialises extensions at the core level
  after it read the project's settings and before it picks a renderer, so Rust sets
  `rendering/renderer/rendering_method` there (`orqwa-gd`'s `renderer.rs`). Restarting the app
  with another argument, as upstream does on Windows and Linux, would show the black window
  first.
- **By the names of the cards Metal lists**, asked through a few lines of Objective-C like the
  microphone's permission, with no new dependency. AMD and Apple keep the full renderer; any
  other or none gets Compatibility. Only the Intel half of the app asks.
- **Shaders work in linear light on both.** Compatibility hands shaders `source_color` values
  in sRGB and takes sRGB back, also from skies. `colour.gdshaderinc` converts at each shader's
  edges and does nothing on the other renderers. The sky's reduced-resolution passes do not
  exist in Compatibility, so it draws the whole sky in one pass, with fewer steps.
- **At most 11 textures a shader.** Apple's OpenGL allows 16, of which Godot takes up to five.
  The ground read 17, roads 17 and the terrain of world files 19, so on Compatibility their
  surfaces are layers of texture arrays (`surface_maps.gdshaderinc`, `SurfaceTextures`). The other
  renderers keep one texture a map. Computers with other OpenGL drivers allow 32 and would not
  show the difference, so `compatibility_render_smoke.gd` counts.

## Consequences

- A new shader reads `source_color` values through `linear()` and gives its colour through
  `drawn()`, or it comes out too dark on Intel Macs.
- The extension now loads at Godot's core level, so the editor has to be restarted to take a
  rebuilt one.
- `VELORBIT_INTEL_MAC_CARDS` makes a debug build pretend to be an Intel Mac with the cards it
  names, to see or test that renderer on another computer.
- Look at this again with Godot 4.8 or later on a real Intel Mac. Apple's macOS 26 is the last
  for Intel Macs.
