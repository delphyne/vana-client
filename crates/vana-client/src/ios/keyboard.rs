//! The on-screen keyboard (iOS; not retail). egui-winit shows it whenever a frame's output names a text input
//! (`platform.ime`), which the client's chat line and egui's own fields already do. The client's other text
//! fields ask for it here. While the keyboard is up, what it would cover is lifted over the scene, which stays
//! where it is (the user, 2026-12-07: "the world doesn't move, just the panels"). In the world with the modern
//! UI each panel the keyboard would cover goes up by what it needs, with the panels that touch it, and the rest
//! stay (`lift_panels`; the user: "only the panes that are obscured, or the panes they are attached to"). The
//! classic UI and the screens before the world are not drawn as panels: there the whole drawn UI goes up
//! (`lift_input`, `lift_jobs`, `lift_layout`).

use block2::RcBlock;
use objc2::encode::{Encode, Encoding};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use std::cell::{Cell, RefCell};
use std::ptr::NonNull;
use winit::keyboard::KeyCode;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// CGRect.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

// SAFETY: CGRect's layout and encoding on 64-bit Apple platforms (a CGPoint and a CGSize of doubles).
unsafe impl Encode for Rect {
    const ENCODING: Encoding = Encoding::Struct(
        "CGRect",
        &[
            Encoding::Struct("CGPoint", &[Encoding::Double, Encoding::Double]),
            Encoding::Struct("CGSize", &[Encoding::Double, Encoding::Double]),
        ],
    );
}

thread_local! {
    /// The main thread's. A text field asked for the keyboard this frame, and its bottom edge as a fraction of the
    /// screen's height when it knows it.
    static WANTED: Cell<Option<Option<f32>>> = const { Cell::new(None) };
    /// The docked keyboard's top edge in the screen's points, while it shows.
    static KEYBOARD_TOP: Cell<Option<f64>> = const { Cell::new(None) };
    /// How far up the UI is to be, in the screen's points; how far up it is drawn this frame, on its way there
    /// (`lift_input`); and when that was last moved on.
    static SLID: Cell<f64> = const { Cell::new(0.0) };
    static LIFT: Cell<f64> = const { Cell::new(0.0) };
    static LIFTED_AT: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
    static OBSERVER: Cell<Option<Retained<AnyObject>>> = const { Cell::new(None) };
    /// The field that asked this frame hides what is typed (a password): its text.
    static WANTED_SECRET: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The system's own password field that stands in for such a field (`password_field`), once made; the text it
    /// and the client's field last agreed on; and frames to leave before the two are compared again (what was
    /// typed takes a frame to reach the client's field).
    static PASSWORD: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    static AGREED: RefCell<String> = const { RefCell::new(String::new()) };
    static SETTLE: Cell<u8> = const { Cell::new(0) };
    /// The bar over the keyboard (`bar`), once made.
    static BAR: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    /// What the bar's buttons asked for, for the next frame: keys to press and text to paste.
    static KEYS: RefCell<Vec<KeyCode>> = const { RefCell::new(Vec::new()) };
    static PASTED: RefCell<Vec<egui::Event>> = const { RefCell::new(Vec::new()) };
    /// The bar's Done put the keyboard away, with the count of touches then: it stays away until the screen is
    /// touched again or no field wants it.
    static DISMISSED: Cell<Option<u64>> = const { Cell::new(None) };
    /// The keyboard was asked for by its button on the screen (`button`), with no text field open.
    static FORCED: Cell<bool> = const { Cell::new(false) };
    /// The field that showed its caret this frame and the panel it is in, in egui's points (`typing_at`).
    static FIELD: Cell<Option<(egui::Rect, egui::LayerId)>> = const { Cell::new(None) };
    /// The modern UI's panels that are up (`lift_panels`): how far each is drawn up now, in egui's points; the
    /// areas seen at the last frame; and when the lifts were last moved on.
    static PANELS: RefCell<std::collections::HashMap<egui::LayerId, (f32, egui::Rect)>> =
        RefCell::new(Default::default());
    /// How far the pointer is moved for the press that is down (`panel_shift`), until it is let go.
    static HELD: Cell<Option<f32>> = const { Cell::new(None) };
    static SEEN: RefCell<std::collections::HashSet<egui::LayerId>> = RefCell::new(Default::default());
    static PANELS_AT: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
}

/// The keys the bar's buttons pressed since the last frame, and the text its Paste took from the pasteboard.
pub fn keys() -> Vec<KeyCode> {
    KEYS.take()
}

pub fn pasted() -> Vec<egui::Event> {
    PASTED.take()
}

