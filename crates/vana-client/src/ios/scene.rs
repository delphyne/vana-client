//! The UIScene life cycle, which iOS 27 demands of an app built with its SDK (one without it is stopped at launch;
//! one stamped with an older SDK runs, but the iPhone Duo shows it letterboxed at an old phone's size).
//!
//! winit 0.30 makes its `UIWindow` the old way, tied to no scene, and such a window is never shown by an app
//! whose Info.plist has a scene manifest. winit installs no application delegate and no scene delegate, so this
//! does the one thing a scene delegate would: when the window scene connects, winit's window is given to it.
//! The scene comes from a notification, so no Objective-C class is declared here.

use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use std::cell::RefCell;
use std::ptr::NonNull;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

thread_local! {
    /// The main thread's: winit's view (its window is asked of it, since winit does not hand the window out), the
    /// connected window scene, and the observer kept alive.
    static VIEW: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    static SCENE: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    static OBSERVER: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    /// The device was upright when the scene connected (before the start's turn to landscape).
    static HELD_UPRIGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Before the event loop runs: watch for the window scene connecting.
pub fn init() {
    let block = RcBlock::new(|note: NonNull<AnyObject>| {
        // SAFETY: an NSNotification, whose object is the UIScene (UISceneWillConnectNotification's contract).
        let scene: Option<Retained<AnyObject>> = unsafe { msg_send![note.as_ref(), object] };
        log::info!("scene connected");
        SCENE.with(|s| *s.borrow_mut() = scene);
        attach();
    });
    let name = NSString::from_str("UISceneWillConnectNotification");
    // SAFETY: plain Foundation calls on the main thread; the block takes the one NSNotification argument.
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
    OBSERVER.with(|o| *o.borrow_mut() = Some(observer));
}

/// The window winit just made: shown in the window scene, now or when one connects.
pub fn adopt(window: &winit::window::Window) {
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::UiKit(h) = handle.as_raw() else { return };
    // SAFETY: the handle's view is winit's live UIView, and this is the main thread (winit made the window on it).
    let view = unsafe { Retained::retain(h.ui_view.as_ptr().cast::<AnyObject>()) };
    VIEW.with(|v| *v.borrow_mut() = view);
    attach();
    super::lifecycle::keep_awake();
}

/// winit's view, once its window is made.
pub fn view() -> Option<Retained<AnyObject>> {
    VIEW.with(|v| v.borrow().clone())
}

/// Gives winit's window to the scene once both exist.
fn attach() {
    let Some(view) = VIEW.with(|v| v.borrow().clone()) else { return };
    let Some(scene) = SCENE.with(|s| s.borrow().clone()).or_else(connected) else { return };
    // SAFETY: UIKit calls on the main thread, on a UIView, its UIWindow and a UIWindowScene.
    unsafe {
        let window: Option<Retained<AnyObject>> = msg_send![&*view, window];
        let Some(window) = window else {
            log::warn!("scene: winit's view has no window yet");
            return;
        };
        let is_window_scene: bool = msg_send![&*scene, isKindOfClass: class!(UIWindowScene)];
        if !is_window_scene {
            return;
        }
        // The way up the scene chose by itself is the way the device is held at the start.
        let chosen: isize = msg_send![&*scene, interfaceOrientation];
        HELD_UPRIGHT.set(chosen == 1);
        let _: () = msg_send![&*window, setWindowScene: &*scene];
        let _: () = msg_send![&*window, makeKeyAndVisible];
    }
    reorient(true);
    log::info!("scene: the window is attached");
}

/// Has the scene take up the orientations winit's view controller allows. The scene chose its orientation before
/// the window (and so the controller) was part of it, and after that a change to the allowed set is only acted on
/// when asked for (iOS 16 on).
///
/// `ask`: also ask the scene outright for those orientations. That is for the start, when the scene has to leave
/// the one it chose; a later change to the allowed set only needs the system told, which then follows the way the
/// device is held.
pub fn reorient(ask: bool) {
    let Some(view) = VIEW.with(|v| v.borrow().clone()) else { return };
    // SAFETY: UIKit calls on the main thread, on winit's view, its window, that window's controller and scene.
    unsafe {
        let window: Option<Retained<AnyObject>> = msg_send![&*view, window];
        let Some(window) = window else { return };
        let controller: Option<Retained<AnyObject>> = msg_send![&*window, rootViewController];
        let scene: Option<Retained<AnyObject>> = msg_send![&*window, windowScene];
        let (Some(controller), Some(scene)) = (controller, scene) else { return };
        let mask: usize = msg_send![&*controller, supportedInterfaceOrientations];
        let _: () = msg_send![&*controller, setNeedsUpdateOfSupportedInterfaceOrientations];
        if ask {
            request(&scene, mask);
        }
    }
}

/// Asks the scene to turn to one of the orientations in `mask` (a UIInterfaceOrientationMask).
fn request(scene: &AnyObject, mask: usize) {
    // SAFETY: UIKit on the main thread, on a UIWindowScene.
    unsafe {
        let prefs: Allocated<AnyObject> = msg_send![class!(UIWindowSceneGeometryPreferencesIOS), alloc];
        let prefs: Retained<AnyObject> = msg_send![prefs, initWithInterfaceOrientations: mask];
        // A refusal is the system's to explain: its words go to the log.
        let refused = RcBlock::new(move |error: NonNull<AnyObject>| {
            let text: Retained<AnyObject> = msg_send![error.as_ref(), localizedDescription];
            let utf8: *const std::ffi::c_char = msg_send![&*text, UTF8String];
            if !utf8.is_null() {
                let said = std::ffi::CStr::from_ptr(utf8).to_string_lossy();
                log::warn!("scene: the turn to {mask:#07b} was refused: {said}");
            }
        });
        let _: () = msg_send![scene, requestGeometryUpdateWithPreferences: &*prefs, errorHandler: &*refused];
    }
}

/// The way the device is held, as UIDeviceOrientation: 1 upright, 2 upside down, 3 and 4 on its sides, 0 not
/// known (also given for lying flat, which says nothing about the picture). Before the device has reported
/// anything, the way the scene chose at the start stands in when that was upright.
pub fn held() -> isize {
    // SAFETY: UIKit on the main thread (the reports were asked for in window::init).
    let held: isize = unsafe {
        let device: Retained<AnyObject> = msg_send![class!(UIDevice), currentDevice];
        msg_send![&*device, orientation]
    };
    match held {
        1..=4 => held,
        0 if HELD_UPRIGHT.get() => 1,
        _ => 0,
    }
}

/// The way up the picture is now, as UIInterfaceOrientation (1 upright, 2 upside down, 3 and 4 the sides; 0 not
/// known).
pub fn shown() -> isize {
    let Some(view) = view() else { return 0 };
    // SAFETY: UIKit calls on the main thread, on winit's view, its window and that window's scene.
    unsafe {
        let window: Option<Retained<AnyObject>> = msg_send![&*view, window];
        let Some(window) = window else { return 0 };
        let scene: Option<Retained<AnyObject>> = msg_send![&*window, windowScene];
        scene.map_or(0, |s| msg_send![&*s, interfaceOrientation])
    }
}

/// Asks the scene to turn to the orientations in `mask` (a UIInterfaceOrientationMask), if it is attached.
pub fn turn(mask: usize) {
    let Some(view) = view() else { return };
    // SAFETY: UIKit calls on the main thread, on winit's view, its window and that window's scene.
    unsafe {
        let window: Option<Retained<AnyObject>> = msg_send![&*view, window];
        let Some(window) = window else { return };
        let scene: Option<Retained<AnyObject>> = msg_send![&*window, windowScene];
        if let Some(scene) = scene {
            request(&scene, mask);
        }
    }
}

/// Turns the scene upright (UIInterfaceOrientationMaskPortrait), whatever way the device is held: for trying the
/// tall view where nothing can turn the device (VANA_IOS_PORTRAIT=force in the Simulator).
pub fn force_portrait() {
    turn(1 << 1);
}

/// A window scene that connected before the notification was watched for, or before the window was made.
fn connected() -> Option<Retained<AnyObject>> {
    // SAFETY: UIKit calls on the main thread.
    unsafe {
        let app: Option<Retained<AnyObject>> = msg_send![class!(UIApplication), sharedApplication];
        let scenes: Retained<AnyObject> = msg_send![&*app?, connectedScenes];
        let all: Retained<AnyObject> = msg_send![&*scenes, allObjects];
        let n: usize = msg_send![&*all, count];
        (0..n).find_map(|i| {
            let s: Retained<AnyObject> = msg_send![&*all, objectAtIndex: i];
            let yes: bool = msg_send![&*s, isKindOfClass: class!(UIWindowScene)];
            yes.then_some(s)
        })
    }
}
