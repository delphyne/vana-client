//! The window on iOS (not retail): the screen, less the parts under a camera or a rounded corner. None of the
//! desktop's size, mode and monitor settings apply. The screen turns, and on the iPhone Duo folds, while the
//! client runs, so which way up it may be and what fits is worked out again whenever either happens.

use super::keyboard::Rect;
use block2::RcBlock;
use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use std::cell::Cell;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use winit::platform::ios::{ScreenEdge, ValidOrientations, WindowAttributesExtIOS, WindowExtIOS};
use winit::window::{Window, WindowAttributes};

/// UIEdgeInsets: top, left, bottom, right.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
struct Insets {
    top: f64,
    left: f64,
    bottom: f64,
    right: f64,
}

// SAFETY: UIEdgeInsets' layout and encoding (four doubles).
unsafe impl Encode for Insets {
    const ENCODING: Encoding =
        Encoding::Struct("UIEdgeInsets", &[Encoding::Double, Encoding::Double, Encoding::Double, Encoding::Double]);
}

/// A phone screen whose short side is at least this many points is a folding phone's inner screen (the iPhone
/// Duo's is 669 across in the Simulator; its cover screen 466, an iPhone Pro Max 440).
const INNER_SCREEN_SHORT_SIDE: f64 = 600.0;

thread_local! {
    /// The main thread's: whether portrait was allowed at the last look (none: not looked yet), and the screen the
    /// window was last fitted to.
    static PORTRAIT: Cell<Option<bool>> = const { Cell::new(None) };
    /// The way the device was held at the last look (for the log).
    static HELD: Cell<isize> = const { Cell::new(0) };
    /// While the window is at the whole screen waiting for its insets to settle: the insets last read and since
    /// when they have been the same.
    static SETTLING: Cell<Option<(Insets, std::time::Instant)>> = const { Cell::new(None) };
    /// What the tall-picture request was last decided for: whether the inner screen stood tall, and the screen.
    static ASKED: Cell<(bool, Rect)> = const { Cell::new((false, Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 })) };
    static FITTED: Cell<Rect> = const { Cell::new(Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }) };
}

/// Something `fit` goes by has changed: the device was turned, or the window changed size (a turn, a fold). Set
/// at the start so the first frame looks.
static CHANGED: AtomicBool = AtomicBool::new(true);

/// The window changed size, or the device was turned: `fit` looks again at the next frame.
pub fn changed() {
    CHANGED.store(true, Ordering::Relaxed);
}

/// Before the event loop runs: hear of the device being turned.
pub fn init() {
    let block = RcBlock::new(|_note: NonNull<AnyObject>| changed());
    let name = NSString::from_str("UIDeviceOrientationDidChangeNotification");
    // SAFETY: UIKit and Foundation on the main thread; the block takes the one NSNotification argument. The
    // observer is kept for the life of the app (leaked).
    unsafe {
        let device: Retained<AnyObject> = msg_send![class!(UIDevice), currentDevice];
        let _: () = msg_send![&*device, beginGeneratingDeviceOrientationNotifications];
        let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
        let observer: Retained<AnyObject> = msg_send![
            &*center,
            addObserverForName: &*name,
            object: Option::<&AnyObject>::None,
            queue: Option::<&AnyObject>::None,
            usingBlock: &*block,
        ];
        std::mem::forget(observer);
    }
}

/// The ways up the picture may be, as a UIInterfaceOrientationMask: what winit's view controller answers once
/// `allow_mask` has run. The two sides until a screen says otherwise.
static MASK: AtomicUsize = AtomicUsize::new(0b11000);

extern "C-unwind" fn supported_orientations(_this: &AnyObject, _cmd: objc2::runtime::Sel) -> usize {
    MASK.load(Ordering::Relaxed)
}