/// One of the bar's buttons: a system symbol, and what a tap does.
///
/// SAFETY: UIKit on the main thread.
unsafe fn bar_button(symbol: &str, act: impl Fn() + 'static) -> Retained<AnyObject> {
    // The handler takes the UIAction.
    let handler = RcBlock::new(move |_action: NonNull<AnyObject>| act());
    unsafe {
        let image: Option<Retained<AnyObject>> =
            msg_send![class!(UIImage), systemImageNamed: &*NSString::from_str(symbol)];
        // No symbol of that name: the name itself is the button's face (a key's character).
        let title = if image.is_some() { "" } else { symbol };
        let action: Retained<AnyObject> = msg_send![
            class!(UIAction),
            actionWithTitle: &*NSString::from_str(title),
            image: image.as_deref(),
            identifier: Option::<&NSString>::None,
            handler: &*handler,
        ];
        let item: Allocated<AnyObject> = msg_send![class!(UIBarButtonItem), alloc];
        msg_send![item, initWithPrimaryAction: &*action]
    }
}

/// The bar over the on-screen keyboard: the field before and the field after (the Up and Down keys, which is what
/// they are on the login screen; in the chat line, the lines typed before), the slash, Escape, Paste, and Done, which puts the
/// keyboard away. The keyboard covers half a phone's screen and has none of these: the next field could not be
/// reached, nothing could be pasted, and the keyboard could not be put away (the user, on the device, 2026-12-06).
fn bar() -> Retained<AnyObject> {
    let width = super::window::screen().map_or(320.0, |s| s.w);
    // SAFETY: UIKit on the main thread (the system asks for the bar there).
    unsafe {
        let buttons = [
            bar_button("chevron.up", || KEYS.with_borrow_mut(|k| k.push(KeyCode::ArrowUp))),
            bar_button("chevron.down", || KEYS.with_borrow_mut(|k| k.push(KeyCode::ArrowDown))),
            // The slash, which starts every command and is two layers down on the system's keyboard (the user,
            // 2026-12-07: "such an important key at all times"). It arrives as a keyboard's does, the key and
            // what it types in one frame: the key opens the chat line when it is closed, the text goes into it.
            bar_button(" / ", || {
                let key = |pressed| egui::Event::Key {
                    key: egui::Key::Slash,
                    physical_key: Some(egui::Key::Slash),
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                };
                PASTED.with_borrow_mut(|p| p.extend([key(true), egui::Event::Text("/".into()), key(false)]));
            }),
            // Escape, which the system's keyboard has not: the way out of anything the round close button does not
            // show for (the user, 2026-12-23: "we should probably add an escape key to our keyboard").
            bar_button(" Esc ", || KEYS.with_borrow_mut(|k| k.push(KeyCode::Escape))),
            msg_send![class!(UIBarButtonItem), flexibleSpaceItem],
            bar_button("doc.on.clipboard", || {
                let board: Retained<AnyObject> = msg_send![class!(UIPasteboard), generalPasteboard];
                let text: Option<Retained<NSString>> = msg_send![&*board, string];
                if let Some(text) = text {
                    PASTED.with_borrow_mut(|p| p.push(egui::Event::Paste(text.to_string())));
                }
            }),
            bar_button("keyboard.chevron.compact.down", dismiss),
        ];
        let pointers = buttons.each_ref().map(|b: &Retained<AnyObject>| &**b as *const AnyObject);
        let items: Retained<AnyObject> =
            msg_send![class!(NSArray), arrayWithObjects: pointers.as_ptr(), count: pointers.len()];
        let bar: Allocated<AnyObject> = msg_send![class!(UIToolbar), alloc];
        let bar: Retained<AnyObject> = msg_send![bar, initWithFrame: Rect { x: 0.0, y: 0.0, w: width, h: 44.0 }];
        // As wide as the keyboard, whichever way up (UIViewAutoresizingFlexibleWidth).
        let _: () = msg_send![&*bar, setAutoresizingMask: 2usize];
        let _: () = msg_send![&*bar, setItems: &*items];
        bar
    }
}

/// winit's view's `inputAccessoryView`: the bar, made at the first asking.
extern "C-unwind" fn accessory(_this: &AnyObject, _cmd: objc2::runtime::Sel) -> *const AnyObject {
    BAR.with_borrow_mut(|b| &**b.get_or_insert_with(bar) as *const AnyObject)
}

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    static UITextContentTypePassword: *const NSString;
}

