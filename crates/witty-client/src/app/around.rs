//! Around a film or an episode, in the app: "Are you still watching?", "What did they say?", the sleep timer's fade,
//! and what is shown when the day's episodes are used up. What each decides is in `crate::video::around`.

use witty_client_api::types::{ScreenTime, ScreenTimeReason};

use super::*;
use crate::ops::Op;
use crate::settings::Effect;
use crate::video::around::{self, BACK, FADE, Said};
use crate::video::sleep::Sleep;

/// How often the sound is turned down a step.
const STEP: Duration = Duration::from_millis(250);

impl Client {
    /// A key, a pointer, a touch or a remote, here or on another device.
    pub(super) fn someone_there(&mut self) {
        self.playing.patience.heard();
    }

    /// A title is about to be opened.
    pub(super) fn around_starting(&mut self, item: &str, audio_only: bool) {
        self.unfade();
        self.playing.asking = None;
        let before = self.film.as_ref().map(|film| film.item.as_str());
        if before != Some(item) {
            self.playing.said = None;
            // "This one" was the title before.
            if before.is_some() && self.playing.sleep == Sleep::End {
                self.playing.sleep = Sleep::Off;
            }
        }
        if !audio_only && let Some(api) = self.api.clone() {
            self.work.start(move || Done::Playing(playing::Got::Patience(api.still_watching())));
        }
    }

    /// The title is over and autoplay would go on. `true` when it asks first instead.
    pub(super) fn asks_first(&mut self, item: &str) -> bool {
        let Some(film) = &self.film else { return false };
        let goes = match &self.queue {
            Some(queue) if queue::is_playing(queue, item) => queue::steps(queue).next,
            _ => film.next.as_ref().is_some_and(|next| next.autoplay),
        };
        if film.audio_only || !goes || self.playing.patience.goes_on() {
            return false;
        }
        self.playing.asking = Some(item.to_owned());
        if let Some(player) = &mut self.player {
            player.pause();
        }
        if let Some(film) = &mut self.film {
            (film.sheet, film.view.remote) = (None, false);
        }
        true
    }

    pub(super) fn keep_watching(&mut self) {
        let Some(item) = self.playing.asking.take() else { return };
        self.someone_there();
        if self.queue.as_ref().is_some_and(|queue| queue::is_playing(queue, &item)) {
            self.advance(QueueDirection::Next);
        } else if let Some(next) = self.film.as_ref().and_then(|film| film.next.clone()) {
            self.play_next_up(&next);
        }
    }

    pub(super) fn stop_here(&mut self) {
        if self.playing.asking.take().is_none() {
            return;
        }
        if let Some(film) = &mut self.film {
            film.up = Up::Cancelled;
        }
        if !self.stay_over() {
            self.stop_film();
        }
    }

