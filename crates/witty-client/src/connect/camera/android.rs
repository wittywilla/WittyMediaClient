//! The camera of an Android device. The system's part is in Java (`QrCamera.java`), which tells what happens by a number,
//! and sends the brightness of a few frames a second.

use std::sync::{Mutex, PoisonError};

use super::super::scan::Frame;
use super::{Camera, CameraEvent, CameraSink};

static SINK: Mutex<Option<CameraSink>> = Mutex::new(None);

pub struct Lens;

impl Lens {
    pub fn new(sink: CameraSink) -> Self {
        *SINK.lock().unwrap_or_else(PoisonError::into_inner) = Some(sink);
        Self
    }
}

impl Camera for Lens {
    fn start(&mut self) {
        if !witty_webview::android::camera(true) {
            heard(CameraEvent::Missing);
        }
    }

    fn stop(&mut self) {
        witty_webview::android::camera(false);
    }
}

fn heard(event: CameraEvent) {
    if let Some(sink) = SINK.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        sink.send(event);
    }
}

/// What the camera's Java says: 0, it is on; 1, the person said no; anything else, there is none to be had.
pub fn said(what: i32) {
    heard(match what {
        0 => CameraEvent::Started,
        1 => CameraEvent::Denied,
        _ => CameraEvent::Missing,
    });
}

pub fn frame(width: i32, height: i32, luma: Vec<u8>) {
    let (Ok(width), Ok(height)) = (usize::try_from(width), usize::try_from(height)) else { return };
    if let Some(frame) = Frame::new(width, height, luma) {
        heard(CameraEvent::Frame(frame));
    }
}
