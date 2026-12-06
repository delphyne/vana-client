//! The app's life on iOS (not retail): the background, the screen's idle timer, memory warnings.
//!
//! iOS stops an app a few seconds after it leaves the screen, and nothing can keep a game connection open past
//! that. What can be done is done here: no frame is drawn in the background (GPU work there is refused), the
//! system is asked for its short grace period so that the network thread, which sends on its own timer, keeps
//! the session alive through a brief switch to another app, and a return to a link the server has dropped ends in
//! the client's own disconnect message at the login screen instead of a world that no longer answers.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use std::cell::Cell;
use std::time::{Duration, Instant};

/// `UIBackgroundTaskInvalid`.
const NO_TASK: usize = 0;
/// How long after a return the link is given to answer, and how quiet it must have been to count as dropped.
const RETURN_GRACE: Duration = Duration::from_secs(10);

thread_local! {
    /// The main thread's: in the background now, when the app last came back, the grace period's task.
    static BACKGROUND: Cell<bool> = const { Cell::new(false) };
    static RETURNED: Cell<Option<Instant>> = const { Cell::new(None) };
    static TASK: Cell<usize> = const { Cell::new(NO_TASK) };
}

fn app() -> Option<Retained<AnyObject>> {
    // SAFETY: a UIKit class method on the main thread.
    unsafe { msg_send![class!(UIApplication), sharedApplication] }
}

/// winit's Occluded on iOS: the app entered the background (true) or is coming back (false).
pub fn occluded(hidden: bool) {
    BACKGROUND.set(hidden);
    if hidden {
        log::info!("background: frames stop ({} MB free)", available_memory() >> 20);
        begin_grace();
    } else {
        log::info!("foreground again");
        end_grace();
        RETURNED.set(Some(Instant::now()));
    }
}

/// No frame is drawn while this holds.
pub fn background() -> bool {
    BACKGROUND.get()
}

/// Once, `RETURN_GRACE` after a return from the background: the message for a link that has been silent since,
/// which the caller hands to the client's disconnect path. `quiet_ms`: since the server's last datagram.
pub fn lost_link(quiet_ms: u64) -> Option<String> {
    let back = RETURNED.get()?;
    if back.elapsed() < RETURN_GRACE {
        return None;
    }
    RETURNED.set(None);
    (quiet_ms >= RETURN_GRACE.as_millis() as u64)
        .then(|| "the connection ended while vana-client was in the background".to_string())
}

/// Asks for the background grace period (about 30 seconds, the system's to decide).
fn begin_grace() {
    if TASK.get() != NO_TASK {
        return;
    }
    let Some(app) = app() else { return };
    let expired = RcBlock::new(|| {
        log::info!("background: the grace period is over");
        end_grace();
    });
    // SAFETY: UIKit on the main thread; the handler takes no arguments and is called on the main thread.
    let task: usize = unsafe {
        msg_send![
            &*app,
            beginBackgroundTaskWithName: &*NSString::from_str("vana-client link"),
            expirationHandler: &*expired,
        ]
    };
    TASK.set(task);
}

fn end_grace() {
    let task = TASK.replace(NO_TASK);
    if task == NO_TASK {
        return;
    }
    if let Some(app) = app() {
        // SAFETY: UIKit on the main thread, with the identifier beginBackgroundTask gave.
        let _: () = unsafe { msg_send![&*app, endBackgroundTask: task] };
    }
}

/// The screen stays on while the client is in front: a controller's input never resets the idle timer, and the
/// game is watched as much as it is played.
pub fn keep_awake() {
    if let Some(app) = app() {
        // SAFETY: UIKit on the main thread.
        let _: () = unsafe { msg_send![&*app, setIdleTimerDisabled: true] };
    }
}

unsafe extern "C" {
    /// <os/proc.h>: the bytes this process may still take before the system ends it.
    fn os_proc_available_memory() -> usize;
}

pub fn available_memory() -> usize {
    // SAFETY: no arguments, no state.
    unsafe { os_proc_available_memory() }
}

/// The system's memory warning. Nothing is dropped yet: what the client could give back has to be found by
/// measuring on a device (phase 8).
pub fn memory_warning() {
    log::warn!("memory warning: {} MB free", available_memory() >> 20);
}

/// For the performance overlay's line.
pub fn memory_note() -> String {
    format!("  free {} MB", available_memory() >> 20)
}
