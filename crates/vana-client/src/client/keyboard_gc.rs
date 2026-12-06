//! A hardware keyboard on iOS (the ios branch; not retail, not upstream), through the GameController framework's
//! `GCKeyboard`.
//!
//! winit 0.30 on iOS hears a keyboard only as typed text, and only while a text field has the on-screen keyboard's
//! place: no arrows, Escape, Tab, function keys or modifiers, and nothing at all in the field. `GCKeyboard` has
//! every key's state by its HID usage, so the keys are read from it each frame and enter the client where a mod's
//! pressed key does (`App::synth_key`): the key functions' table and egui's key events. Typed characters still
//! come from winit. Held keys repeat for egui (the windows' lists) as a desktop's would; the key functions have
//! retail's own repeat.
//!
//! Return and Backspace reach winit too while a text field is open, so with a keyboard connected winit's copies are
//! dropped (`window_event`), or each would count twice.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use winit::event::WindowEvent;
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};

#[link(name = "GameController", kind = "framework")]
unsafe extern "C" {}

/// A held key's first repeat and the ones after, as a desktop keyboard's usual setting.
const REPEAT_DELAY: Duration = Duration::from_millis(400);
const REPEAT_EVERY: Duration = Duration::from_millis(40);

/// HID keyboard usages (GCKeyCode's values) and the keys they are.
const KEYS: &[(isize, KeyCode)] = {
    use KeyCode::*;
    &[
        (0x04, KeyA),
        (0x05, KeyB),
        (0x06, KeyC),
        (0x07, KeyD),
        (0x08, KeyE),
        (0x09, KeyF),
        (0x0a, KeyG),
        (0x0b, KeyH),
        (0x0c, KeyI),
        (0x0d, KeyJ),
        (0x0e, KeyK),
        (0x0f, KeyL),
        (0x10, KeyM),
        (0x11, KeyN),
        (0x12, KeyO),
        (0x13, KeyP),
        (0x14, KeyQ),
        (0x15, KeyR),
        (0x16, KeyS),
        (0x17, KeyT),
        (0x18, KeyU),
        (0x19, KeyV),
        (0x1a, KeyW),
        (0x1b, KeyX),
        (0x1c, KeyY),
        (0x1d, KeyZ),
        (0x1e, Digit1),
        (0x1f, Digit2),
        (0x20, Digit3),
        (0x21, Digit4),
        (0x22, Digit5),
        (0x23, Digit6),
        (0x24, Digit7),
        (0x25, Digit8),
        (0x26, Digit9),
        (0x27, Digit0),
        (0x28, Enter),
        (0x29, Escape),
        (0x2a, Backspace),
        (0x2b, Tab),
        (0x2c, Space),
        (0x2d, Minus),
        (0x2e, Equal),
        (0x2f, BracketLeft),
        (0x30, BracketRight),
        (0x31, Backslash),
        (0x33, Semicolon),
        (0x34, Quote),
        (0x35, Backquote),
        (0x36, Comma),
        (0x37, Period),
        (0x38, Slash),
        (0x3a, F1),
        (0x3b, F2),
        (0x3c, F3),
        (0x3d, F4),
        (0x3e, F5),
        (0x3f, F6),
        (0x40, F7),
        (0x41, F8),
        (0x42, F9),
        (0x43, F10),
        (0x44, F11),
        (0x45, F12),
        (0x49, Insert),
        (0x4a, Home),
        (0x4b, PageUp),
        (0x4c, Delete),
        (0x4d, End),
        (0x4e, PageDown),
        (0x4f, ArrowRight),
        (0x50, ArrowLeft),
        (0x51, ArrowDown),
        (0x52, ArrowUp),
        (0x54, NumpadDivide),
        (0x55, NumpadMultiply),
        (0x56, NumpadSubtract),
        (0x57, NumpadAdd),
        (0x58, NumpadEnter),
        (0x59, Numpad1),
        (0x5a, Numpad2),
        (0x5b, Numpad3),
        (0x5c, Numpad4),
        (0x5d, Numpad5),
        (0x5e, Numpad6),
        (0x5f, Numpad7),
        (0x60, Numpad8),
        (0x61, Numpad9),
        (0x62, Numpad0),
        (0x63, NumpadDecimal),
        (0xe0, ControlLeft),
        (0xe1, ShiftLeft),
        (0xe2, AltLeft),
        (0xe3, SuperLeft),
        (0xe4, ControlRight),
        (0xe5, ShiftRight),
        (0xe6, AltRight),
        (0xe7, SuperRight),
    ]
};

/// A key that changed this frame, or a held key's repeat (for egui only).
pub struct Change {
    pub key: KeyCode,
    pub down: bool,
    pub repeat: bool,
}

struct Held {
    key: KeyCode,
    next_repeat: Instant,
}

thread_local! {
    static HELD: RefCell<Vec<Held>> = const { RefCell::new(Vec::new()) };
    /// Keys tapped on the screen (`tap`), and whether each has gone down yet.
    static TAPS: RefCell<Vec<(KeyCode, bool)>> = const { RefCell::new(Vec::new()) };
    /// The last frame's key events for egui (`a_frame_late`).
    static LATE: RefCell<Vec<egui::Event>> = const { RefCell::new(Vec::new()) };
}

/// Keeps this frame's key events for egui and gives back the last frame's.
pub fn a_frame_late(now: Vec<egui::Event>) -> Vec<egui::Event> {
    LATE.replace(now)
}

