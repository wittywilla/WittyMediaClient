//! The visualizer in the app: when it shows, what it is told of the player and the device, and what it asks back. What it
//! decides is the core's; the host is `crate::visualizer`.

use witty_visualizer::core::session::Playback;
use witty_visualizer::core::stage::{Ask as Wanted, Key as Pressed};

use super::*;
use crate::engine::State as Going;
use crate::screens::visualizer::pressed;
use crate::spectrum::Spectrum;
use crate::visualizer::Surroundings;

impl Client {
    /// Whether the flashing note was read on this device.
    fn notice_read(&self) -> bool {
        self.here.get(visualizer::MODULE, visualizer::NOTICE).and_then(serde_json::Value::as_bool).unwrap_or(false)
    }

    fn surroundings(&self) -> Surroundings {
        Surroundings {
            calm: self.host.calm || self.viewport.as_ref().is_some_and(|viewport| viewport.comfort.reduce_motion),
            accent: visualizer::hex(self.theme.accent),
            visible: !self.unseen,
        }
    }

    /// It was chosen behind the player, so it shows with the player again.
    pub(super) fn visual_chosen(&mut self) {
        let folder = self.folder.as_deref();
        self.here.set(folder, visualizer::MODULE, visualizer::WITH_PLAYER, true.into());
        self.visualizer_settings.on = true;
    }

    /// Starts the visualizer for the music on the player screen, once its files are here.
    pub(super) fn show_if_music(&mut self) {
        // "Show it when I open the full player", as this device keeps it; choosing it behind the player turns it on.
        if self.here.get(visualizer::MODULE, visualizer::WITH_PLAYER).and_then(serde_json::Value::as_bool)
            == Some(false)
        {
            return;
        }
        let around = self.surroundings();
        let mut settings = self.visualizer_settings.clone();
        // The note about flashing and the favourites are this device's.
        settings.notice = self.notice_read();
        if let Some(kept) = self.here.get(visualizer::MODULE, visualizer::FAVOURITES) {
            settings.favourites = serde_json::from_value(kept.clone()).unwrap_or_default();
        }
        let (Some(film), Some(pack), Some(api)) = (&self.film, &self.pack, &self.api) else {
            return;
        };
        if matches!(self.screen, Screen::Player)
            && film.audio_only
            && !film.declined
            && self.show.is_none()
            && self.listening.visualizes()
            && (film.local.is_none() || self.listening.sound().is_some())
        {
            self.show = Some(Show::new(
                pack.clone(),
                settings,
                api.clone(),
                film.url.clone(),
                around,
                self.tv,
                self.listening.sound(),
            ));
        }
    }

    /// The app's own visualiser as it is to be drawn now, where the server has none and it is wanted behind the player.
    pub(super) fn spectrum_shapes(
        &mut self,
        viewport: &Viewport,
        style: crate::spectrum::Style,
    ) -> Option<Vec<(witty_scene::Rect, witty_scene::Paint)>> {
        let sound = self.listening.sound();
        let wanted = self.pack_missing && self.listening.visualizes();
        let film = self
            .film
            .as_ref()
            .filter(|film| wanted && film.audio_only && !film.declined && (film.local.is_none() || sound.is_some()));
        let Some(film) = film else {
            self.spectrum = None;
            return None;
        };
        let followed = sound.is_none().then(|| film.url.clone());
        if self.spectrum.as_ref().is_none_or(|spectrum| spectrum.followed != followed) {
            // The old one stops listening before the new one starts.
            self.spectrum = None;
            let api = self.api.clone()?;
            self.spectrum = Some(Box::new(Spectrum::new(api, followed, sound)));
        }
        let calm = self.host.calm || viewport.comfort.reduce_motion;
        let spectrum = self.spectrum.as_mut()?;
        spectrum.step(film.status.position, film.status.state == Going::Playing, calm);
        Some(spectrum.shapes(style, viewport.size, self.theme.accent))
    }

    pub(super) fn spectrum_wake(&mut self, ask: &mut Ask) {
        if !matches!(self.screen, Screen::Player) || self.film.is_none() {
            self.spectrum = None;
        }
        if let Some(spectrum) = &mut self.spectrum
            && spectrum.due.is_some_and(|due| due <= Instant::now())
        {
            spectrum.due = None;
            ask.refresh();
        }
    }

