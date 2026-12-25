//! The camera of an iPhone, an iPad or a Mac: a capture session whose frames are read for their brightness alone.

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchRetained};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_av_foundation::{
    AVAuthorizationStatus, AVCaptureConnection, AVCaptureDevice, AVCaptureDeviceInput, AVCaptureOutput,
    AVCaptureSession, AVCaptureSessionPreset1280x720, AVCaptureVideoDataOutput,
    AVCaptureVideoDataOutputSampleBufferDelegate, AVMediaTypeVideo,
};
use objc2_core_media::CMSampleBuffer;
use objc2_core_video::{
    CVPixelBufferGetBaseAddressOfPlane, CVPixelBufferGetBytesPerRowOfPlane, CVPixelBufferGetHeightOfPlane,
    CVPixelBufferGetWidthOfPlane, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
};
use objc2_foundation::{NSDictionary, NSNumber, NSObject, NSObjectProtocol, NSString};

use super::super::scan::Frame;
use super::{Camera, CameraEvent, CameraSink};

/// A few frames a second are enough to read a code, and keep a phone cool.
const EVERY: Duration = Duration::from_millis(150);

struct Hears {
    sink: CameraSink,
    last: Cell<Option<Instant>>,
}

define_class!(
    // SAFETY: NSObject asks nothing of a subclass, and this one has no `Drop`. Frames come one at a time, on one queue.
    #[unsafe(super(NSObject))]
    #[name = "WittyCameraFrames"]
    #[ivars = Hears]
    struct Frames;

    unsafe impl NSObjectProtocol for Frames {}

    unsafe impl AVCaptureVideoDataOutputSampleBufferDelegate for Frames {
        #[unsafe(method(captureOutput:didOutputSampleBuffer:fromConnection:))]
        fn frame(&self, _: &AVCaptureOutput, buffer: &CMSampleBuffer, _: &AVCaptureConnection) {
            let hears = self.ivars();
            if hears.last.get().is_some_and(|last| last.elapsed() < EVERY) {
                return;
            }
            hears.last.set(Some(Instant::now()));
            if let Some(frame) = brightness(buffer) {
                hears.sink.send(CameraEvent::Frame(frame));
            }
        }
    }
);

/// The first plane of the picture, which is its brightness, without what pads each row.
fn brightness(buffer: &CMSampleBuffer) -> Option<Frame> {
    // SAFETY: the picture is there for as long as the buffer is, and its bytes are read only while it is locked.
    unsafe {
        let picture = buffer.image_buffer()?;
        if CVPixelBufferLockBaseAddress(&picture, CVPixelBufferLockFlags::ReadOnly) != 0 {
            return None;
        }
        let (width, height) = (CVPixelBufferGetWidthOfPlane(&picture, 0), CVPixelBufferGetHeightOfPlane(&picture, 0));
        let row = CVPixelBufferGetBytesPerRowOfPlane(&picture, 0);
        let start = CVPixelBufferGetBaseAddressOfPlane(&picture, 0).cast::<u8>();
        let mut luma = Vec::with_capacity(width * height);
        if !start.is_null() && row >= width {
            for line in 0..height {
                luma.extend_from_slice(std::slice::from_raw_parts(start.add(line * row), width));
            }
        }
        CVPixelBufferUnlockBaseAddress(&picture, CVPixelBufferLockFlags::ReadOnly);
        Frame::new(width, height, luma)
    }
}

/// The session, which its own queue starts and stops.
struct Session(Retained<AVCaptureSession>);
// SAFETY: a session may be used from any thread, one at a time, and everything done to this one is done on one queue.
unsafe impl Send for Session {}
unsafe impl Sync for Session {}

pub struct Lens {
    sink: CameraSink,
    queue: DispatchRetained<DispatchQueue>,
    session: Arc<std::sync::Mutex<Option<Session>>>,
    wanted: Arc<AtomicBool>,
}

