//! Picture in picture on iPhone and iPad. The app draws the film itself, so what the system's small window shows is fed
//! to it: each picture goes into an `AVSampleBufferDisplayLayer` that lies under the app's own view, and an
//! `AVPictureInPictureController` takes that layer to the small window when the app is left.
//!
//! Plain Objective-C and C calls, declared here, rather than another five crates.

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use block2::DynBlock;
use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::CFRetained;
use objc2_core_video::{CVPixelBufferGetHeight, CVPixelBufferGetWidth};
use objc2_foundation::NSString;
use witty_paint::{Overlay, Pixels, Planes, Transfer, Video};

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

#[repr(C)]
#[derive(Clone, Copy)]
struct Size {
    width: f64,
    height: f64,
}

// SAFETY: a CGSize is two doubles.
unsafe impl Encode for Size {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}

/// A CMTimebaseRef's structure.
#[repr(C)]
struct Timebase {
    _private: [u8; 0],
}
// SAFETY: a CMTimebaseRef is a pointer to this structure.
unsafe impl RefEncode for Timebase {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("OpaqueCMTimebase", &[]));
}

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
    static kCMSampleAttachmentKey_DisplayImmediately: *const c_void;
    fn CMTimebaseCreateWithSourceClock(allocator: *const c_void, clock: Ref, out: *mut *mut Timebase) -> i32;
    fn CMTimebaseSetTime(timebase: *mut Timebase, time: CMTime) -> i32;
    fn CMTimebaseSetRate(timebase: *mut Timebase, rate: f64) -> i32;
    fn CMTimebaseGetTime(timebase: *mut Timebase) -> CMTime;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
    fn CGColorSpaceRelease(space: *mut c_void);
    fn CGBitmapContextCreate(
        data: *mut u8,
        width: usize,
        height: usize,
        bits: usize,
        row: usize,
        space: *mut c_void,
        info: u32,
    ) -> *mut c_void;
    fn CGContextTranslateCTM(context: *mut c_void, x: f64, y: f64);
    fn CGContextScaleCTM(context: *mut c_void, x: f64, y: f64);
    fn CGContextRelease(context: *mut c_void);
}

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    fn UIGraphicsPushContext(context: *mut c_void);
    fn UIGraphicsPopContext();
}

/// A time in thousandths of a second.
fn millis(seconds: f64) -> CMTime {
    CMTime { value: (seconds.clamp(0.0, 1e8) * 1000.0) as i64, timescale: 1000, flags: 1, epoch: 0 }
}

