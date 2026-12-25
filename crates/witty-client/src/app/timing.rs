//! Screen time, in the app: asking the server how much is left, saying so while something plays, and what is shown once
//! it's over. What to say and when is in `people::over`; the page and asking a parent are in the settings' pages.

use std::time::{Duration, Instant};

use witty_client_api::types::{ScreenTime, ScreenTimeReason};
use witty_scene::{Access, Action, Fill, Focus, Paint, Rect, Role, Scene, TextStyle, Theme};
use witty_shell::{Ask, Viewport};

use super::{Client, Done, Screen};
use crate::ops::Op;
use crate::people::over::Heard;
use crate::people::when;
use crate::screens;
use crate::settings::{Effect, View};

/// The press on the words at the top of a page that say why nothing can be played now.
pub(super) const CLOSED: &str = "app/time/closed";

/// Puts those words at the top of a page, `top` below the window's edge: the server leaves every Play button out while
/// it isn't this profile's time, and a page doesn't say why.
pub(super) fn strip(scene: &mut Scene, viewport: &Viewport, theme: &Theme, words: String, top: f32) {
    let size = screens::bar_height(viewport) / 9.0;
    let high = size * 2.2;
    let room = viewport.size.0 - viewport.insets.left - viewport.insets.right - size;
    let wide = (size * 26.0).min(room);
    let rect = Rect::new(viewport.insets.left + size * 0.5 + (room - wide) / 2.0, top + size * 0.4, wide, high);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: high / 2.0, border: Some((1.0, theme.border)) };
    let node = scene.push(CLOSED, rect, None, paint);
    node.focus = Some(Focus { order: 0, group: None });
    node.action = Some(Action::App(CLOSED));
    node.access = Some(Access::new(Role::Button, format!("{words}. Ask a parent")));
    let style = TextStyle::new(size * 0.85, theme.text).bold().centered();
    let inside = Rect::new(rect.x, rect.y + (high - size * 1.1) / 2.0, rect.w, size * 1.1);
    scene.push("app/time/closed/words", inside, None, Paint::Text { text: words, style });
}

/// Why nothing can be played now, and from when it can.
fn closed(time: &ScreenTime) -> Option<String> {
    if time.allowed {
        return None;
    }
    let why = match time.reason {
        Some(ScreenTimeReason::Allowance) => "Today's time is used up",
        Some(ScreenTimeReason::Bedtime) => "It's past bedtime",
        Some(ScreenTimeReason::Early) => "Too early to watch",
        Some(ScreenTimeReason::Episodes) => "Today's episodes are used up",
        _ => "Watching isn't allowed now",
    };
    let next = time.next_at.as_deref().and_then(|next| when::clock(next, jiff::tz::TimeZone::system()));
    Some(next.map_or_else(|| why.to_owned(), |next| format!("{why}. Again from {next}")))
}

/// How long words about the time stay.
const SAID: Duration = Duration::from_secs(8);

impl Client {
    /// Why this profile can't play anything now. Nothing when it can.
    pub(super) fn time_closed(&self) -> Option<String> {
        self.api.as_ref().filter(|api| !api.admin())?;
        self.time.last.as_ref().and_then(closed)
    }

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
            // The words at the top of a page may have come or gone.
            Heard::Nothing => ask.refresh(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn why_nothing_plays_is_said_only_while_nothing_may() {
        let time = |json: serde_json::Value| -> ScreenTime { serde_json::from_value(json).unwrap() };
        let early = time(serde_json::json!({
            "allowed": false, "reason": "early", "usedSeconds": 0, "extraSeconds": 0, "nextAt": "2030-01-01T12:00:00Z",
        }));
        assert!(closed(&early).unwrap().starts_with("Too early to watch. Again from "));
        let open = time(serde_json::json!({ "allowed": true, "usedSeconds": 0, "extraSeconds": 0 }));
        assert_eq!(closed(&open), None);
    }
}
