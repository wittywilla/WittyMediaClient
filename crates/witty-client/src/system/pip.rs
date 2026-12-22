//! Picture in picture on iPhone and iPad. The app draws the film itself, so what the system's small window shows is fed
//! to it: each picture goes into an `AVSampleBufferDisplayLayer` that lies under the app's own view, and an
//! `AVPictureInPictureController` takes that layer to the small window when the app is left.
//!
//! Plain Objective-C and C calls, declared here, rather than another five crates.

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

use block2::DynBlock;
use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::NSString;
use witty_paint::{Pixels, Planes, Transfer, Video};

use super::{Heard, Inbox};

#[link(name = "AVKit", kind = "framework")]
unsafe extern "C" {}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct CMTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct CMTimeRange {
    start: CMTime,
    duration: CMTime,
}

#[repr(C)]
struct SampleTiming {
    duration: CMTime,
    presented: CMTime,
    decoded: CMTime,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Dimensions {
    width: i32,
    height: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

const TIME: Encoding =
    Encoding::Struct("?", &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING]);

// SAFETY: laid out as CoreMedia's own.
unsafe impl Encode for CMTime {
    const ENCODING: Encoding = TIME;
}
// SAFETY: two of the above, as CoreMedia has them.
unsafe impl Encode for CMTimeRange {
    const ENCODING: Encoding = Encoding::Struct("?", &[TIME, TIME]);
}
// SAFETY: two 32-bit numbers.
unsafe impl Encode for Dimensions {
    const ENCODING: Encoding = Encoding::Struct("?", &[i32::ENCODING, i32::ENCODING]);
}
// SAFETY: a CGRect is an origin and a size of two doubles each.
unsafe impl Encode for Area {
    const ENCODING: Encoding = Encoding::Struct(
        "CGRect",
        &[
            Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]),
            Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]),
        ],
    );
}
// SAFETY: a pointer to it is a pointer to the above.
unsafe impl RefEncode for Area {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}

/// An opaque Core Foundation object.
#[repr(C)]
struct Opaque {
    _private: [u8; 0],
}
// SAFETY: a CMSampleBufferRef is a pointer to this structure.
unsafe impl RefEncode for Opaque {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("opaqueCMSampleBuffer", &[]));
}

type Ref = *mut Opaque;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(what: Ref);
    fn CFArrayGetValueAtIndex(array: Ref, at: isize) -> Ref;
    fn CFDictionarySetValue(dictionary: Ref, key: *const c_void, value: *const c_void);
    static kCFBooleanTrue: *const c_void;
}

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    fn CVPixelBufferCreate(
        allocator: *const c_void,
        width: usize,
        height: usize,
        format: u32,
        attributes: *const c_void,
        out: *mut Ref,
    ) -> i32;
    fn CVPixelBufferLockBaseAddress(buffer: Ref, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(buffer: Ref, flags: u64) -> i32;
    fn CVPixelBufferGetBaseAddress(buffer: Ref) -> *mut u8;
    fn CVPixelBufferGetBytesPerRow(buffer: Ref) -> usize;
    fn CVPixelBufferGetBaseAddressOfPlane(buffer: Ref, plane: usize) -> *mut u8;
    fn CVPixelBufferGetBytesPerRowOfPlane(buffer: Ref, plane: usize) -> usize;
    fn CVBufferSetAttachment(buffer: Ref, key: *const c_void, value: *const c_void, mode: u32);
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMVideoFormatDescriptionCreateForImageBuffer(allocator: *const c_void, buffer: Ref, out: *mut Ref) -> i32;
    fn CMSampleBufferCreateReadyWithImageBuffer(
        allocator: *const c_void,
        buffer: Ref,
        format: Ref,
        timing: *const SampleTiming,
        out: *mut Ref,
    ) -> i32;
    fn CMSampleBufferGetSampleAttachmentsArray(sample: Ref, create: u8) -> Ref;
    fn CMClockGetHostTimeClock() -> Ref;
    fn CMClockGetTime(clock: Ref) -> CMTime;
    static kCMSampleAttachmentKey_DisplayImmediately: *const c_void;
}

/// What the small window asks, which the system's delegate answers from any time.
static PAUSED: AtomicBool = AtomicBool::new(false);
static RESTORING: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);