impl Lens {
    pub fn new(sink: CameraSink) -> Self {
        let queue = DispatchQueue::new("witty.camera", None);
        Self { sink, queue, session: Arc::default(), wanted: Arc::default() }
    }
}

/// Makes the session and starts it. `None` when there is no camera, or it can't be had.
fn begin(sink: &CameraSink, queue: &DispatchQueue) -> Option<Session> {
    // SAFETY: the system's own calls, with what they ask for: a device of this app's, and settings of the right types.
    unsafe {
        let device = AVCaptureDevice::defaultDeviceWithMediaType(AVMediaTypeVideo?)?;
        let input = AVCaptureDeviceInput::deviceInputWithDevice_error(&device).ok()?;
        let session = AVCaptureSession::new();
        if !session.canAddInput(&input) {
            return None;
        }
        session.addInput(&input);
        if session.canSetSessionPreset(AVCaptureSessionPreset1280x720) {
            session.setSessionPreset(AVCaptureSessionPreset1280x720);
        }
        let output = AVCaptureVideoDataOutput::new();
        let key: &NSString = &*(&raw const *kCVPixelBufferPixelFormatTypeKey).cast::<NSString>();
        let kind = NSNumber::new_u32(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange);
        let kind: &AnyObject = &kind;
        output.setVideoSettings(Some(&NSDictionary::from_slices(&[key], &[kind])));
        output.setAlwaysDiscardsLateVideoFrames(true);
        let frames = Frames::alloc().set_ivars(Hears { sink: sink.clone(), last: Cell::new(None) });
        let frames: Retained<Frames> = msg_send![super(frames), init];
        output.setSampleBufferDelegate_queue(Some(ProtocolObject::from_ref(&*frames)), Some(queue));
        // The output keeps its listener weakly: it goes with the app, as the one session does.
        std::mem::forget(frames);
        if !session.canAddOutput(&output) {
            return None;
        }
        session.addOutput(&output);
        session.startRunning();
        Some(Session(session))
    }
}

impl Camera for Lens {
    fn start(&mut self) {
        self.wanted.store(true, Ordering::Relaxed);
        let (sink, queue, session, wanted) =
            (self.sink.clone(), self.queue.clone(), self.session.clone(), self.wanted.clone());
        let on = move || {
            let (sink, session, wanted, frames) = (sink.clone(), session.clone(), wanted.clone(), queue.clone());
            queue.exec_async(move || {
                let mut session = session.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                // Given up on while the system asked.
                if !wanted.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(Session(there)) = &*session {
                    // SAFETY: on the session's own queue.
                    unsafe { there.startRunning() };
                } else {
                    *session = begin(&sink, &frames);
                }
                sink.send(if session.is_some() { CameraEvent::Started } else { CameraEvent::Missing });
            });
        };
        // SAFETY: the system's own calls. The answer may come on any thread, and what it holds may go to any.
        unsafe {
            let Some(video) = AVMediaTypeVideo else { return self.sink.send(CameraEvent::Missing) };
            match AVCaptureDevice::authorizationStatusForMediaType(video) {
                AVAuthorizationStatus::Authorized => on(),
                AVAuthorizationStatus::NotDetermined => {
                    let sink = self.sink.clone();
                    let answered = RcBlock::new(
                        move |given: Bool| {
                            if given.as_bool() { on() } else { sink.send(CameraEvent::Denied) }
                        },
                    );
                    AVCaptureDevice::requestAccessForMediaType_completionHandler(video, &answered);
                }
                _ => self.sink.send(CameraEvent::Denied),
            }
        }
    }

    fn stop(&mut self) {
        self.wanted.store(false, Ordering::Relaxed);
        let session = self.session.clone();
        self.queue.exec_async(move || {
            if let Some(Session(there)) = &*session.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) {
                // SAFETY: on the session's own queue.
                unsafe { there.stopRunning() };
            }
        });
    }
}
