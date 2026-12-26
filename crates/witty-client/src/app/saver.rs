//! A television left alone: the pictures of the library, one at a time and never in the same place twice running, with
//! the time under them, so that nothing burns into the screen. Nothing moves, so it is the same for whoever asked for
//! less motion. A profile with a limit on its time has none of it.

use std::time::{Duration, Instant};

use witty_scene::{Access, Fill, Paint, Rect, Rgba, Role, Scene, TextStyle};
use witty_shell::{Ask, Viewport};

use super::*;

/// How long nobody has to do anything first.
const IDLE: Duration = Duration::from_secs(5 * 60);
/// How long one picture stays.
const EACH: Duration = Duration::from_secs(30);
/// Where the picture stands in turn, as parts of the room left free.
const PLACES: [(f32, f32); 4] = [(0.12, 0.2), (0.8, 0.7), (0.75, 0.15), (0.2, 0.75)];

pub(super) struct Saver {
    last: Instant,
    /// Since when it is shown, and when the picture is next changed.
    shown: Option<(Instant, Instant)>,
}

impl Saver {
    pub(super) fn new() -> Self {
        Self { last: Instant::now(), shown: None }
    }
}

impl Client {
    pub(super) fn saver_up(&self) -> bool {
        self.saver.shown.is_some()
    }

    /// Somebody did something. `true` when that only put the saver away.
    pub(super) fn saver_stir(&mut self) -> bool {
        self.saver.last = Instant::now();
        self.saver.shown.take().is_some()
    }

    /// Whether what is on the screen may be covered: not a picture that moves, and not for a profile with a limit.
    fn may_save(&self) -> bool {
        let playing = self.film.as_ref().is_some_and(|film| film.status.state == State::Playing && !film.audio_only);
        let limited = self.api.as_ref().is_some_and(|api| !api.admin())
            && self.time.last.as_ref().is_some_and(|time| !time.allowed || time.remaining_seconds.is_some());
        // A slideshow and followed words are being watched with nothing pressed.
        let slides = matches!(&self.screen, Screen::Photo(photo) if photo.slideshow.is_some());
        let watched = slides || self.hear_watched();
        self.tv && !playing && !watched && !limited && !self.live_plays() && self.disc.is_none() && self.game.is_none()
    }

    pub(super) fn saver_alarm(&self) -> Option<Instant> {
        let at = self.saver.shown.map_or(self.saver.last + IDLE, |(_, next)| next);
        self.may_save().then_some(at)
    }

    pub(super) fn saver_wake(&mut self, ask: &mut Ask) {
        let now = Instant::now();
        // The wait starts when the film ends, not at the last press before it.
        if !self.may_save() {
            self.saver.last = now;
        }
        if self.saver_alarm().is_none_or(|at| at > now) {
            return;
        }
        let since = self.saver.shown.map_or(now, |(since, _)| since);
        self.saver.shown = Some((since, now + EACH));
        ask.refresh();
    }

    /// The saver in place of the screen, while it is shown.
    pub(super) fn saver_scene(&mut self, viewport: &Viewport) -> Option<Scene> {
        let (since, _) = self.saver.shown.filter(|_| self.may_save())?;
        let slot = (since.elapsed().as_secs() / EACH.as_secs()) as usize;
        let (width, height) = viewport.size;
        let mut scene = Scene::new("Screen saver", viewport.size, &self.theme);
        scene.background = Rgba([0, 0, 0, 255]);
        let (wide, high) = (width * 0.55, height * 0.55);
        let (across, down) = PLACES[slot % PLACES.len()];
        let at = Rect::new((width - wide) * across, (height - high) * down, wide, high);
        let art = self.artwork.backdrops();
        if let Some(url) = art.get(slot % art.len().max(1)).cloned() {
            self.artwork.showing(&url);
            let paint = Paint::Image { url: url.into(), fill: false, radius: 16.0, placeholder: scene.background };
            scene.push("saver/picture", at, None, paint);
        }
        if let Some((time, _)) = frame::clock() {
            let size = height * 0.05;
            let paint = Paint::Text { text: time.clone(), style: TextStyle::new(size, Rgba([200, 200, 200, 255])) };
            let place = Rect::new(at.x, at.bottom() + size * 0.4, wide, size * 1.3);
            scene.push("saver/time", place, None, paint).access = Some(Access::new(Role::Status, time.as_str()));
        }
        let cover = Paint::Box { fill: Fill::Solid(Rgba([0, 0, 0, 90])), radius: 0.0, border: None };
        scene.push("saver/dim", Rect::new(0.0, 0.0, width, height), None, cover);
        Some(scene)
    }
}