define_class!(
    // SAFETY: NSObject asks nothing of a subclass, and this one has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "WittyPictureDelegate"]
    struct Delegate;

    impl Delegate {
        #[unsafe(method(pictureInPictureController:setPlaying:))]
        fn set_playing(&self, _controller: &AnyObject, playing: Bool) {
            PAUSED.store(!playing.as_bool(), Ordering::Relaxed);
            Inbox::shared().put(if playing.as_bool() { Heard::Play } else { Heard::Pause });
        }

        #[unsafe(method(pictureInPictureControllerTimeRangeForPlayback:))]
        fn time_range(&self, _controller: &AnyObject) -> CMTimeRange {
            // Without ends, as the app's own seek bar is where the place is chosen.
            let endless = |value, flags| CMTime { value, timescale: 0, flags, epoch: 0 };
            // Valid and negative infinity; valid and positive infinity.
            CMTimeRange { start: endless(0, 1 | 8), duration: endless(0, 1 | 4) }
        }

        #[unsafe(method(pictureInPictureControllerIsPlaybackPaused:))]
        fn is_paused(&self, _controller: &AnyObject) -> Bool {
            Bool::new(PAUSED.load(Ordering::Relaxed))
        }

        #[unsafe(method(pictureInPictureController:didTransitionToRenderSize:))]
        fn resized(&self, _controller: &AnyObject, _size: Dimensions) {}

        #[unsafe(method(pictureInPictureController:skipByInterval:completionHandler:))]
        fn skip(&self, _controller: &AnyObject, by: CMTime, done: &DynBlock<dyn Fn()>) {
            if by.timescale != 0 {
                Inbox::shared().put(Heard::Step(by.value as f64 / f64::from(by.timescale)));
            }
            done.call(());
        }

        #[unsafe(method(pictureInPictureControllerWillStartPictureInPicture:))]
        fn starting(&self, _controller: &AnyObject) {
            RESTORING.store(false, Ordering::Relaxed);
            ACTIVE.store(true, Ordering::Relaxed);
            Inbox::shared().put(Heard::Small(true));
        }

        #[unsafe(method(pictureInPictureController:restoreUserInterfaceForPictureInPictureStopWithCompletionHandler:))]
        fn restoring(&self, _controller: &AnyObject, done: &DynBlock<dyn Fn(Bool)>) {
            // Tapped to come back: the player is still what is on screen.
            RESTORING.store(true, Ordering::Relaxed);
            done.call((Bool::YES,));
        }

        #[unsafe(method(pictureInPictureControllerDidStopPictureInPicture:))]
        fn stopped(&self, _controller: &AnyObject) {
            ACTIVE.store(false, Ordering::Relaxed);
            // Closed rather than tapped: playing stops, and the place is kept.
            if !RESTORING.load(Ordering::Relaxed) {
                Inbox::shared().put(Heard::Pause);
            }
            Inbox::shared().put(Heard::Small(false));
        }

        #[unsafe(method(pictureInPictureController:failedToStartPictureInPictureWithError:))]
        fn failed(&self, _controller: &AnyObject, _error: &AnyObject) {
            ACTIVE.store(false, Ordering::Relaxed);
            Inbox::shared().put(Heard::Pause);
        }
    }
);

fn class(name: &std::ffi::CStr) -> Option<&'static AnyClass> {
    AnyClass::get(name)
}

/// Whether this device has picture in picture.
pub(super) fn supported() -> bool {
    let Some(controller) = class(c"AVPictureInPictureController") else { return false };
    // SAFETY: a class method of no arguments that says yes or no.
    let yes: Bool = unsafe { msg_send![controller, isPictureInPictureSupported] };
    yes.as_bool()
}

pub(super) struct Pip {
    layer: Retained<AnyObject>,
    controller: Retained<AnyObject>,
    // The controller keeps neither of these.
    _delegate: Retained<Delegate>,
    serial: u64,
}

