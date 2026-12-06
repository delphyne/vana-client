//! The iOS build's own code (the `ios` branch; not retail, and not upstream). Shared files call in here through
//! one `cfg(target_os = "ios")` line each, so the branch rebases onto `integration` with few conflicts.

pub mod firstrun;
pub mod keyboard;
pub mod lifecycle;
pub mod paths;
pub mod rfd;
pub mod scene;
#[cfg(target_env = "sim")]
mod sim;
pub mod system;
pub mod touch;
pub mod window;

/// The window winit just made.
pub fn adopt(window: &winit::window::Window) {
    scene::adopt(window);
    keyboard::plain_typing(window);
}

/// Before the event loop runs.
pub fn init() {
    scene::init();
    keyboard::init();
    #[cfg(target_env = "sim")]
    sim::init();
}