    /// While it asks, Back stops here and the play key keeps watching.
    pub(super) fn still_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        if self.playing.asking.is_none() || !matches!(self.screen, Screen::Player) {
            return false;
        }
        match event {
            Event::Back => self.stop_here(),
            Event::PlayPause => self.keep_watching(),
            _ => return false,
        }
        ask.refresh();
        true
    }

    /// "What did they say?": back ten seconds with subtitles on, until playback passes where it was.
    pub(super) fn what_was_said(&mut self, ask: &mut Ask) {
        let may = self.film.as_ref().is_some_and(|film| !film.audio_only && !film.subtitles.is_empty());
        if !may || self.in_party() {
            return;
        }
        let Some(at) = self.player.as_ref().map(|player| player.status().position) else { return };
        let to = (at - BACK).max(0.0);
        // Asked again before it got back: further back, and still until the first place.
        if let Some(said) = &mut self.playing.said {
            said.until = said.until.max(at);
            self.seek_seconds(to);
            return;
        }
        let subtitles = self.subtitle_choices();
        let on = subtitles.iter().any(|one| one.chosen);
        self.seek_seconds(to);
        ask.announce("Back ten seconds");
        if on {
            return;
        }
        let audio = self.audio_choices();
        let heard = audio.iter().find(|one| one.chosen).and_then(|one| one.language.clone());
        let Some(choice) = around::said_pick(&subtitles, heard.as_deref()).cloned() else { return };
        // A stream that has to be made again starts from here.
        if let Some(film) = &mut self.film {
            film.view.place = to;
        }
        self.pick_track(Kind::Subtitles, Some(&choice), true, ask);
        self.playing.said = Some(Said::new(at));
    }

    /// Turns the subtitles off again once playback has passed where it was.
    pub(super) fn said_wake(&mut self, ask: &mut Ask) {
        let still = self.replaying.is_none() && self.film.as_ref().is_some_and(|f| f.status.state == State::Playing);
        let Some(position) = self.player.as_ref().map(|player| player.status().position).filter(|_| still) else {
            return;
        };
        if self.playing.said.as_mut().is_some_and(|said| said.passed(position)) {
            self.playing.said = None;
            self.pick_track(Kind::Subtitles, None, true, ask);
        }
    }

    pub(super) fn said_alarm(&self) -> Option<Instant> {
        let said = self.playing.said.as_ref()?;
        let film = self.film.as_ref().filter(|film| film.status.state == State::Playing)?;
        let left = (said.until - self.player.as_ref()?.status().position) / film.speed.max(0.1);
        let wait = if said.began { Duration::from_secs_f64(left.clamp(0.05, 86_400.0)) } else { STEP };
        Some(Instant::now() + wait)
    }

    /// The seconds until the sleep timer pauses what plays.
    fn sleep_left(&self) -> Option<f64> {
        let film = self.film.as_ref().filter(|film| !film.audio_only && film.status.state == State::Playing)?;
        match self.playing.sleep {
            Sleep::Off => None,
            Sleep::At(at) => Some(at.saturating_duration_since(Instant::now()).as_secs_f64()),
            Sleep::End => {
                let all = film.status.duration.or(film.duration)?;
                Some((all - self.player.as_ref()?.status().position).max(0.0) / film.speed.max(0.1))
            }
        }
    }

    /// Takes the sound down over the last seconds. The person's own volume is kept, and put back.
    pub(super) fn sleep_fade(&mut self) {
        let Some(left) = self.sleep_left().filter(|left| *left <= FADE) else {
            // Paused in those seconds, it stays as quiet as it got until it goes on or the timer changes.
            let paused = self.film.as_ref().is_some_and(|film| film.status.state != State::Playing);
            if !paused || self.playing.sleep == Sleep::Off {
                self.unfade();
            }
            return;
        };
        let Some(player) = &mut self.player else { return };
        let volume = *self.playing.faded.get_or_insert_with(|| player.volume());
        player.set_volume(around::faded(volume, left));
    }

    pub(super) fn unfade(&mut self) {
        if let (Some(volume), Some(player)) = (self.playing.faded.take(), &mut self.player) {
            player.set_volume(volume);
        }
    }

    pub(super) fn sleep_alarm(&self) -> Option<Instant> {
        let now = Instant::now();
        match self.sleep_left() {
            Some(left) if left <= FADE => Some(now + STEP),
            Some(left) => Some(now + Duration::from_secs_f64((left - FADE).min(86_400.0))),
            None => self.playing.sleep.at(),
        }
    }

    /// The server wouldn't start a title: what is shown for why, where that is more than its words.
    pub(super) fn say_refusal(&mut self) {
        let Some(api) = &self.api else { return };
        if let Some(words) = api.unplayable_words() {
            self.play_failed = Some(words.clone());
            self.screen = Screen::Message(words);
        } else if let Some(words) = api.episodes_used_up() {
            self.episodes_over(words);
        }
    }

    /// The day's episodes are used up: the server's words, with a parent to ask. Nothing is tried again, and nothing
    /// plays on by itself.
    pub(super) fn episodes_over(&mut self, words: String) {
        let mut time = self.time.last.clone().unwrap_or(ScreenTime {
            allowed: false,
            reason: None,
            message: None,
            allowance_seconds: None,
            used_seconds: 0,
            extra_seconds: 0,
            remaining_seconds: None,
            until: None,
            next_at: None,
        });
        (time.allowed, time.reason, time.message) = (false, Some(ScreenTimeReason::Episodes), Some(words));
        self.screen = Screen::Preferences(Box::new(Preferences::time_over(time)));
        self.effect(Effect::Run(Op::Me), &mut Ask::default());
    }
}