impl Pip {
    /// `view` is the app's `UIView`, on the main thread.
    pub(super) fn new(view: *mut c_void) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        // SAFETY: the window's view, which lives as long as the window does.
        let view: &AnyObject = unsafe { view.cast::<AnyObject>().as_ref() }?;
        let layer_class = class(c"AVSampleBufferDisplayLayer")?;
        let source_class = class(c"AVPictureInPictureControllerContentSource")?;
        let controller_class = class(c"AVPictureInPictureController")?;
        // SAFETY: NSObject's own initialiser.
        let delegate: Retained<Delegate> = unsafe { msg_send![mtm.alloc::<Delegate>(), init] };
        // SAFETY: each call is the class's own, with the kinds of argument it takes.
        unsafe {
            let layer: Allocated<AnyObject> = msg_send![layer_class, alloc];
            let layer: Option<Retained<AnyObject>> = msg_send![layer, init];
            let layer = layer?;
            let under: Option<Retained<AnyObject>> = msg_send![view, layer];
            let under = under?;
            let bounds: Area = msg_send![&*under, frame];
            let () = msg_send![&*layer, setFrame: bounds];
            let gravity = NSString::from_str("AVLayerVideoGravityResizeAspect");
            let () = msg_send![&*layer, setVideoGravity: &*gravity];
            // Under the app's own layer, where it is never seen until it is taken to the small window.
            let above: Option<Retained<AnyObject>> = msg_send![&*under, superlayer];
            let above = above?;
            let () = msg_send![&*above, insertSublayer: &*layer, below: &*under];
            let source: Allocated<AnyObject> = msg_send![source_class, alloc];
            let source: Option<Retained<AnyObject>> =
                msg_send![source, initWithSampleBufferDisplayLayer: &*layer, playbackDelegate: &*delegate];
            let controller: Allocated<AnyObject> = msg_send![controller_class, alloc];
            let controller: Option<Retained<AnyObject>> = msg_send![controller, initWithContentSource: &*source?];
            let controller = controller?;
            let () = msg_send![&*controller, setDelegate: &*delegate];
            let () = msg_send![&*controller, setCanStartPictureInPictureAutomaticallyFromInline: Bool::YES];
            Some(Self { layer, controller, _delegate: delegate, serial: 0 })
        }
    }

    pub(super) fn active() -> bool {
        ACTIVE.load(Ordering::Relaxed)
    }

    pub(super) fn playing(&self, playing: bool) {
        if PAUSED.swap(!playing, Ordering::Relaxed) == playing {
            // SAFETY: the controller's own method of no arguments.
            let () = unsafe { msg_send![&*self.controller, invalidatePlaybackState] };
        }
    }

    /// Puts a picture in the layer the small window shows.
    pub(super) fn show(&mut self, video: &Video<'_>) {
        if video.serial == self.serial || !video.is_whole() {
            return;
        }
        self.serial = video.serial;
        let Some(buffer) = pixel_buffer(video) else { return };
        let (mut format, mut sample): (Ref, Ref) = (ptr::null_mut(), ptr::null_mut());
        // SAFETY: a whole pixel buffer, and places for what is made of it, released below.
        unsafe {
            if CMVideoFormatDescriptionCreateForImageBuffer(ptr::null(), buffer, &mut format) == 0 {
                let none = CMTime { value: 0, timescale: 0, flags: 0, epoch: 0 };
                let timing = SampleTiming {
                    duration: none,
                    presented: CMClockGetTime(CMClockGetHostTimeClock()),
                    decoded: none,
                };
                if CMSampleBufferCreateReadyWithImageBuffer(ptr::null(), buffer, format, &timing, &mut sample) == 0 {
                    let all = CMSampleBufferGetSampleAttachmentsArray(sample, 1);
                    if !all.is_null() {
                        let first = CFArrayGetValueAtIndex(all, 0);
                        CFDictionarySetValue(first, kCMSampleAttachmentKey_DisplayImmediately, kCFBooleanTrue);
                    }
                    // 2 is failed, after which it takes nothing until it is flushed.
                    let status: isize = msg_send![&*self.layer, status];
                    if status == 2 {
                        let () = msg_send![&*self.layer, flush];
                    }
                    let () = msg_send![&*self.layer, enqueueSampleBuffer: sample];
                    CFRelease(sample);
                }
                CFRelease(format);
            }
            CFRelease(buffer);
        }
    }
}

