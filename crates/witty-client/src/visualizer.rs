//! The visualizer behind music: the module's effects, run on the GPU, or plain bars where there is none (VIS-022).
//!
//! The effects are the module's data, fetched from its assets on the server when the first music plays. Nothing of the
//! module runs here. Nothing at all is kept or ticked while no music is playing: the show is dropped when the player
//! screen goes, and its session does no work while paused.

use std::sync::Arc;
use std::time::{Duration, Instant};

use witty_paint::{Handles, View, Views};
use witty_scene::Rgba;
use witty_visualizer::core::settings::Settings;
use witty_visualizer::{Follow, Follower, MediaSource, Pack, Renderer, Session, skyline};

use crate::api::Api;

/// Where the server serves a file the module's `witty.json` declares: `GET /api/v2/modules/{module}/files/{path}`. The
/// module's id and this route are the one place either is written.
const FILES: &str = "/api/v2/modules/wittyvisualizer/files/";
/// The module's version, for `?v=` so a cache may keep the files for long. Until the client reads the installed
/// modules' versions it's left off, and the server answers without the long cache.
const VERSION: Option<&str> = None;

/// The most pixels along the longer side that the effects are drawn at. The picture is stretched to the screen, and soft
/// effects don't need more; a weak machine is helped further by the frame budget.
const LONGEST: f32 = 1280.0;

/// The bars drawn without a GPU.
const BARS: usize = 48;

/// What a person without a GPU sees the bars in.
const BAR_COLOUR: Rgba = Rgba([110, 168, 254, 255]);

/// Why the pattern moves, said when it does: the reason the file couldn't be followed comes after it.
const NO_SOUND: &str = "The sound of this one can't be read here, so the picture follows a pattern";

/// The person's visualizer settings. The one place to read them from the module's settings page
/// (`GET /api/sdui/modules/wittyvisualizer/settings`, through the client's module-settings support, which is on
/// `rust-rebuild-forms`): `Settings::from_loose` takes what that page answers. Until that lands these are the core's
/// defaults, with the visualizer on, since being on the music screen is asking for it.
fn settings() -> Settings {
    Settings { on: true, ..Settings::default() }
}

/// A colour as `#rrggbb`, for the theme's accent.
pub fn hex(Rgba([r, g, b, _]): Rgba) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Asks the server for the module's files. Run off the window's thread.
pub fn load(api: &Api) -> Result<Pack, String> {
    Pack::load(|name| {
        let version = VERSION.map(|v| format!("?v={v}")).unwrap_or_default();
        let bytes = api.fetch(&format!("{FILES}{name}{version}"))?;
        String::from_utf8(bytes).map_err(|_| format!("{name} isn't text"))
    })
}

/// One showing, from the moment music plays on the player screen until it goes.
pub struct Show {
    session: Session,
    renderer: Option<Renderer>,
    /// Decodes the file's own sound beside the player. The player's place goes in on every frame.
    follower: Follower,
    started: Instant,
    /// When the next frame is due, while it plays.
    due: Option<Instant>,
    /// A frame was made that the window hasn't drawn.
    fresh: bool,
    /// Something has been drawn, so there's a picture to keep showing while paused.
    shown: bool,
}

impl Show {
    pub fn new(pack: Arc<Pack>, api: Api, url: String, reduce_motion: bool, accent: Option<String>) -> Self {
        let settings = settings();
        let software = std::env::var("WITTY_DRAW").as_deref() == Ok("memory");
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |since| since.as_nanos() as u64);
        let mut session = Session::new(pack, settings, reduce_motion, software, seed);
        session.set_accent(accent);
        // Until the file is open and followed, the pattern moves; then it's the sound.
        session.set_fed(false, NO_SOUND);
        let follower = Follower::start(
            move || api.ranged(&url).map(|source| Box::new(source) as Box<dyn MediaSource>),
            session.tap(),
        );
        Self { session, renderer: None, follower, started: Instant::now(), due: None, fresh: false, shown: false }
    }

    /// The scene's slot for what's showing, such as `visualizer.skyline`.
    pub fn slot(&self) -> String {
        format!("visualizer.{}", self.session.effect())
    }

    /// Follows the player: it plays, or it doesn't.
    pub fn playing(&mut self, playing: bool) {
        if self.session.playing() == playing {
            return;
        }
        self.session.set_playing(playing);
        self.due = playing.then(Instant::now);
    }

    /// When the window should be woken to make the next frame. `None` while nothing plays.
    pub fn alarm(&self) -> Option<Instant> {
        self.due
    }

    /// Makes the next frame if one is due, and says whether the window has anything new to draw, and whether the slot's
    /// name changed (a new effect), which needs the scene again.
    pub fn wake(&mut self, playing: bool, position: f64) -> (bool, bool) {
        self.playing(playing);
        self.follower.set_place(position, playing);
        match self.follower.state() {
            Follow::Following => self.session.set_fed(true, ""),
            Follow::Failed(why) => self.session.set_fed(false, &format!("{NO_SOUND}: {why}.")),
            Follow::Opening => {}
        }
        if !self.due.is_some_and(|due| due <= Instant::now()) {
            return (false, false);
        }
        let before = self.slot();
        self.fresh = self.session.tick(self.started.elapsed().as_secs_f64()).is_some();
        self.shown |= self.fresh;
        self.due = self.session.next_frame_in().map(|seconds| Instant::now() + Duration::from_secs_f64(seconds));
        (self.fresh, self.slot() != before)
    }

    /// Puts what the slot shows into the window's views: the effect's texture, or plain bars.
    pub fn views(&mut self, gpu: Option<&Handles>, views: &mut Views, size: (f32, f32), scale: f32) {
        if !self.shown {
            return;
        }
        let slot = self.slot();
        match gpu {
            Some(handles) => {
                let pack = self.session.pack();
                let renderer =
                    self.renderer.get_or_insert_with(|| Renderer::new(&handles.device, &handles.queue, pack));
                if std::mem::take(&mut self.fresh)
                    && let Some(plan) = self.session.latest()
                {
                    let (width, height) = (size.0 * scale, size.1 * scale);
                    let shrink = (LONGEST / width.max(height)).min(1.0);
                    renderer.draw(&plan, (width * shrink).round() as u32, (height * shrink).round() as u32);
                }
                if let (Some(view), Some((width, height))) = (renderer.view(), renderer.size()) {
                    views.set(slot, View::Texture { view: view.clone(), width, height });
                }
            }
            None => {
                self.fresh = false;
                views.set(slot, View::Bars { rects: skyline::rects(self.session.heard(), BARS), color: BAR_COLOUR });
            }
        }
    }
}