/// The system's password field has new text (typed, pasted, or filled in by a password manager): the client's
/// field is brought to it by the keys that would have typed it, Backspace back to what the two share and then the
/// rest as text.
fn password_changed() {
    let Some(field) = PASSWORD.with_borrow(|f| f.clone()) else { return };
    // SAFETY: a UITextField on the main thread.
    let text: Option<Retained<NSString>> = unsafe { msg_send![&*field, text] };
    let new = text.map(|t| t.to_string()).unwrap_or_default();
    let old = AGREED.replace(new.clone());
    let shared = old.chars().zip(new.chars()).take_while(|(a, b)| a == b).count();
    let backspace = |pressed| egui::Event::Key {
        key: egui::Key::Backspace,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    PASTED.with_borrow_mut(|events| {
        for _ in shared..old.chars().count() {
            events.extend([backspace(true), backspace(false)]);
        }
        let rest: String = new.chars().skip(shared).collect();
        if !rest.is_empty() {
            events.push(egui::Event::Text(rest));
        }
    });
    SETTLE.set(3);
}

/// The system's password field, made at the first need and put in winit's view where it cannot be seen. A
/// password manager fills in only a text field of the system's own kind (winit's view takes typed characters and
/// nothing else, and got no Passwords key: the user, on the device, 2026-12-06), so while a field of the client's
/// that hides its text is typed in, this one has the keyboard and the client's field follows it.
fn password_field(view: &AnyObject) -> Retained<AnyObject> {
    if let Some(field) = PASSWORD.with_borrow(|f| f.clone()) {
        return field;
    }
    // SAFETY: UIKit on the main thread. The control events are UIControlEventEditingChanged (1 << 17) and
    // UIControlEventPrimaryActionTriggered (1 << 13, the Return key); each handler takes the UIAction.
    let field: Retained<AnyObject> = unsafe {
        let field: Allocated<AnyObject> = msg_send![class!(UITextField), alloc];
        let field: Retained<AnyObject> = msg_send![field, initWithFrame: Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }];
        let _: () = msg_send![&*field, setSecureTextEntry: true];
        let _: () = msg_send![&*field, setTextContentType: &*UITextContentTypePassword];
        let _: () = msg_send![&*field, setAutocapitalizationType: 0isize];
        let _: () = msg_send![&*field, setAutocorrectionType: 1isize];
        let _: () = msg_send![&*field, setSpellCheckingType: 1isize];
        // Not to be seen, but not hidden: a hidden view cannot have the keyboard.
        let _: () = msg_send![&*field, setAlpha: 0.02f64];
        let clear: Retained<AnyObject> = msg_send![class!(UIColor), clearColor];
        let _: () = msg_send![&*field, setTintColor: &*clear];
        let bar = BAR.with_borrow_mut(|b| b.get_or_insert_with(bar).clone());
        let _: () = msg_send![&*field, setInputAccessoryView: &*bar];
        let changed = RcBlock::new(|_action: NonNull<AnyObject>| password_changed());
        let action: Retained<AnyObject> = msg_send![class!(UIAction), actionWithHandler: &*changed];
        let _: () = msg_send![&*field, addAction: &*action, forControlEvents: 1usize << 17];
        let entered = RcBlock::new(|_action: NonNull<AnyObject>| KEYS.with_borrow_mut(|k| k.push(KeyCode::Enter)));
        let action: Retained<AnyObject> = msg_send![class!(UIAction), actionWithHandler: &*entered];
        let _: () = msg_send![&*field, addAction: &*action, forControlEvents: 1usize << 13];
        let _: () = msg_send![view, addSubview: &*field];
        field
    };
    PASSWORD.set(Some(field.clone()));
    field
}

/// Gives the keyboard to the system's password field while a field that hides its text (`secret`: that text) is
/// typed in, and back to winit's view, or to nothing, afterwards. `keyboard`: some field wants the keyboard.
fn password_frame(window: &winit::window::Window, secret: Option<String>, keyboard: bool) {
    if secret.is_none() && PASSWORD.with_borrow(|f| f.is_none()) {
        return;
    }
    let Some(view) = view(window) else { return };
    let field = password_field(&view);
    // SAFETY: UIKit on the main thread, on winit's view and a UITextField in it.
    unsafe {
        let has: bool = msg_send![&*field, isFirstResponder];
        match secret {
            Some(text) => {
                let settling = SETTLE.get();
                SETTLE.set(settling.saturating_sub(1));
                // Its text is the client's field's: at the start, and whenever the client changes the field
                // itself (a remembered password filled in, the field cleared after a refusal).
                if !has || (settling == 0 && AGREED.with_borrow(|a| *a != text)) {
                    let _: () = msg_send![&*field, setText: &*NSString::from_str(&text)];
                    AGREED.set(text);
                }
                if !has {
                    let _: bool = msg_send![&*field, becomeFirstResponder];
                }
            }
            None if has && keyboard => {
                let _: bool = msg_send![&*view, becomeFirstResponder];
            }
            None if has => {
                let _: bool = msg_send![&*field, resignFirstResponder];
            }
            None => {}
        }
    }
}