/// Makes the window's view controller (winit's) answer `supportedInterfaceOrientations` with `MASK`.
fn allow_mask(ui_window: &AnyObject) {
    use objc2::ffi;
    // SAFETY: the controller is winit's own class, which implements this method (an NSUInteger from no
    // arguments); replacing the implementation again with the same function is harmless.
    unsafe {
        let controller: Option<Retained<AnyObject>> = msg_send![ui_window, rootViewController];
        let Some(controller) = controller else { return };
        let class = ffi::object_getClass((&*controller as *const AnyObject).cast());
        let method = ffi::class_getInstanceMethod(class, objc2::sel!(supportedInterfaceOrientations));
        if method.is_null() {
            return;
        }
        let imp: objc2::runtime::Imp = std::mem::transmute(
            supported_orientations as extern "C-unwind" fn(&AnyObject, objc2::runtime::Sel) -> usize,
        );
        ffi::method_setImplementation(method.cast_mut(), imp);
    }
}

extern "C-unwind" fn app_orientations(
    _this: &AnyObject,
    _cmd: objc2::runtime::Sel,
    _window: *const AnyObject,
) -> usize {
    MASK.load(Ordering::Relaxed)
}

/// Makes UIApplication's own answer for a window's orientations `MASK`, so that upside down can be in it: on the
/// unfolded iPhone Duo that is one of the two ways the tall view comes (the power button's side down).
///
/// Read from UIKit in the iPhone Duo's simulator runtime (iOS 27.2):
/// `-[UIApplication _supportedInterfaceOrientationsForWindow:]` takes the scene delegate's, the app delegate's or
/// the Info.plist's set and, on a phone for which `+[UIDevice _hasHomeButton]` is false, takes upside down out of
/// it, and the view controller's answer is cut to what is left. On the device the app answered 26 (all but upside
/// down) folded and unfolded, and held that way the picture stayed on its side; with this in, the system turns
/// to all four ways by itself and its keyboard with it (the user, on the device, 2026-12-07). A private method:
/// this app is not for the App Store.
fn allow_app_mask() {
    use objc2::ffi;
    // SAFETY: a private method of UIApplication's (an NSUInteger from a UIWindow), replaced only when it is there.
    unsafe {
        let class: *const objc2::runtime::AnyClass = class!(UIApplication);
        let method = ffi::class_getInstanceMethod(class.cast(), objc2::sel!(_supportedInterfaceOrientationsForWindow:));
        if method.is_null() {
            log::warn!("UIApplication has no _supportedInterfaceOrientationsForWindow: to replace");
            return;
        }
        let imp: objc2::runtime::Imp = std::mem::transmute(
            app_orientations as extern "C-unwind" fn(&AnyObject, objc2::runtime::Sel, *const AnyObject) -> usize,
        );
        ffi::method_setImplementation(method.cast_mut(), imp);
    }
}

/// For the log: what each part of UIKit answers for the ways up the picture may be (UIInterfaceOrientationMask:
/// 30 is all four, 26 all but upside down, 999 not answered), and the two things UIKit's own rule goes by.
fn report(ui_window: &AnyObject) {
    // SAFETY: UIKit on the main thread; each private selector is asked for before it is sent.
    unsafe {
        let ask = |o: &AnyObject, sel: objc2::runtime::Sel| -> usize {
            let responds: bool = msg_send![o, respondsToSelector: sel];
            if responds { objc2::runtime::MessageReceiver::send_message(o, sel, ()) } else { 999 }
        };
        let app: Option<Retained<AnyObject>> = msg_send![class!(UIApplication), sharedApplication];
        let Some(app) = app else { return };
        let for_window = objc2::sel!(_supportedInterfaceOrientationsForWindow:);
        let app_responds: bool = msg_send![&*app, respondsToSelector: for_window];
        let app_mask: usize =
            if app_responds { msg_send![&*app, _supportedInterfaceOrientationsForWindow: ui_window] } else { 999 };
        let controller: Option<Retained<AnyObject>> = msg_send![ui_window, rootViewController];
        let controller_mask = controller.map_or(999, |c| ask(&c, objc2::sel!(__supportedInterfaceOrientations)));
        let scene: Option<Retained<AnyObject>> = msg_send![ui_window, windowScene];
        let scene_mask = scene.map_or(999, |s| ask(&s, objc2::sel!(_currentlySupportedInterfaceOrientations)));
        let device: &AnyObject = &*(class!(UIDevice) as *const objc2::runtime::AnyClass).cast();
        let home_sel = objc2::sel!(_hasHomeButton);
        let home_responds: bool = msg_send![device, respondsToSelector: home_sel];
        let home: Option<bool> = home_responds.then(|| msg_send![device, _hasHomeButton]);
        let idiom = libc::dlsym(libc::RTLD_DEFAULT, c"_UIDeviceNativeUserInterfaceIdiom".as_ptr());
        let idiom: Option<isize> = (!idiom.is_null()).then(|| {
            let f: extern "C" fn() -> isize = std::mem::transmute(idiom);
            f()
        });
        log::debug!(
            "orientations: the app answers {app_mask}, the controller {controller_mask}, the scene {scene_mask}; \
             home button {home:?}, native idiom {idiom:?} (0 a phone)"
        );
    }
}

