//! Touches as a pointer (iOS; not retail). The user's choice for this build: a touch taps and drags windows, the
//! login and the settings as a mouse's left button would, and does nothing in the world (moving, the camera and
//! targeting are the controller's). So a touch is turned into the mouse events the client already handles, and the
//! touch event itself goes no further (egui would otherwise count it a second time).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use winit::event::{DeviceId, ElementState, MouseButton, Touch, TouchPhase, WindowEvent};

thread_local! {
    /// The round buttons' ground, edge and icon colours from the modern interface's theme (`look`); none in the
    /// classic interface, where they are black with white lines.
    static LOOK: Cell<Option<[egui::Color32; 3]>> = const { Cell::new(None) };
    /// What the column's round buttons keep clear of this frame (`avoid`).
    static AVOID: RefCell<Vec<egui::Rect>> = const { RefCell::new(Vec::new()) };
    /// Every panel on the screen this frame, which the next-target button keeps clear of (`avoid`).
    static PANELS: RefCell<Vec<egui::Rect>> = const { RefCell::new(Vec::new()) };
    /// The finger being followed: the first one down, until it lifts. Others are ignored.
    static FINGER: Cell<Option<u64>> = const { Cell::new(None) };
    /// Where the last touch began, as a fraction of the height it was told, and when.
    static TAP: Cell<Option<(f32, Instant)>> = const { Cell::new(None) };
    /// The button's presses and releases and the pointer's leaving, still to be handed on, each with whether a
    /// frame has been drawn since it was put here (`due`).
    static LATER: RefCell<VecDeque<(WindowEvent, bool)>> = const { RefCell::new(VecDeque::new()) };
    /// A second finger while the first is down, where the two fingers are now (pixels), and the middle between them
    /// when the second came down.
    static SECOND: Cell<Option<u64>> = const { Cell::new(None) };
    static AT: Cell<[(f64, f64); 2]> = const { Cell::new([(0.0, 0.0); 2]) };
    static FROM: Cell<(f64, f64)> = const { Cell::new((0.0, 0.0)) };
    /// What the two fingers are doing (`walk`).
    static WALK: Cell<Walk> = const { Cell::new(Walk::No) };
    /// The first finger's press became a two-finger drag on the world: its release is no click (`took_press`).
    static TOOK: Cell<bool> = const { Cell::new(false) };
    /// How many touches have begun (`touches`).
    static BEGUN: Cell<u64> = const { Cell::new(0) };
}

/// How many touches have begun since the start: something that asks "has the screen been touched since".
pub fn touches() -> u64 {
    BEGUN.get()
}

/// Two fingers down: not so; not known yet whether the first finger's press was a window's or the world's; the
/// world's, so the drag moves the character; a window's, so the second finger does nothing.
#[derive(Clone, Copy, PartialEq)]
enum Walk {
    No,
    Unknown,
    World,
    Window,
}

/// How far the two fingers are dragged for a full tilt of the movement stick, and the slack before any, in points.
const WALK_FULL: f64 = 70.0;
const WALK_SLACK: f64 = 8.0;

/// The controller's sticks (movement X / Y, camera X / Y; right and down positive) with a two-finger drag on the
/// world as the movement stick: the way and the distance the fingers have gone from where the second came down
/// (the user, 2026-12-06: one finger turns the camera, two move). `left_down`: the client holds the left button
/// for the world, which is how a press that was not a window's is told. `scale`: the screen's pixels per point.
///
/// Seen on a device (2026-12-06). Xcode 27.2's Device Hub gives no way to make a two-finger drag in the Simulator.
pub fn walk(stick: [f32; 4], left_down: bool, scale: f64) -> [f32; 4] {
    if WALK.get() == Walk::Unknown && LATER.with_borrow(|q| q.is_empty()) {
        WALK.set(if left_down { Walk::World } else { Walk::Window });
        TOOK.set(left_down);
    }
    if WALK.get() != Walk::World {
        return stick;
    }
    let ([a, b], from) = (AT.get(), FROM.get());
    let scale = scale.max(1.0);
    let (dx, dy) = (((a.0 + b.0) / 2.0 - from.0) / scale, ((a.1 + b.1) / 2.0 - from.1) / scale);
    let far = (dx * dx + dy * dy).sqrt();
    if far < WALK_SLACK {
        return [0.0, 0.0, stick[2], stick[3]];
    }
    let k = ((far - WALK_SLACK) / (WALK_FULL - WALK_SLACK)).min(1.0) / far;
    [(dx * k) as f32, (dy * k) as f32, stick[2], stick[3]]
}

