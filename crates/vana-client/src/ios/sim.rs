//! The iOS Simulator only (`target_env = "sim"`); no device runs this.
//!
//! wgpu asks Metal what a GPU can do through `supportsFeatureSet:`, an interface Apple retired in iOS 13, and the
//! Simulator's GPU answers no to every set. wgpu then takes it for a GPU without indirect draws, base vertices,
//! cube array textures or comparison samplers, and the first world pipeline is refused. The Simulator's GPU is the
//! Mac's and has all of them, so its answer for the iOS sets is made yes. With that the client draws in the
//! Simulator, which is where the port is tried before a device is at hand.

use objc2::ffi;
use objc2::runtime::{AnyObject, Bool, Imp, Sel};
use objc2::sel;

#[link(name = "Metal", kind = "framework")]
unsafe extern "C" {
    fn MTLCreateSystemDefaultDevice() -> *mut AnyObject;
}

/// `MTLFeatureSet`'s iOS values are below 10000 (macOS's start there, tvOS's at 30000).
extern "C-unwind" fn supports_feature_set(_this: &AnyObject, _cmd: Sel, set: usize) -> Bool {
    Bool::new(set < 10000)
}

pub fn init() {
    // SAFETY: the device is a live object (leaked: it is the one every later call gets too), and the replacement
    // has `supportsFeatureSet:`'s signature (an NSUInteger in, a BOOL out).
    unsafe {
        let device = MTLCreateSystemDefaultDevice();
        if device.is_null() {
            return;
        }
        let class = ffi::object_getClass(device.cast());
        let method = ffi::class_getInstanceMethod(class, sel!(supportsFeatureSet:));
        if method.is_null() {
            return;
        }
        let imp: Imp =
            std::mem::transmute(supports_feature_set as extern "C-unwind" fn(&AnyObject, Sel, usize) -> Bool);
        ffi::method_setImplementation(method.cast_mut(), imp);
    }
    log::info!("simulator: the GPU answers yes to Metal's iOS feature sets");
}