impl Drop for Pip {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::Relaxed);
        // SAFETY: the controller's and the layer's own methods.
        unsafe {
            let () = msg_send![&*self.controller, stopPictureInPicture];
            let () = msg_send![&*self.layer, removeFromSuperlayer];
        }
    }
}

const fn code(name: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*name)
}

/// The picture as the system's own kind of buffer. The caller releases it.
fn pixel_buffer(video: &Video<'_>) -> Option<Ref> {
    let (width, height) = (video.width as usize, video.height as usize);
    let kind = match video.pixels {
        Pixels::Rgba(_) => code(b"BGRA"),
        Pixels::Nv12(_) if video.full_range => code(b"420f"),
        Pixels::Nv12(_) => code(b"420v"),
        Pixels::P010(_) if video.full_range => code(b"xf20"),
        Pixels::P010(_) => code(b"x420"),
    };
    let key = NSString::from_str("IOSurfaceProperties");
    let mut buffer: Ref = ptr::null_mut();
    // SAFETY: an empty dictionary under the one key, which CoreVideo takes as "back it with a surface".
    unsafe {
        let dictionary = class(c"NSDictionary")?;
        let empty: Retained<AnyObject> = msg_send![dictionary, dictionary];
        let attributes: Retained<AnyObject> = msg_send![dictionary, dictionaryWithObject: &*empty, forKey: &*key];
        let attributes = Retained::as_ptr(&attributes).cast::<c_void>();
        if CVPixelBufferCreate(ptr::null(), width, height, kind, attributes, &mut buffer) != 0 {
            return None;
        }
        if CVPixelBufferLockBaseAddress(buffer, 0) != 0 {
            CFRelease(buffer);
            return None;
        }
        match video.pixels {
            Pixels::Rgba(bytes) => {
                let to = CVPixelBufferGetBaseAddress(buffer);
                let stride = CVPixelBufferGetBytesPerRow(buffer);
                for (y, row) in bytes.chunks_exact(width * 4).enumerate().take(height) {
                    let out = std::slice::from_raw_parts_mut(to.add(y * stride), width * 4);
                    for (out, pixel) in out.chunks_exact_mut(4).zip(row.chunks_exact(4)) {
                        out.copy_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
                    }
                }
            }
            Pixels::Nv12(planes) => copy_planes(buffer, planes, width, height, 1),
            Pixels::P010(planes) => copy_planes(buffer, planes, width, height, 2),
        }
        CVPixelBufferUnlockBaseAddress(buffer, 0);
    }
    if let Some(hdr) = video.hdr {
        let transfer = match hdr.transfer {
            Transfer::Pq => "SMPTE_ST_2084_PQ",
            Transfer::Hlg => "ITU_R_2100_HLG",
        };
        for (key, value) in [
            ("CVImageBufferTransferFunction", transfer),
            ("CVImageBufferColorPrimaries", "ITU_R_2020"),
            ("CVImageBufferYCbCrMatrix", "ITU_R_2020"),
        ] {
            let (key, value) = (NSString::from_str(key), NSString::from_str(value));
            let pointer = |string: &NSString| (string as *const NSString).cast::<c_void>();
            // SAFETY: a name and a value of CoreVideo's own, as strings, which it keeps a hold of. 1 passes it on.
            unsafe { CVBufferSetAttachment(buffer, pointer(&key), pointer(&value), 1) };
        }
    }
    Some(buffer)
}

/// Copies the two planes row by row, as the strides differ.
///
/// # Safety
/// `buffer` is locked, two-plane, and of this size, and `planes` is whole for it.
unsafe fn copy_planes(buffer: Ref, planes: Planes<'_>, width: usize, height: usize, bytes: usize) {
    let halves = (width.div_ceil(2) * 2, height.div_ceil(2));
    for (plane, from, stride, row, rows) in [
        (0, planes.y, planes.y_stride, width * bytes, height),
        (1, planes.uv, planes.uv_stride, halves.0 * bytes, halves.1),
    ] {
        // SAFETY: as the function's own.
        unsafe {
            let to = CVPixelBufferGetBaseAddressOfPlane(buffer, plane);
            let to_stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane);
            for y in 0..rows {
                ptr::copy_nonoverlapping(from.as_ptr().add(y * stride), to.add(y * to_stride), row.min(to_stride));
            }
        }
    }
}