/// A touch that begins and ends off the screen, while egui has seen none (`seen`: its `has_touch_screen`). egui
/// lets a list be dragged to scroll it only once it has seen a touch (`DragScroll::OnTouch`), and the touches here
/// reach it as a mouse's pointer: without this a finger could scroll a list only by its scroll bar (the user,
/// 2026-12-06). It was given once, at the first frame's input; a build on the device then moved the window on a
/// drag over a list and selected the chat log's text, which is egui with no touch seen (the user, 2026-12-08), so
/// an input that was made and not run must have carried it. Now it is given until egui has it.
pub fn announce(seen: bool) -> Vec<egui::Event> {
    if seen {
        return Vec::new();
    }
    let touch = |phase| egui::Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(0),
        phase,
        pos: egui::pos2(-1000.0, -1000.0),
        force: None,
    };
    vec![touch(egui::TouchPhase::Start), touch(egui::TouchPhase::End)]
}

/// One of the screen's points in egui's units: egui's scale follows the client's Interface Size, not the screen's,
/// so anything a finger has to hit is sized through this.
pub fn points(ctx: &egui::Context) -> f32 {
    ctx.native_pixels_per_point().unwrap_or(1.0) / ctx.pixels_per_point().max(0.01)
}

/// A round button in the column at the screen's top right (`slot` 0 the top one), 44 of the screen's points
/// across whatever egui's own scale is (the Interface Size sets that); `icon` draws on it, given its centre, its
/// size and a point's length. True when tapped. It is placed down by the UI's lift over the keyboard
/// (src/ios/keyboard.rs), which leaves it where it was on the screen.
pub fn round_button(
    ctx: &egui::Context,
    name: &str,
    slot: u8,
    icon: impl FnOnce(&egui::Painter, egui::Pos2, f32, f32),
) -> bool {
    round_button_at(ctx, name, column_place(ctx, slot), icon)
}

/// The top left of the column's button `slot`.
fn column_place(ctx: &egui::Context, slot: u8) -> egui::Pos2 {
    let k = points(ctx);
    let size = 44.0 * k;
    let screen = ctx.content_rect();
    let down = 12.0 * k + f32::from(slot) * 54.0 * k + super::keyboard::lift(ctx);
    clear_of_tabs(egui::pos2(screen.right() - size - 12.0 * k, screen.top() + down), size, k)
}

/// A round button's place moved left of any edge tab it would cover (`avoid`), and of the next one there.
fn clear_of_tabs(mut at: egui::Pos2, size: f32, k: f32) -> egui::Pos2 {
    AVOID.with_borrow(|tabs| {
        for _ in 0..3 {
            let own = egui::Rect::from_min_size(at, egui::vec2(size, size));
            match tabs.iter().find(|t| t.intersects(own)) {
                Some(t) => at.x = t.min.x - size - 8.0 * k,
                None => break,
            }
        }
    });
    at
}

/// The round buttons in the modern interface's look: its panels' ground, its lines' colour and its titles' for
/// the icons, told each frame the modern interface draws, so a skin (ui.skin.colour) colours the buttons with the
/// panels. None gives the classic interface's black and white back.
pub fn look(colours: Option<[egui::Color32; 3]>) {
    LOOK.set(colours);
}