/// The keyboards as one (GameController merges them), when any is connected.
fn keyboard_input() -> Option<Retained<AnyObject>> {
    // SAFETY: GameController calls on the main thread; both return an object or nil.
    unsafe {
        let keyboard: Option<Retained<AnyObject>> = msg_send![class!(GCKeyboard), coalescedKeyboard];
        msg_send![&*keyboard?, keyboardInput]
    }
}

/// A key pressed and let go from the screen (the Escape button, src/ios/touch.rs): it goes down at the next poll
/// and up at the one after, as a keyboard's would.
pub fn tap(key: KeyCode) {
    TAPS.with_borrow_mut(|t| t.push((key, false)));
}

pub fn connected() -> bool {
    keyboard_input().is_some()
}

fn modifier(key: KeyCode) -> bool {
    use KeyCode::*;
    matches!(key, ControlLeft | ControlRight | ShiftLeft | ShiftRight | AltLeft | AltRight | SuperLeft | SuperRight)
}

/// The keys that went down or up since the last poll, in the table's order, then the held keys' repeats.
pub fn poll() -> Vec<Change> {
    let input = keyboard_input();
    let now = Instant::now();
    HELD.with_borrow_mut(|held| {
        let mut out = Vec::new();
        TAPS.with_borrow_mut(|taps| {
            taps.retain_mut(|(key, down)| {
                out.push(Change { key: *key, down: !*down, repeat: false });
                !std::mem::replace(down, true)
            })
        });
        // Nothing down and nothing held: most frames.
        let any: bool = match &input {
            // SAFETY: a GCKeyboardInput.
            Some(i) => unsafe { msg_send![&**i, isAnyKeyPressed] },
            None => false,
        };
        if !any && held.is_empty() {
            return out;
        }
        for &(usage, key) in KEYS {
            let down = any
                && input.as_ref().is_some_and(|i| {
                    // SAFETY: buttonForKeyCode: takes a GCKeyCode (a CFIndex) and returns a button or nil.
                    let b: Option<Retained<AnyObject>> = unsafe { msg_send![&**i, buttonForKeyCode: usage] };
                    b.is_some_and(|b| unsafe { msg_send![&*b, isPressed] })
                });
            let at = held.iter().position(|h| h.key == key);
            match (down, at) {
                (true, None) => {
                    trace_key(key);
                    held.push(Held { key, next_repeat: now + REPEAT_DELAY });
                    out.push(Change { key, down: true, repeat: false });
                }
                (false, Some(i)) => {
                    held.remove(i);
                    out.push(Change { key, down: false, repeat: false });
                }
                _ => {}
            }
        }
        // The last key down repeats, as a keyboard's own repeat does.
        if let Some(h) = held.iter_mut().rev().find(|h| !modifier(h.key))
            && now >= h.next_repeat
        {
            h.next_repeat = now + REPEAT_EVERY;
            out.push(Change { key: h.key, down: true, repeat: true });
        }
        out
    })
}

/// A hardware key went down (debug log): which, unless it types a character (a password goes through here), and
/// whether winit's view has the system's text input, without which no typed character arrives.
fn trace_key(key: KeyCode) {
    if !log::log_enabled!(log::Level::Debug) {
        return;
    }
    let name = format!("{key:?}");
    let typed = name.starts_with("Key") || name.starts_with("Digit") || name.starts_with("Numpad");
    // SAFETY: winit's UIView on the main thread.
    let first = crate::ios::scene::view().map(|v| -> bool { unsafe { msg_send![&*v, isFirstResponder] } });
    log::debug!(
        "hardware key down: {}; the view has text input: {first:?}",
        if typed { "a character key" } else { name.as_str() }
    );
}

/// (ctrl, alt, shift) as held now.
pub fn modifiers() -> (bool, bool, bool) {
    use KeyCode::*;
    HELD.with_borrow(|held| {
        let any = |a: KeyCode, b: KeyCode| held.iter().any(|h| h.key == a || h.key == b);
        (any(ControlLeft, ControlRight), any(AltLeft, AltRight), any(ShiftLeft, ShiftRight))
    })
}

/// winit's modifier state, which it never reports on iOS.
pub fn modifiers_state() -> ModifiersState {
    let (ctrl, alt, shift) = modifiers();
    let mut m = ModifiersState::empty();
    m.set(ModifiersState::CONTROL, ctrl);
    m.set(ModifiersState::ALT, alt);
    m.set(ModifiersState::SHIFT, shift);
    m
}

/// A window event as the client should see it on iOS. winit gives Return as the character "\n" with no key: it is
/// made the Enter key, so the chat line and the windows take it as one. With a hardware keyboard connected, Return
/// and Backspace also come through `poll`, so winit's copies are dropped (none: nothing to handle).
pub fn fix(mut event: WindowEvent) -> Option<WindowEvent> {
    if let WindowEvent::KeyboardInput { event: k, .. } = &mut event {
        let enter = matches!(&k.logical_key, Key::Character(c) if c == "\n" || c == "\r");
        let backspace = k.physical_key == PhysicalKey::Code(KeyCode::Backspace);
        if (enter || backspace) && connected() {
            return None;
        }
        if enter {
            k.logical_key = Key::Named(NamedKey::Enter);
            k.physical_key = PhysicalKey::Code(KeyCode::Enter);
            k.text = None;
        }
    }
    Some(event)
}
