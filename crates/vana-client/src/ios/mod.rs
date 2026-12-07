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
pub mod sync;
pub mod system;
pub mod touch;
pub mod window;

/// The window winit just made.
pub fn adopt(window: &winit::window::Window) {
    scene::adopt(window);
    keyboard::plain_typing(window);
}

/// Each frame, before egui-winit takes the frame's output (`ime`: its text input; `screen`: egui's screen).
/// `panels`: the modern UI's panels are what is on the screen (in the world), for the keyboard to lift one by one.
pub fn frame(
    window: &winit::window::Window,
    ctx: &egui::Context,
    panels: bool,
    ime: &mut Option<egui::output::IMEOutput>,
    screen: egui::Rect,
) {
    self::window::fit(window);
    keyboard::frame(window, ctx, panels, ime, screen);
}

/// Before the event loop runs.
pub fn init() {
    scene::init();
    window::init();
    keyboard::init();
    #[cfg(target_env = "sim")]
    sim::init();
}
