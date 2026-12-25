//! AirPlay: the film goes to the system's own player, which has the button for it, and comes back where it got to.

use std::time::{Duration, Instant};

use super::*;

/// How often the system's player is looked at, to see whether it was closed.
const LOOK: Duration = Duration::from_millis(500);

/// A film that is with the system's player, or on its way there.
pub(super) struct Aired {
    /// The server's name for the playback made for it, to end it with.
    playback: String,
    shown: bool,
    next: Instant,
}

impl Client {
    pub(super) fn air(&mut self, ask: &mut Ask) {
        let (Some(film), Some(api)) = (&self.film, self.api.clone()) else { return };
        if self.aired.is_some() {
            return;
        }
        let (item, at) = (film.item.clone(), film.status.position);
        self.aired = Some(Aired { playback: String::new(), shown: false, next: Instant::now() + LOOK });
        ask.announce("Opening the player with AirPlay");
        self.work.start(move || Done::Airing(api.play_for_airplay(&item, (at * 1000.0) as i64), at));
    }

    pub(super) fn airing_ready(&mut self, made: Result<Playback, String>, at: f64, ask: &mut Ask) {
        let Some(aired) = &mut self.aired else { return };
        match made {
            Ok(playback) => {
                aired.playback.clone_from(&playback.id);
                let playing = self.film.as_ref().is_some_and(|film| film.status.state != State::Paused);
                if playing {
                    self.play_pause();
                }
                if self.own.system.air(playback.url.expose(), at, self.muted) {
                    if let Some(aired) = &mut self.aired {
                        aired.shown = true;
                    }
                } else {
                    self.end_airing();
                    ask.announce("The system's player couldn't be opened.");
                }
            }
            Err(words) => {
                self.aired = None;
                ask.announce(&words);
            }
        }
    }

    pub(super) fn airing_alarm(&self) -> Option<Instant> {
        self.aired.as_ref().filter(|aired| aired.shown).map(|aired| aired.next)
    }

    pub(super) fn airing_wake(&mut self, ask: &mut Ask) {
        let Some(aired) = self.aired.as_mut().filter(|aired| aired.shown && aired.next <= Instant::now()) else {
            return;
        };
        aired.next = Instant::now() + LOOK;
        if let Some(at) = self.own.system.aired() {
            self.end_airing();
            self.seek_seconds(at);
            if self.film.as_ref().is_some_and(|film| film.status.state == State::Paused) {
                self.play_pause();
            }
            ask.refresh();
        }
    }

    fn end_airing(&mut self) {
        let Some(aired) = self.aired.take() else { return };
        if let (false, Some(api)) = (aired.playback.is_empty(), self.api.clone()) {
            self.work.start(move || {
                if let Err(error) = api.stop(&aired.playback) {
                    log::warn!("The server didn't hear that the title is over: {error}");
                }
                Done::Saved
            });
        }
    }
}