/// A round button at the screen's top right, the second of the three (the menu's over it, the Escape button
/// under it; src/ios/touch.rs), while `show`: a tap brings the on-screen keyboard up with no text field open, and
/// a tap with it up, or the bar's Done, puts it away again. What is typed then goes where a desktop's keys go (a letter or `/` opens the chat line, the
/// keys' own functions run): without it nothing could be typed until something asked for text (the user, on the
/// device, 2026-12-06).
pub fn button(ctx: &egui::Context, show: bool) {
    if !show {
        return;
    }
    let k = super::touch::points(ctx);
    let size = 44.0 * k;
    let screen = ctx.content_rect();
    // In the modern interface: at the right end of the chat line, over the chat window's grip (the user's place for
    // it on the design canvas, 2026-12-07). Else in the column, down by the UI's lift, which leaves it where it was
    // on the screen.
    let at = match super::touch::panel(ctx, "chat") {
        // A window over the chat window would have it on its rows: at the foot of the column then.
        Some(chat) => {
            let at = egui::pos2(chat.max.x - size - 8.0, chat.max.y - size - 26.0);
            let own = egui::Rect::from_min_size(at, egui::Vec2::splat(size));
            if super::touch::window_over(ctx, own) { super::touch::column_end(ctx) } else { at }
        }
        None => egui::pos2(screen.right() - size - 12.0 * k, screen.top() + (12.0 + 2.0 * 54.0) * k + lift(ctx)),
    };
    egui::Area::new(egui::Id::unique("ios keyboard button")).order(egui::Order::Foreground).fixed_pos(at).show(
        ctx,
        |ui| {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
            let p = ui.painter();
            super::touch::disc(p, rect.center(), size, k, resp.is_pointer_button_down_on());
            // A keyboard: its outline, two rows of keys and the space bar.
            let body = egui::Rect::from_center_size(rect.center(), egui::vec2(size * 0.5, size * 0.32));
            let white = super::touch::ink();
            p.rect_stroke(body, 2.0 * k, egui::Stroke::new(1.5 * k, white), egui::StrokeKind::Inside);
            for row in 0..2 {
                for col in 0..4 {
                    let x = body.left() + body.width() * (0.2 + 0.2 * col as f32);
                    let y = body.top() + body.height() * (0.28 + 0.24 * row as f32);
                    p.circle_filled(egui::pos2(x, y), 1.1 * k, white);
                }
            }
            let y = body.top() + body.height() * 0.78;
            p.line_segment(
                [egui::pos2(body.left() + body.width() * 0.3, y), egui::pos2(body.right() - body.width() * 0.3, y)],
                egui::Stroke::new(1.5 * k, white),
            );
            // A tap with it up puts it away, as the bar's Done does.
            if resp.clicked() && shown() {
                dismiss();
            } else if resp.clicked() {
                DISMISSED.set(None);
                FORCED.set(true);
            }
        },
    );
}

/// The on-screen keyboard is up, or asked for by its button.
pub fn shown() -> bool {
    FORCED.get() || KEYBOARD_TOP.get().is_some()
}

/// Puts the keyboard away, as the bar's Done does: it stays away until the screen is touched again or no field
/// wants it.
pub fn dismiss() {
    FORCED.set(false);
    DISMISSED.set(Some(super::touch::touches()));
}

/// A text field of the client's takes typing this frame. `bottom`: its lower edge as a fraction of the screen's
/// height, if known; unknown, the place last touched stands in.
pub fn want(bottom: Option<f32>) {
    WANTED.set(Some(bottom));
}

/// As `want`, for a field that hides what is typed when `secret` (its text): the system's own password field
/// then takes the typing for it (`password_field`), with the system's Passwords key and a password manager's
/// filling in.
pub fn want_field(bottom: Option<f32>, secret: Option<&str>) {
    want(bottom);
    WANTED_SECRET.set(secret.map(str::to_string));
}

/// A text field of the modern UI's draws its caret in `field` this frame. The keyboard is then kept off that
/// field and, where there is room, off the whole panel it is in (the egui area `ui` draws in): what is typed is
/// read in its panel, a search over its hits and the chat line under its log (the user, on the device,
/// 2026-12-06: "it should push the panels it would otherwise obscure up above the keyboard").
pub fn typing_at(ui: &egui::Ui, field: egui::Rect) {
    FIELD.set(Some((field, ui.layer_id())));
}

