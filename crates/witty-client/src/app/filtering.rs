//! The profile's content filters at work: the parts a title marks are skipped, muted or warned of, wherever they are
//! come to (playing on, a seek, a title gone on with, another device's remote, a watch party, a copy on this device).
//! What each filter does is in `crate::video::filters`; this puts it to the player.
//!
//! A parental control: what isn't known counts as "skip it". The picture of a skipped part is never drawn, even before
//! the player has got out of it.

use witty_scene::{Fill, Paint, Rgba, Scene};

use super::*;
use crate::video::filters::{Rule, Rules};

/// How long before filters that couldn't be read are asked for again, while a title with marks plays.
const ASK_AGAIN: Duration = Duration::from_secs(10);

const NO_COPY: &str = "This copy doesn't say which parts your content filters leave out. Play it once while the server \
    is there.";
const NO_DISC: &str = "Content filters are on for this profile, and this disc has parts they leave out. That can't be \
    done on a disc, so it isn't played.";

impl Client {
    /// Whether a grown-up is signed in, as far as is known: with no server, from what was kept of the sign-in.
    fn grown_up(&self) -> bool {
        match &self.api {
            Some(api) => api.grown_up(),
            None => {
                let kept = self.current_server().and_then(|server| keep::load(self.folder.as_deref()?, &server));
                kept.is_some_and(|kept| kept.grown_up)
            }
        }
    }

    /// The filters to go by. A copy on this device has those last heard from the server when it isn't there now.
    pub(super) fn filters_for(&self, local: bool) -> Rules {
        match self.api.as_ref().map(Api::filters).unwrap_or_default() {
            Rules::Unread if local => self.downloads.filters(),
            known => known,
        }
    }

    /// Reads the profile's filters again: they may have been changed anywhere.
    pub(super) fn look_filters(&mut self) {
        self.filters_asked = Some(Instant::now());
        let (Some(api), downloads) = (self.api.clone(), self.downloads.clone()) else { return };
        self.work.start(move || {
            if api.preferences().is_ok() {
                downloads.keep_filters(&api);
            }
            Done::Filters(Ok(()))
        });
    }

    pub(super) fn choose_filter(&mut self, kind: usize, rule: Rule) {
        let Some(api) = self.api.clone().filter(Api::grown_up) else { return };
        let downloads = self.downloads.clone();
        self.work.start(move || {
            let changed = api.change_filter(kind, rule);
            downloads.keep_filters(&api);
            Done::Filters(changed)
        });
    }

    /// Does what the filters say at the place the player is at. Called on every wake, so with every picture.
    pub(super) fn filter_wake(&mut self, now: Instant, ask: &mut Ask) {
        let Some(film) = &self.film else { return };
        if film.audio_only {
            return;
        }
        let (rules, marked) = (self.filters_for(film.local.is_some()), !film.view.filterer.hits().is_empty());
        let unread = marked && rules == Rules::Unread && self.api.is_some();
        if unread && self.filters_asked.is_none_or(|at| now.saturating_duration_since(at) >= ASK_AGAIN) {
            self.look_filters();
        }
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        if film.view.filterer.set(rules) {
            ask.refresh();
        }
        if !marked {
            return;
        }
        let status = player.status();
        let going = status.state == State::Playing;
        let ready = (going || status.state == State::Paused)
            && film.view.trouble.is_none()
            && film.view.over.is_none()
            && self.replaying.is_none();
        let duration = status.duration.or(film.duration);
        let done = film.view.filter(status.position, film.speed, duration, (ready, going), now);
        if unread {
            let again = now + ASK_AGAIN;
            film.view.filter_at = Some(film.view.filter_at.map_or(again, |at| at.min(again)));
        }
        if let Some(mute) = done.mute {
            player.mute(self.muted || film.hushed || mute);
        }
        if let Some(to) = done.jump {
            player.seek(to);
            film.status.position = to;
            // The others of a party see it all: here the player waits past it for them.
            self.party.jumped(to);
        }
        if let Some(words) = done.said {
            ask.announce(words);
        }
        if done.changed {
            ask.refresh();
        }
    }

    pub(super) fn filter_alarm(&self) -> Option<Instant> {
        let film = self.film.as_ref().filter(|film| !film.audio_only && !film.view.filterer.hits().is_empty())?;
        self.player.as_ref().and(film.view.filter_at)
    }

    /// Whether the player's picture is of a part that is skipped, and so isn't shown.
    pub(super) fn picture_hidden(&self) -> bool {
        let (Some(film), Some(player)) = (&self.film, &self.player) else { return false };
        !film.audio_only && !film.view.filterer.hits().is_empty() && film.view.hides(player.status().position)
    }

    /// Puts black where a hidden picture would be, for a television whose own player draws under the window.
    pub(super) fn cover_picture(&self, scene: &mut Scene) {
        if !self.picture_hidden() {
            return;
        }
        for node in scene.nodes.iter_mut().filter(|node| node.paint == Paint::Video) {
            node.paint = Paint::Box { fill: Fill::Solid(Rgba([0, 0, 0, 255])), radius: 0.0, border: None };
        }
    }

    /// Whether a copy may play as it is: its marks are known, or no filter needs them. If not, they are asked for once
    /// (`asked`), and then a grown-up is told, and nobody else gets to see it.
    pub(super) fn copy_may_play(&mut self, id: &str, local: &downloads::Local, asked: bool) -> bool {
        if local.audio_only || local.marks.is_some() || !self.filters_for(true).hides() {
            return true;
        }
        if let (Some(api), false) = (self.api.clone(), asked) {
            let (downloads, id) = (self.downloads.clone(), id.to_owned());
            self.work.start(move || {
                downloads.learn(&api, &id, true);
                Done::Learned(id)
            });
            return false;
        }
        if self.grown_up() {
            let words = "This copy doesn't say which parts are marked, so your content filters do nothing in it.";
            self.toast = Some((words.into(), true, Instant::now() + TOAST));
            return true;
        }
        if let Screen::Downloads(list) = &mut self.screen {
            list.note = Some(NO_COPY.into());
        } else {
            self.toast = Some((NO_COPY.into(), true, Instant::now() + TOAST));
        }
        false
    }

    /// Whether a disc may be opened: its player has no filters, so for a child or a guest the server is asked first
    /// whether they would leave something out.
    pub(super) fn disc_may_play(&mut self, to: &str, item: &str) -> bool {
        if self.grown_up() || self.disc_cleared.take().is_some_and(|cleared| cleared == item) {
            return true;
        }
        let Some(api) = self.api.clone() else { return false };
        let (to, item) = (to.to_owned(), item.to_owned());
        self.work.start(move || {
            let hides = api.hides_part_of(&item);
            Done::DiscMarks(to, item, hides)
        });
        false
    }

    pub(super) fn disc_marks(&mut self, to: &str, item: String, hides: Result<bool, String>) {
        match hides {
            Ok(false) => {
                self.disc_cleared = Some(item);
                self.disc_route(to);
            }
            Ok(true) => self.screen = Screen::Message(NO_DISC.into()),
            Err(problem) => self.screen = Screen::Message(problem),
        }
    }
}
