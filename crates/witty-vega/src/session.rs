//! What plays, for the system, and what it asks of it: by voice ("pause", "skip ahead 30 seconds") and from its own
//! controls.

use std::ffi::{c_uint, c_void};

use witty_client::system::vega::Vega;
use witty_client::system::{Heard, Inbox, Now};

use crate::ffi;

#[derive(Default)]
pub struct Session;

pub fn listen() {
    // SAFETY: the function stays, and takes nothing.
    unsafe { ffi::wv_session_listen(asked, std::ptr::null_mut()) };
}

extern "C" fn asked(_: *mut c_void, ask: c_uint, value: i64) {
    let seconds = value as f64 / 1000.0;
    Inbox::shared().put(match ask {
        1 => Heard::Play,
        2 => Heard::Pause,
        3 => Heard::PlayPause,
        4 => Heard::Stop,
        5 => Heard::Next,
        6 => Heard::Previous,
        7 => Heard::Seek(seconds),
        8 => Heard::Step(seconds),
        _ => return,
    });
}

impl Vega for Session {
    fn playing(&self, now: Option<&Now>) {
        let Some(now) = now else {
            // SAFETY: null says that nothing plays.
            return unsafe { ffi::wv_session_tell(std::ptr::null()) };
        };
        let (title, line) = (ffi::words(&now.title), ffi::words(&now.line));
        let playing = ffi::Playing {
            title: title.as_ptr(),
            artist: line.as_ptr(),
            album: c"".as_ptr(),
            // The system would have to fetch it, and an address of the server has the way in to it.
            picture: c"".as_ptr(),
            length_ms: now.duration.map_or(-1, |seconds| (seconds * 1000.0) as i64),
            position_ms: (now.position * 1000.0) as i64,
            speed: now.speed,
            video: now.film,
            paused: !now.playing,
            can_next: now.next,
            can_previous: true,
            can_seek: now.duration.is_some(),
        };
        // SAFETY: all it points to stays for the call.
        unsafe { ffi::wv_session_tell(&playing) };
    }

    /// The system keeps the screen on by itself while a film plays, and starts its screen saver over music.
    fn awake(&self, _: bool, _: bool) {}
}