/// A round button's ground and ring, `size` across at `c`: the theme's ground and line (the design canvas's round
/// buttons), a little lighter while `down`; black under a white ring in the classic interface.
pub fn disc(p: &egui::Painter, c: egui::Pos2, size: f32, k: f32, down: bool) {
    let (fill, edge) = match LOOK.get() {
        Some([ground, line, _]) => (if down { ground.gamma_multiply(0.75) } else { ground }, line),
        None => (egui::Color32::from_black_alpha(if down { 150 } else { 110 }), egui::Color32::from_white_alpha(170)),
    };
    p.circle_filled(c, size / 2.0, fill);
    p.circle_stroke(c, size / 2.0 - k, egui::Stroke::new(1.5 * k, edge));
}

/// The icons' line colour: the theme's while the modern interface draws, else white.
pub fn ink() -> egui::Color32 {
    LOOK.get().map_or(egui::Color32::WHITE, |l| l[2])
}

/// The narrow panels on the screen this frame (the modern interface's edge tabs), told before the buttons are
/// drawn. A column button over one stands left of it instead: the button is drawn over everything and takes the
/// taps, so a tab under it could not be reached or dragged away (the user, on the device, 2026-12-08: "my XP
/// panel is trapped under the menu button").
/// `panels` are all the panels: the next-target button, which stands in the open over the chat window where
/// panels are put (the party list, an edge window), goes up over any it would cover.
pub fn avoid(tabs: Vec<egui::Rect>, panels: Vec<egui::Rect>) {
    AVOID.set(tabs);
    PANELS.set(panels);
}

/// A round button's place moved left of each panel it would cover (the party list where the player has put it,
/// an open edge window), as far as the screen's left allows; then, with no room there, up over them; where it was
/// when neither way is clear. It never stays on a panel that one of the two ways clears.
fn clear_of_panels(from: egui::Pos2, size: f32, k: f32, screen: egui::Rect) -> egui::Pos2 {
    PANELS.with_borrow(|panels| {
        let hit = |at: egui::Pos2| {
            let own = egui::Rect::from_min_size(at, egui::vec2(size, size));
            panels.iter().find(|p| p.intersects(own)).copied()
        };
        let walk = |step: &dyn Fn(egui::Pos2, egui::Rect) -> egui::Pos2| {
            let mut at = from;
            for _ in 0..6 {
                match hit(at) {
                    Some(p) => at = step(at, p),
                    None => return Some(at),
                }
                if at.x < screen.left() || at.y < screen.top() {
                    return None;
                }
            }
            None
        };
        walk(&|at, p| egui::pos2(p.min.x - size - 8.0 * k, at.y))
            .or_else(|| walk(&|at, p| egui::pos2(at.x, p.min.y - size - 8.0 * k)))
            .unwrap_or(from)
    })
}

/// A modern panel's place as egui last laid it out (`id`: client/modern/mod.rs `Panels::show`'s), for the buttons
/// that stand by one. None in the classic interface, which has no such panels.
pub fn panel(ctx: &egui::Context, id: &str) -> Option<egui::Rect> {
    ctx.memory(|m| m.area_rect(egui::Id::unique(("modern panel", id))))
}

/// How wide the round buttons' column at the screen's right is, in egui's units.
pub fn column(ctx: &egui::Context) -> f32 {
    68.0 * points(ctx)
}

/// The modern interface's windows, which the round buttons would cover (they are drawn over everything and take the
/// taps): those with the keys (client/modern/mod.rs `focus_panel`) and what stands beside them, not the HUD's panels.
const WINDOWS: [&str; 29] = [
    "command",
    "command sub",
    "window",
    "controller",
    "cats",
    "list",
    "iteminfo",
    "loot",
    "check",
    "blklist",
    "chatctrl",
    "comment",
    "map0",
    "mapv2",
    "mapv3",
    "maplist",
    "mapscan",
    "scanlist",
    "friendlist",
    "msglist",
    "msgline",
    "results",
    "arealist",
    "linklist",
    "levelsync",
    "region info",
    "palette",
    "uimodes",
    "mods",
];

/// The panels on the chat window that the keyboard's button gives way to as well: the action menu (with the magic and
/// ability lists in its place on a short screen) and the prompts.
const ON_CHAT: [&str; 6] = ["combat", "confirm", "choice", "event input", "mogdoor", "raise"];