/// The screen's pixels per point, for `ui_size` (which is asked without a window at hand).
static SCALE: AtomicU32 = AtomicU32::new(3);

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

/// The classic UI's layout size for a screen of `window` pixels. On a desktop it is a fixed size (Menu Size) that is
/// stretched to the window; here the window changes shape, so the layout takes the window's shape, at about 0.87
/// points to a layout pixel (what a first start's Menu Size came to on the iPhone Duo's cover screen), and never
/// under retail's 480 lines.
pub fn ui_size(window: [u32; 2]) -> [u32; 2] {
    let scale = SCALE.load(Ordering::Relaxed).max(1) as f32;
    let short = window[0].min(window[1]).max(1) as f32 / scale;
    let k = 1.15f32.max(480.0 / short) / scale;
    window.map(|v| ((v as f32 * k).round() as u32).max(320))
}

/// The vertical field of view for a view `aspect` wide. Retail holds the vertical one and its narrowest view is
/// 5:4; the iPhone Duo's inner screen upright is 0.70:1, which would show little more than half that width. Below
/// 5:4 the horizontal field of view is held at 5:4's instead, so a tall screen sees as wide and more above and
/// below.
pub fn fov_y(fov_y: f32, aspect: f32) -> f32 {
    const NARROWEST: f32 = 1.25;
    if aspect >= NARROWEST || aspect <= 0.0 {
        return fov_y;
    }
    2.0 * ((fov_y * 0.5).tan() * NARROWEST / aspect).atan()
}

/// The vertical scale of the title's art (the logo, the copyright line, the menu's buttons and expansion logos),
/// where `sx` and `sy` stretch its 1024x768 design to the screen. The client stretches both ways
/// (`render/screens.rs`), which on the upright iPhone Duo (0.70:1) draws the logo twice as tall for its width as it
/// was made. A screen taller than the design takes the width's scale both ways instead; a wider one is stretched
/// as on a desktop.
pub fn title_scale(sx: f32, sy: f32) -> f32 {
    sx.min(sy)
}

/// The scale, both ways, of the title menu's five buttons on a screen taller than the design (`title_scale`). At
/// the art's scale they are 16 points tall on the upright iPhone Duo, too small for a finger (the user,
/// 2026-12-06), with half the screen empty around them: 2.6 times that (about 41 points), less as the screen nears
/// the design's shape and the room goes.
pub fn title_button_scale(sx: f32, sy: f32) -> f32 {
    let art = title_scale(sx, sy);
    (art * 2.6).min(art + (sy - art) * 2.4)
}

/// egui's zoom for the modern interface (`Theme::zoom`): 1, whatever the screen's size and the Interface Size
/// setting. egui multiplies in the screen's pixels to a point, so one of the interface's units is one point: its
/// body text is 16 points and, in the touch sizes, a row is 44, on the cover screen and the inner one, held either
/// way. A desktop's zoom goes by the window's size against a 1080-line design, which on a phone's screens (466 to
/// 669 points across) came to text of 6 to 8 points at the first start's Interface Size.
pub fn interface_zoom(_window: [u32; 2], _scale: u32) -> f32 {
    1.0
}