/// How far up the UI is drawn this frame, in egui's points.
pub fn lift(ctx: &egui::Context) -> f32 {
    LIFT.get() as f32 * super::touch::points(ctx)
}

/// At a frame's start, on the frame's input for egui. The lift moves on towards where it is to be (most of the
/// way in the keyboard's own quarter of a second), and the pointer's places are moved down by it: a touch then
/// lands on what is drawn under the finger. Only egui's copy is moved, which the modern layer and the classic
/// windows read; a touch on the world goes by the window's own events and is where it was.
pub fn lift_input(ctx: &egui::Context, raw: &mut egui::RawInput) {
    let now = std::time::Instant::now();
    let dt = LIFTED_AT.replace(Some(now)).map_or(0.0, |t| now.duration_since(t).as_secs_f64());
    let (at, to) = (LIFT.get(), SLID.get());
    let next = to + (at - to) * (-dt * 16.0).exp();
    LIFT.set(if (next - to).abs() < 0.5 { to } else { next });
    let dy = lift(ctx);
    for e in &mut raw.events {
        match e {
            // A press keeps its shift until it is let go: a drag that leaves the panel stays the panel's.
            egui::Event::PointerButton { pos, pressed, .. } => {
                let shift = HELD.get().unwrap_or_else(|| panel_shift(*pos));
                HELD.set(pressed.then_some(shift));
                pos.y += dy + shift;
            }
            egui::Event::PointerMoved(pos) | egui::Event::Touch { pos, .. } => {
                pos.y += dy + HELD.get().unwrap_or_else(|| panel_shift(*pos));
            }
            _ => {}
        }
    }
}

/// The modern layer's meshes drawn higher by the lift, once egui has made them.
pub fn lift_jobs(ctx: &egui::Context, jobs: &mut [egui::ClippedPrimitive]) {
    let dy = lift(ctx);
    if dy == 0.0 {
        return;
    }
    let up = egui::vec2(0.0, -dy);
    for job in jobs {
        job.clip_rect = job.clip_rect.translate(up);
        match &mut job.primitive {
            egui::epaint::Primitive::Mesh(mesh) => mesh.translate(up),
            egui::epaint::Primitive::Callback(c) => c.rect = c.rect.translate(up),
        }
    }
}

/// The lift in the classic UI's layout units: `layout` its size, drawn over a window `size` pixels.
pub fn lift_layout(ctx: &egui::Context, layout: [u32; 2], size: [u32; 2]) -> f32 {
    lift(ctx) * ctx.pixels_per_point() * layout[1] as f32 / size[1].max(1) as f32
}

/// How far up the UI goes for a keyboard whose top is at `keyboard`, in a window `height` tall: by the
/// keyboard's own height, so that everything it would cover is above it, but no further than leaves the top of
/// the panel being typed in (`panel`: its top; with none, the field's) on the screen, and always far enough for
/// the field's `foot` to come clear with a little air. `field`: its top and foot; None with the keyboard up and
/// no field open. All in the window's points, from its top.
fn slide_for(keyboard: f64, height: f64, field: Option<(f64, f64)>, panel: Option<f64>) -> f64 {
    let whole = (height - keyboard).max(0.0);
    let Some((top, foot)) = field else { return whole };
    whole.min(panel.unwrap_or(top) - 8.0).max(foot + 16.0 - keyboard).clamp(0.0, whole)
}

/// The round buttons at the screen's top right (here and src/ios/touch.rs), which no panel takes up with it.
fn pinned(id: egui::Id) -> bool {
    id == egui::Id::unique("ios keyboard button")
        || ["escape", "menu", "macros"].iter().any(|n| id == egui::Id::unique(("ios round button", *n)))
}

