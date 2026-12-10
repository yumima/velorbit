//! Which of Godot's renderers Velorbit starts with (R369, ADR 0104), chosen as the library is
//! loaded: after Godot read the project's settings and before it opens a window with them.
//!
//! Godot draws on Intel Macs through `MoltenVK`, and the one in Godot 4.7 leaves the window black
//! or crashes on Intel's and NVIDIA's cards. Its Compatibility renderer, on OpenGL, works there.

use godot::classes::{Engine, ProjectSettings};
use godot::prelude::*;

/// Godot's setting, which `--rendering-method` on the command line overrides.
const SETTING: &str = "rendering/renderer/rendering_method";
/// Godot's renderer on OpenGL.
const COMPATIBILITY: &str = "gl_compatibility";
/// Pretends in debug builds to be an Intel Mac with these cards, one a line, for the checks.
const PRETEND: &str = "VELORBIT_INTEL_MAC_CARDS";

/// Has Godot start with the Compatibility renderer on a Mac that needs it. Elsewhere Godot
/// chooses, as it does in the editor, which would save the setting with the project.
pub fn choose() {
    let Some(cards) = intel_mac_cards() else {
        return;
    };
    if needs_compatibility(&cards) && !Engine::singleton().is_editor_hint() {
        ProjectSettings::singleton().set_setting(SETTING, &COMPATIBILITY.to_variant());
    }
}

/// Whether an Intel Mac with these `cards`, one a line, cannot draw with Godot's full renderer.
/// AMD's cards can, and Godot takes one of those over an Intel chip beside it; so can Apple's,
/// for the Intel half of the app under Rosetta. Any other, or none known, is not trusted to: a
/// plainer world is better than a black window.
fn needs_compatibility(cards: &str) -> bool {
    !cards.lines().any(|card| {
        ["AMD", "Radeon", "Apple"]
            .iter()
            .any(|maker| card.contains(maker))
    })
}

/// The names of this Intel Mac's graphics cards; `None` on any other computer.
fn intel_mac_cards() -> Option<String> {
    if cfg!(debug_assertions)
        && let Ok(cards) = std::env::var(PRETEND)
    {
        return Some(cards);
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        Some(metal_cards())
    }
    #[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
    {
        None
    }
}

/// The names of the cards Metal knows, one a line.
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
fn metal_cards() -> String {
    unsafe extern "C" {
        fn orqwa_graphics_cards(names: *mut std::ffi::c_char, size: usize);
    }
    let mut names = [0u8; 1024];
    // SAFETY: a synchronous C function that writes a C string within the size given.
    unsafe { orqwa_graphics_cards(names.as_mut_ptr().cast(), names.len()) };
    std::ffi::CStr::from_bytes_until_nul(&names)
        .map(|names| names.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intel_macs_start_on_opengl_unless_their_card_draws_the_full_renderer() {
        for card in [
            "Intel(R) Iris(TM) Plus Graphics 650",
            "Intel(R) UHD Graphics 617",
            "NVIDIA GeForce GT 750M",
            "",
        ] {
            assert!(needs_compatibility(card), "{card}");
        }
        for cards in [
            "AMD Radeon Pro 555X",
            "Intel(R) UHD Graphics 630\nAMD Radeon Pro 5300M",
            "Apple M1",
        ] {
            assert!(!needs_compatibility(cards), "{cards}");
        }
    }
}
