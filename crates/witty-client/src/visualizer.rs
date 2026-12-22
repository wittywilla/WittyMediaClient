//! The visualizer behind music: the module's effects, run on the GPU behind the flash guard.
//!
//! The effects are the module's data, fetched from its assets on the server when the first music plays. What is decided
//! (which effect, the controls, the notice about flashing, when to stop) is the core's [`Stage`]; this hands it what
//! happens and draws what it says. Nothing is shown that did not go through the guard, and where the guard can't prove
//! itself on this device there is a card saying so and no picture at all: there is no other way to draw it.
//!
//! Nothing is kept or ticked while no music is playing: the show is dropped when the player screen goes, and a show that
//! can't be seen or has nothing to play makes no frames.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use witty_paint::{Handles, View, Views};
use witty_scene::{NodeId, Rgba};
use witty_sound::Sound;
use witty_visualizer::core::budget::Place;
use witty_visualizer::core::guard::GuardFault;
use witty_visualizer::core::look::{self, Frame, Measure};
use witty_visualizer::core::session::{Phase, Playback, Session, Source, Start};
use witty_visualizer::core::settings::{Loose, Settings, module_setting_values};
use witty_visualizer::core::stage::{Ask, Can, Command, Key, Stage};
use witty_visualizer::core::tap::SampleTap;
use witty_visualizer::{Follow, Follower, MediaSource, Pack, Renderer};

use crate::api::Api;

/// The module's id, as its `witty.json` says.
pub const MODULE: &str = "wittyvisualizer";
/// The device-scope row (in `device.json`) that says the note about flashing was read.
pub const NOTICE: &str = "flashingNoticeRead";
/// The device-scope row of the favourite effects, which the module's settings page has no field for.
pub const FAVOURITES: &str = "favourites";
/// The device-scope row that says whether it shows when the full player opens.
pub const WITH_PLAYER: &str = "showWithPlayer";
/// The one slot of the scene the picture goes in.
pub const SLOT: &str = "visualizer";
/// Where the server serves a file the module's `witty.json` declares: `GET /api/v2/modules/{module}/files/{path}`.
fn files(path: &str) -> String {
    format!("/api/v2/modules/{MODULE}/files/{path}")
}

/// Why the pattern moves, said when it does: the reason the file couldn't be followed comes after it.
const NO_SOUND: &str = "The sound of this one can't be read here";

/// Why nothing can be drawn without a graphics card.
const NO_GPU: &str = "This device has no graphics card the visualizer can draw with.";

/// The person's visualizer settings, from the module's settings for this account. If they can't be had, the core's
/// defaults: being on the music screen is asking for the visualizer, so it is on.
fn settings(api: &Api) -> Settings {
    let mut settings = match api.view_settings(MODULE) {
        Ok(values) => Loose::deserialize(serde_json::Value::Object(values))
            .map(|values| Settings::from_loose(&values))
            .unwrap_or_default(),
        Err(why) => {
            log::info!("The visualizer's settings can't be read: {}", why.title);
            Settings::default()
        }
    };
    settings.on = true;
    settings
}

/// The settings before the server's have come: the core's, with the visualizer on.
pub fn defaults() -> Settings {
    Settings { on: true, ..Settings::default() }
}

/// A colour as `#rrggbb`, for the theme's accent.
pub fn hex(Rgba([r, g, b, _]): Rgba) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Asks the server for the module's files and the person's settings. Run off the window's thread.
///
/// `?v=<module version>` (for long-lived caching) is left off: the client doesn't read the installed modules' versions
/// yet, and the server answers a file without it just as well, only with the short cache.
pub fn load(api: &Api) -> Result<(Pack, Settings), String> {
    let pack = Pack::load(|name| {
        let bytes = api.fetch(&files(name))?;
        String::from_utf8(bytes).map_err(|_| format!("{name} isn't text"))
    })?;
    Ok((pack, settings(api)))
}

