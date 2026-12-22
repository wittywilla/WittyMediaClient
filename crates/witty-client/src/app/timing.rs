//! Screen time, in the app: asking the server how much is left, saying so while something plays, and what is shown once
//! it's over. What to say and when is in `people::over`; the page and asking a parent are in the settings' pages.

use std::time::{Duration, Instant};

use witty_client_api::types::ScreenTime;
use witty_shell::Ask;

use super::{Client, Done, Screen};
use crate::people::over::Heard;
use crate::ops::Op;
use crate::settings::{Effect, View};

/// How long words about the time stay.
const SAID: Duration = Duration::from_secs(8);

impl Client {
    pub(super) fn time_wake(&mut self) {
        // An administrator has no limits.
        let Some(api) = self.api.as_ref().filter(|api| !api.admin()) else { return };
        let Some(me) = api.account().map(str::to_owned) else { return };
        self.time.playing(self.film.is_some() || self.disc.is_some() || self.live_plays());
        if !self.time.asks(Instant::now()) {
            return;
        }
        let api = api.clone();
        self.work.start(move || Done::Time(me.clone(), api.screen_time(&me).ok()));
    }

    pub(super) fn time_alarm(&self) -> Option<Instant> {
        self.api.as_ref().filter(|api| !api.admin() && api.account().is_some()).and_then(|_| self.time.alarm())
    }

    /// The server said how the time stands, or didn't answer.
    pub(super) fn time_heard(&mut self, whose: &str, time: Option<ScreenTime>, ask: &mut Ask) {
        // Another profile is signed in by now.
        if self.api.as_ref().and_then(|api| api.account()) != Some(whose) {
            return;
        }
        if let Some(time) = &time {
            self.limit_heard(whose, time);
        }
        let playing = self.film.is_some() || self.disc.is_some() || self.live_plays();
        match self.time.heard(time, playing, Instant::now()) {
            Heard::Nothing => {}
            Heard::Warn(words) => {
                ask.announce(words.clone());
                if let Some(film) = &mut self.film {
                    film.view.note = Some((words.clone(), Instant::now() + SAID));
                }
                self.toast = Some((words, false, Instant::now() + SAID));
                ask.refresh();
            }
            Heard::Over => {
                self.time_over();
                ask.refresh();
            }
        }
    }

    /// Stops what plays, and says that the time is over, with a parent to ask and other profiles to switch to.
    pub(super) fn time_over(&mut self) {
        let Some(time) = self.time.last.clone() else { return };
        // A copy that is kept on this device stops as well: the time is the profile's, whatever it watches.
        if self.film.is_some() {
            self.stop_film();
        }
        self.end_disc(true);
        self.live_stop();
        self.screen = Screen::Preferences(Box::new(View::time_over(time)));
        self.effect(Effect::Run(Op::Me), &mut Ask::default());
    }
}
