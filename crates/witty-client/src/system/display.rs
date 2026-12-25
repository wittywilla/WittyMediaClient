//! Apple TV: asks the television for a film's frame rate and range, where the person lets apps do so ("Match
//! Content" in the system's settings).

use std::ffi::c_void;
use std::ptr;

use objc2::encode::{Encoding, RefEncode};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_foundation::NSString;
use objc2_ui_kit::UIApplication;

use super::{Format, Range};

#[link(name = "AVKit", kind = "framework")]
unsafe extern "C" {}

#[repr(C)]
struct Description {
    _private: [u8; 0],
}
// SAFETY: a CMFormatDescriptionRef is a pointer to this structure.
unsafe impl RefEncode for Description {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("opaqueCMFormatDescription", &[]));
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMVideoFormatDescriptionCreate(
        allocator: *const c_void,
        codec: u32,
        width: i32,
        height: i32,
        extensions: *const c_void,
        out: *mut *mut Description,
    ) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(what: *mut Description);
}

/// The window's display manager, when the person lets apps change the television's mode.
#[allow(deprecated, reason = "the key window is the one whose screen is matched")]
fn manager() -> Option<Retained<AnyObject>> {
    let mtm = MainThreadMarker::new()?;
    let window = UIApplication::sharedApplication(mtm).keyWindow()?;
    // SAFETY: AVKit's own property of a window on Apple TV.
    let manager: Option<Retained<AnyObject>> = unsafe { msg_send![&*window, avDisplayManager] };
    let manager = manager?;
    // SAFETY: a property that says yes or no.
    let on: Bool = unsafe { msg_send![&*manager, isDisplayCriteriaMatchingEnabled] };
    on.as_bool().then_some(manager)
}

/// The description the system reads the range from: the film's own. The window is bright while a film with HDR is on, once
/// the television is; one that has no HDR stays as it is, and the film is tone-mapped.
fn describe(range: Range) -> Option<*mut Description> {
    let dictionary = AnyClass::get(c"NSMutableDictionary")?;
    let (transfer, primaries, matrix) = match range {
        Range::Sdr => ("ITU_R_709_2", "ITU_R_709_2", "ITU_R_709_2"),
        Range::Pq => ("SMPTE_ST_2084_PQ", "ITU_R_2020", "ITU_R_2020"),
        Range::Hlg => ("ITU_R_2100_HLG", "ITU_R_2020", "ITU_R_2020"),
    };
    let mut out = ptr::null_mut();
    // SAFETY: names and values of CoreMedia's own, in a dictionary of strings; the codec is HEVC.
    unsafe {
        let extensions: Retained<AnyObject> = msg_send![dictionary, dictionary];
        for (key, value) in [
            ("CVImageBufferTransferFunction", transfer),
            ("CVImageBufferColorPrimaries", primaries),
            ("CVImageBufferYCbCrMatrix", matrix),
        ] {
            let (key, value) = (NSString::from_str(key), NSString::from_str(value));
            let () = msg_send![&*extensions, setObject: &*value, forKey: &*key];
        }
        let extensions = Retained::as_ptr(&extensions).cast::<c_void>();
        let codec = u32::from_be_bytes(*b"hvc1");
        (CMVideoFormatDescriptionCreate(ptr::null(), codec, 3840, 2160, extensions, &mut out) == 0).then_some(out)
    }
}

pub(super) fn match_to(format: Option<Format>) -> bool {
    let Some(manager) = manager() else { return false };
    let Some(format) = format else {
        // SAFETY: nothing puts the television back as it was.
        let () = unsafe { msg_send![&*manager, setPreferredDisplayCriteria: None::<&AnyObject>] };
        return true;
    };
    let Some(class) = AnyClass::get(c"AVDisplayCriteria") else { return false };
    // The initialiser is tvOS 17's; the class is older, so the class alone says nothing.
    // SAFETY: every class answers this.
    let new: Bool =
        unsafe { msg_send![class, instancesRespondToSelector: sel!(initWithRefreshRate:formatDescription:)] };
    if !new.as_bool() {
        return false;
    }
    let Some(description) = describe(format.range) else { return false };
    // SAFETY: the initialiser of tvOS 17, asked for above.
    unsafe {
        let criteria: Allocated<AnyObject> = msg_send![class, alloc];
        let criteria: Option<Retained<AnyObject>> =
            msg_send![criteria, initWithRefreshRate: format.rate, formatDescription: description];
        CFRelease(description);
        let Some(criteria) = criteria else { return false };
        let () = msg_send![&*manager, setPreferredDisplayCriteria: &*criteria];
    }
    true
}