/// Keeps what was chosen in the player with the account, as the module's settings have it: only what changed.
pub fn keep(api: &Api, before: &Settings, after: &Settings) -> Result<(), String> {
    let rows = |settings: &Settings| match serde_json::to_value(module_setting_values(settings)) {
        Ok(serde_json::Value::Object(rows)) => rows,
        _ => serde_json::Map::new(),
    };
    let before = rows(before);
    let mut changed = rows(after);
    changed.retain(|key, value| before.get(key) != Some(value));
    if changed.is_empty() {
        return Ok(());
    }
    api.keep_view_settings(MODULE, changed).map_err(|why| why.title)
}

/// What a wake found.
#[derive(Default)]
pub struct Woken {
    /// There is a new picture.
    pub redraw: bool,
    /// The controls changed, so the scene is made again.
    pub refresh: bool,
}

/// What the device is like now, which the core is told when it changes.
#[derive(Clone, PartialEq)]
pub struct Surroundings {
    /// It asks for less motion.
    pub calm: bool,
    /// The theme's accent, as `#rrggbb`.
    pub accent: String,
    /// The window can be seen.
    pub visible: bool,
}

/// One showing, from the moment music plays on the player screen until it goes.
pub struct Show {
    stage: Stage,
    pack: Arc<Pack>,
    /// Only one that proved its guard is ever here.
    renderer: Option<Renderer>,
    /// The sound that is heard, which the tap is given as it is played.
    sound: Option<Sound>,
    /// Without that, decodes the file's own sound beside the player. The player's place goes in on every frame.
    follower: Option<Follower>,
    /// Why the follower gave up, once it has been said.
    deaf: bool,
    around: Surroundings,
    started: Instant,
    /// When the window should be woken next; `None` when nothing needs a frame.
    due: Option<Instant>,
    /// The time the last tick's frame covers, until that frame has been through the guard. A frame drawn again has
    /// none, so that drawing twice can't make anything brighter.
    fresh: Option<f32>,
    /// The revision of the controls in the scene.
    seen: u64,
    /// The controls as they were last drawn, for what is pressed.
    view: Option<look::View>,
}

