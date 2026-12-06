//! Touches as a pointer (iOS; not retail). The user's choice for this build: a touch taps and drags windows, the
//! login and the settings as a mouse's left button would, and does nothing in the world (moving, the camera and
//! targeting are the controller's). So a touch is turned into the mouse events the client already handles, and the
//! touch event itself goes no further (egui would otherwise count it a second time).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use winit::event::{DeviceId, ElementState, MouseButton, Touch, TouchPhase, WindowEvent};

thread_local! {
    /// The finger being followed: the first one down, until it lifts. Others are ignored.
    static FINGER: Cell<Option<u64>> = const { Cell::new(None) };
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
/// Unconfirmed: never run with two fingers. Xcode 27.2's Device Hub gave no way to make a two-finger drag in the
/// Simulator (2026-12-06), so this waits for a device.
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

/// The left button's release ends a press that became a two-finger drag: it is no click on the world.
pub fn took_press() -> bool {
    TOOK.get()
}

/// The mouse events one touch event stands for, to be handled now. The pointer moves at once; the button and the
/// pointer's leaving follow a frame apart (`due`), as a mouse's would:
/// - the press a frame after the pointer arrives. Whether a press is a window's or the world's is known from the
///   frame before it (egui's pointer, the classic windows' hover), and a finger's pointer arrives with its press:
///   dragging a window turned the camera as well (the user, 2026-12-06);
/// - the pointer's leaving a frame after the release. The client's windows take a click only with a pointer over
///   them (`UiInput` reads egui's hover position, gone the moment the pointer leaves): with both in one frame no
///   tap on the login screen or a classic window did anything (the user, 2026-12-06).
pub fn as_pointer(t: &Touch) -> Vec<WindowEvent> {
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
