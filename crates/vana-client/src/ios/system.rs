//! What the desktop builds get by running a program (`open`, `date`), which no iOS app can do.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, class, msg_send};
use objc2_foundation::NSString;

/// Opens an http(s) address in the system's browser.
pub fn open_url(url: &str) -> std::io::Result<()> {
    let err = |m: &str| std::io::Error::other(m.to_string());
    MainThreadMarker::new().ok_or_else(|| err("not on the main thread"))?;
    // SAFETY: Foundation and UIKit calls on the main thread; `openURL:options:completionHandler:` takes a
    // dictionary and an optional block.
    unsafe {
        let text = NSString::from_str(url);
        let url: Option<Retained<AnyObject>> = msg_send![class!(NSURL), URLWithString: &*text];
        let url = url.ok_or_else(|| err("not a URL"))?;
        let app: Option<Retained<AnyObject>> = msg_send![class!(UIApplication), sharedApplication];
        let app = app.ok_or_else(|| err("no application"))?;
        let options: Retained<AnyObject> = msg_send![class!(NSDictionary), dictionary];
        let _: () = msg_send![
            &*app,
            openURL: &*url,
            options: &*options,
            completionHandler: Option::<&AnyObject>::None,
        ];
    }
    Ok(())
}

/// What this device is, for `client.platform()`: `tablet` on an iPad, else `phone` (a folding phone too, open or shut).
pub fn device() -> &'static str {
    // SAFETY: a plain UIDevice property; the mods, its only callers, run on the main thread.
    let idiom: isize = unsafe {
        let device: Retained<AnyObject> = msg_send![class!(UIDevice), currentDevice];
        msg_send![&*device, userInterfaceIdiom]
    };
    // UIUserInterfaceIdiomPad.
    if idiom == 1 { "tablet" } else { "phone" }
}

/// Local time's offset from UTC in seconds, now.
pub fn utc_offset() -> i64 {
    // SAFETY: time and localtime_r with valid pointers; tm is plain data.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return 0;
        }
        tm.tm_gmtoff as i64
    }
}