impl Show {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pack: Arc<Pack>,
        settings: Settings,
        api: Api,
        url: String,
        around: Surroundings,
        television: bool,
        sound: Option<Sound>,
    ) -> Self {
        let software = std::env::var("WITTY_DRAW").as_deref() == Ok("memory");
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |since| since.as_nanos() as u64);
        let start = Start { device_calm: around.calm, software, place: Place::Panel, seed };
        let mut session = Session::new(pack.catalogue.clone(), settings, &start);
        session.set_accent(Some(&around.accent));
        session.set_visible(around.visible);
        let tap = Arc::new(SampleTap::new());
        session.listen(Source::Tap(tap.clone()));
        if let Some(sound) = &sound {
            let tap = tap.clone();
            sound.listen(Some(Arc::new(move |pairs: &[i16], rate, ahead| {
                if tap.enabled() {
                    tap.set_rate(rate);
                    tap.set_delay_frames(ahead);
                    tap.write(pairs);
                }
            })));
        }
        let follower = sound.is_none().then(|| {
            Follower::start(move || api.ranged(&url).map(|source| Box::new(source) as Box<dyn MediaSource>), tap)
        });
        // Effects of someone's own need the module's translation from GLSL, which isn't a crate the app can have yet.
        let can = Can { full_screen: false, own_effects: false, keys: !television };
        Self {
            stage: Stage::new(session, can),
            pack,
            renderer: None,
            sound,
            follower,
            deaf: false,
            around,
            started: Instant::now(),
            due: None,
            fresh: None,
            seen: 0,
            view: None,
        }
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// Something is over the player that takes the keys: the notice, the card that says why not, or a sheet.
    pub fn modal(&self) -> bool {
        self.stage.sheet().is_some() || matches!(self.stage.session().phase(), Phase::Notice | Phase::NoGuard)
    }

    /// The controls, laid out in this frame.
    pub fn lay(&mut self, frame: Frame, measure: &Measure<'_>) -> &look::View {
        self.stage.set_frame(frame);
        self.seen = self.stage.revision();
        self.view.insert(self.stage.view(measure))
    }

    /// Whether the window can be seen. Nothing ticks while it can't.
    pub fn visible(&mut self, visible: bool) {
        if self.around.visible != visible {
            self.around.visible = visible;
            self.stage.session_mut().set_visible(visible);
            self.due = visible.then(Instant::now);
        }
    }

    /// When the window should be woken to make the next frame. `None` while nothing needs one.
    pub fn alarm(&self) -> Option<Instant> {
        self.due
    }

    /// Follows the player and the device, takes what the core asks, and makes the next frame if one is due.
    pub fn wake(&mut self, playback: Playback, position: f64, around: &Surroundings) -> (Woken, Vec<Ask>) {
        self.visible(around.visible);
        if self.around.calm != around.calm {
            self.stage.session_mut().set_device_calm(around.calm);
        }
        if self.around.accent != around.accent {
            self.stage.session_mut().set_accent(Some(&around.accent));
        }
        self.around = around.clone();
        if self.stage.session().playback() != playback {
            self.stage.session_mut().set_playback(playback);
        }
        if let Some(follower) = &mut self.follower {
            follower.set_place(position, playback == Playback::Playing);
            if let Follow::Failed(why) = follower.state()
                && !self.deaf
            {
                self.deaf = true;
                self.stage.session_mut().listen(Source::Pattern(format!("{NO_SOUND}: {why}.")));
            }
        }
        let now = self.now();
        self.stage.tick(now);
        // Before drawing: an effect that is dropped moves those after it down by one.
        let asks = self.asks();
        let mut woken = Woken::default();
        if let Some(plan) = self.stage.draw(now) {
            (self.fresh, woken.redraw) = (Some(plan.dt), true);
        }
        woken.refresh = self.stage.revision() != self.seen;
        self.due = self
            .stage
            .session()
            .next_frame_in()
            .map(|seconds| Instant::now() + Duration::from_secs_f64(seconds.max(0.001)));
        (woken, asks)
    }

    /// What only the app can do, since the last time. Programs of effects that were taken out are let go here.
    fn asks(&mut self) -> Vec<Ask> {
        let mut asks = self.stage.take_asks();
        asks.retain(|ask| match ask {
            Ask::DropEffect { index, .. } | Ask::ForgetEffect { index, .. } => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.forget(*index);
                }
                false
            }
            _ => true,
        });
        asks
    }

    /// What a screen reader is to be told, since the last time.
    pub fn said(&mut self) -> Vec<String> {
        self.stage.take_said().iter().map(witty_visualizer::core::words::Words::text).collect()
    }

    /// Does what a control says.
    fn act(&mut self, command: &Command) -> Vec<Ask> {
        let now = self.now();
        self.stage.act(command, now);
        self.due = Some(Instant::now());
        self.asks()
    }

    /// The control at this place of the last view was pressed. `by` is -1 or 1 for a slider's two ends.
    pub fn press(&mut self, at: usize, by: i32) -> Vec<Ask> {
        let Some(node) = self.view.as_ref().and_then(|view| view.nodes.get(at)) else { return Vec::new() };
        let command = match (&node.command, &node.range) {
            (Some(Command::Set { setting, .. }), Some(range)) if by != 0 => {
                Command::Set { setting: *setting, value: range.now + f64::from(by) * range.step }
            }
            (Some(command), _) if !node.disabled => command.clone(),
            _ => return Vec::new(),
        };
        self.act(&command)
    }

    /// A screen reader set a slider.
    pub fn set_value(&mut self, id: NodeId, to: f64) -> Option<Vec<Ask>> {
        let command = self.view.as_ref()?.nodes.iter().find_map(|node| match &node.command {
            Some(Command::Set { setting, .. }) if NodeId::of(&format!("viz/{}", node.key)) == id => {
                Some(Command::Set { setting: *setting, value: to })
            }
            _ => None,
        })?;
        Some(self.act(&command))
    }

    /// A key. `None` when it isn't the visualizer's: the arrows and letters stay the player's unless a sheet or a
    /// card is up.
    pub fn key(&mut self, key: Key) -> Option<Vec<Ask>> {
        let (now, within) = (self.now(), self.modal());
        if !self.stage.key(key, within, now, &look::estimate) {
            return None;
        }
        self.due = Some(Instant::now());
        Some(self.asks())
    }

    /// Makes and proves the renderer on the device there is now, or tells the core why there is none.
    fn guard(&mut self, gpu: Option<&Handles>) {
        if self.renderer.as_ref().is_some_and(|renderer| Some(renderer.device()) != gpu.map(|gpu| &gpu.device)) {
            // The graphics card went away: nothing draws until it has proved itself again.
            self.renderer = None;
            self.stage.session_mut().lose_guard();
        }
        if self.renderer.is_some() || self.stage.session().guard_fault().is_some() {
            return;
        }
        let proved = match gpu {
            Some(gpu) => Renderer::new(&gpu.device, &gpu.queue, self.pack.clone()).and_then(|renderer| {
                let proved = renderer.prove()?;
                self.renderer = Some(renderer);
                Ok(proved)
            }),
            None => Err(GuardFault(NO_GPU.into())),
        };
        if let Err(fault) = &proved {
            log::warn!("The visualizer stays off: {fault}");
        }
        self.stage.session_mut().set_guard(proved);
        // The controls changed, and the first frame can be made.
        self.due = Some(Instant::now());
    }

    /// Puts the guarded picture into the window's views. There is never anything else to put there.
    pub fn views(&mut self, gpu: Option<&Handles>, views: &mut Views, size: (f32, f32), scale: f32) {
        self.guard(gpu);
        let Some(renderer) = &mut self.renderer else { return };
        let session = self.stage.session();
        let wanted = session.picture_size((size.0 * scale) as u32, (size.1 * scale) as u32);
        let fresh = self.fresh.take();
        // A new frame, or the last one again at a new size, with no time passed for it.
        if (fresh.is_some() || renderer.size().is_some_and(|size| size != wanted))
            && let Some(mut plan) = session.latest()
        {
            plan.dt = fresh.unwrap_or(0.0);
            if let Err(why) = renderer.draw(&plan, wanted).map(drop) {
                log::warn!("The visualizer stays off: {why}");
                self.renderer = None;
                self.stage.session_mut().set_guard(Err(GuardFault(format!("it couldn't be drawn here: {why}"))));
                self.due = Some(Instant::now());
                return;
            }
        }
        if let (Some(view), Some((width, height))) = (renderer.view(), renderer.size()) {
            views.set(SLOT, View::Texture { view: view.clone(), width, height });
        }
    }
}

