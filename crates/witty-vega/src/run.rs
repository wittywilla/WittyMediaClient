//! The app's loop: waits for the system, and tells the app in the order winit has on every system.

use std::cell::Cell;
use std::ffi::{CString, c_int, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::cursor::{CustomCursor, CustomCursorSource};
use winit::error::{NotSupportedError, RequestError};
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{
    ActiveEventLoop, ControlFlow, DeviceEvents, EventLoopProxy, EventLoopProxyProvider, OwnedDisplayHandle,
};
use winit::monitor::MonitorHandle;
use winit::raw_window_handle::HasDisplayHandle;
use winit::window::{Theme, Window, WindowAttributes};
use witty_shell::{Host, Waker};

use crate::window::{ID, REDRAW, Screen};
use crate::{ffi, keys};

/// Out of sight for this long, the app gives back the memory of what it draws: a stick has little, and what it runs next
/// needs it.
const LET_GO: Duration = Duration::from_secs(10);
/// The system ends an app that takes longer over a wait than this without looking at what it was told.
const LONGEST: Duration = Duration::from_secs(60);

static WOKEN: AtomicBool = AtomicBool::new(false);

fn wake() {
    if !WOKEN.swap(true, Ordering::AcqRel) {
        // SAFETY: it wakes whoever waits, from any thread.
        unsafe { ffi::vp_wake() };
    }
}

pub struct Vega;

impl Host for Vega {
    fn waker(&self) -> Waker {
        Waker::new(wake)
    }

    fn run(&self, app: Box<dyn ApplicationHandler>) -> Result<(), String> {
        run(app)
    }

    fn gl(&self, name: &str) -> *const c_void {
        let Ok(name) = CString::new(name) else { return std::ptr::null() };
        // SAFETY: the name stays for the call.
        unsafe { ffi::vp_gl_get_proc(name.as_ptr()) }
    }

    fn framebuffer(&self) -> u32 {
        // SAFETY: the context is this thread's.
        unsafe { ffi::vp_gl_framebuffer() }
    }

    fn present(&self) -> bool {
        // SAFETY: the context is this thread's.
        let shown = unsafe { ffi::vp_gl_swap() };
        if shown && FIRST.swap(false, Ordering::AcqRel) {
            // SAFETY: a mark for the system's own measure of how long an app takes to start.
            unsafe { ffi::vp_report_fully_drawn() };
        }
        shown
    }

    fn reads(&self) -> bool {
        // SAFETY: it only asks.
        unsafe { ffi::wv_reads() }
    }

    fn read(&self, words: &str) {
        let words = ffi::words(words);
        // SAFETY: the words stay for the call.
        unsafe { ffi::wv_read(words.as_ptr()) };
    }
}

/// Nothing was shown yet.
static FIRST: AtomicBool = AtomicBool::new(true);

#[derive(Debug)]
struct Loop {
    flow: Cell<ControlFlow>,
    over: Cell<bool>,
    screen: Screen,
}

#[derive(Debug)]
struct Proxy;

impl EventLoopProxyProvider for Proxy {
    fn wake_up(&self) {
        wake();
    }
}

const NOT_HERE: NotSupportedError = NotSupportedError::new("a television has no pointer");

impl ActiveEventLoop for Loop {
    fn create_proxy(&self) -> EventLoopProxy {
        EventLoopProxy::new(Arc::new(Proxy))
    }
    fn create_window(&self, _: WindowAttributes) -> Result<Box<dyn Window>, RequestError> {
        Ok(Box::new(Screen))
    }
    fn create_custom_cursor(&self, _: CustomCursorSource) -> Result<CustomCursor, RequestError> {
        Err(NOT_HERE.into())
    }
    fn available_monitors(&self) -> Box<dyn Iterator<Item = MonitorHandle>> {
        Box::new(std::iter::empty())
    }
    fn primary_monitor(&self) -> Option<MonitorHandle> {
        None
    }
    fn listen_device_events(&self, _: DeviceEvents) {}
    fn system_theme(&self) -> Option<Theme> {
        None
    }
    fn set_control_flow(&self, flow: ControlFlow) {
        self.flow.set(flow);
    }
    fn control_flow(&self) -> ControlFlow {
        self.flow.get()
    }
    fn exit(&self) {
        self.over.set(true);
    }
    fn exiting(&self) -> bool {
        self.over.get()
    }
    fn owned_display_handle(&self) -> OwnedDisplayHandle {
        OwnedDisplayHandle::new(Arc::new(Screen))
    }
    fn rwh_06_handle(&self) -> &dyn HasDisplayHandle {
        &self.screen
    }
}

fn run(mut app: Box<dyn ApplicationHandler>) -> Result<(), String> {
    let mut display = ffi::Display::default();
    // SAFETY: called in the order the layer wants, on the one thread that draws. `display` stays for the call.
    unsafe {
        if !ffi::vp_video_init(&mut display) || !ffi::vp_window_create() {
            return Err("There is no window to draw in.".into());
        }
        ffi::vp_fully_drawn_manual();
        if !ffi::vp_gl_load() || !ffi::vp_gl_create_context() || !ffi::vp_gl_make_current(true) {
            return Err("OpenGL ES didn't start.".into());
        }
    }
    log::info!(
        "Vega: a screen of {}x{} at {} Hz, drawn at {}x{}",
        display.width,
        display.height,
        f64::from(display.refresh_mhz) / 1000.0,
        display.canvas_width,
        display.canvas_height
    );
    let at = Loop { flow: Cell::new(ControlFlow::Wait), over: Cell::new(false), screen: Screen };
    let (mut keyboard, mut pad) = (keys::Keyboard::default(), keys::Pad::default());
    // Since when nobody sees the app, and whether it has let go of what it draws with.
    let mut hidden: Option<Instant> = None;
    let mut let_go = false;

    app.new_events(&at, StartCause::Init);
    app.can_create_surfaces(&at);
    app.resumed(&at);
    app.window_event(&at, ID, WindowEvent::Focused(true));
    launched();
    REDRAW.store(true, Ordering::Release);

    while !at.exiting() {
        app.about_to_wait(&at);
        if at.exiting() {
            break;
        }
        let start = Instant::now();
        let flow = at.control_flow();
        let mut until = match flow {
            ControlFlow::Poll => Some(start),
            ControlFlow::Wait => None,
            ControlFlow::WaitUntil(until) => Some(until),
        };
        if WOKEN.load(Ordering::Acquire) || (hidden.is_none() && REDRAW.load(Ordering::Acquire)) {
            until = Some(start);
        }
        let limit = match hidden {
            Some(since) if !let_go => since + LET_GO,
            _ => start + LONGEST,
        };
        let wait = until.map_or(limit, |until| until.min(limit)).saturating_duration_since(start);
        // Up to the next whole millisecond, or it would wake just before what it waits for.
        let wait = wait.as_micros().div_ceil(1000) as c_int;
        let mut events = Vec::new();
        // SAFETY: an event is plain data, all of whose bits may be nought, and is written to by the two.
        unsafe {
            let mut event: ffi::Event = std::mem::zeroed();
            if ffi::vp_wait_event(&mut event, wait) {
                events.push(event);
            }
            while ffi::vp_poll_event(&mut event) {
                events.push(event);
            }
        }
        app.new_events(
            &at,
            match flow {
                ControlFlow::Poll => StartCause::Poll,
                ControlFlow::WaitUntil(until) if Instant::now() >= until => {
                    StartCause::ResumeTimeReached { start, requested_resume: until }
                }
                ControlFlow::WaitUntil(until) => StartCause::WaitCancelled { start, requested_resume: Some(until) },
                ControlFlow::Wait => StartCause::WaitCancelled { start, requested_resume: None },
            },
        );
        for event in events {
            match event.kind {
                ffi::KEY => {
                    if let Some(held) = keyboard.changes(event.name(), event.down) {
                        app.window_event(&at, ID, WindowEvent::ModifiersChanged(held.into()));
                    }
                    if let Some(event) = keyboard.event(event.name(), event.down, event.repeat) {
                        let pressed = WindowEvent::KeyboardInput { device_id: None, event, is_synthetic: false };
                        app.window_event(&at, ID, pressed);
                    }
                }
                ffi::PAD_BUTTON => pad.button(event.name(), event.down),
                ffi::PAD_AXIS => pad.axis(event.name(), event.value),
                ffi::PAD_ADDED => pad.added(event.vendor, event.product),
                ffi::BACKGROUND if hidden.is_none() => {
                    hidden = Some(Instant::now());
                    keyboard.let_go();
                    pad.let_go();
                    app.window_event(&at, ID, WindowEvent::ModifiersChanged(Default::default()));
                    app.window_event(&at, ID, WindowEvent::Focused(false));
                    app.suspended(&at);
                }
                ffi::FOREGROUND if hidden.is_some() => {
                    hidden = None;
                    if std::mem::take(&mut let_go) {
                        app.can_create_surfaces(&at);
                    }
                    app.resumed(&at);
                    app.window_event(&at, ID, WindowEvent::Focused(true));
                    REDRAW.store(true, Ordering::Release);
                }
                ffi::LAUNCH => launched(),
                ffi::QUIT => at.exit(),
                _ => {}
            }
        }
        // SAFETY: it only asks.
        if unsafe { ffi::vp_quit_requested() } {
            at.exit();
        }
        if WOKEN.swap(false, Ordering::AcqRel) {
            app.proxy_wake_up(&at);
        }
        if hidden.is_some_and(|since| since.elapsed() >= LET_GO) && !let_go {
            let_go = true;
            app.destroy_surfaces(&at);
        }
        // SAFETY: it only asks. A window nobody sees would wait here until somebody does.
        let seen = hidden.is_none() && unsafe { ffi::vp_is_foreground() };
        if seen && !at.exiting() && REDRAW.swap(false, Ordering::AcqRel) {
            app.window_event(&at, ID, WindowEvent::RedrawRequested);
        }
    }
    app.window_event(&at, ID, WindowEvent::Focused(false));
    app.suspended(&at);
    app.destroy_surfaces(&at);
    drop(app);
    // SAFETY: nothing is drawn any more, on the thread that did.
    unsafe {
        ffi::vp_gl_destroy_context();
        ffi::vp_video_quit();
    }
    Ok(())
}

/// The address the app was opened with, when that is one of ours: a plain start has the system's own.
fn launched() {
    // SAFETY: the layer gives words that end, which stay until the next call from this thread.
    let link = unsafe { ffi::read(ffi::vp_launch_uri_received()) };
    if link.starts_with("wittymedia://") {
        witty_shell::opened(vec![link]);
    }
}
