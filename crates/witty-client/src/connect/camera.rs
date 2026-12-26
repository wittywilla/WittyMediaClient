//! The camera that reads a QR code. Each system has its own (a capture session on Apple, CameraX on Android); the app
//! asks a [`Camera`] to start and stop, and the system's camera tells it what happened through a [`CameraSink`] from
//! whatever thread it runs on. Frames are only brightness, a few a second at a size a QR code is still readable at: the
//! app reads them, and shows the last as the preview.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use witty_shell::Waker;

use super::scan::Frame;

#[cfg(target_os = "android")]
pub mod android;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "macos"))]
mod apple;

/// This system's camera. `None` where the app has no way to one: there the code is typed.
pub fn of_system() -> Option<fn(CameraSink) -> Box<dyn Camera>> {
    #[cfg(target_os = "android")]
    return Some(|sink| Box::new(android::Lens::new(sink)));
    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "macos"))]
    return Some(|sink| Box::new(apple::Lens::new(sink)));
    #[cfg(not(any(target_os = "android", any(target_os = "ios", target_os = "visionos"), target_os = "macos")))]
    None
}

/// Whether scanning a code is worth offering: a television has no camera to point, and some systems give the app none,
/// nor does a headset: Apple's shows an app a drawn likeness of the person, not what stands before them.
/// (The tests draw it wherever they run.)
pub fn worth_offering(tv: bool) -> bool {
    let headset = crate::host::in_headset() || cfg!(target_os = "visionos");
    !tv && !headset && (cfg!(test) || HANDED_OVER.load(Ordering::Relaxed) || of_system().is_some())
}

/// Set once something hands the app a camera of its own, as the journeys do: then there is one to scan with.
pub(crate) static HANDED_OVER: AtomicBool = AtomicBool::new(false);

/// What a camera tells the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CameraEvent {
    /// The camera is on and sending frames.
    Started,
    /// The person said no to the camera, or it is off for this app in the system's settings.
    Denied,
    /// There is no camera, or another app has it.
    Missing,
    Frame(Frame),
}

/// What the app asks of a camera. Both are quick and may be called again when it is already so.
pub trait Camera: Send {
    /// Starts it, asking the person for permission first if the system wants that. It answers by [`CameraEvent`].
    fn start(&mut self);
    /// Stops it and lets the system know the camera is free.
    fn stop(&mut self);
}

/// Where a camera sends what it has to say. Cheap to copy and safe to use from any thread.
#[derive(Clone)]
pub struct CameraSink {
    queue: Arc<Mutex<VecDeque<CameraEvent>>>,
    waker: Waker,
}

/// How many frames wait to be read. A slow reader gets the newest, not a growing pile.
const WAITING: usize = 2;

impl CameraSink {
    pub(crate) fn new(waker: &Waker) -> Self {
        Self { queue: Arc::default(), waker: waker.clone() }
    }

    pub fn send(&self, event: CameraEvent) {
        {
            let mut queue = self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if matches!(event, CameraEvent::Frame(_)) {
                while queue.iter().filter(|waiting| matches!(waiting, CameraEvent::Frame(_))).count() >= WAITING {
                    if let Some(at) = queue.iter().position(|waiting| matches!(waiting, CameraEvent::Frame(_))) {
                        queue.remove(at);
                    }
                }
            }
            queue.push_back(event);
        }
        self.waker.wake();
    }

    pub(crate) fn take(&self) -> Option<CameraEvent> {
        self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).pop_front()
    }

    pub(crate) fn clear(&self) {
        self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(grey: u8) -> CameraEvent {
        CameraEvent::Frame(Frame::new(2, 2, vec![grey; 4]).unwrap())
    }

    #[test]
    fn a_slow_reader_gets_the_newest_frames_and_every_other_event() {
        let sink = CameraSink::new(&Waker::new(|| {}));
        sink.send(CameraEvent::Started);
        for grey in 0..5 {
            sink.send(frame(grey));
        }
        sink.send(CameraEvent::Denied);
        let mut got = Vec::new();
        while let Some(event) = sink.take() {
            got.push(event);
        }
        assert_eq!(got, [CameraEvent::Started, frame(3), frame(4), CameraEvent::Denied]);
        sink.send(CameraEvent::Missing);
        sink.clear();
        assert_eq!(sink.take(), None);
    }
}