impl Drop for Show {
    fn drop(&mut self) {
        if let Some(sound) = &self.sound {
            sound.listen(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack() -> Arc<Pack> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../witty-visualizer/tests/pack");
        Arc::new(Pack::load(|name| std::fs::read_to_string(dir.join(name)).map_err(|error| error.to_string())).unwrap())
    }

    fn session(notice: bool) -> Stage {
        let settings = Settings { notice, ..defaults() };
        let session = Session::new(pack().catalogue.clone(), settings, &Start::default());
        Stage::new(session, Can::default())
    }

    /// With no graphics card there is no proof, so there is nothing to draw, ever, and the card says so.
    #[test]
    fn without_a_guard_nothing_is_drawn_and_it_says_why() {
        let mut stage = session(true);
        stage.session_mut().set_playback(Playback::Playing);
        assert!(stage.draw(0.0).is_none(), "nothing before the proof");
        stage.session_mut().set_guard(Err(GuardFault(NO_GPU.into())));
        for frame in 0..10 {
            assert!(stage.draw(f64::from(frame)).is_none());
        }
        assert!(stage.session().latest().is_none());
        assert_eq!(stage.session().phase(), Phase::NoGuard);
        assert!(stage.view(&look::estimate).node("noGuard").is_some());
    }

    /// Nothing is drawn before the note about flashing is answered, and saying "Not now" turns it off.
    #[test]
    fn the_note_about_flashing_comes_first() {
        let mut stage = session(false);
        stage.session_mut().set_playback(Playback::Playing);
        assert_eq!(stage.session().phase(), Phase::Notice);
        assert!(stage.draw(0.0).is_none());
        stage.act(&Command::Off, 0.0);
        assert!(stage.take_asks().contains(&Ask::Closed));
        assert!(stage.draw(1.0).is_none());
    }
}
