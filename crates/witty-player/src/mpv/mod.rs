//! libmpv, for Windows, Linux and FreeBSD. See docs/RUST-REBUILD.md, "Video and audio".
//!
//! mpv draws each picture into a buffer of ours, at the size the window will show it, through its render API's software
//! target. The window then draws that buffer where the scene has its video, so our controls are always over it, and
//! the same code serves Windows, X11, Wayland and FreeBSD, with or without a GPU.
//!
//! mpv is only started when something is opened, and gone when it stops, so a window with no video costs nothing.

mod api;

use std::cell::Cell;
use std::ffi::{CString, c_int, c_void};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use raw_window_handle::RawWindowHandle;

use self::api::{Api, EndFile, Event, Handle, Param, RenderContext};
use crate::{Frame, Player, State, Status};

/// Set for every film. `vo=libmpv` is the render API; hardware decoding stays on, and copies back to memory.
const OPTIONS: &[(&str, &str)] = &[
    ("vo", "libmpv"),
    ("hwdec", "auto-copy"),
    // Our own controls and subtitles are drawn over the picture.
    ("osc", "no"),
    ("osd-level", "0"),
    ("sid", "no"),
    ("input-default-bindings", "no"),
    ("input-vo-keyboard", "no"),
    ("terminal", "no"),
    ("load-scripts", "no"),
    ("ytdl", "no"),
    ("config", "no"),
    // The last picture stays, and the end is read from `eof-reached`.
    ("keep-open", "yes"),
    ("audio-display", "no"),
    ("audio-client-name", "Witty"),
    // Small buffers, for the memory the document promises a low-end PC.
    ("demuxer-max-bytes", "48MiB"),
    ("demuxer-max-back-bytes", "16MiB"),
];

/// The biggest picture asked for, in pixels on a side.
const LARGEST: f64 = 8192.0;

/// What mpv's own threads may reach.
#[derive(Default)]
struct Shared {
    /// mpv has a new picture, which the window hasn't drawn.
    pending: AtomicBool,
    wake: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

impl Shared {
    fn wake(&self) {
        if let Some(wake) = self.wake.get() {
            wake();
        }
    }
}

/// Called on one of mpv's threads, which mustn't be held up or call back into mpv.
unsafe extern "C" fn new_picture(data: *mut c_void) {
    // SAFETY: `data` is the pointer of an `Arc<Shared>` that's kept until mpv has stopped calling.
    let shared = unsafe { &*data.cast::<Shared>() };
    shared.pending.store(true, Ordering::Release);
    shared.wake();
}

/// The same, for something to read with `wait_event`.
unsafe extern "C" fn something_happened(data: *mut c_void) {
    // SAFETY: as above.
    unsafe { &*data.cast::<Shared>() }.wake();
}

/// One opened address: an mpv that's been started for it.
struct Session {
    api: Arc<Api>,
    handle: *mut Handle,
    render: *mut RenderContext,
    /// The two clones the callbacks hold.
    callbacks: Vec<*const Shared>,
    loaded: Cell<bool>,
    failed: Cell<bool>,
}

impl Session {
    fn start(api: &Arc<Api>, shared: &Arc<Shared>, options: &[(&str, &str)]) -> Result<Self, String> {
        // SAFETY: it takes no arguments.
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err("libmpv couldn't be started.".into());
        }
        let mut session = Self {
            api: api.clone(),
            handle,
            render: ptr::null_mut(),
            callbacks: Vec::new(),
            loaded: false.into(),
            failed: false.into(),
        };
        for (name, value) in options {
            let code = session.option(name, value);
            if code < 0 {
                // An option this mpv doesn't know is no reason not to play.
                log::debug!("mpv option {name}: {}", api.explain(code));
            }
        }
        // SAFETY: `handle` is mpv's, and is only used from this thread.
        let code = unsafe { (api.initialize)(handle) };
        if code < 0 {
            return Err(format!("libmpv wouldn't start: {}", api.explain(code)));
        }

        let kind = c"sw";
        let mut params = [
            Param { kind: api::PARAM_API_TYPE, data: kind.as_ptr().cast_mut().cast() },
            Param { kind: 0, data: ptr::null_mut() },
        ];
        // SAFETY: the parameters end with a zero, and `kind` outlives the call.
        let code = unsafe { (api.render_context_create)(&mut session.render, handle, params.as_mut_ptr()) };
        if code < 0 {
            session.render = ptr::null_mut();
            return Err(format!("libmpv can't draw into memory: {}", api.explain(code)));
        }
        // Each callback holds its own count, which is given back when mpv has stopped.
        for set in [true, false] {
            let held = Arc::into_raw(shared.clone());
            session.callbacks.push(held);
            let data = held.cast_mut().cast::<c_void>();
            // SAFETY: `held` stays alive until `Drop`, after the callbacks are taken away.
            unsafe {
                if set {
                    (api.render_context_set_update_callback)(session.render, Some(new_picture), data);
                } else {
                    (api.set_wakeup_callback)(handle, Some(something_happened), data);
                }
            }
        }
        Ok(session)
    }