/// The modern UI's panels against a keyboard whose top is at `keyboard` (egui's points; None: no keyboard), with
/// the field being typed in and its area when one is. A panel the keyboard would cover goes up until it is
/// clear and takes with it the panels standing on it; every other panel stays where it is. This only works out
/// how far up each is: `lift_shapes` draws them there and `lift_input` sends the touches after them.
fn lift_panels(ctx: &egui::Context, keyboard: Option<(f32, Option<(egui::Rect, Option<egui::LayerId>)>)>) {
    let now = std::time::Instant::now();
    let dt = PANELS_AT.replace(Some(now)).map_or(0.0, |t| now.duration_since(t).as_secs_f32());
    let screen = ctx.content_rect();
    // Not what fills the screen (a page over everything), nor the layers under and over the panels.
    let areas: Vec<(egui::LayerId, egui::Rect)> = ctx.memory(|m| {
        (m.areas().visible_layer_ids().into_iter())
            .filter(|l| !matches!(l.order, egui::Order::Background | egui::Order::Debug) && !pinned(l.id))
            .filter_map(|l| m.area_rect(l.id).map(|r| (l, r)))
            .filter(|(_, r)| r.height() < screen.height() * 0.9 || r.width() < screen.width() * 0.9)
            .collect()
    });
    let mut to: std::collections::HashMap<egui::LayerId, f32> = Default::default();
    if let Some((top, field)) = keyboard {
        // The panels, lowest first, and how far up each goes for itself: until the keyboard no longer covers
        // it, but not off the screen's top, except that the field typed in always comes clear (the field by its
        // area when it named one, else by the panel it is in).
        let mut panels: Vec<(egui::LayerId, egui::Rect, f32)> = (areas.iter())
            .filter(|(l, _)| l.order == egui::Order::Middle)
            .map(|(l, r)| {
                let typed = field.filter(|(at, of)| of.map_or(r.contains(at.center()), |of| of == *l));
                let room = (r.top() - screen.top() - 8.0).max(0.0);
                let up = (r.bottom() + 8.0 - top).clamp(0.0, room);
                (*l, *r, up.max(typed.map_or(0.0, |(at, _)| at.bottom() + 16.0 - top)))
            })
            .collect();
        panels.sort_by(|a, b| b.1.top().total_cmp(&a.1.top()));
        // A panel going up takes with it what stands over it and would be in its way (the compass on the chat
        // window), each keeping the gap it had and none leaving the screen's top.
        for low in 0..panels.len() {
            let (_, under, up) = panels[low];
            for over in panels.iter_mut().skip(low + 1) {
                let beside = over.1.right() <= under.left() || over.1.left() >= under.right();
                if !beside && over.1.center().y < under.center().y {
                    let pushed = up - (under.top() - over.1.bottom()).max(0.0);
                    over.2 = over.2.max(pushed.min(over.1.top() - screen.top()));
                }
            }
        }
        // What is drawn over a panel for a moment (a tip, a list that drops from it) goes with the panel it is on.
        for (l, r) in areas.iter().filter(|(l, _)| l.order != egui::Order::Middle) {
            let on = panels.iter().filter(|p| p.1.expand(8.0).intersects(*r)).map(|p| p.2).fold(0.0, f32::max);
            to.insert(*l, on);
        }
        to.extend(panels.iter().map(|p| (p.0, p.2)));
        to.retain(|_, up| *up > 0.0);
    }
    let seen: std::collections::HashSet<egui::LayerId> = areas.iter().map(|(l, _)| *l).collect();
    let was = SEEN.replace(seen);
    PANELS.with_borrow_mut(|at| {
        let layers: Vec<egui::LayerId> = at.keys().chain(to.keys()).copied().collect();
        for l in layers {
            let goal = to.get(&l).copied().unwrap_or(0.0);
            // An area that was not there a frame ago (a list opening on a panel that is up) starts where it belongs.
            let from = at.get(&l).map_or(if was.contains(&l) { 0.0 } else { goal }, |a| a.0);
            let next = goal + (from - goal) * (-dt * 16.0).exp();
            let next = if (next - goal).abs() < 0.5 { goal } else { next };
            let rect = areas.iter().find(|a| a.0 == l).map(|a| a.1);
            match rect.filter(|_| next != 0.0) {
                Some(rect) => {
                    if at.insert(l, (next, rect)).is_none() {
                        log::info!("keyboard: a panel goes up {goal:.0} (keyboard top {:?})", keyboard.map(|k| k.0));
                    }
                }
                None => _ = at.remove(&l),
            }
        }
    });
}

/// At the end of egui's pass: what each panel that is up has drawn is moved up by its lift. Only the drawing
/// moves. The panel is laid out where it always is, and its touches are brought to it there (`lift_input`); the
/// modern UI reads the pointer's place itself in many places, which a transform of the layer would not reach.
pub fn lift_shapes(ctx: &egui::Context) {
    PANELS.with_borrow(|at| {
        for (layer, (up, _)) in at {
            ctx.transform_layer_shapes(*layer, egui::emath::TSTransform::from_translation(egui::vec2(0.0, -up)));
        }
    });
}