    /// When the next picture of it is due. Nothing ticks while the window can't be seen.
    pub(super) fn spectrum_alarm(&self) -> Option<Instant> {
        self.spectrum.as_ref().filter(|_| !self.unseen).and_then(|spectrum| spectrum.due)
    }

    /// The window came into sight, or went out of it.
    pub(super) fn visual_seen(&mut self, seen: bool) {
        self.unseen = !seen;
        if let Some(show) = &mut self.show {
            show.visible(seen);
        }
    }

    pub(super) fn visual_wake(&mut self, ask: &mut Ask) {
        let around = self.surroundings();
        let status = self.player.as_ref().map(|player| player.status());
        let playback = match status.as_ref().map(|status| status.state) {
            Some(Going::Playing) => Playback::Playing,
            Some(Going::Paused | Going::Loading) => Playback::Paused,
            _ => Playback::Stopped,
        };
        let position = status.map_or(0.0, |status| status.position);
        let Some(show) = &mut self.show else { return };
        let (woken, wanted) = show.wake(playback, position, &around);
        if woken.refresh {
            ask.refresh();
        } else if woken.redraw {
            ask.redraw();
        }
        self.visual_answer(wanted, ask);
    }

    /// Does what only the app can, and has what the core says said aloud.
    fn visual_answer(&mut self, wanted: Vec<Wanted>, ask: &mut Ask) {
        for words in self.show.as_mut().map(Show::said).unwrap_or_default() {
            ask.announce(words);
        }
        for each in wanted {
            match each {
                Wanted::Save { settings } => {
                    let before = std::mem::replace(&mut self.visualizer_settings, settings.clone());
                    if settings.notice && !self.notice_read() {
                        let folder = self.folder.as_deref();
                        self.here.set(folder, visualizer::MODULE, visualizer::NOTICE, true.into());
                    }
                    if before.on != settings.on {
                        let folder = self.folder.as_deref();
                        self.here.set(folder, visualizer::MODULE, visualizer::WITH_PLAYER, settings.on.into());
                    }
                    if before.favourites != settings.favourites {
                        let folder = self.folder.as_deref();
                        let kept = serde_json::json!(settings.favourites);
                        self.here.set(folder, visualizer::MODULE, visualizer::FAVOURITES, kept);
                    }
                    let Some(api) = self.api.clone() else { continue };
                    self.work.start(move || match visualizer::keep(&api, &before, &settings) {
                        Ok(()) => Done::Saved,
                        Err(why) => Done::Listening(Box::new(listening::Arrived::Said(Err(why)))),
                    });
                }
                Wanted::Closed => {
                    self.show = None;
                    if let Some(film) = &mut self.film {
                        film.declined = true;
                    }
                }
                // It was made without a whole screen of its own or effects of one's own, and never needs a press.
                _ => {}
            }
            ask.refresh();
        }
    }

    /// A control of the visualizer's was pressed. `false` when the name isn't one.
    pub(super) fn visual_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        let Some((at, by)) = pressed(name) else { return false };
        if let Some(show) = &mut self.show {
            let wanted = show.press(at, by);
            self.visual_answer(wanted, ask);
            ask.refresh();
        }
        true
    }

    /// The keys, and a screen reader's slider.
    pub(super) fn visual_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let audio = self.film.as_ref().is_some_and(|film| film.audio_only);
        if !matches!(self.screen, Screen::Player) || !audio || !self.listening.panels_closed() {
            return false;
        }
        let Some(show) = &mut self.show else { return false };
        let wanted = match event {
            Event::Back if show.modal() => show.key(Pressed::Back),
            Event::Key { key: witty_shell::Key::Char(letter), ctrl: false, .. } => show.key(Pressed::Char(*letter)),
            Event::SetValue(node, to) => show.set_value(*node, *to),
            // The arrows move the focus; under a card or a sheet they must not move the song.
            Event::Left | Event::Right | Event::Up | Event::Down if show.modal() => Some(Vec::new()),
            _ => None,
        };
        let Some(wanted) = wanted else { return false };
        self.visual_answer(wanted, ask);
        ask.refresh();
        true
    }
}