/// Where a modern panel `wide` across at `at` stands: a window that has the room to the left keeps clear of the column.
pub fn beside_column(ctx: &egui::Context, id: &str, at: egui::Pos2, wide: f32) -> egui::Pos2 {
    let screen = ctx.content_rect();
    let x = screen.right() - column(ctx) - wide;
    if WINDOWS.contains(&id) { egui::pos2(at.x.min(x.max(screen.left())), at.y) } else { at }
}

/// A window is over `at` (last frame's places, those drawn this frame or the last).
pub fn window_over(ctx: &egui::Context, own: egui::Rect) -> bool {
    WINDOWS.iter().chain(&ON_CHAT).any(|id| {
        // The prompts are in the front layer, the windows in the middle one (client/modern/mod.rs `layer`).
        let shown = [egui::Order::Middle, egui::Order::Foreground].iter().any(|order| {
            let layer = egui::LayerId::new(*order, egui::Id::unique(("modern panel", *id)));
            ctx.memory(|m| m.areas().is_visible(&layer))
        });
        shown && panel(ctx, id).is_some_and(|r| r.intersects(own))
    })
}

/// The column's last place, under the next-target button's, for the keyboard's button while a window is over its own.
pub fn column_end(ctx: &egui::Context) -> egui::Pos2 {
    let k = points(ctx);
    let size = 44.0 * k;
    let screen = ctx.content_rect();
    egui::pos2(screen.right() - size - 12.0 * k, screen.bottom() - size - 8.0 * k)
}

/// `round_button` with its top left at `at`.
pub fn round_button_at(
    ctx: &egui::Context,
    name: &str,
    at: egui::Pos2,
    icon: impl FnOnce(&egui::Painter, egui::Pos2, f32, f32),
) -> bool {
    let k = points(ctx);
    let size = 44.0 * k;
    // It takes a tap a little way off its circle too, 12 points to either side and 5 above and below (the column's
    // buttons are 10 apart): a tap meant for the close button fell just beside it, on the Mods window's search
    // field under it (the user, on the device, 2026-12-08).
    let slop = egui::vec2(12.0 * k, 5.0 * k);
    egui::Area::new(egui::Id::unique(("ios round button", name)))
        .order(egui::Order::Foreground)
        .fixed_pos(at - slop)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size) + slop * 2.0, egui::Sense::click());
            let p = ui.painter();
            disc(p, rect.center(), size, k, resp.is_pointer_button_down_on());
            icon(p, rect.center(), size, k);
            resp.clicked()
        })
        .inner
}

/// The last button of the three while `show`: true when tapped, which the caller makes the Escape key (it closes
/// the window that has the keys or the chat line) or, with nothing of that open, the on-screen keyboard's going. The modern UI's windows have no close button and the classic UI's close by a
/// key, so without a keyboard or a controller nothing could be closed (the user, 2026-12-06).
pub fn escape_button(ctx: &egui::Context, show: bool) -> bool {
    // Under the menu's button where the keyboard's has gone to the chat window (the modern interface), else third.
    let slot = if panel(ctx, "chat").is_some() { 2 } else { 3 };
    show && round_button(ctx, "escape", slot, |p, c, size, k| {
        let r = size * 0.17;
        let line = egui::Stroke::new(2.5 * k, ink());
        p.line_segment([c + egui::vec2(-r, -r), c + egui::vec2(r, r)], line);
        p.line_segment([c + egui::vec2(-r, r), c + egui::vec2(r, -r)], line);
    })
}

/// The first button, over the keyboard's, while `show` (in the world): a tap on it is the main menu's key (true
/// when tapped). Without a keyboard or a controller nothing else opens the menu (the user, on the device,
/// 2026-12-07). The order (menu, keyboard, close, from the place the keyboard's button first had) is the user's
/// too.
pub fn menu_button(ctx: &egui::Context, show: bool) -> bool {
    show && round_button(ctx, "menu", 1, |p, c, size, k| {
        let r = size * 0.2;
        let line = egui::Stroke::new(2.5 * k, ink());
        for dy in [-0.3, 0.0, 0.3] {
            p.line_segment([c + egui::vec2(-r, size * dy * 0.5), c + egui::vec2(r, size * dy * 0.5)], line);
        }
    })
}