    fn option(&self, name: &str, value: &str) -> c_int {
        let (Ok(name), Ok(value)) = (CString::new(name), CString::new(value)) else { return -1 };
        // SAFETY: both are C strings that outlive the call.
        unsafe { (self.api.set_option_string)(self.handle, name.as_ptr(), value.as_ptr()) }
    }

    fn property(&self, name: &str, value: &str) -> Result<(), String> {
        let (Ok(name), Ok(value)) = (CString::new(name), CString::new(value)) else { return Err("bad text".into()) };
        // SAFETY: as above.
        let code = unsafe { (self.api.set_property_string)(self.handle, name.as_ptr(), value.as_ptr()) };
        if code < 0 { Err(self.api.explain(code)) } else { Ok(()) }
    }

    fn command(&self, words: &[&str]) -> Result<(), String> {
        let owned: Vec<CString> = words
            .iter()
            .map(|word| CString::new(*word).map_err(|_| "An address can't hold a zero byte.".to_owned()))
            .collect::<Result<_, _>>()?;
        let mut args: Vec<*const std::ffi::c_char> = owned.iter().map(|word| word.as_ptr()).collect();
        args.push(ptr::null());
        // SAFETY: the list ends with a null, and the strings outlive the call.
        let code = unsafe { (self.api.command)(self.handle, args.as_mut_ptr()) };
        if code < 0 { Err(self.api.explain(code)) } else { Ok(()) }
    }

    fn double(&self, name: &str) -> Option<f64> {
        let mut value = 0.0_f64;
        self.read(name, api::FORMAT_DOUBLE, ptr::from_mut(&mut value).cast()).then_some(value)
    }

    fn flag(&self, name: &str) -> Option<bool> {
        let mut value: c_int = 0;
        self.read(name, api::FORMAT_FLAG, ptr::from_mut(&mut value).cast()).then_some(value != 0)
    }

    fn read(&self, name: &str, format: c_int, into: *mut c_void) -> bool {
        let Ok(name) = CString::new(name) else { return false };
        // SAFETY: `into` points to a value of the size `format` says.
        unsafe { (self.api.get_property)(self.handle, name.as_ptr(), format, into) >= 0 }
    }

    /// Takes what mpv has said since the last time.
    fn listen(&self) {
        loop {
            // SAFETY: only this thread waits for events, and a zero timeout doesn't wait.
            let event = unsafe { (self.api.wait_event)(self.handle, 0.0) };
            // SAFETY: mpv returns an event that's valid until the next call.
            let Some(Event { id, data, .. }) = (unsafe { event.as_ref() }) else { return };
            match *id {
                0 => return,
                api::EVENT_FILE_LOADED => self.loaded.set(true),
                api::EVENT_SHUTDOWN => self.failed.set(true),
                api::EVENT_END_FILE => {
                    // SAFETY: an end-of-file event's data is an `EndFile`.
                    if let Some(EndFile { reason, error }) = unsafe { data.cast::<EndFile>().as_ref() }
                        && *reason == api::END_FILE_ERROR
                    {
                        log::warn!("mpv couldn't play it: {}", self.api.explain(*error));
                        self.failed.set(true);
                    }
                }
                _ => {}
            }
        }
    }

