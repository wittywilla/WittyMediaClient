//! The visualizer behind music: the module's effects, run on the GPU, or plain bars where there is none (VIS-022).
//!
//! The effects are the module's data, fetched from its assets on the server when the first music plays. Nothing of the
//! module runs here. Nothing at all is kept or ticked while no music is playing: the show is dropped when the player
//! screen goes, and its session does no work while paused.

use std::sync::Arc;
use std::time::{Duration, Instant};

use witty_paint::{Handles, View, Views};
use witty_scene::Rgba;
use witty_player::Player;
use witty_visualizer::core::settings::Settings;
use witty_visualizer::{Pack, Renderer, Session, skyline};

use crate::api::Api;

/// Where the server serves the module's files. The server's route for module assets is the one place this is written.
const ASSETS: &str = "/api/modules/wittyvisualizer/assets/";

/// The most pixels along the longer side that the effects are drawn at. The picture is stretched to the screen, and soft
/// effects don't need more; a weak machine is helped further by the frame budget.
const LONGEST: f32 = 1280.0;

/// The bars drawn without a GPU.
const BARS: usize = 48;

/// What a person without a GPU sees the bars in.
const BAR_COLOUR: Rgba = Rgba([110, 168, 254, 255]);

/// Why the pattern moves, said when it does.
const NO_TAP: &str = "This player can't share its sound yet, so the picture follows a pattern.";

/// Asks the server for the module's files. Run off the window's thread.
pub fn load(api: &Api) -> Result<Pack, String> {
    Pack::load(|name| {
        let bytes = api.fetch(&format!("{ASSETS}{name}"))?;
        String::from_utf8(bytes).map_err(|_| format!("{name} isn't text"))
    })
}

/// One showing, from the moment music plays on the player screen until it goes.
pub struct Show {
    session: Session,
    renderer: Option<Renderer>,
    started: Instant,
    /// When the next frame is due, while it plays.
    due: Option<Instant>,
    /// A frame was made that the window hasn't drawn.
    fresh: bool,
}

impl Show {
    pub fn new(pack: Arc<Pack>, player: &mut dyn Player, reduce_motion: bool, accent: Option<String>) -> Self {
        // Showing with the player is the point of being here, so a person's saved "off" is the settings page's to say.
        let settings = Settings { on: true, ..Settings::default() };
        let software = std::env::var("WITTY_DRAW").as_deref() == Ok("memory");
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |since| since.as_nanos() as u64);
        let mut session = Session::new(pack, settings, reduce_motion, software, seed);
        session.set_accent(accent);
        let fed = player.tap(session.tap());
        session.set_fed(fed, NO_TAP);
        Self { session, renderer: None, started: Instant::now(), due: None, fresh: false }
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
    pub fn wake(&mut self, playing: bool) -> (bool, bool) {
        self.playing(playing);
        if !self.due.is_some_and(|due| due <= Instant::now()) {
            return (false, false);
        }
        let before = self.slot();
        self.fresh = self.session.tick(self.started.elapsed().as_secs_f64()).is_some();
        self.due = self.session.next_frame_in().map(|seconds| Instant::now() + Duration::from_secs_f64(seconds));
        (self.fresh, self.slot() != before)
    }

    /// Puts what the slot shows into the window's views: the effect's texture, or plain bars.
    pub fn views(&mut self, gpu: Option<&Handles>, views: &mut Views, size: (f32, f32), scale: f32) {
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