/// The button under the close button's place while `show` (in the world): a tap on it is the next-target key (true
/// when tapped), so a target can be had without hitting it with a finger (asked for on the design canvas,
/// 2026-12-07: "the target button is a good idea"). A ring with four ticks.
pub fn target_button(ctx: &egui::Context, show: bool) -> bool {
    if !show {
        return false;
    }
    let icon = |p: &egui::Painter, c: egui::Pos2, size: f32, k: f32| {
        let r = size * 0.2;
        let line = egui::Stroke::new(2.5 * k, ink());
        p.circle_stroke(c, r, line);
        for d in [egui::vec2(1.0, 0.0), egui::vec2(-1.0, 0.0), egui::vec2(0.0, 1.0), egui::vec2(0.0, -1.0)] {
            p.line_segment([c + d * r * 0.6, c + d * r * 1.6], line);
        }
    };
    round_button_at(ctx, "target", target_place(ctx), icon)
}

/// The next-target button's top left.
fn target_place(ctx: &egui::Context) -> egui::Pos2 {
    // In the modern interface: at the right end of what stands on the chat window (our vitals, the macro bar),
    // over it, where a thumb is (the user's place for it on the design canvas). Else in the column, with the lock's
    // button between it and the close button.
    let k = points(ctx);
    let size = 44.0 * k;
    let Some(chat) = panel(ctx, "chat") else { return column_place(ctx, 5) };
    let top = ["vitals", "macro bar"]
        .iter()
        .filter_map(|id| panel(ctx, id))
        .filter(|r| r.max.y <= chat.min.y + 1.0 && chat.min.y - r.min.y < 200.0)
        .map(|r| r.min.y)
        .fold(chat.min.y, f32::min);
    let screen = ctx.content_rect();
    // With the chat window short of the right side (a screen held sideways) it is in the round buttons' own
    // column (the user, 2026-12-22: "the target button should be on the right not in middle fo the screen"),
    // over the party list there, with room for the target's plate between them whether there is a target or
    // not, so it holds still while it is tapped. Not where that reaches the close button.
    let x = screen.right() - size - 12.0 * k;
    if chat.max.x <= x {
        let party = panel(ctx, "party").filter(|r| r.max.x > x).map_or(screen.bottom(), |r| r.min.y);
        let y = party - 66.0 - size - 8.0;
        if y >= screen.top() + (12.0 + 3.0 * 54.0) * k {
            return egui::pos2(x, y);
        }
    }
    // Left of an edge tab there, as the column's buttons are (the user, on the device, 2026-12-08: "the
    // target button isn't ducking out of the way for panels like the menu button").
    // And left of a panel standing there, or up over it (the user, the same day: "the target button
    // can't cover the party").
    let at = clear_of_tabs(egui::pos2(chat.max.x - size, top - size - 8.0), size, k);
    clear_of_panels(at, size, k, screen)
}

