//! The window on iOS: always the whole screen, so none of the desktop's size, mode and monitor settings apply.

use winit::platform::ios::{ScreenEdge, ValidOrientations, WindowAttributesExtIOS};
use winit::window::WindowAttributes;

/// The desktop's attributes made iOS's: no size asked for (winit would make a view of that size in the screen's
/// corner), no full-screen mode (winit's is for external screens), landscape, and the system's own bars and edge
/// swipes out of the way of the game.
pub fn attributes(mut attrs: WindowAttributes) -> WindowAttributes {
    attrs.inner_size = None;
    attrs.fullscreen = None;
    attrs
        .with_valid_orientations(ValidOrientations::Landscape)
        .with_prefers_home_indicator_hidden(true)
        .with_prefers_status_bar_hidden(true)
        .with_preferred_screen_edges_deferring_system_gestures(ScreenEdge::ALL)
}

/// The scene's short side at most, in pixels. A phone's screen has more pixels than its GPU should shade (the
/// iPhone Duo's inner screen is 2670x1878); the scene is drawn smaller and scaled up, the UI at the screen's size.
/// A first guess, to be set from a measurement on the devices.
const SCENE_SHORT_SIDE: u32 = 1080;

/// The scene's size for a screen of `window` pixels: the screen's shape, its short side capped.
pub fn scene_size(window: [u32; 2]) -> [u32; 2] {
    let short = window[0].min(window[1]).max(1);
    if short <= SCENE_SHORT_SIDE {
        return window;
    }
    // Even sizes: the upscaler's half-resolution passes want them.
    window.map(|v| ((v as u64 * SCENE_SHORT_SIDE as u64 / short as u64) as u32).max(2) & !1)
}