/// How far down a touch at `pos` (as drawn) is moved to land on the panel drawn there: the lift of the panel
/// that is up under it. On none of those, but where one of them is laid out (nothing of it is drawn there now):
/// off the screen, so the touch is nothing's.
fn panel_shift(pos: egui::Pos2) -> f32 {
    PANELS.with_borrow(|at| {
        let up = |(up, rect): &(f32, egui::Rect)| rect.translate(egui::vec2(0.0, -up)).contains(pos).then_some(*up);
        match at.values().filter_map(up).reduce(f32::max) {
            Some(up) => up,
            None if at.values().any(|(_, rect)| rect.contains(pos)) => 1.0e6,
            None => 0.0,
        }
    })
}

/// The UI's lift in the window's pixels.
pub fn lift_pixels() -> f64 {
    LIFT.get() * f64::from(super::window::scale())
}

/// Before the event loop runs: follow the keyboard's frame.
pub fn init() {
    let block = RcBlock::new(|note: NonNull<AnyObject>| {
        // SAFETY: an NSNotification whose userInfo holds the keyboard's end frame as an NSValue of a CGRect, in
        // the screen's coordinates.
        let frame: Option<Rect> = unsafe {
            let info: Option<Retained<AnyObject>> = msg_send![note.as_ref(), userInfo];
            info.and_then(|info| {
                let key = NSString::from_str("UIKeyboardFrameEndUserInfoKey");
                let value: Option<Retained<AnyObject>> = msg_send![&*info, objectForKey: &*key];
                value.map(|v| msg_send![&*v, CGRectValue])
            })
        };
        // The scene's size: the iPhone Duo has two screens, and `UIScreen.mainScreen` is not always ours.
        let Some(screen) = super::window::screen() else { return };
        log::info!("keyboard frame {:?} in a screen of {}x{}", frame.map(|f| (f.x, f.y, f.w, f.h)), screen.w, screen.h);
        // Docked: as wide as the screen and reaching its foot. A floating or split keyboard (iPad) is the user's to
        // move, and one below the screen is hidden.
        let top = frame.filter(|f| f.h > 0.0 && f.y < screen.h && f.w >= screen.w - 1.0 && f.y + f.h >= screen.h - 1.0);
        KEYBOARD_TOP.set(top.map(|f| f.y));
    });
    let name = NSString::from_str("UIKeyboardWillChangeFrameNotification");
    // SAFETY: Foundation calls on the main thread; the block takes the one NSNotification argument.
    let observer: Retained<AnyObject> = unsafe {
        let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
        msg_send![
            &*center,
            addObserverForName: &*name,
            object: Option::<&AnyObject>::None,
            queue: Option::<&AnyObject>::None,
            usingBlock: &*block,
        ]
    };
    OBSERVER.set(Some(observer));
}

/// Once a frame, before egui-winit takes the frame's output. A field that asked through `want` is given to egui's
/// output so the keyboard shows; then how far up the UI is to be, for the field in use to stay above the keyboard. `screen`: the
/// screen in egui's points.
pub fn frame(
    window: &winit::window::Window,
    ctx: &egui::Context,
    panels: bool,
    ime: &mut Option<egui::output::IMEOutput>,
    screen: egui::Rect,
) {
    let mut asked = WANTED.take();
    let typed = FIELD.take();
    // Asked for by its button with no field open: it shows, and the UI goes up by its whole height.
    let fieldless = FORCED.get() && asked.is_none() && ime.is_none();
    if fieldless {
        asked = Some(Some(0.0));
    }
    // Put away by the bar's Done: it stays away until the screen is touched or nothing wants it.
    if let Some(touches) = DISMISSED.get() {
        if (asked.is_none() && ime.is_none()) || super::touch::touches() != touches {
            DISMISSED.set(None);
        } else {
            (asked, *ime) = (None, None);
        }
    }
    let secret = WANTED_SECRET.take().filter(|_| asked.is_some());
    if ime.is_none()
        && let Some(bottom) = asked
    {
        let bottom = bottom.or_else(super::touch::last_tap).unwrap_or(0.0).clamp(0.0, 1.0);
        let y = screen.top() + bottom * screen.height();
        let rect =
            egui::Rect::from_min_max(egui::pos2(screen.center().x, y - 1.0), egui::pos2(screen.center().x + 1.0, y));
        *ime = Some(egui::output::IMEOutput {
            purpose: egui::IMEPurpose::Normal,
            rect,
            cursor_rect: rect,
            should_interrupt_composition: false,
        });
    }
    password_frame(window, secret, ime.is_some());
    // The field against the keyboard's top. A field that drew its caret this frame says where it is and which
    // panel it is in; otherwise the text input's place stands for it (egui's own fields, the classic chat line's
    // caret, the login's fields, and for the rest the place last touched).
    let (mut slide, mut keyboard) = (0.0, None);
    if let (Some(i), Some(top)) = (ime.as_ref(), KEYBOARD_TOP.get())
        && screen.height() > 0.0
    {
        // The window may be drawn in from the screen's top (src/ios/window.rs): the keyboard's top in its points.
        let Some((y, height)) = window_span(window) else { return };
        let top = (top - y).clamp(0.0, height);
        let field = (!fieldless || typed.is_some()).then(|| typed.map_or((i.rect, None), |(r, l)| (r, Some(l))));
        if panels {
            // The keyboard's top in egui's points.
            keyboard = Some((screen.top() + (top / height) as f32 * screen.height(), field));
        } else {
            let points = |at: f32| ((at - screen.top()) / screen.height()) as f64 * height;
            let panel = field.and_then(|f| f.1).and_then(|l| ctx.memory(|m| m.area_rect(l.id)));
            let field = field.map(|(r, _)| (points(r.top()), points(r.bottom())));
            slide = slide_for(top, height, field, panel.map(|p| points(p.top())));
        }
    }
    lift_panels(ctx, keyboard);
    if (slide - SLID.get()).abs() >= 1.0 {
        log::info!("keyboard: the UI goes up {slide:.0} points (keyboard top {:?})", KEYBOARD_TOP.get());
        SLID.set(slide);
    }
}

