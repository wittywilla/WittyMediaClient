//! The mouse and keyboard of a computer, for a headset on it. A small window takes them: a click gives the mouse to the
//! headset, where it is a pointer from the eyes, and F12 gives it back. What is typed goes to the app.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use glam::Vec2;
use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ButtonSource, DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::icon::{Icon, RgbaIcon};
use winit::keyboard::{Key as Pressed, ModifiersState, NamedKey as Named};
use winit::window::{CursorGrabMode, Window, WindowAttributes, WindowId};
use witty_paint::{Marks, Pictures, Text, Views};
use witty_scene::{Rect, Role, TextStyle};
use witty_shell::Key;
use witty_shell::hosted::{Held, key_of};

use crate::plate::{Ui, over_the_room};

/// How far the pointer turns for one step of the mouse, in radians.
const TURN: f32 = 0.0011;
/// One notch of a wheel, in points.
const NOTCH: f32 = 60.0;
const SIZE: (f32, f32) = (560.0, 240.0);

/// A key that went down.
#[derive(Clone, Debug)]
pub struct Typed {
    pub key: Key,
    pub words: Option<String>,
    pub again: bool,
    pub held: Held,
}

/// What came since it was last asked.
#[derive(Clone, Debug, Default)]
pub struct Came {
    /// The mouse belongs to the headset.
    pub on: bool,
    /// How far it went: right and up, in radians.
    pub by: Vec2,
    /// The left button is down.
    pub down: bool,
    /// Presses too short to have been seen as down.
    pub clicks: u32,
    /// The right button was pressed.
    pub context: bool,
    pub wheel: Vec2,
    pub keys: Vec<Typed>,
    /// Enter was let go.
    pub let_go: bool,
    /// The window was closed.
    pub quit: bool,
}

#[derive(Clone, Default)]
pub struct Desk(Arc<Mutex<Came>>);

impl Desk {
    fn with<T>(&self, change: impl FnOnce(&mut Came) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn take(&self) -> Came {
        self.with(|came| {
            let kept = Came { on: came.on, down: came.down, quit: came.quit, ..Came::default() };
            std::mem::replace(came, kept)
        })
    }
}

struct Taker {
    desk: Desk,
    window: Option<Arc<dyn Window>>,
    surface: Option<Surface<Arc<dyn Window>, Arc<dyn Window>>>,
    modifiers: ModifiersState,
    text: Text,
    /// The headset's own thread, whose end is this window's too.
    work: Option<JoinHandle<()>>,
}

impl Taker {
    fn give(&mut self, on: bool) {
        let Some(window) = &self.window else { return };
        if on {
            let locked = window.set_cursor_grab(CursorGrabMode::Locked);
            if locked.or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined)).is_err() {
                log::warn!("The mouse can't be given to the headset here.");
                return;
            }
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
        }
        window.set_cursor_visible(!on);
        self.desk.with(|came| (came.on, came.down) = (on, false));
        window.request_redraw();
    }

    fn draw(&mut self) -> Result<(), String> {
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else { return Ok(()) };
        let size = window.surface_size();
        let (Some(w), Some(h)) = (size.width.try_into().ok(), size.height.try_into().ok()) else { return Ok(()) };
        let scale = window.scale_factor() as f32;
        let points = (size.width as f32 / scale, size.height as f32 / scale);
        let theme = over_the_room();
        let mut ui = Ui::new("WittyMediaClient in the headset", points, &theme);
        let on = self.desk.with(|came| came.on);
        let (big, small) = if on {
            ("The mouse is in the headset", "Press F12 to bring it back. What you type goes to the app.")
        } else {
            ("The app is in your headset", "Click here to use this mouse there. What you type goes to the app.")
        };
        let room = (points.0 - 48.0).max(1.0);
        let title = TextStyle::new(24.0, theme.text).bold().centered();
        let about = TextStyle::new(17.0, theme.text_secondary).centered().lines(3);
        let middle = points.1 / 2.0;
        ui.words("title", Rect::new(24.0, middle - 44.0, room, 32.0), big, title, Role::Heading);
        ui.words("about", Rect::new(24.0, middle, room, 70.0), small, about, Role::Text);
        surface.resize(w, h).map_err(|error| error.to_string())?;
        let picture = witty_paint::render_at(
            &ui.scene,
            scale,
            Marks::default(),
            &mut self.text,
            &mut Pictures::default(),
            None,
            &Views::default(),
            1.0,
        );
        let mut buffer = surface.buffer_mut().map_err(|error| error.to_string())?;
        let rows = picture.data().chunks(usize::from(picture.width()).max(1));
        for (to, from) in buffer.chunks_mut(size.width as usize).zip(rows) {
            for (to, from) in to.iter_mut().zip(from) {
                *to = u32::from(from.r) << 16 | u32::from(from.g) << 8 | u32::from(from.b);
            }
        }
        window.pre_present_notify();
        buffer.present().map_err(|error| error.to_string())
    }
}