    fn state(&self) -> Status {
        self.listen();
        let state = if self.failed.get() {
            State::Failed
        } else if !self.loaded.get() {
            State::Loading
        } else if self.flag("eof-reached") == Some(true) {
            State::Ended
        } else if self.flag("paused-for-cache") == Some(true) {
            State::Loading
        } else if self.flag("pause") == Some(true) {
            State::Paused
        } else {
            State::Playing
        };
        Status {
            position: self.double("time-pos").unwrap_or(0.0).max(0.0),
            duration: self.double("duration").filter(|seconds| *seconds > 0.0),
            state,
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: the render context goes first, then mpv, and then the callbacks' counts: nothing calls after that.
        unsafe {
            if !self.render.is_null() {
                (self.api.render_context_set_update_callback)(self.render, None, ptr::null_mut());
                (self.api.render_context_free)(self.render);
            }
            (self.api.set_wakeup_callback)(self.handle, None, ptr::null_mut());
            (self.api.terminate_destroy)(self.handle);
            for held in self.callbacks.drain(..) {
                drop(Arc::from_raw(held));
            }
        }
    }
}

pub struct Mpv {
    /// Loaded when something is opened and let go when it stops, so an app that isn't playing doesn't carry it.
    api: Option<Arc<Api>>,
    shared: Arc<Shared>,
    session: Option<Session>,
    muted: bool,
    /// Options added after the usual ones. Tests use this to leave audio out altogether.
    extra: Vec<(&'static str, &'static str)>,
    /// The size of picture the window wants, in pixels.
    size: (u32, u32),
    /// The size of the one in `pixels`.
    drawn: (u32, u32),
    pixels: Vec<u8>,
    serial: u64,
}

impl Mpv {
    /// libmpv is loaded when something is played, and says plainly then when there isn't one.
    #[cfg(not(target_vendor = "apple"))]
    pub fn new() -> Result<Self, String> {
        Ok(Self::with(&[]))
    }

    fn with(extra: &[(&'static str, &'static str)]) -> Self {
        Self {
            api: None,
            shared: Arc::default(),
            session: None,
            muted: false,
            extra: extra.to_vec(),
            size: (1, 1),
            drawn: (0, 0),
            pixels: Vec::new(),
            serial: 0,
        }
    }

    /// Draws mpv's newest picture into `pixels` when there's a new one, or when the size has changed.
    fn draw(&mut self) {
        let Some(session) = &self.session else { return };
        let fresh = self.shared.pending.swap(false, Ordering::Acquire);
        // SAFETY: the render context is mpv's, and is only used from this thread.
        let flags = if fresh { unsafe { (session.api.render_context_update)(session.render) } } else { 0 };
        if flags & api::UPDATE_FRAME == 0 && self.drawn == self.size {
            return;
        }
        let (width, height) = self.size;
        // What's been kept is never larger than a screen, and is only changed when the window is.
        self.pixels.resize(width as usize * height as usize * 4, 0);
        let mut size: [c_int; 2] = [width as c_int, height as c_int];
        let mut stride = width as usize * 4;
        let mut params = [
            Param { kind: api::PARAM_SW_SIZE, data: size.as_mut_ptr().cast() },
            Param { kind: api::PARAM_SW_FORMAT, data: c"rgb0".as_ptr().cast_mut().cast() },
            Param { kind: api::PARAM_SW_STRIDE, data: ptr::from_mut(&mut stride).cast() },
            Param { kind: api::PARAM_SW_POINTER, data: self.pixels.as_mut_ptr().cast() },
            Param { kind: 0, data: ptr::null_mut() },
        ];
        // SAFETY: the buffer holds `stride` bytes for each of `height` rows, and mpv writes nothing past that.
        let code = unsafe { (session.api.render_context_render)(session.render, params.as_mut_ptr()) };
        if code < 0 {
            log::warn!("mpv couldn't draw: {}", session.api.explain(code));
            return;
        }
        // The fourth byte of each pixel is padding, and the window needs it opaque.
        for pixel in self.pixels.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        self.drawn = self.size;
        self.serial += 1;
    }
}

impl Player for Mpv {
    fn attach(&mut self, _window: RawWindowHandle) {
        // The window draws the picture itself, so there's no surface to make.
    }

    fn open(&mut self, url: &str, start: f64) -> Result<(), String> {
        self.stop();
        let begin = format!("{:.3}", start.max(0.0));
        let mut options: Vec<(&str, &str)> = OPTIONS.to_vec();
        options.push(("mute", if self.muted { "yes" } else { "no" }));
        options.push(("start", &begin));
        options.extend(self.extra.iter().copied());
        let api = match &self.api {
            Some(api) => api.clone(),
            None => self.api.insert(Arc::new(Api::load()?)).clone(),
        };
        let session = Session::start(&api, &self.shared, &options)?;
        session.command(&["loadfile", url, "replace"]).map_err(|error| format!("libmpv wouldn't open it: {error}"))?;
        self.session = Some(session);
        Ok(())
    }

    fn place(&mut self, _x: f64, _y: f64, width: f64, height: f64, scale: f64) {
        let pixels = |points: f64| (points * scale).round().clamp(1.0, LARGEST) as u32;
        self.size = (pixels(width), pixels(height));
    }

    fn play(&mut self) {
        if let Some(session) = &self.session {
            drop(session.property("pause", "no"));
        }
    }