/// The screen's corner radius in points, 0 when the screen does not say. UIKit has no public answer; UIScreen's
/// `_displayCornerRadius` is asked for when it is there (a private method: this app is not for the App Store).
/// Written from the name alone and not yet run on a device or in the Simulator: the log line says what came back.
fn corner_radius() -> f32 {
    let Some(view) = super::scene::view() else { return 0.0 };
    // SAFETY: UIKit calls on the main thread, on winit's view, its UIWindow and that window's UIScreen; the
    // private getter is only sent when the screen answers to it, and gives a CGFloat.
    let r: f64 = unsafe {
        let ui_window: Option<Retained<AnyObject>> = msg_send![&*view, window];
        let Some(ui_window) = ui_window else { return 0.0 };
        let screen: Option<Retained<AnyObject>> = msg_send![&*ui_window, screen];
        let Some(screen) = screen else { return 0.0 };
        let sel = objc2::sel!(_displayCornerRadius);
        let responds: bool = msg_send![&*screen, respondsToSelector: sel];
        if !responds {
            log::info!("screen corners: the screen has no _displayCornerRadius");
            return 0.0;
        }
        msg_send![&*screen, _displayCornerRadius]
    };
    log::info!("screen corners: radius {r:.1} points");
    if r.is_finite() { (r as f32).clamp(0.0, 120.0) } else { 0.0 }
}

/// The screen's corner radius in points as `fit` last read it (`corner_radius`), 0 until then.
static CORNER: AtomicU32 = AtomicU32::new(0);

/// How far to move a panel at `r` so that none of its corners is under one of the screen's rounded corners
/// (`screen`: the whole glass, egui's viewport, in the same points): the shorter of the way down or up and the
/// way in from the side, nothing when it is clear already.
///
/// Only a panel that really stands in a corner is moved. The screen's edges were drawn in for every panel at
/// first, the sides and then the top and bottom alone, and either way a strip along an edge took no panel and
/// showed no map (the user, on the device, 2026-12-08: "the top still has an unusable area panes can't be docked
/// to and the map doesn't render").
pub fn out_of_corners(r: egui::Rect, screen: egui::Rect) -> egui::Vec2 {
    let radius = f32::from_bits(CORNER.load(Ordering::Relaxed));
    if radius <= 0.0 {
        return egui::Vec2::ZERO;
    }
    // A window frame's own corner (its ornament, 10 points of it) may go under the glass's: what is inside it
    // may not.
    let r = r.shrink(10.0);
    let mut out = egui::Vec2::ZERO;
    // Each screen corner with the panel's corner nearest it: (the screen's corner, the panel's, the way in).
    for (corner, own, dir) in [
        (screen.left_top(), r.left_top(), egui::vec2(1.0, 1.0)),
        (screen.right_top(), r.right_top(), egui::vec2(-1.0, 1.0)),
        (screen.left_bottom(), r.left_bottom(), egui::vec2(1.0, -1.0)),
        (screen.right_bottom(), r.right_bottom(), egui::vec2(-1.0, -1.0)),
    ] {
        // The panel's corner measured in from the screen's, both ways positive.
        let d = (own + out - corner) * dir;
        let (dx, dy) = (radius - d.x, radius - d.y);
        if dx <= 0.0 || dy <= 0.0 || dx * dx + dy * dy <= radius * radius {
            continue;
        }
        // Onto the curve by going in along one axis: the shorter way.
        let along_y = dy - (radius * radius - dx * dx).max(0.0).sqrt();
        let along_x = dx - (radius * radius - dy * dy).max(0.0).sqrt();
        if along_y <= along_x {
            out.y += along_y.ceil() * dir.y;
        } else {
            out.x += along_x.ceil() * dir.x;
        }
    }
    out
}

/// Whether the screen is a phone's: its short side under 700 points (the iPhone Duo's inner screen is 669
/// across, its cover screen 466; the smallest iPad 744). The modern party window is compact there. Kept by `fit`,
/// which looks when the screen changes, so nothing is asked of the system each frame.
pub fn small() -> bool {
    SMALL.load(Ordering::Relaxed)
}