/// What the small window asks, which the system's delegate answers from any time.
static PAUSED: AtomicBool = AtomicBool::new(false);
static RESTORING: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// A button asked for the small window, which hasn't come yet.
static WANTED: AtomicBool = AtomicBool::new(false);
/// How long the film is, as the bits of an `f64`; 0 when it has no known end.
static LENGTH: AtomicU64 = AtomicU64::new(0);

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
            let length = f64::from_bits(LENGTH.load(Ordering::Relaxed));
            if length > 0.0 {
                return CMTimeRange { start: millis(0.0), duration: millis(length) };
            }
            // A channel, or one whose length isn't known: without ends.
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
            WANTED.store(false, Ordering::Relaxed);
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
            // One that was asked for by the button left the film on screen, where it goes on.
            if !WANTED.swap(false, Ordering::Relaxed) {
                Inbox::shared().put(Heard::Pause);
            }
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
    /// The clock the small window's progress is read from.
    timebase: *mut Timebase,
    /// The button's start was tried.
    tried: bool,
    words: Vec<String>,
    /// The words as a picture, and for which words and height it was drawn.
    drawn: Option<(String, u32, u32, Overlay)>,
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
            let mut timebase = ptr::null_mut();
            if CMTimebaseCreateWithSourceClock(ptr::null(), CMClockGetHostTimeClock(), &mut timebase) != 0 {
                return None;
            }
            CMTimebaseSetRate(timebase, 1.0);
            let () = msg_send![&*layer, setControlTimebase: timebase];
            LENGTH.store(0, Ordering::Relaxed);
            WANTED.store(false, Ordering::Relaxed);
            Some(Self {
                layer,
                controller,
                _delegate: delegate,
                serial: 0,
                timebase,
                tried: false,
                words: Vec::new(),
                drawn: None,
            })
        }
    }

    pub(super) fn active() -> bool {
        ACTIVE.load(Ordering::Relaxed)
    }

    /// Whether the button's start is still to come.
    pub(super) fn wanted() -> bool {
        WANTED.load(Ordering::Relaxed)
    }

    /// Asks for the small window once there is a picture to put in it.
    pub(super) fn ask(&mut self) {
        WANTED.store(true, Ordering::Relaxed);
        self.tried = false;
        self.start();
    }

    fn start(&mut self) {
        if self.tried || !Self::wanted() {
            return;
        }
        // SAFETY: the controller's own property and method, of no arguments.
        unsafe {
            let possible: Bool = msg_send![&*self.controller, isPictureInPicturePossible];
            if possible.as_bool() {
                self.tried = true;
                let () = msg_send![&*self.controller, startPictureInPicture];
            }
        }
    }

    /// Sets the small window's clock: where the film is, how fast it goes, and how long it is.
    pub(super) fn clock(&self, position: f64, rate: f64, length: Option<f64>) {
        let length = length.filter(|length| length.is_finite() && *length > 0.0).unwrap_or(0.0);
        // SAFETY: the timebase made with this, and the controller's own method of no arguments.
        unsafe {
            CMTimebaseSetTime(self.timebase, millis(position));
            CMTimebaseSetRate(self.timebase, rate);
            if LENGTH.swap(length.to_bits(), Ordering::Relaxed) != length.to_bits() {
                let () = msg_send![&*self.controller, invalidatePlaybackState];
            }
        }
    }

    pub(super) fn words(&mut self, words: &[String]) {
        if self.words != words {
            self.words = words.to_vec();
            // The picture that is up is made again with them.
            self.serial = 0;
        }
    }

    pub(super) fn playing(&self, playing: bool) {
        if PAUSED.swap(!playing, Ordering::Relaxed) == playing {
            // SAFETY: the controller's own method of no arguments.
            let () = unsafe { msg_send![&*self.controller, invalidatePlaybackState] };
        }
    }

    /// Puts a picture in the layer the small window shows.
    pub(super) fn show(&mut self, video: &Video<'_>) {
        self.start();
        if video.serial == self.serial || !video.is_whole() {
            return;
        }
        self.serial = video.serial;
        let text = self.words.join("\n");
        if text.is_empty() {
            self.drawn = None;
        } else if !self.drawn.as_ref().is_some_and(|(said, width, height, _)| {
            (said, *width, *height) == (&text, video.width, video.height)
        }) {
            self.drawn = draw_words(&text, video.width, video.height).map(|over| (text, video.width, video.height, over));
        }
        let words = self.drawn.as_ref().map(|(.., over)| over);
        let Some(buffer) = pixel_buffer(video, words) else { return };
        let (mut format, mut sample): (Ref, Ref) = (ptr::null_mut(), ptr::null_mut());
        // SAFETY: a whole pixel buffer, and places for what is made of it, released below.
        unsafe {
            if CMVideoFormatDescriptionCreateForImageBuffer(ptr::null(), buffer, &mut format) == 0 {
                let none = CMTime { value: 0, timescale: 0, flags: 0, epoch: 0 };
                let timing = SampleTiming {
                    duration: none,
                    presented: CMTimebaseGetTime(self.timebase),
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
        WANTED.store(false, Ordering::Relaxed);
        // SAFETY: the controller's and the layer's own methods; the timebase is released once the layer lets go of it.
        unsafe {
            let () = msg_send![&*self.controller, stopPictureInPicture];
            let () = msg_send![&*self.layer, removeFromSuperlayer];
            let () = msg_send![&*self.layer, setControlTimebase: ptr::null_mut::<Timebase>()];
            CFRelease(self.timebase.cast());
        }
    }
}

const fn code(name: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*name)
}

/// The decoder's own buffer, when nothing has to be drawn on the picture. The caller releases it.
fn held(video: &Video<'_>, words: Option<&Overlay>) -> Option<Ref> {
    let Pixels::Held(held) = video.pixels else { return None };
    if words.is_some() || video.subtitles.iter().any(Overlay::is_whole) {
        return None;
    }
    let held: &dyn std::any::Any = held;
    let buffer = held.downcast_ref::<super::surface::Surface>()?.buffer();
    // One with more than the picture in it would show that too.
    let whole = (CVPixelBufferGetWidth(buffer), CVPixelBufferGetHeight(buffer))
        == (video.width as usize, video.height as usize);
    whole.then(|| CFRetained::into_raw(buffer.clone()).as_ptr().cast())
}

/// The picture as the system's own kind of buffer. The caller releases it.
fn pixel_buffer(video: &Video<'_>, words: Option<&Overlay>) -> Option<Ref> {
    let buffer = held(video, words).or_else(|| copied(&video.in_memory(), words))?;
    say_hdr(buffer, video);
    Some(buffer)
}

/// A new buffer with the picture, its subtitles and the words in it.
fn copied(video: &Video<'_>, words: Option<&Overlay>) -> Option<Ref> {
    if !video.is_whole() {
        return None;
    }
    let (width, height) = (video.width as usize, video.height as usize);
    let kind = match video.pixels {
        Pixels::Rgba(_) => code(b"BGRA"),
        Pixels::Nv12(_) if video.full_range => code(b"420f"),
        Pixels::Nv12(_) => code(b"420v"),
        Pixels::P010(_) if video.full_range => code(b"xf20"),
        Pixels::P010(_) => code(b"x420"),
        // Drawn by the system under the window: there are no pixels here to copy.
        Pixels::Under(_) | Pixels::Held(_) => return None,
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
            Pixels::Under(_) | Pixels::Held(_) => {}
        }
        // Subtitles are burned into the picture: the small window shows nothing else of the app's.
        for over in video.subtitles.iter().filter(|over| over.is_whole()) {
            burn(buffer, video, over, false);
        }
        if let Some(over) = words {
            burn(buffer, video, over, true);
        }
        CVPixelBufferUnlockBaseAddress(buffer, 0);
    }
    Some(buffer)
}

