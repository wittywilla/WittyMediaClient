//! "Cast to TV": in a headset with a television standing in the room, a film or a channel goes onto its glass and the
//! window stays free for browsing. It is the same playing as in the window: one player, shown somewhere else.

use witty_scene::Scene;

use super::*;
use crate::engine::State;
use crate::livetv::watch::Place;
use crate::screens::cast;

/// What a title page would play: its first button that plays. Home and a library list many things, so neither offers
/// one.
pub(super) fn of_page(kind: &str, scene: &Scene) -> Option<Action> {
    let mut plays = scene.nodes.iter().filter_map(|node| node.action.as_ref());
    let first = plays.find(|action| matches!(action, Action::Play { .. }));
    first.filter(|_| !matches!(kind, "home" | "library")).cloned()
}

impl Client {
    /// The host's screen can be cast to: a television stands in the headset's room.
    pub(super) fn cast_offered(&self) -> bool {
        crate::host::in_headset() && self.host.television
    }

    /// What casting shows: whether it is running, and what it is called.
    fn cast_on(&self) -> Option<(String, bool)> {
        if !self.host.casting {
            return None;
        }
        if let Some(film) = self.film.as_ref().filter(|film| !film.audio_only) {
            return Some((film.title.clone(), film.status.state == State::Paused));
        }
        let demo = || self.host.demo.clone().map(|title| (title, false));
        self.channel_now().map(|channel| (channel.name, channel.run == super::outside::Run::Paused)).or_else(demo)
    }

    /// What the strip over the page says. It is there as long as the set is, so that casting is where one looks for it.
    pub(super) fn cast_strip(&self) -> cast::Strip {
        let on = self.cast_on();
        let film = self.film.as_ref().filter(|film| !film.audio_only);
        let offer = match &self.host.found {
            Some(Action::Play { item, .. }) if on.is_none() || film.is_none_or(|film| film.item != *item) => {
                Some(cast::PAGE)
            }
            _ if on.is_none() && (film.is_some() || self.channel_now().is_some()) => Some(cast::THIS),
            _ => None,
        };
        cast::Strip { on, offer }
    }

    pub(super) fn cast_action(&mut self, name: &str, ask: &mut Ask) {
        match name {
            cast::PAGE => {
                let Some(action) = self.host.found.clone() else { return };
                self.act(action, ask);
                // It starts a moment later, and `start` then leaves the window as it is.
                self.host.casting = true;
            }
            cast::THIS => self.cast_this(),
            cast::STOP => self.stop_casting(),
            cast::PAUSE => self.cast_play_pause(),
            cast::QUIETER => drop(self.turn_volume(-0.1)),
            cast::LOUDER => drop(self.turn_volume(0.1)),
            _ => {}
        }
        self.waker.wake();
    }

    /// What was cast takes the window again.
    pub(super) fn cast_back(&mut self) {
        if self.film.as_ref().is_some_and(|film| !film.audio_only) {
            self.screen = Screen::Player;
        } else {
            self.show_live();
        }
    }

    /// A channel that is cast doesn't keep the window.
    pub(super) fn cast_settle(&mut self) {
        if !self.host.casting || !matches!(self.screen, Screen::Live) {
            return;
        }
        if let Some(watch) = &mut self.live.watch {
            (watch.place, watch.panel) = (Place::Corner, None);
            self.settle();
            self.live_sound();
        }
    }

    /// Moves what plays from the window to the set.
    fn cast_this(&mut self) {
        self.host.casting = true;
        if matches!(self.screen, Screen::Live) {
            self.cast_settle();
        } else if let Some(film) = &mut self.film {
            film.view.corner = false;
            film.sheet = None;
            if matches!(self.screen, Screen::Player) {
                self.save();
                self.show = None;
                self.settle();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use witty_scene::{Rect, Rgba};

    #[test]
    fn a_title_page_offers_what_its_button_plays_and_home_offers_nothing() {
        let mut scene = Scene::new("Page", (100.0, 100.0), &witty_scene::Theme::default());
        let play = Action::Play { item: "7".into(), resume: true, queue: Vec::new(), start: None };
        let paint = witty_scene::Paint::Box { fill: witty_scene::Fill::Solid(Rgba([0; 4])), radius: 0.0, border: None };
        scene.push("play", Rect::new(0.0, 0.0, 10.0, 10.0), None, paint).action = Some(play.clone());
        assert_eq!(of_page("detail", &scene), Some(play));
        assert_eq!(of_page("home", &scene), None);
    }
}
