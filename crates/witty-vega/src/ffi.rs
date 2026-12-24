//! The C layer's functions: vega/glue/vegaplat/vegaplat.h and vega/glue/witty_vega.h.

use std::ffi::{CStr, CString, c_char, c_float, c_int, c_uint, c_void};

macro_rules! opaque {
    ($($name:ident)*) => { $(#[repr(C)] pub struct $name([u8; 0]);)* };
}
opaque!(Audio Film);

#[repr(C)]
#[derive(Default)]
pub struct Display {
    pub width: c_int,
    pub height: c_int,
    pub refresh_mhz: c_int,
    pub canvas_width: c_int,
    pub canvas_height: c_int,
}

pub const KEY: c_uint = 1;
pub const PAD_BUTTON: c_uint = 2;
pub const PAD_AXIS: c_uint = 3;
pub const PAD_ADDED: c_uint = 4;
pub const FOREGROUND: c_uint = 5;
pub const BACKGROUND: c_uint = 6;
pub const QUIT: c_uint = 7;
pub const LAUNCH: c_uint = 8;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub kind: c_uint,
    name: [c_char; 24],
    pub down: bool,
    pub repeat: bool,
    pub value: c_float,
    pub vendor: c_int,
    pub product: c_int,
    pub timestamp_ns: u64,
}

impl Event {
    pub fn name(&self) -> &str {
        let end = self.name.iter().position(|letter| *letter == 0).unwrap_or(self.name.len());
        // SAFETY: a `c_char` is a byte with or without a sign, so a slice of one is a slice of the other.
        let bytes = unsafe { std::slice::from_raw_parts(self.name.as_ptr().cast::<u8>(), end) };
        std::str::from_utf8(bytes).unwrap_or_default()
    }
}

#[repr(C)]
pub struct Picture {
    pub mime: *const c_char,
    pub width: c_int,
    pub height: c_int,
    pub rate: f64,
    pub config: *const u8,
    pub config_size: usize,
    pub light: c_uint,
    pub wide_colour: bool,
    pub full_range: bool,
    pub max_light: c_int,
    pub average_light: c_int,
    pub mastered: bool,
    pub mastering: [f64; 10],
}

#[repr(C)]
pub struct Sound {
    pub mime: *const c_char,
    pub rate: c_int,
    pub channels: c_int,
    pub config: *const u8,
    pub config_size: usize,
}

#[repr(C)]
pub struct Playing {
    pub title: *const c_char,
    pub artist: *const c_char,
    pub album: *const c_char,
    pub picture: *const c_char,
    pub length_ms: i64,
    pub position_ms: i64,
    pub speed: f64,
    pub video: bool,
    pub paused: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_seek: bool,
}

pub type Lifecycle = extern "C" fn(foreground: bool, user: *mut c_void);
pub type Heard = extern "C" fn(user: *mut c_void, event: c_uint, detail: c_int, words: *const c_char);
pub type Asked = extern "C" fn(user: *mut c_void, ask: c_uint, value: i64);

unsafe extern "C" {
    fn vp_log(format: *const c_char, ...);
    pub fn vp_video_init(out: *mut Display) -> bool;
    pub fn vp_window_create() -> bool;
    pub fn vp_window_size(width: *mut c_int, height: *mut c_int);
    pub fn vp_gl_load() -> bool;
    pub fn vp_gl_get_proc(name: *const c_char) -> *mut c_void;
    pub fn vp_gl_create_context() -> bool;
    pub fn vp_gl_make_current(current: bool) -> bool;
    pub fn vp_gl_framebuffer() -> c_uint;
    pub fn vp_gl_swap() -> bool;
    pub fn vp_gl_destroy_context();
    pub fn vp_fully_drawn_manual();
    pub fn vp_report_fully_drawn();
    pub fn vp_video_quit();
    pub fn vp_poll_event(event: *mut Event) -> bool;
    pub fn vp_wait_event(event: *mut Event, timeout_ms: c_int) -> bool;
    pub fn vp_wake();
    pub fn vp_is_foreground() -> bool;
    pub fn vp_set_lifecycle_callback(callback: Lifecycle, user: *mut c_void);
    pub fn vp_quit_requested() -> bool;
    pub fn vp_launch_uri_received() -> *const c_char;
    pub fn vp_audio_open(rate: c_int, channels: c_int, frames: *mut c_int) -> *mut Audio;
    pub fn vp_audio_write(audio: *mut Audio, data: *const c_void, bytes: c_int) -> c_int;
    pub fn vp_audio_set_paused(audio: *mut Audio, paused: bool);
    pub fn vp_audio_latency_ms(audio: *mut Audio) -> c_int;

    pub fn wv_film_open(picture: *const Picture, sound: *const Sound, heard: Heard, user: *mut c_void) -> *mut Film;
    pub fn wv_film_give(
        film: *mut Film,
        track: c_uint,
        data: *const u8,
        size: usize,
        show_ms: i64,
        decode_ms: i64,
        length_ms: i64,
        key: bool,
    ) -> c_int;
    pub fn wv_film_end(film: *mut Film, track: c_uint);
    pub fn wv_film_seek(film: *mut Film, ms: i64);
    pub fn wv_film_play(film: *mut Film);
    pub fn wv_film_pause(film: *mut Film);
    pub fn wv_film_speed(film: *mut Film, speed: f64);
    pub fn wv_film_volume(film: *mut Film, volume: f64);
    pub fn wv_film_position(film: *mut Film) -> f64;
    pub fn wv_film_shown(film: *mut Film, shown: *mut i64, dropped: *mut i64) -> bool;
    pub fn wv_film_place(film: *mut Film, x: c_int, y: c_int, width: c_int, height: c_int);
    pub fn wv_film_close(film: *mut Film);
    pub fn wv_session_listen(heard: Asked, user: *mut c_void);
    pub fn wv_session_tell(playing: *const Playing);
    pub fn wv_reads() -> bool;
    pub fn wv_read(words: *const c_char);
}

/// Words for C, which ends them at a nought.
pub fn words(words: &str) -> CString {
    CString::new(words.replace('\0', "")).unwrap_or_default()
}

/// # Safety
/// `words` is null, or words that end with a nought and stay for the call.
pub unsafe fn read(words: *const c_char) -> String {
    if words.is_null() {
        return String::new();
    }
    // SAFETY: the caller's promise.
    unsafe { CStr::from_ptr(words) }.to_string_lossy().into_owned()
}

/// Into the system's own log.
pub fn say(line: &str) {
    let line = words(line);
    // SAFETY: the format takes one string, which lives for the call.
    unsafe { vp_log(c"%s".as_ptr(), line.as_ptr()) };
}