impl ApplicationHandler for Taker {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = WindowAttributes::default()
            .with_title("WittyMediaClient: headset")
            .with_window_icon(logo())
            .with_surface_size(LogicalSize::new(SIZE.0, SIZE.1));
        let made = event_loop.create_window(attributes).map_err(|error| error.to_string()).and_then(|window| {
            let window: Arc<dyn Window> = window.into();
            let context = Context::new(window.clone()).map_err(|error| error.to_string())?;
            let surface = Surface::new(&context, window.clone()).map_err(|error| error.to_string())?;
            Ok((window, surface))
        });
        match made {
            Ok((window, surface)) => {
                window.request_redraw();
                (self.window, self.surface) = (Some(window), Some(surface));
            }
            // The headset works without it.
            Err(error) => log::warn!("No window for the mouse and keyboard: {error}"),
        }
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.work.as_ref().is_none_or(JoinHandle::is_finished) {
            event_loop.exit();
        }
    }

    fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let on = self.desk.with(|came| came.on);
        match event {
            // The headset's thread ends first, and wakes this one then.
            WindowEvent::CloseRequested => self.desk.with(|came| came.quit = true),
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.draw() {
                    log::warn!("The window wasn't drawn: {error}");
                }
            }
            WindowEvent::SurfaceResized(_) => {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::Focused(false) if on => self.give(false),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => {
                let down = event.state == ElementState::Pressed;
                if event.logical_key == Pressed::Named(Named::F12) {
                    if down && !event.repeat {
                        self.give(!on);
                    }
                    return;
                }
                if !down {
                    if event.logical_key == Pressed::Named(Named::Enter) {
                        self.desk.with(|came| came.let_go = true);
                    }
                    return;
                }
                let Some(key) = key_of(&event.logical_key) else { return };
                let words = event.text.as_ref().map(|text| text.to_string());
                let held = Held {
                    ctrl: self.modifiers.control_key(),
                    shift: self.modifiers.shift_key(),
                    alt: self.modifiers.alt_key(),
                };
                self.desk.with(|came| came.keys.push(Typed { key, words, again: event.repeat, held }));
            }
            WindowEvent::PointerButton { state, button: ButtonSource::Mouse(button), .. } => {
                let down = state == ElementState::Pressed;
                match button {
                    MouseButton::Left if !on => {
                        if down {
                            self.give(true);
                        }
                    }
                    MouseButton::Left => self.desk.with(|came| {
                        came.down = down;
                        came.clicks += u32::from(down);
                    }),
                    MouseButton::Right if on && down => self.desk.with(|came| came.context = true),
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } if on => {
                let by = match delta {
                    MouseScrollDelta::LineDelta(x, y) => Vec2::new(x, y) * NOTCH,
                    MouseScrollDelta::PixelDelta(by) => Vec2::new(by.x as f32, by.y as f32),
                    _ => return,
                };
                self.desk.with(|came| came.wheel += by);
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &dyn ActiveEventLoop, _: Option<DeviceId>, event: DeviceEvent) {
        if let DeviceEvent::PointerMotion { delta: (x, y) } = event {
            self.desk.with(|came| {
                if came.on {
                    came.by += Vec2::new(x as f32, -y as f32) * TURN;
                }
            });
        }
    }
}

/// Our logo, for the window's corner and the list of windows.
fn logo() -> Option<Icon> {
    const LOGO: &[u8] = include_bytes!("../../../packaging/icons/128x128.png");
    let picture = image::load_from_memory(LOGO).ok()?.into_rgba8();
    let (wide, high) = picture.dimensions();
    Some(RgbaIcon::new(picture.into_raw(), wide, high).ok()?.into())
}

/// Runs `work`, the headset's loop, on a thread of its own beside the window, which has to be on the first one. Where there
/// is nowhere to open a window it runs here.
pub fn beside(work: impl FnOnce(Desk) -> Result<(), String> + Send + 'static) -> Result<(), String> {
    let desk = Desk::default();
    let event_loop = match EventLoop::new() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            log::warn!("No window for the mouse and keyboard: {error}");
            return work(desk);
        }
    };
    let proxy = event_loop.create_proxy();
    let result = Arc::new(Mutex::new(None));
    let handle = std::thread::Builder::new().name("headset".into()).stack_size(8 << 20).spawn({
        let (desk, result) = (desk.clone(), result.clone());
        move || {
            // However it ends, the window has to hear of it.
            struct Ends(winit::event_loop::EventLoopProxy);
            impl Drop for Ends {
                fn drop(&mut self) {
                    let proxy = self.0.clone();
                    // A moment later, when this thread is over.
                    let _ = std::thread::Builder::new().spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        proxy.wake_up();
                    });
                }
            }
            let _ends = Ends(proxy);
            let done = work(desk);
            *result.lock().unwrap_or_else(PoisonError::into_inner) = Some(done);
        }
    });
    let handle = handle.map_err(|error| error.to_string())?;
    let taker = Taker {
        desk: desk.clone(),
        window: None,
        surface: None,
        modifiers: ModifiersState::default(),
        text: Text::default(),
        work: Some(handle),
    };
    let ran = event_loop.run_app(Box::new(taker)).map_err(|error| error.to_string());
    desk.with(|came| came.quit = true);
    ran?;
    result
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .unwrap_or_else(|| Err("The headset's part of the app stopped by itself.".into()))
}
