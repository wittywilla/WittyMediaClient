//! The app's own sound: music, books, and whatever has no picture. A film's goes with it (`film.rs`).

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use wmp_media::Pulls;

use crate::ffi;

/// How long after a failure the speakers are asked for again.
const AGAIN: Duration = Duration::from_secs(2);

struct Open {
    audio: *mut ffi::Audio,
    /// When opening it failed last.
    failed: Option<Instant>,
}

// SAFETY: the layer's sound may be used from any thread, and the lock around this lets one in at a time.
unsafe impl Send for Open {}

pub struct Speakers(Mutex<Open>);

impl Default for Speakers {
    fn default() -> Self {
        Self(Mutex::new(Open { audio: std::ptr::null_mut(), failed: None }))
    }
}

impl Speakers {
    fn open(&self) -> MutexGuard<'_, Open> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Pulls for Speakers {
    fn play(&self, samples: &[i16]) -> bool {
        // Nothing is heard of an app that isn't seen, and music goes on where it was.
        crate::away::wait();
        let mut open = self.open();
        if open.audio.is_null() {
            if open.failed.is_some_and(|failed| failed.elapsed() < AGAIN) {
                return false;
            }
            let (rate, channels) = self.shape();
            // SAFETY: nothing is asked back by the pointer that is null.
            open.audio = unsafe { ffi::vp_audio_open(rate as i32, channels as i32, std::ptr::null_mut()) };
            if open.audio.is_null() {
                open.failed = Some(Instant::now());
                return false;
            }
        }
        // Every output rests the one stream when it ends, and the next one has not rested it, so would not wake it.
        // SAFETY: the sound is open. Doing nothing where it already goes is the glue's own.
        unsafe { ffi::vp_audio_set_paused(open.audio, false) };
        let bytes = i32::try_from(size_of_val(samples)).unwrap_or(0);
        // SAFETY: the sound is open, and the samples are as long as is said and stay for the call.
        unsafe { ffi::vp_audio_write(open.audio, samples.as_ptr().cast(), bytes) >= 0 }
    }

    fn latency(&self) -> Duration {
        let open = self.open();
        if open.audio.is_null() {
            return Duration::ZERO;
        }
        // SAFETY: the sound is open.
        Duration::from_millis(unsafe { ffi::vp_audio_latency_ms(open.audio) }.max(0) as u64)
    }

    fn rest(&self, resting: bool) {
        let open = self.open();
        if !open.audio.is_null() {
            // SAFETY: the sound is open.
            unsafe { ffi::vp_audio_set_paused(open.audio, resting) };
        }
    }
}