/// `small`'s answer, a phone until `fit` has looked.
static SMALL: AtomicBool = AtomicBool::new(true);

/// The window's pixels to a point.
pub fn scale() -> u32 {
    SCALE.load(Ordering::Relaxed).max(1)
}

/// The scene's bounds: the screen the window is on, the way it is turned, in points.
pub fn screen() -> Option<Rect> {
    let view = super::scene::view()?;
    // SAFETY: UIKit calls on the main thread, on winit's view, its UIWindow and that window's scene.
    unsafe {
        let ui_window: Option<Retained<AnyObject>> = msg_send![&*view, window];
        let scene: Option<Retained<AnyObject>> = msg_send![&*ui_window?, windowScene];
        let space: Retained<AnyObject> = msg_send![&*scene?, coordinateSpace];
        Some(msg_send![&*space, bounds])
    }
}

/// Which way up the screen may be, the scene turned to the way the device is held, and (when asked for) the window
/// kept clear of the camera and the corners. Called every frame, but it only looks when the device was turned or
/// the window changed size (`changed`), or while the window's insets are settling after one of those.
pub fn fit(window: &Window) {
    if !CHANGED.swap(false, Ordering::Relaxed) && SETTLING.get().is_none() {
        return;
    }
    SCALE.store(window.scale_factor().round().max(1.0) as u32, Ordering::Relaxed);
    let Some(view) = super::scene::view() else { return };
    // SAFETY: UIKit calls on the main thread, on winit's view, its UIWindow and that window's UIScreen.
    let (ui_window, screen, frame, insets, phone): (Retained<AnyObject>, Rect, Rect, Insets, bool) = unsafe {
        let ui_window: Option<Retained<AnyObject>> = msg_send![&*view, window];
        let Some(ui_window) = ui_window else { return };
        let scene: Option<Retained<AnyObject>> = msg_send![&*ui_window, windowScene];
        let Some(scene) = scene else { return };
        // The scene's own space: the screen it is on, the way it is turned.
        let space: Retained<AnyObject> = msg_send![&*scene, coordinateSpace];
        let screen: Rect = msg_send![&*space, bounds];
        let frame: Rect = msg_send![&*ui_window, frame];
        let insets: Insets = msg_send![&*ui_window, safeAreaInsets];
        let device: Retained<AnyObject> = msg_send![class!(UIDevice), currentDevice];
        let idiom: isize = msg_send![&*device, userInterfaceIdiom];
        (ui_window, screen, frame, insets, idiom == 0)
    };
    SMALL.store(screen.w.min(screen.h) < 700.0, Ordering::Relaxed);
    CORNER.store(corner_radius().to_bits(), Ordering::Relaxed);
    // Landscape everywhere; upright too on a folding phone's inner screen (the user's choice, 2026-12-05).
    // VANA_IOS_PORTRAIT=1 allows it on any screen, to try the tall view without the device (=force also turns the
    // scene upright at once).
    let inner = phone && screen.w.min(screen.h) >= INNER_SCREEN_SHORT_SIDE;
    let portrait = inner || std::env::var_os("VANA_IOS_PORTRAIT").is_some();
    if PORTRAIT.replace(Some(portrait)) != Some(portrait) {
        log::info!(
            "screen {}x{} points: portrait {}",
            screen.w,
            screen.h,
            if portrait { "allowed" } else { "not allowed" }
        );
        // All four ways on the inner screen, the two sides elsewhere (UIInterfaceOrientationMask's bits). winit
        // would give a phone all but upside down, and on the unfolded Duo that is one of the two ways the tall
        // view comes: turned one way it showed at once, turned the other only after going right round (the user,
        // 2026-12-05). So winit's controller is made to answer with this mask.
        MASK.store(if portrait { 0b11110 } else { 0b11000 }, Ordering::Relaxed);
        allow_mask(&ui_window);
        allow_app_mask();
        // winit is told too (it keeps its own copy and nudges the system when it changes).
        window.set_valid_orientations(if portrait {
            ValidOrientations::LandscapeAndPortrait
        } else {
            ValidOrientations::Landscape
        });
        // SAFETY: the window's controller answers an NSUInteger.
        let answers: usize = unsafe {
            let c: Option<Retained<AnyObject>> = msg_send![&*ui_window, rootViewController];
            c.map_or(0, |c| msg_send![&*c, supportedInterfaceOrientations])
        };
        log::info!("the controller allows {answers:#07b} (bit 1 upright, 2 upside down, 3 and 4 the sides)");
        // Losing upright (the Duo folded while the picture is upright) has to turn the scene: it is asked. Gaining
        // it is the system's to act on at the device's next turn.
        super::scene::reorient(!portrait);
        if std::env::var("VANA_IOS_PORTRAIT").is_ok_and(|v| v == "force") {
            super::scene::force_portrait();
        }
    }
    // Turns of the device are the system's to follow, as in any iOS app, with one exception on the unfolded Duo.
    // It opens like a book, so its inner screen stands tall when the device reports being on its side (3 or 4).
    // Unfolded while already on its side, no turn follows and the system leaves the wide picture lying on the tall
    // screen (seen in the Simulator, 2026-12-06): the tall picture for that side is asked for, upright for 3 and
    // upside down for 4 (which the system gives once `allow_app_mask` has run).
    let (held, shown) = (super::scene::held(), super::scene::shown());
    if HELD.replace(held) != held {
        log::info!("device held {held}, picture {shown} (1 upright, 2 upside down, 3 and 4 the sides)");
        report(&ui_window);
    }
    let tall = inner && matches!(held, 3 | 4);
    let want: isize = if held == 4 { 2 } else { 1 };
    if ASKED.replace((tall, screen)) != (tall, screen) && tall && shown != want {
        log::info!("the inner screen stands tall: the scene is asked for picture {want}");
        super::scene::turn(1 << want);
    }
    // The screen changed (a turn, a fold): the window takes the whole of it again, and its insets are read there.
    // Once they have been the same for three quarters of a second (they move while the system turns the picture), the window is
    // drawn in by them at the top and the sides, once, so nothing sits under a camera or a corner. The foot is left
    // alone: the home indicator hides itself and the edge's swipe is deferred.
    let set = |want: Rect| {
        if want != frame && want.w > 100.0 && want.h > 100.0 {
            log::info!(
                "window {}x{} at {},{} in a screen of {}x{} points",
                want.w,
                want.h,
                want.x,
                want.y,
                screen.w,
                screen.h
            );
            // SAFETY: a UIWindow on the main thread.
            let _: () = unsafe { msg_send![&*ui_window, setFrame: want] };
        }
    };
    // Off unless VANA_IOS_SAFE_AREA is set: on the iPhone Duo simulator's cover screen this left a clean band
    // beside the camera, but an iPhone 18 Pro simulator in landscape reported its island's 62 points at the top and
    // lost that much picture for nothing (2026-12-05). Until that is understood the window is the whole screen and
    // a corner of the picture may sit under a camera.
    if std::env::var_os("VANA_IOS_SAFE_AREA").is_none() {
        return;
    }
    if FITTED.replace(screen) != screen {
        SETTLING.set(Some((Insets::default(), std::time::Instant::now())));
        set(screen);
        return;
    }
    let Some((last, since)) = SETTLING.get() else { return };
    if frame != screen {
        // Not ours to measure yet: the system is still sizing the window.
        SETTLING.set(Some((insets, std::time::Instant::now())));
        set(screen);
        return;
    }
    // The system turns the picture over about a third of a second and gives the new insets at its end.
    if insets != last {
        SETTLING.set(Some((insets, std::time::Instant::now())));
    } else if since.elapsed() >= std::time::Duration::from_millis(750) {
        SETTLING.set(None);
        let (top, left, right) = (insets.top.ceil(), insets.left.ceil(), insets.right.ceil());
        set(Rect { x: screen.x + left, y: screen.y + top, w: screen.w - left - right, h: screen.h - top });
    }
}