fn view(window: &winit::window::Window) -> Option<Retained<AnyObject>> {
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::UiKit(h) = handle.as_raw() else { return None };
    // SAFETY: winit's live UIView, on the main thread.
    unsafe { Retained::retain(h.ui_view.as_ptr().cast::<AnyObject>()) }
}

/// Where the window starts down the screen, and its height, in points.
fn window_span(window: &winit::window::Window) -> Option<(f64, f64)> {
    let view = view(window)?;
    // SAFETY: a UIView and its UIWindow on the main thread.
    unsafe {
        let ui_window: Option<Retained<AnyObject>> = msg_send![&*view, window];
        let ui_window = ui_window?;
        let bounds: Rect = msg_send![&*ui_window, bounds];
        let centre: Point = msg_send![&*ui_window, center];
        Some((centre.y - bounds.h / 2.0, bounds.h))
    }
}

/// CGPoint.
#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

// SAFETY: CGPoint's layout and encoding (two doubles).
unsafe impl Encode for Point {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[Encoding::Double, Encoding::Double]);
}

/// Answers "none" or "no" (the value differs by trait) to one of UITextInputTraits' questions.
extern "C-unwind" fn trait_value<const V: isize>(_this: &AnyObject, _cmd: objc2::runtime::Sel) -> isize {
    V
}

/// The on-screen keyboard types what is tapped and nothing else. winit's view answers none of UITextInputTraits'
/// questions, so the system's defaults applied: the first letter of a field was capitalised (a login name or a
/// password typed as "Cutscenes"), words were corrected, and straight quotes and double hyphens were replaced,
/// which no account name, chat command or macro survives. The answers are added to winit's view class.
pub fn plain_typing(window: &winit::window::Window) {
    use objc2::ffi;
    use objc2::runtime::{Imp, Sel};
    let Some(view) = view(window) else { return };
    type Getter = extern "C-unwind" fn(&AnyObject, Sel) -> isize;
    // UITextAutocapitalizationTypeNone is 0; for the others "no" is 1 (0 is "default").
    let traits: [(&std::ffi::CStr, Getter); 6] = [
        (c"autocapitalizationType", trait_value::<0>),
        (c"autocorrectionType", trait_value::<1>),
        (c"spellCheckingType", trait_value::<1>),
        (c"smartQuotesType", trait_value::<1>),
        (c"smartDashesType", trait_value::<1>),
        (c"smartInsertDeleteType", trait_value::<1>),
    ];
    // SAFETY: the class is winit's own view class, which declares UITextInputTraits and implements none of these;
    // each is a getter taking no arguments and returning an NSInteger ("q@:"). class_addMethod leaves a method
    // that is already there alone.
    unsafe {
        let class = ffi::object_getClass((&*view as *const AnyObject).cast());
        for (name, getter) in traits {
            let imp: Imp = std::mem::transmute(getter);
            ffi::class_addMethod(class.cast_mut(), Sel::register(name), imp, c"q@:".as_ptr());
        }
        // The bar over the keyboard (an object: UIResponder's own `inputAccessoryView` answers nil, and winit's
        // class has none of its own).
        let imp: Imp = std::mem::transmute(accessory as extern "C-unwind" fn(&AnyObject, Sel) -> *const AnyObject);
        ffi::class_addMethod(class.cast_mut(), Sel::register(c"inputAccessoryView"), imp, c"@@:".as_ptr());
    }
}