    fn pause(&mut self) {
        if let Some(session) = &self.session {
            drop(session.property("pause", "yes"));
        }
    }

    fn seek(&mut self, seconds: f64) {
        if let Some(session) = &self.session {
            let to = format!("{:.3}", seconds.max(0.0));
            if let Err(error) = session.command(&["seek", &to, "absolute"]) {
                log::debug!("mpv didn't seek: {error}");
            }
        }
    }

    fn mute(&mut self, muted: bool) {
        self.muted = muted;
        if let Some(session) = &self.session {
            drop(session.property("mute", if muted { "yes" } else { "no" }));
        }
    }

    fn stop(&mut self) {
        self.session = None;
        self.api = None;
        self.pixels = Vec::new();
        self.shared.pending.store(false, Ordering::Release);
        self.drawn = (0, 0);
    }

    fn status(&self) -> Status {
        self.session.as_ref().map(Session::state).unwrap_or_default()
    }

    fn wake_with(&mut self, wake: Box<dyn Fn() + Send + Sync>) {
        drop(self.shared.wake.set(wake));
    }

    fn waiting(&self) -> bool {
        self.shared.pending.load(Ordering::Acquire)
    }

    fn frame(&mut self) -> Option<Frame<'_>> {
        self.draw();
        (self.session.is_some() && self.drawn == self.size && self.serial > 0).then_some(Frame {
            width: self.size.0,
            height: self.size.1,
            pixels: &self.pixels,
            serial: self.serial,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    use super::*;

    /// A test pattern that ends after three seconds, and nothing that makes a sound.
    const PATTERN: &str = "av://lavfi:testsrc=duration=3:size=320x240:rate=25";

    fn wait(what: &str, mut done: impl FnMut() -> bool) {
        let until = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < until, "gave up waiting for {what}");
            sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn plays_a_test_pattern_to_its_end() {
        if let Err(reason) = Api::load() {
            return println!("libmpv can't be loaded here, so nothing was played: {reason}");
        }
        let mut player = Mpv::with(&[("ao", "null")]);
        player.place(0.0, 0.0, 320.0, 240.0, 1.0);
        player.open(PATTERN, 0.0).unwrap();

        // A picture comes through the render API, and it's a test pattern and not a blank one.
        let colours = |frame: &Frame| {
            let colours: std::collections::HashSet<_> =
                frame.pixels.as_chunks::<4>().0.iter().map(|pixel| (pixel[0], pixel[1], pixel[2])).collect();
            colours.len()
        };
        wait("a picture", || player.frame().is_some_and(|frame| colours(&frame) > 8));
        let frame = player.frame().unwrap();
        assert_eq!((frame.width, frame.height), (320, 240));
        assert_eq!(frame.pixels.len(), 320 * 240 * 4);
        assert!(frame.pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255), "every pixel is opaque");

        // The clock goes forward.
        wait("the clock to start", || player.status().position > 0.0);
        let first = player.status().position;
        wait("the clock to go on", || {
            player.frame();
            player.status().position > first + 0.2
        });

        // Pausing holds it, and playing lets it go on.
        player.pause();
        wait("it to pause", || player.status().state == State::Paused);
        let held = player.status().position;
        sleep(Duration::from_millis(400));
        assert!((player.status().position - held).abs() < 0.1, "paused, but the clock moved");
        player.play();
        wait("it to play again", || {
            player.frame();
            player.status().state == State::Playing
        });

        // A generated source can't always be sought in, and then there's nothing to check.
        if player.session.as_ref().and_then(|session| session.flag("seekable")) == Some(true) {
            player.seek(2.0);
            wait("the seek", || {
                player.frame();
                player.status().position >= 1.9
            });
        } else {
            println!("The test pattern can't be sought in, so seeking wasn't checked.");
        }

        // And it reaches the end.
        wait("the end", || {
            player.frame();
            player.status().state == State::Ended
        });
        assert!(player.status().position > 2.0);
        // A generated source may not know how long it is.
        if let Some(seconds) = player.status().duration {
            assert!((seconds - 3.0).abs() < 0.5, "{seconds} seconds");
        }
        player.stop();
        assert!(player.frame().is_none());
    }

    #[test]
    fn something_that_isnt_there_fails() {
        if let Err(reason) = Api::load() {
            return println!("libmpv can't be loaded here, so nothing was played: {reason}");
        }
        let mut player = Mpv::with(&[("ao", "null")]);
        player.open("/nowhere/there-is-nothing-here.mkv", 0.0).unwrap();
        wait("it to fail", || player.status().state == State::Failed);
    }
}