/// The button right over the next-target one while `show` (there is a target to lock on to): true when tapped, which
/// locks on to it, or lets go when `locked` (the user, 2026-12-23: "it should be right above the target button, and
/// should only appear when something is targeted"). A padlock, open until it is locked.
pub fn lock_button(ctx: &egui::Context, show: bool, locked: bool) -> bool {
    if !show {
        return false;
    }
    let k = points(ctx);
    let at = target_place(ctx) - egui::vec2(0.0, 54.0 * k);
    // Beside the target's button where the column's own buttons are over it (a short screen held sideways).
    let own = egui::Rect::from_min_size(at, egui::Vec2::splat(44.0 * k));
    let taken = [1, 2, 3]
        .iter()
        .any(|&slot| egui::Rect::from_min_size(column_place(ctx, slot), own.size()).expand(5.0 * k).intersects(own));
    let at = if taken && panel(ctx, "chat").is_some() { at + egui::vec2(-54.0 * k, 54.0 * k) } else { at };
    round_button_at(ctx, "lock", at, |p, c, size, k| {
        let (w, line) = (size * 0.17, egui::Stroke::new(2.5 * k, ink()));
        let body = egui::Rect::from_min_max(c + egui::vec2(-w, -size * 0.02), c + egui::vec2(w, size * 0.24));
        if locked {
            p.rect_filled(body, 2.0 * k, ink());
        }
        p.rect_stroke(body, 2.0 * k, line, egui::StrokeKind::Middle);
        // The shackle: both feet in the body, or lifted with its right foot out.
        let (r, up) = (w * 0.68, if locked { 0.0 } else { size * 0.07 });
        let top = body.min.y - size * 0.08 - up;
        let mut arc = vec![egui::pos2(c.x - r, body.min.y)];
        arc.extend((0..=12).map(|i| {
            let a = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
            egui::pos2(c.x + r * a.cos(), top + r * a.sin())
        }));
        if locked {
            arc.push(egui::pos2(c.x + r, body.min.y));
        }
        p.add(egui::Shape::line(arc, line));
    })
}

/// The column's button under the close button's place, where a skin asks for it (ui.skin.panel("macro bar", {button =
/// true})): true when tapped, which shows the macro bar, or hides it when `up` (the user, 2026-12-23: "hiding it by
/// default is great, but sometimes you need to pop it up"). The bar's two rows of keys, filled while it is up.
pub fn macro_button(ctx: &egui::Context, up: bool) -> bool {
    round_button(ctx, "macros", 3, |p, c, size, k| {
        let (key, step) = (size * 0.13, size * 0.19);
        for (x, y) in [-1.0, 0.0, 1.0].into_iter().flat_map(|x| [(x, -0.5), (x, 0.5)]) {
            let r = egui::Rect::from_center_size(c + egui::vec2(x * step, y * step), egui::Vec2::splat(key));
            if up {
                p.rect_filled(r, k, ink());
            }
            p.rect_stroke(r, k, egui::Stroke::new(1.5 * k, ink()), egui::StrokeKind::Middle);
        }
    })
}

/// A finger's tap that is on no actor exactly: the actor `pick` finds at one of eight places a finger's
/// half-width (22 points) round `at` (the window's pixels), if any. A finger covers what it taps, and a tap just
/// off an actor was taken as a tap on nothing (the user, on the device, 2026-12-07).
pub fn near(at: (f64, f64), pick: impl Fn((f64, f64)) -> Option<u32>) -> Option<u32> {
    let r = 22.0 * f64::from(super::window::scale());
    (0..8).find_map(|i| {
        let a = f64::from(i) * std::f64::consts::FRAC_PI_4;
        pick((at.0 + r * a.cos(), at.1 + r * a.sin()))
    })
}

/// The left button's release ends a press that became a two-finger drag: it is no click on the world.
pub fn took_press() -> bool {
    TOOK.get()
}

/// Where the screen was last touched (a fraction of its height, from the top), if that was a moment ago: the
/// text field a tap opened is taken to be there (src/ios/keyboard.rs).
pub fn last_tap() -> Option<f32> {
    TAP.get().filter(|(_, at)| at.elapsed() < Duration::from_secs(20)).map(|(y, _)| y)
}

