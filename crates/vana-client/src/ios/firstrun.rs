//! No game files on the device: iOS has no installer (the files are copied from the Mac, `make ios-data` in the
//! workspace), so the first-start window only says so and waits for them.

use std::time::Duration;

/// The game files are all in `game_dir`: the copy from the Mac writes this empty file last (`tools/ios_sync.py` in
/// the workspace). Going by the first file to arrive, the client tried to start on a tenth of the files and said
/// the game data could not be loaded (the first copy to a device, 2026-12-06).
pub fn copied(game_dir: &std::path::Path) -> bool {
    game_dir.join(".vana-copied").is_file()
}

/// The page drawn in place of the desktop's first-start window, until the game files are `there`. Whether they are.
pub fn ui(ctx: &egui::Context, there: bool) -> bool {
    if there {
        return true;
    }
    // Drawn again once a second: a copy from the Mac lands while this page shows.
    ctx.request_repaint_after(Duration::from_secs(1));
    let gold = egui::Color32::from_rgb(0xe8, 0xc8, 0x80);
    ctx.layer_painter(egui::LayerId::background()).rect_filled(
        ctx.content_rect(),
        0.0,
        egui::Color32::from_rgb(0x12, 0x14, 0x22),
    );
    egui::Area::new(egui::Id::unique("ios first run")).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(
        ctx,
        |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(0x1e, 0x22, 0x3a))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(0x6a, 0x70, 0xa8)))
                .corner_radius(6.0)
                .inner_margin(32.0)
                .show(ui, |ui| {
                    ui.set_max_width((ctx.content_rect().width() - 96.0).clamp(200.0, 620.0));
                    ui.label(egui::RichText::new("FINAL FANTASY XI game files").size(30.0).color(gold));
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(
                            "The game files are not on this device yet. They are copied from the Mac: connect the \
                         device and run\n\n    make ios-data\n\nin the vana-client workspace. This page closes by \
                         itself once they are here.",
                        )
                        .size(18.0),
                    );
                });
        },
    );
    false
}