/// Says on the buffer which kind of HDR it is.
fn say_hdr(buffer: Ref, video: &Video<'_>) {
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

/// The words as a picture for a frame of this size, white with a black edge, its colour multiplied by alpha, placed
/// near the foot.
fn draw_words(words: &str, width: u32, height: u32) -> Option<Overlay> {
    let size = (f64::from(height) * 0.055).max(12.0);
    let dictionary = class(c"NSMutableDictionary")?;
    let font = class(c"UIFont")?;
    let colour = class(c"UIColor")?;
    let style = class(c"NSMutableParagraphStyle")?;
    let number = class(c"NSNumber")?;
    let text = NSString::from_str(words);
    // SAFETY: UIKit's and Foundation's own methods, each with the kinds it takes; the bitmap outlives its context.
    unsafe {
        let attributes: Retained<AnyObject> = msg_send![dictionary, dictionary];
        let put = |name: &str, value: &AnyObject| {
            let name = NSString::from_str(name);
            let () = msg_send![&*attributes, setObject: value, forKey: &*name];
        };
        let font: Retained<AnyObject> = msg_send![font, boldSystemFontOfSize: size];
        let white: Retained<AnyObject> = msg_send![colour, whiteColor];
        let black: Retained<AnyObject> = msg_send![colour, blackColor];
        let centred: Retained<AnyObject> = msg_send![style, new];
        // 1 is centred on an iPhone.
        let () = msg_send![&*centred, setAlignment: 1isize];
        // Less than 0: filled as well as edged, in hundredths of the font's size.
        let edge: Retained<AnyObject> = msg_send![number, numberWithDouble: -4.0f64];
        put("NSFont", &font);
        put("NSColor", &white);
        put("NSStrokeColor", &black);
        put("NSStrokeWidth", &edge);
        put("NSParagraphStyle", &centred);
        let most = Size { width: f64::from(width) * 0.9, height: f64::from(height) * 0.5 };
        // 1 lays the text out in lines.
        let bounds: Area =
            msg_send![&*text, boundingRectWithSize: most, options: 1isize, attributes: &*attributes, context: None::<&AnyObject>];
        let wide = most.width.ceil() as usize;
        let high = (bounds.height + 4.0).ceil().min(most.height) as usize;
        if wide == 0 || high == 0 {
            return None;
        }
        let mut rgba = vec![0u8; wide * high * 4];
        let space = CGColorSpaceCreateDeviceRGB();
        // Alpha last and already multiplied in, bytes in the order red, green, blue, alpha.
        let context = CGBitmapContextCreate(rgba.as_mut_ptr(), wide, high, 8, wide * 4, space, 1 | (4 << 12));
        CGColorSpaceRelease(space);
        if context.is_null() {
            return None;
        }
        CGContextTranslateCTM(context, 0.0, high as f64);
        CGContextScaleCTM(context, 1.0, -1.0);
        UIGraphicsPushContext(context);
        let area = Area { x: 0.0, y: 2.0, width: wide as f64, height: high as f64 };
        let () = msg_send![&*text, drawWithRect: area, options: 1isize, attributes: &*attributes, context: None::<&AnyObject>];
        UIGraphicsPopContext();
        CGContextRelease(context);
        let (across, down) = (wide as f32 / width as f32, high as f32 / height as f32);
        let rect = [(1.0 - across) / 2.0, (0.95 - down).max(0.0), across, down];
        Some(Overlay { width: wide as u32, height: high as u32, rgba: std::sync::Arc::new(rgba), rect, key: 0 })
    }
}

/// Draws a picture over the frame in its buffer. `multiplied`: its colour already has alpha in it.
///
/// # Safety
/// `buffer` is locked and was made for `video`, and `over` is whole.
unsafe fn burn(buffer: Ref, video: &Video<'_>, over: &Overlay, multiplied: bool) {
    let (width, height) = (video.width as usize, video.height as usize);
    let [x, y, w, h] = over.rect;
    let (left, top) = ((x * width as f32).max(0.0) as usize, (y * height as f32).max(0.0) as usize);
    let (wide, high) = ((w * width as f32).round() as usize, (h * height as f32).round() as usize);
    if wide == 0 || high == 0 {
        return;
    }
    // White at full strength would glare on an HDR picture: it is brought down to where paper white lies.
    let strength = if video.hdr.is_some() { 0.58 } else { 1.0 };
    let (black, span, chroma) = if video.full_range { (0.0, 1.0, 1.0) } else { (16.0, 219.0 / 255.0, 224.0 / 255.0) };
    for row in top..height.min(top + high) {
        let from_row = (row - top) * over.height as usize / high;
        for column in left..width.min(left + wide) {
            let from = (column - left) * over.width as usize / wide;
            let at = (from_row * over.width as usize + from) * 4;
            let Some(&[r, g, b, a]) = over.rgba.get(at..at + 4).and_then(|pixel| pixel.first_chunk::<4>()) else {
                continue;
            };
            if a == 0 {
                continue;
            }
            let alpha = f32::from(a) / 255.0;
            let times = if multiplied { 1.0 } else { alpha };
            let [r, g, b] = [r, g, b].map(|c| f32::from(c) * times);
            let keep = 1.0 - alpha;
            // SAFETY: the column and row are inside the buffer, whose strides it says itself.
            unsafe {
                if let Pixels::Rgba(_) = video.pixels {
                    let to = CVPixelBufferGetBaseAddress(buffer)
                        .add(row * CVPixelBufferGetBytesPerRow(buffer) + column * 4);
                    for (channel, value) in [b, g, r].into_iter().enumerate() {
                        let out = to.add(channel);
                        *out = (value + f32::from(*out) * keep).min(255.0) as u8;
                    }
                    continue;
                }
                let deep = matches!(video.pixels, Pixels::P010(_));
                let [r, g, b] = [r, g, b].map(|c| c * strength);
                let luma = black * alpha + (0.2126 * r + 0.7152 * g + 0.0722 * b) * span;
                let put = |plane: usize, row: usize, sample: usize, value: f32| {
                    let line = CVPixelBufferGetBaseAddressOfPlane(buffer, plane)
                        .add(row * CVPixelBufferGetBytesPerRowOfPlane(buffer, plane));
                    if deep {
                        // Ten bits at the top of two bytes: the same numbers, 256 times over.
                        let out = line.cast::<u16>().add(sample);
                        out.write(((value + f32::from(out.read() >> 8) * keep) * 256.0).min(65535.0) as u16);
                    } else {
                        let out = line.add(sample);
                        *out = (value + f32::from(*out) * keep).min(255.0) as u8;
                    }
                };
                put(0, row, column, luma);
                if row % 2 == 0 && column % 2 == 0 {
                    let u = 128.0 * alpha + (-0.1146 * r - 0.3854 * g + 0.5 * b) * chroma;
                    let v = 128.0 * alpha + (0.5 * r - 0.4542 * g - 0.0458 * b) * chroma;
                    put(1, row / 2, column, u);
                    put(1, row / 2, column + 1, v);
                }
            }
        }
    }
}