/// The mouse events one touch event stands for, to be handled now. The pointer moves at once; the button and the
/// pointer's leaving follow a frame apart (`due`), as a mouse's would:
/// - the press a frame after the pointer arrives. Whether a press is a window's or the world's is known from the
///   frame before it (egui's pointer, the classic windows' hover), and a finger's pointer arrives with its press:
///   dragging a window turned the camera as well (the user, 2026-12-06);
/// - the pointer's leaving a frame after the release. The client's windows take a click only with a pointer over
///   them (`UiInput` reads egui's hover position, gone the moment the pointer leaves): with both in one frame no
///   tap on the login screen or a classic window did anything (the user, 2026-12-06).
pub fn as_pointer(t: &Touch, height: u32) -> Vec<WindowEvent> {
    if t.phase == TouchPhase::Started {
        BEGUN.set(BEGUN.get() + 1);
    }
    if t.phase == TouchPhase::Started && height > 0 {
        TAP.set(Some((t.location.y as f32 / height as f32, Instant::now())));
    }
    let device_id = DeviceId::dummy();
    let moved = WindowEvent::CursorMoved { device_id, position: t.location };
    let button = |state| WindowEvent::MouseInput { device_id, state, button: MouseButton::Left };
    let at = (t.location.x, t.location.y);
    // The first finger lifts, or the second does while the two move the character: the button comes up where the
    // pointer is and then the pointer leaves, and what is left of either touch is ignored.
    let lift = || {
        FINGER.set(None);
        SECOND.set(None);
        WALK.set(Walk::No);
        LATER.with_borrow_mut(|q| {
            q.push_back((button(ElementState::Released), true));
            q.push_back((WindowEvent::CursorLeft { device_id }, false));
        });
    };
    match t.phase {
        // A second finger: with the first on the world the two move the character (`walk`) and the pointer stays
        // where it is, so the camera holds still.
        TouchPhase::Started if FINGER.get().is_some() && SECOND.get().is_none() => {
            SECOND.set(Some(t.id));
            let first = AT.get()[0];
            AT.set([first, at]);
            FROM.set(((first.0 + at.0) / 2.0, (first.1 + at.1) / 2.0));
            WALK.set(Walk::Unknown);
            Vec::new()
        }
        TouchPhase::Moved if SECOND.get() == Some(t.id) => {
            AT.set([AT.get()[0], at]);
            Vec::new()
        }
        TouchPhase::Ended | TouchPhase::Cancelled if SECOND.get() == Some(t.id) => {
            if WALK.get() == Walk::Window {
                SECOND.set(None);
                WALK.set(Walk::No);
            } else {
                lift();
            }
            Vec::new()
        }
        TouchPhase::Moved if FINGER.get() == Some(t.id) && SECOND.get().is_some() && WALK.get() != Walk::Window => {
            AT.set([at, AT.get()[1]]);
            Vec::new()
        }
        TouchPhase::Ended | TouchPhase::Cancelled
            if FINGER.get() == Some(t.id) && SECOND.get().is_some() && WALK.get() != Walk::Window =>
        {
            lift();
            Vec::new()
        }
        TouchPhase::Started if FINGER.get().is_none() => {
            FINGER.set(Some(t.id));
            AT.set([at, at]);
            TOOK.set(false);
            // The last touch's button, if a frame has not come for it yet, goes first; its leaving is dropped.
            let mut out: Vec<WindowEvent> = LATER.with_borrow_mut(|q| {
                q.drain(..).map(|(e, _)| e).filter(|e| !matches!(e, WindowEvent::CursorLeft { .. })).collect()
            });
            out.extend([WindowEvent::CursorEntered { device_id }, moved]);
            LATER.with_borrow_mut(|q| q.push_back((button(ElementState::Pressed), false)));
            out
        }
        TouchPhase::Moved if FINGER.get() == Some(t.id) => {
            AT.set([at, AT.get()[1]]);
            vec![moved]
        }
        // Lifted, or taken by the system (a swipe from an edge): the button comes up and then the pointer leaves, so
        // nothing stays hovered under a finger that is gone.
        TouchPhase::Ended | TouchPhase::Cancelled if FINGER.get() == Some(t.id) => {
            lift();
            vec![moved]
        }
        _ => Vec::new(),
    }
}

/// The kept event that is due, to be handled ahead of `event`: one for each frame (`event` is its redraw), and only
/// one that has waited a frame.
pub fn due(event: &WindowEvent) -> Option<WindowEvent> {
    if !matches!(event, WindowEvent::RedrawRequested) {
        return None;
    }
    LATER.with_borrow_mut(|q| {
        let out = if q.front().is_some_and(|(_, waited)| *waited) { q.pop_front().map(|(e, _)| e) } else { None };
        q.iter_mut().for_each(|(_, waited)| *waited = true);
        out
    })
}
