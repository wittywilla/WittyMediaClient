//! Live TV in the app: a channel on its own screen, in the corner of a page and in the guide's own box, what the viewer
//! does to it, what a guide page needs that other pages don't, and the reminders. What a channel is made of is in
//! `crate::livetv`; the one engine plays it.

use std::time::{Duration, Instant};

use serde_json::json;
use witty_page::Deed;
use witty_page::timegrid::{self, DAY, STEP};
use witty_scene::{Direction, NodeId, Rect, Scene, TextMeasure};
use witty_shell::{Ask, Button, Event, Key, NamedKey, Viewport};

use super::{Client, Done, HERE, Screen, TOAST};
use crate::engine::{Cue, Kind, LiveStart, State};
use crate::livetv::banner::Banner;
use crate::livetv::guard::{self, Do};
use crate::livetv::keys;
use crate::livetv::watch::{self, EDGE, KEEP, Land, PADDING, Panel, Place, TWICE, Watch, When, Wish};
use crate::livetv::{
    Allowed, DIAL, Guide, MODULE, Recording, Refusal, Reminder, SKIP, Span, Timeline, Tuned, beside, dial, dialled,
    finds, look, seconds, trim,
};
use crate::modroutes::Role;
use crate::screens::{self, Look, Row, livetv as draw};
use crate::system::{Heard, Now};
use crate::tracks;

/// How far the step forward goes, as in every player.
const SKIP_ON: f64 = SKIP * 3.0;

const SIZES: [i64; 5] = [220, 320, 460, 640, 880];
/// How long the list of channels is good for, and how far ahead it goes.
const LISTED: Duration = Duration::from_secs(300);
const AHEAD: i64 = 6 * 3600;
/// How often the reminders are asked for.
const REMINDERS: Duration = Duration::from_secs(300);
/// Tries to open a channel again by itself before it says that it stopped.
const RETRIES: u32 = 3;
/// How often the server hears how far a title was watched.
const TELL: Duration = Duration::from_secs(20);
/// How many channels Page up and Page down go by.
const PAGE: i32 = 8;
/// How long after the last press of channel up or down the channel is asked for.
const ZAPPED: Duration = Duration::from_millis(500);
/// How long the banner can stay, in seconds. 0: until it is dismissed.
const BANNERS: [i64; 4] = [3, 5, 8, 0];
/// How many channels watched lately are kept.
const RECENTS: usize = 8;
/// How far the wheel and a finger go for one channel, in points.
const WHEEL: f32 = 30.0;
const SWIPE: f32 = 60.0;


/// What came back from the server.
pub(super) enum Arrived {
    Allowed(Allowed),
    Tuned(u64, Result<Box<Tuned>, Refusal>),
    /// The channels, and when the server named another set than the one remembered here: that one, and its own.
    Channels(Option<(String, String)>, Result<Guide, String>),
    /// Every channel, to find the one with a number that the chosen set doesn't have.
    Number(String, Result<Guide, String>),
    Sets(Vec<crate::api::Set>),
    Quality(u64, String, bool),
    Timeline(u64, Option<Timeline>),
    Recordings(Vec<Recording>),
    Reminders(Vec<Reminder>),
    /// A command was carried out, or wasn't.
    Said(String, bool),
    /// The person's settings of the TV module.
    Own(serde_json::Map<String, serde_json::Value>),
}

/// How far the guide moves.
#[derive(Clone, Copy)]
enum Shift {
    By(i64),
    Now,
}

impl Client {
    // ---- What may be watched -------------------------------------------------------------------------------------

    /// Asks what this profile may watch. Until that is known nothing plays.
    pub(super) fn live_rules(&mut self) {
        let Some(api) = self.api.clone() else { return };
        self.live.asking = true;
        self.work.start(move || Done::Live(Box::new(Arrived::Allowed(api.tv_allowed()))));
        self.live_own();
    }

    /// Reads the person's settings of the TV module again.
    fn live_own(&mut self) {
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || match api.own_settings(MODULE) {
            Ok(own) => Done::Live(Box::new(Arrived::Own(own))),
            Err(_) => Done::Saved,
        });
    }

    /// The theme of the channel's banner, what is on now and next, and the small guide over the picture.
    fn live_theme(&self) -> witty_scene::Theme {
        let shell = self.menu.as_ref().and_then(|menu| menu.shell.as_ref());
        let experience = shell.and_then(|shell| witty_screens::catalogue::experience(&shell.experience));
        let suggested = experience.map_or("", |experience| experience.tv_theme.as_str());
        look::dressed(&self.theme, &self.page_theme, &self.live.own, &self.finish.tv_theme, suggested)
    }

    /// A channel is playing where it is seen, so the screen stays on.
    pub(super) fn live_awake(&self) -> bool {
        self.live_seen()
            && !self.live.hidden
            && self.live.watch.as_ref().is_some_and(|watch| {
                watch.refusal.is_none() && matches!(watch.status.state, State::Playing | State::Loading)
            })
    }

    /// A channel over the whole screen with nothing on it, or put full screen: the device's own bars go, as for a film.
    pub(super) fn live_only_picture(&self) -> bool {
        matches!(self.screen, Screen::Live)
            && self.live.watch.as_ref().is_some_and(|watch| {
                watch.place == Place::Full
                    && (self.fullscreen
                        || watch.panel.is_none()
                            && watch.refusal.is_none()
                            && watch.controls_until.is_none()
                            && watch.banner_until.is_none()
                            && watch.status.state == State::Playing)
            })
    }

    /// The TV module's settings closed: the look is read again and the page asked for again.
    fn live_settings_closed(&mut self) {
        let open = matches!(&self.screen, Screen::Settings(form) if form.module == MODULE);
        if std::mem::replace(&mut self.live.settings_open, open) && !open {
            self.live_own();
            self.page_again();
        }
    }

    /// Someone signed in: what they may watch, and what they asked to be told of.
    pub(super) fn live_signed_in(&mut self) {
        self.live = watch::Tv::new();
        self.live.last = None;
        self.live_rules();
    }

    fn live_ruled(&mut self, allowed: Allowed) {
        (self.live.allowed, self.live.asking) = (Some(allowed), false);
        self.live.channels.retain(|channel| allowed.channel(&channel.key));
        trim(allowed, &mut self.live.reminders, &mut self.live.recordings);
        if self.live.card.as_ref().is_some_and(|card| !allowed.channel(&card.channel)) {
            self.live.card = None;
        }
        // A channel that is newly allowed appears the next time the list is wanted.
        (self.live.listed, self.live.reminded) = (None, None);
        if let Some(watch) = self.live.watch.as_ref().filter(|watch| !allowed.channel(&watch.key)) {
            let (key, when, place) = (watch.key.clone(), watch.when, watch.place);
            self.live_stop();
            if place == Place::Full {
                self.live_refused(&key, when, Refusal::NotAllowed("This channel isn't for this profile.".into()));
            }
        }
        if let Some((key, when, place)) = self.live.wanted.take() {
            self.live_watch(&key, when, place);
        }
        if allowed.any() && self.live.reminded.is_none() {
            self.live_reminders();
        }
        self.live_first();
    }

    // ---- For a host with a television of its own (`outside.rs`) --------------------------------------------------

    /// Why there is no channel to watch, in a few words. `None` when there is, or that isn't known yet.
    pub fn live_missing(&self) -> Option<&'static str> {
        if self.api.is_none() {
            return Some("Sign in to a server to watch channels");
        }
        if self.live.allowed.is_some_and(|allowed| !allowed.any()) {
            return Some("Live TV isn't turned on for this profile");
        }
        if self.live.list_problem.is_some() {
            return Some("The channels can't be reached");
        }
        (self.live.listed.is_some() && self.live.channels.is_empty()).then_some("This server has no channels")
    }

    /// Puts live TV on: the channel that is on already, else the one watched last, else the first there is.
    pub fn watch_live(&mut self) {
        if let Some(watch) = self.live.watch.as_ref().filter(|watch| watch.refusal.is_none()) {
            let (key, when) = (watch.key.clone(), watch.when);
            return self.live_watch(&key, when, Place::Full);
        }
        self.live.first = true;
        if self.live.allowed.is_none() {
            if !self.live.asking {
                self.live_rules();
            }
            return;
        }
        self.live_list();
        self.live_first();
    }

    /// Goes to the channel that was asked for before there was a list of them.
    fn live_first(&mut self) {
        if !self.live.first || self.live.allowed.is_none() {
            return;
        }
        if self.live.listed.is_none() {
            return self.live_list();
        }
        self.live.first = false;
        let kept = self.here.get(HERE, "tvLast").and_then(serde_json::Value::as_str);
        let there = |key: &&str| self.live.channel(key).is_some();
        let key = kept.filter(there).or_else(|| self.live.channels.first().map(|channel| channel.key.as_str()));
        if let Some(key) = key.map(str::to_owned) {
            self.live_watch(&key, When::Now, Place::Full);
            self.cast_settle();
        }
        self.waker.wake();
    }

    /// Switches live TV off, wherever it plays.
    pub fn stop_live(&mut self) {
        self.live.first = false;
        if self.live.watch.is_some() {
            self.live_stop();
            self.waker.wake();
        }
    }

    /// So many channels up or down, whatever page the app is on.
    pub fn zap_live(&mut self, by: i64) {
        if self.live.watch.is_none() {
            return self.watch_live();
        }
        self.live_zap(by);
        self.waker.wake();
    }

    /// The channel watched before this one.
    pub fn last_live(&mut self) {
        self.live_go_last();
        self.waker.wake();
    }

    /// Makes what plays louder or quieter, and says how loud it is now.
    pub fn turn_volume(&mut self, by: f64) -> f64 {
        if let Some(player) = &mut self.player {
            player.set_volume((player.volume() + by).clamp(0.0, 1.0));
        }
        if std::mem::take(&mut self.live.hushed) {
            self.live_sound();
        }
        self.loudness()
    }

    /// Turns a channel's sound off or on again. Returns whether it is off.
    pub fn hush_live(&mut self) -> bool {
        self.live.hushed = !self.live.hushed;
        self.live_sound();
        self.waker.wake();
        self.live.hushed
    }

    /// Has the channel take the app's screen, with its controls up when nothing else is over it.
    pub fn show_live(&mut self) {
        let Some(watch) = &self.live.watch else { return };
        if watch.place != Place::Full || !matches!(self.screen, Screen::Live) {
            let (key, when) = (watch.key.clone(), watch.when);
            self.live_watch(&key, when, Place::Full);
        }
        self.waker.wake();
    }

    /// Brings the channel's controls.
    pub fn show_live_controls(&mut self) {
        self.show_live();
        if let Some(watch) = &mut self.live.watch {
            watch.show();
        }
    }

    // ---- Opening and leaving -------------------------------------------------------------------------------------

    /// Opens a route that is live TV's own. `false` when it isn't.
    pub(super) fn live_route(&mut self, to: &str) -> bool {
        // The player is there when the server lists it: a module that is off, or not this person's, plays nothing.
        let watch = match to.strip_prefix("native:livePlayer/") {
            Some(about) => {
                let (key, query) = about.split_once('?').unwrap_or((about, ""));
                let at = self.routes.player(MODULE, key);
                at.and_then(|at| self.routes.watch(MODULE, &format!("{at}?{query}")))
            }
            None => self.routes.watch(MODULE, to),
        };
        if let Some((key, from, until)) = watch {
            // Opened in the window, it is watched there until it is cast.
            self.host.casting = false;
            let when = from.map_or(When::Now, |from| When::Past { from, to: until });
            self.live_watch(&key, when, Place::Full);
            return true;
        }
        if let Some(page) = guide_settings(to) {
            self.open_settings(MODULE, page);
            return true;
        }
        if to == "native:guide" {
            if let Some(guide) = self.routes.address(MODULE, Role::Home) {
                self.go(&guide);
            }
            return true;
        }
        let tv = self.routes.find(to).is_some_and(|found| found.module == MODULE);
        if tv && self.live.allowed.is_some_and(|allowed| !allowed.any()) {
            self.screen = Screen::Message("Live TV isn't turned on for this profile.".into());
            return true;
        }
        false
    }

    /// The guide's "watch" says a channel of live TV by its key, with the times of one that was on (`key@from-to`):
    /// that is watched on the channel's own screen, with its banner and channel up and down. `false` when it isn't one.
    pub(super) fn live_play_key(&mut self, module: &str, key: &str) -> bool {
        if module != MODULE || self.routes.player(MODULE, key).is_none() {
            return false;
        }
        let past = key.split_once('@').and_then(|(key, times)| {
            let (from, to) = times.split_once('-')?;
            Some((key, When::Past { from: from.parse().ok()?, to: to.parse().ok() }))
        });
        let (key, when) = past.unwrap_or((key, When::Now));
        self.live_watch(key, when, Place::Full);
        true
    }

    /// Watches a channel. One that is on already only changes its place.
    fn live_watch(&mut self, key: &str, when: When, place: Place) {
        let Some(allowed) = self.live.allowed else {
            self.live.wanted = Some((key.to_owned(), when, place));
            if !self.live.asking {
                self.live_rules();
            }
            return;
        };
        // Screen time that is over is over for live TV as well: the page that says so has a parent to ask on it.
        if place == Place::Preview && self.time.last.as_ref().is_some_and(|time| !time.allowed) {
            return;
        }
        if place != Place::Preview && self.live.watch.is_none() && self.over_limit() {
            return;
        }
        if !allowed.channel(key) {
            if place == Place::Full {
                let words = "This channel isn't for this profile, or what it may watch can't be checked right now.";
                self.live_refused(key, when, Refusal::NotAllowed(words.into()));
            }
            return;
        }
        if let Some(watch) = &mut self.live.watch
            && (watch.key.as_str(), watch.when) == (key, when)
            && watch.refusal.is_none()
        {
            watch.place = place;
            watch.panel = None;
            watch.show();
            self.live_sound();
            if place == Place::Full {
                self.screen = Screen::Live;
                self.live_list();
            }
            return;
        }
        if place != Place::Preview {
            self.stop_film();
            self.end_disc(false);
        }
        self.live_release();
        let settled = self.here.get(HERE, "tvSettled").and_then(serde_json::Value::as_i64);
        // From away it starts at 720 lines, whatever this device settled on at home.
        let away = self.api.as_ref().is_some_and(|api| witty_player::way::most(api.server()).is_some());
        let settled = if away { Some(settled.unwrap_or(720).min(720)) } else { settled };
        let wish = self.here.get(HERE, "tvHeight").and_then(serde_json::Value::as_i64);
        let mut watch = Watch::new(key, when, place, wish.map_or(Wish::Auto, Wish::Height), settled);
        watch.controls_until = None;
        self.live.watch = Some(Box::new(watch));
        self.live.timed = 0;
        let stays = self.live_banner_seconds();
        if let Some(watch) = &mut self.live.watch {
            watch.banner(stays);
        }
        if place == Place::Full {
            self.screen = Screen::Live;
            self.here.set(self.folder.as_deref(), HERE, "tvLast", key.into());
            self.live_list();
            self.live_recordings();
        }
        if std::mem::take(&mut self.live.zapping) {
            if let Some(watch) = &mut self.live.watch {
                watch.tune_at = Some(Instant::now() + ZAPPED);
                watch.next_tick = Instant::now() + ZAPPED;
            }
        } else {
            self.live_tune();
        }
    }

    /// The page that says why a channel can't be watched, with nothing asked of the server.
    fn live_refused(&mut self, key: &str, when: When, refusal: Refusal) {
        self.live_release();
        let mut watch = Watch::new(key, when, Place::Full, Wish::Auto, None);
        watch.refusal = Some(refusal);
        self.live.watch = Some(Box::new(watch));
        self.screen = Screen::Live;
        self.live_list();
    }

    /// Asks the server for the channel's stream.
    fn live_tune(&mut self) {
        let Some(api) = self.api.clone() else { return };
        self.live.serial += 1;
        let serial = self.live.serial;
        let Some(watch) = &mut self.live.watch else { return };
        (watch.serial, watch.asked, watch.refusal, watch.started) = (serial, Some(Instant::now()), None, false);
        watch.tune_at = None;
        watch.next_tick = Instant::now();
        let (key, when, choice, viewer) =
            (watch.key.clone(), watch.when, watch.choice.clone(), self.live.viewer.clone());
        if let Some(player) = &mut self.player {
            player.stop();
        }
        self.work.start(move || {
            let tuned = api.tv_tune(&key, when, &viewer, &choice).map(Box::new);
            Done::Live(Box::new(Arrived::Tuned(serial, tuned)))
        });
    }

    /// Tunes to the same channel again, going on from where the picture is when that isn't live.
    fn live_again(&mut self) {
        let Some(watch) = &mut self.live.watch else { return };
        let at = watch.at();
        watch.wanted = None;
        if let When::Past { from, to } = watch.when {
            // A channel of the library starts anywhere; a kept programme starts at its start.
            if watch.key.starts_with("lib-") {
                watch.when = When::Past { from: (at as i64).max(from), to };
            } else {
                watch.wanted = Some(at);
            }
        } else if watch.started && watch.late() > EDGE {
            watch.wanted = Some(at);
        }
        (watch.lag, watch.window) = (None, None);
        self.live_tune();
    }

    /// Tells the server that this player has left the channel, and keeps which it was.
    fn live_release(&mut self) {
        let Some(watch) = self.live.watch.take() else { return };
        if watch.place != Place::Preview && watch.started {
            self.live.last = Some(watch.key.clone());
        }
        // A film that took the engine keeps it.
        if self.film.is_none()
            && self.disc.is_none()
            && let Some(player) = &mut self.player
        {
            player.stop();
        }
        self.live_left(&watch);
    }

    fn live_left(&self, watch: &Watch) {
        if watch.tuned.is_none() && watch.asked.is_none() {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        let (key, when, choice, viewer) =
            (watch.key.clone(), watch.when, watch.choice.clone(), self.live.viewer.clone());
        self.work.start(move || {
            api.tv_leave(&key, when, &viewer, &choice);
            Done::Saved
        });
    }

    /// Stops the channel, wherever it plays.
    pub(super) fn live_stop(&mut self) {
        self.live_release();
        self.live.typed.clear();
        self.live.typed_at = None;
        if matches!(self.screen, Screen::Live) {
            self.settle();
        }
    }

    /// The app is closing: the server hears of it now or never.
    pub(super) fn live_closing(&mut self) {
        let Some(watch) = self.live.watch.take() else { return };
        if let Some(player) = &mut self.player {
            player.stop();
        }
        if let Some(api) = &self.api {
            api.tv_leave(&watch.key, watch.when, &self.live.viewer, &watch.choice);
        }
    }

    /// Back from the channel's screen: what is over the picture closes first. Then it goes on in the guide's box, or in
    /// the corner where that was chosen, or stops.
    pub(super) fn live_back(&mut self) {
        if self.live.card.is_some() {
            return self.live_dismiss();
        }
        self.live.typed.clear();
        // With a remote, Back over a playing picture first takes the controls away.
        if self.tv
            && matches!(self.screen, Screen::Live)
            && let Some(watch) = &mut self.live.watch
            && watch.panel.is_none()
            && watch.started
            && watch.refusal.is_none()
            && watch.status.state != State::Paused
            && watch.controls()
        {
            watch.controls_until = None;
            self.waker.wake();
            return;
        }
        // On a television of the host's own the channel simply goes on.
        let own = self.host.casting;
        let corner = (own || self.viewing.corner_on_back && !self.tv) && !self.trail.is_empty();
        let previews = !own && self.top_page().is_some_and(|page| page.grid_preview().is_some());
        let Some(watch) = &mut self.live.watch else { return self.settle() };
        if let Some(panel) = watch.panel.take() {
            if matches!(panel, Panel::Audio | Panel::Subtitles | Panel::Quality) {
                watch.panel = Some(Panel::Settings);
            }
            (watch.scrolled, watch.fresh) = (None, true);
            watch.show();
            self.live.picking = false;
            return;
        }
        // The guide shows the channel that was watched, in its middle.
        let row = self.routes.player(MODULE, &watch.key);
        self.live.land = row.map(|channel| Land { channel, at: seconds() as i64, from: None });
        self.live.over = None;
        if watch.refusal.is_none() && previews && watch.when == When::Now {
            watch.place = Place::Preview;
            self.settle();
            self.live_sound();
        } else if watch.refusal.is_none() && corner {
            watch.place = Place::Corner;
            self.settle();
        } else {
            let on = watch.refusal.is_none() && watch.when == When::Now;
            let guide = self.routes.address(MODULE, Role::Home);
            let there = self.top_page().is_some_and(|page| page.grid().is_some());
            match guide.filter(|_| !there) {
                Some(guide) => {
                    if let Some(watch) = self.live.watch.as_mut().filter(|_| on) {
                        watch.place = Place::Preview;
                        self.live.to_guide = Some(Instant::now());
                    } else {
                        self.live_stop();
                    }
                    self.go(&guide);
                    self.live_sound();
                }
                None => self.live_stop(),
            }
        }
        self.waker.wake();
    }

    /// A channel is on, wherever its picture is.
    pub(super) fn live_plays(&self) -> bool {
        self.live.watch.as_ref().is_some_and(|watch| watch.refusal.is_none())
    }

    /// The channel that is watched, on its screen or in the corner, for the system's sake.
    fn live_watched(&self) -> Option<&Watch> {
        let watched = |watch: &&Watch| watch.place != Place::Preview && watch.refusal.is_none() && !self.live.away;
        self.live.watch.as_deref().filter(watched)
    }

    /// The same, as the system's card says it, with whether it is on its own screen and what names it. A broadcast has
    /// no length or place of its own to show or seek in; next and previous are the channels either side.
    pub(super) fn live_on_card(&self) -> Option<(Now, bool, String)> {
        let watch = self.live_watched()?;
        let channel = self.live.channel(&watch.key);
        let (number, name) = channel
            .map(|one| (one.number.as_str(), one.name.as_str()))
            .or_else(|| watch.tuned.as_ref().map(|one| (one.number.as_str(), one.name.as_str())))
            .unwrap_or_default();
        let now = Now {
            title: draw::named(number, name),
            line: watch.programme(channel).map(|programme| programme.title.clone()).unwrap_or_default(),
            playing: watch.status.state == State::Playing,
            description: watch.programme(channel).map(|programme| programme.desc.clone()).unwrap_or_default(),
            speed: 1.0,
            next: true,
            previous: true,
            film: true,
            live: true,
            ..Now::default()
        };
        let full = watch.place == Place::Full && matches!(self.screen, Screen::Live);
        Some((now, full, format!("live/{}", watch.key)))
    }

    pub(super) fn live_state(&self) -> Option<State> {
        self.live_watched().map(|watch| watch.status.state)
    }

    /// Pauses or goes on. Unlike two presses of the button, this never jumps to what is on now.
    pub(super) fn live_pause_or_play(&mut self) {
        self.live.paused = None;
        self.live_pause();
    }

    /// What the system's own media controls asked for, when it is a channel that plays.
    pub(super) fn live_heard(&mut self, heard: &Heard) -> bool {
        let Some(watch) = self.live.watch.as_ref().filter(|watch| watch.place != Place::Preview) else { return false };
        let (paused, at) = (watch.status.state == State::Paused, watch.at());
        match heard {
            // A call or an alarm: held, and it goes on only if it was playing.
            Heard::Interrupted(true) => {
                self.own.interrupted = !paused;
                if !paused {
                    self.live_pause();
                }
            }
            Heard::Interrupted(false) => {
                if std::mem::take(&mut self.own.interrupted) && paused {
                    self.live_pause();
                }
            }
            Heard::PlayPause => self.live_pause(),
            // There is no place in a broadcast that the system was told of.
            Heard::Seek(_) => {}
            Heard::Play if paused => self.live_pause(),
            Heard::Pause if !paused => self.live_pause(),
            Heard::Play | Heard::Pause => {}
            Heard::Stop => self.live_stop(),
            Heard::Next => self.live_zap(1),
            Heard::Previous => self.live_zap(-1),
            Heard::Step(by) => self.live_seek(at + by),
            Heard::Back => self.live_seek(at - SKIP),
            Heard::On => self.live_seek(at + SKIP_ON),
            _ => return false,
        }
        true
    }

    fn live_player_muted(&self) -> bool {
        let still = self.live.watch.as_ref().is_some_and(|watch| watch.still.silenced());
        let quiet = self.live.place() == Some(Place::Preview)
            && self.page().and_then(witty_page::Page::grid_preview).is_none_or(|preview| preview.muted);
        self.muted || self.live.hushed || still || quiet
    }

    pub(super) fn live_sound(&mut self) {
        let muted = self.live_player_muted();
        if let Some(player) = &mut self.player {
            player.mute(muted);
        }
    }

    fn live_say(&mut self, words: impl Into<String>, bad: bool) {
        self.toast = Some((words.into(), bad, Instant::now() + TOAST));
    }

    // ---- What comes back -----------------------------------------------------------------------------------------

    pub(super) fn live_arrived(&mut self, arrived: Arrived, ask: &mut Ask) {
        match arrived {
            Arrived::Allowed(allowed) => self.live_ruled(allowed),
            Arrived::Tuned(serial, result) => self.live_tuned(serial, result),
            Arrived::Channels(chosen, result) => {
                // Not over a set picked here while the answer was on its way.
                if let Some((_, chosen)) = chosen.filter(|(before, _)| *before == self.live_set()) {
                    self.here.set(self.folder.as_deref(), HERE, "tvSet", chosen.into());
                }
                self.live.listing = false;
                self.live.listed = Some(Instant::now());
                match result {
                    Ok(guide) => {
                        let allowed = self.live.allowed.unwrap_or_default();
                        self.live.channels = guide.channels;
                        self.live.channels.retain(|channel| allowed.channel(&channel.key));
                        self.live.list_problem = None;
                    }
                    Err(problem) => self.live.list_problem = Some(problem),
                }
                self.live_first();
            }
            Arrived::Number(typed, result) => {
                let allowed = self.live.allowed.unwrap_or_default();
                let found = result.map(|guide| {
                    let mut channels = guide.channels;
                    channels.retain(|channel| allowed.channel(&channel.key));
                    dialled(&channels, &typed).map(|channel| channel.key.clone())
                });
                match found {
                    Ok(Some(key)) => self.live_watch(&key, When::Now, Place::Full),
                    Ok(None) => self.live_say(format!("No channel {typed}"), true),
                    Err(problem) => self.live_say(problem, true),
                }
            }
            Arrived::Sets(sets) => self.live.sets = sets.into_iter().map(|set| (set.id, set.name)).collect(),
            Arrived::Quality(serial, choice, true) => {
                if let Some(watch) = self.live.watch.as_mut().filter(|watch| watch.serial == serial) {
                    watch.choice = choice;
                }
            }
            Arrived::Quality(serial, choice, false) => {
                if self.live.watch.as_ref().is_some_and(|watch| watch.serial == serial) {
                    // Under another choice it is another stream, so the one there is, is left.
                    if let Some(watch) = &self.live.watch {
                        self.live_left(watch);
                    }
                    if let Some(watch) = &mut self.live.watch {
                        watch.choice = choice;
                    }
                    self.live_again();
                }
            }
            Arrived::Timeline(serial, timeline) => {
                if let Some(tuned) = self
                    .live
                    .watch
                    .as_mut()
                    .filter(|watch| watch.serial == serial)
                    .and_then(|watch| watch.tuned.as_mut())
                    && timeline.is_some()
                {
                    tuned.timeline = timeline;
                }
            }
            Arrived::Recordings(mut recordings) => {
                trim(self.live.allowed.unwrap_or_default(), &mut Vec::new(), &mut recordings);
                self.live.recordings = recordings;
            }
            Arrived::Reminders(mut reminders) => {
                trim(self.live.allowed.unwrap_or_default(), &mut reminders, &mut Vec::new());
                self.live.reminders = reminders;
            }
            Arrived::Own(own) => self.live.own = own,
            Arrived::Said(words, bad) => {
                if !words.is_empty() {
                    ask.announce(words.clone());
                    self.live_say(words, bad);
                }
                self.live_recordings();
                self.live_reminders();
                self.live.listed = None;
                if matches!(self.screen, Screen::Live) {
                    self.live_list();
                }
                self.page_again();
            }
        }
        ask.refresh();
        self.waker.wake();
    }

    fn live_tuned(&mut self, serial: u64, result: Result<Box<Tuned>, Refusal>) {
        let muted = self.live_player_muted();
        let Some(watch) = self.live.watch.as_mut().filter(|watch| watch.serial == serial) else { return };
        let tuned = match result {
            Ok(tuned) => tuned,
            Err(refusal) => {
                (watch.refusal, watch.asked) = (Some(refusal), None);
                return;
            }
        };
        let url = tuned.stream_url.clone();
        let wanted = watch.wanted;
        let asked = watch.asked;
        watch.take(*tuned);
        // Still on its way until the picture is there.
        watch.asked = asked;
        let start = match (watch.when, wanted) {
            (When::Now, Some(at)) => LiveStart::At(at),
            (When::Now, None) => LiveStart::Edge,
            (When::Past { .. }, _) => LiveStart::Oldest,
        };
        let opened = match &mut self.player {
            Some(player) => {
                super::signs_in(player.as_mut(), self.api.as_ref());
                player.open_live(&url, start).map(|()| {
                    player.mute(muted);
                    player.play();
                })
            }
            None => Err(self.no_player.clone()),
        };
        if let Err(problem) = opened {
            log::warn!("A channel didn't open: {problem}");
            watch.refusal = Some(Refusal::Unreachable("This channel can't be played right now.".into()));
        }
    }

    // ---- Lists ---------------------------------------------------------------------------------------------------

    /// The set of channels that Channel up and down go through.
    fn live_set(&self) -> String {
        self.here.get(HERE, "tvSet").and_then(serde_json::Value::as_str).unwrap_or_default().to_owned()
    }

    /// Asks for the channels, when those there are have grown old.
    fn live_list(&mut self) {
        if self.live.listing || self.live.listed.is_some_and(|at| at.elapsed() < LISTED) {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        self.live.listing = true;
        let (set, from) = (self.live_set(), seconds() as i64);
        let sets = self.live.sets.is_empty();
        let ask = !std::mem::replace(&mut self.live.set_asked, true);
        self.work.start(move || {
            let chosen = ask.then(|| api.tv_guide_set()).flatten().map(|chosen| (set.clone(), chosen));
            let set = chosen.as_ref().map_or(&set, |(_, chosen)| chosen);
            let guide = api.tv_channels(set, from - 1800, from + AHEAD);
            Done::Live(Box::new(Arrived::Channels(chosen, guide)))
        });
        if sets && let Some(api) = self.api.clone() {
            self.work.start(move || Done::Live(Box::new(Arrived::Sets(api.tv_sets().unwrap_or_default()))));
        }
    }

    fn live_recordings(&mut self) {
        let Some(api) = self.api.clone().filter(|_| self.live.allowed.is_some_and(|allowed| allowed.record)) else {
            return;
        };
        self.work.start(move || match api.tv_recordings() {
            Ok(recordings) => Done::Live(Box::new(Arrived::Recordings(recordings))),
            Err(_) => Done::Saved,
        });
    }

    fn live_reminders(&mut self) {
        let Some(api) = self.api.clone() else { return };
        self.live.reminded = Some(Instant::now());
        self.work.start(move || match api.tv_reminders() {
            Ok(reminders) => Done::Live(Box::new(Arrived::Reminders(reminders))),
            Err(_) => Done::Saved,
        });
    }

    /// Sends one of the module's commands, and says what came of it.
    fn live_command(&mut self, op: &'static str, item: String, params: serde_json::Value) {
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || {
            let (words, bad) = api.tv_command(op, &item, params);
            Done::Live(Box::new(Arrived::Said(words, bad)))
        });
    }

    /// The guide's buttons act on the channel that is highlighted. With none, this says so: the server would only
    /// answer that the channel is missing.
    pub(super) fn live_unpicked(&mut self, op: &str, item: &str, ask: &mut Ask) -> bool {
        let unpicked = op == "wittytv:guide.favourite" && item.is_empty();
        if unpicked {
            let words = "Highlight a channel first.";
            ask.announce(words.to_owned());
            self.live_say(words.to_owned(), true);
            ask.refresh();
        }
        unpicked
    }

    /// A page's own command is on its way: one that chooses the channels chooses them for the player as well.
    pub(super) fn live_commanded(&mut self, op: &str, item: &str) {
        if op == "wittytv:guide.choose" {
            self.here.set(self.folder.as_deref(), HERE, "tvSet", item.into());
            self.live.listed = None;
        } else if op.starts_with("wittytv:") {
            (self.live.listed, self.live.reminded) = (None, None);
        }
    }

    fn live_choose_set(&mut self, id: &str) {
        self.live_commanded("wittytv:guide.choose", id);
        self.live.channels.clear();
        let id = if id.is_empty() { "all".to_owned() } else { id.to_owned() };
        self.live_command("guide.choose", id, json!({}));
        self.live_list();
    }

    /// The next set, or the one before it, round the ends.
    fn live_next_set(&mut self, by: i64) {
        let now = self.live_set();
        let sets = &self.live.sets;
        if sets.is_empty() {
            self.live.listed = None;
            return self.live_list();
        }
        let at = sets.iter().position(|(id, _)| *id == now || (now.is_empty() && id == "all")).unwrap_or(0) as i64;
        let (id, name) = sets[(at + by).rem_euclid(sets.len() as i64) as usize].clone();
        self.live_say(name, false);
        self.live_choose_set(&id);
    }

    // ---- Doing things to the channel -----------------------------------------------------------------------------

    fn live_zap(&mut self, by: i64) {
        let Some(watch) = &self.live.watch else { return };
        let next = if self.live_favourites_only() {
            let kept: Vec<_> = self.live.channels.iter().filter(|channel| channel.favourite).cloned().collect();
            beside(&kept, &watch.key, by).map(|channel| channel.key.clone())
        } else {
            beside(&self.live.channels, &watch.key, by).map(|channel| channel.key.clone())
        };
        match next {
            Some(key) => {
                self.live.zapping = true;
                self.live_watch(&key, When::Now, Place::Full);
                self.live.zapping = false;
            }
            None => {
                let words = self.live.list_problem.clone().unwrap_or_else(|| {
                    if self.live.listing {
                        "The channels are on their way.".into()
                    } else {
                        "There is no other channel.".into()
                    }
                });
                self.live.listed = None;
                self.live_list();
                self.live_say(words, false);
            }
        }
    }

    fn live_favourites_only(&self) -> bool {
        self.here.get(HERE, "tvFavourites").and_then(serde_json::Value::as_bool).unwrap_or_default()
    }

    /// How long the banner stays: this device's choice, else the person's of the module.
    fn live_banner_seconds(&self) -> i64 {
        let own = || {
            let kept = self.live.own.get("tvBannerSeconds")?;
            kept.as_i64().or_else(|| kept.as_str()?.parse().ok())
        };
        self.here.get(HERE, "tvBanner").and_then(serde_json::Value::as_i64).or_else(own).unwrap_or(BANNERS[0])
    }

    /// The channels watched lately, newest first.
    fn live_recent(&self) -> Vec<String> {
        let kept = self.here.get(HERE, "tvRecent").and_then(serde_json::Value::as_array);
        kept.into_iter().flatten().filter_map(|key| key.as_str().map(str::to_owned)).collect()
    }

    fn live_remember(&mut self, key: &str) {
        let mut recent = self.live_recent();
        recent.retain(|one| one != key);
        recent.insert(0, key.to_owned());
        recent.truncate(RECENTS);
        self.here.set(self.folder.as_deref(), HERE, "tvRecent", recent.into());
    }

    /// Those of them there are to go to now.
    fn live_lately(&self) -> Vec<&crate::livetv::Channel> {
        let now = self.live.watch.as_ref().map(|watch| watch.key.as_str());
        let recent = self.live_recent();
        recent.iter().filter(|key| Some(key.as_str()) != now).filter_map(|key| self.live.channel(key)).collect()
    }

    /// The controls, with the focus on the first of them.
    fn live_options(&mut self, ask: &mut Ask) {
        let Some(watch) = &mut self.live.watch else { return };
        (watch.panel, watch.banner_until) = (None, None);
        watch.show();
        ask.focus(NodeId::of(if watch.started { draw::PLAY } else { draw::CHANNELS }));
    }

    /// The wheel over the picture changes the channel.
    pub(super) fn live_wheeled(&mut self, dy: f32) -> bool {
        let open = self.live.watch.as_ref().is_some_and(|watch| watch.panel.is_none());
        if !open || !matches!(self.screen, Screen::Live) {
            return false;
        }
        self.live.rolled += dy;
        let soon = self.live.rolled_at.is_some_and(|at| at.elapsed() < Duration::from_millis(150));
        if self.live.rolled.abs() >= WHEEL && !soon {
            let by = if self.live.rolled < 0.0 { 1 } else { -1 };
            (self.live.rolled, self.live.rolled_at) = (0.0, Some(Instant::now()));
            self.live_zap(by);
            self.waker.wake();
        }
        true
    }

    /// A finger up or down the picture changes the channel, once for each touch.
    pub(super) fn live_drag(&mut self, dx: f32, dy: f32) -> bool {
        let open = self.live.watch.as_ref().is_some_and(|watch| watch.panel.is_none());
        if !open || !matches!(self.screen, Screen::Live) || dy.abs() <= dx.abs() {
            return false;
        }
        self.live.rolled += dy;
        if !self.live.swiped && self.live.rolled.abs() >= SWIPE {
            self.live.swiped = true;
            self.live_zap(if self.live.rolled < 0.0 { 1 } else { -1 });
            self.waker.wake();
        }
        true
    }

    /// A new touch or click starts the count again.
    pub(super) fn live_touched(&mut self) {
        (self.live.rolled, self.live.swiped) = (0.0, false);
    }

    /// OK held down on the picture asks what can be done with it.
    pub(super) fn live_offers(&self, id: NodeId) -> bool {
        matches!(self.screen, Screen::Live)
            && id == NodeId::of("picture")
            && self.live.watch.as_ref().is_some_and(|watch| watch.panel.is_none() && watch.refusal.is_none())
    }

    /// A press on a programme of the guide that is on now plays it. Its details are behind Info and a long press.
    pub(super) fn live_press_plays(&mut self) -> bool {
        if !matches!(self.screen, Screen::Page) {
            return false;
        }
        let now = seconds() as i64;
        let on = self.live_slot().filter(|slot| slot.start <= now && now < slot.end).and_then(|slot| slot.live);
        on.map(|live| self.go(&live)).is_some()
    }

    fn live_last(&self) -> Option<String> {
        let now = self.live.watch.as_ref().map(|watch| watch.key.as_str());
        self.live.last.clone().filter(|last| Some(last.as_str()) != now)
    }

    fn live_pause(&mut self) {
        let now = Instant::now();
        let twice = self.live.paused.replace(now).is_some_and(|last| now.duration_since(last) < TWICE);
        let Some(watch) = &mut self.live.watch else { return };
        if twice && (watch.behind().is_some() || watch.when.past()) {
            return self.live_now();
        }
        let Some(player) = self.player.as_mut().filter(|_| watch.started) else { return };
        if watch.status.state == State::Paused {
            player.play();
            watch.paused_at = None;
        } else {
            player.pause();
            watch.paused_at = Some(now);
        }
        watch.show();
        watch.next_tick = now;
    }

    /// Goes to a moment of the schedule: in what is kept, or by asking for the channel from there.
    fn live_seek(&mut self, to: f64) {
        let Some(watch) = &mut self.live.watch else { return };
        if !watch.started {
            return;
        }
        watch.show();
        let Some((start, end)) = watch.kept() else { return };
        if watch.when.past() && to >= watch.server_now() - EDGE {
            return self.live_now();
        }
        if to >= start - 1.0 {
            let to = watch.stream(to.clamp(start, end));
            if let Some(player) = &mut self.player {
                player.seek(to);
            }
            watch.next_tick = Instant::now();
            return;
        }
        let library = watch.key.starts_with("lib-");
        let programme = watch.programme(self.live.channels.iter().find(|channel| channel.key == watch.key)).cloned();
        let earliest = watch.timeline().map(|timeline| timeline.earliest).filter(|earliest| *earliest > 0);
        let key = watch.key.clone();
        match programme {
            Some(_) if library && watch.starts_over() => {
                let from = (to as i64).max(earliest.unwrap_or(0));
                self.live_past(&key, When::Past { from, to: None }, None);
            }
            Some(programme) if watch.starts_over() => {
                let when = When::Past { from: programme.start, to: Some(programme.end) };
                self.live_past(&key, when, Some(to.max(programme.start as f64)));
            }
            _ => {
                let to = watch.stream(start);
                if let Some(player) = &mut self.player {
                    player.seek(to);
                }
                self.live_say("This is as far back as the channel is kept.", false);
            }
        }
    }

    fn live_past(&mut self, key: &str, when: When, wanted: Option<f64>) {
        let place = self.live.place().unwrap_or(Place::Full);
        self.live_watch(key, when, place);
        if let Some(watch) = &mut self.live.watch {
            watch.wanted = wanted;
            watch.show();
        }
    }

    fn live_over(&mut self) {
        let Some(watch) = &self.live.watch else { return };
        if let Some(now) = watch.programme(self.live.channel(&watch.key)) {
            self.live_seek(now.start as f64);
        }
    }

    /// Back to what is on now.
    fn live_now(&mut self) {
        let Some(watch) = &mut self.live.watch else { return };
        if watch.when.past() || watch.refusal.is_some() {
            let (key, place) = (watch.key.clone(), watch.place);
            return self.live_watch(&key, When::Now, place);
        }
        if let (Some(player), Some(window)) = (&mut self.player, watch.window) {
            player.seek(window.end);
            player.play();
        }
        watch.show();
        watch.next_tick = Instant::now();
    }

    fn live_quality(&mut self, choice: String) {
        let Some(api) = self.api.clone() else { return };
        let Some(watch) = self.live.watch.as_ref().filter(|watch| watch.choice != choice && watch.tuned.is_some())
        else {
            return;
        };
        let (key, from, viewer, serial) =
            (watch.key.clone(), watch.choice.clone(), self.live.viewer.clone(), watch.serial);
        if watch.place == Place::Full {
            let words = guard::height(&choice).map_or("The best picture".to_owned(), |height| format!("{height}p"));
            self.live_say(format!("Picture: {words}"), false);
        }
        self.work.start(move || {
            let changed = api.tv_quality(&key, &viewer, &from, &choice);
            Done::Live(Box::new(Arrived::Quality(serial, choice, changed)))
        });
    }

    /// Opens a panel over the picture, or closes it when it is open.
    fn live_panel(&mut self, panel: Panel, ask: &mut Ask) {
        if matches!(panel, Panel::Mini | Panel::Recent) {
            self.live_list();
        }
        if panel == Panel::Channels {
            self.live.picking = false;
            self.live.find.clear();
            // The set may have been chosen elsewhere since.
            (self.live.set_asked, self.live.listed) = (false, None);
            self.live_list();
        }
        let Some(watch) = &mut self.live.watch else { return };
        watch.panel = if watch.panel == Some(panel) { None } else { Some(panel) };
        (watch.scrolled, watch.fresh) = (None, true);
        watch.show();
        if let Some(first) = self.live_focus() {
            ask.focus(first);
        }
    }

    /// Where focus starts on what is over the picture now.
    fn live_focus(&self) -> Option<NodeId> {
        let watch = self.live.watch.as_ref()?;
        match watch.panel {
            Some(Panel::Channels) if !self.live.picking => Some(NodeId::of(&format!("live/channel/{}", watch.key))),
            Some(Panel::Mini) => Some(NodeId::of(&format!("live/mini-guide/{}", watch.key))),
            Some(Panel::Recent) => {
                let first = self.live_lately().first().map(|one| draw::row_key(&one.key));
                Some(NodeId::of(first.as_deref().unwrap_or(draw::CLOSE)))
            }
            // The first of what can be done, which only the scene knows.
            Some(Panel::Info) => None,
            Some(_) => {
                let rows = self.live_rows();
                let at = rows.iter().position(|row| row.chosen).or_else(|| rows.iter().position(|row| row.works))?;
                screens::choose_name(at).map(NodeId::of)
            }
            // What opened the panel that closed, as when it is closed by Back.
            None => watch.controls().then(|| self.sheet_from.unwrap_or(NodeId::of(draw::PLAY))),
        }
    }

    fn live_dial(&mut self, key: char) -> bool {
        if !dial(&mut self.live.typed, key) {
            return false;
        }
        self.live.typed_at = Some(Instant::now());
        true
    }

    /// The number that was typed is whole: goes to its channel, or shows it in the guide.
    fn live_dialled(&mut self) {
        let typed = std::mem::take(&mut self.live.typed);
        self.live.typed_at = None;
        if matches!(self.screen, Screen::Page) {
            let params = json!({"number": typed}).to_string();
            return self.command(("wittytv:guide.go", "", ""), (&params, ""));
        }
        if let Some(key) = dialled(&self.live.channels, &typed).map(|channel| channel.key.clone()) {
            return self.live_watch(&key, When::Now, Place::Full);
        }
        let Some(api) = self.api.clone() else { return };
        let now = seconds() as i64;
        self.work.start(move || {
            let every = api.tv_channels("all", now, now + 1);
            Done::Live(Box::new(Arrived::Number(typed, every)))
        });
    }

    /// The lines of the panel that is open, when it is a list of choices.
    fn live_rows(&self) -> Vec<Row> {
        let Some(watch) = &self.live.watch else { return Vec::new() };
        let link = |label: &str, detail: String| Row {
            label: label.to_owned(),
            chosen: false,
            works: true,
            look: Look::Link,
            detail: Some(detail).filter(|detail| !detail.is_empty()),
            picture: None,
        };
        let pick = |label: String, chosen: bool| Row {
            label,
            chosen,
            works: true,
            look: Look::Radio,
            detail: None,
            picture: None,
        };
        let switch = |label: &str, on: bool| Row {
            label: label.to_owned(),
            chosen: on,
            works: true,
            look: Look::Switch,
            detail: None,
            picture: None,
        };
        let minutes = |minutes: i64| if minutes == 0 { "None".to_owned() } else { format!("{minutes} min") };
        match watch.panel {
            Some(Panel::Channels) if self.live.picking => {
                let now = self.live_set();
                let chosen = |id: &str| id == now || (now.is_empty() && id == "all");
                self.live.sets.iter().map(|(id, name)| pick(name.clone(), chosen(id))).collect()
            }
            Some(Panel::Record) => {
                let options = self.live.options;
                if let Some(recording) = self.live.recording() {
                    let words = if recording.status == "recording" { "Stop recording" } else { "Cancel recording" };
                    let mut rows = vec![link(words, String::new()), link("All recordings", String::new())];
                    if recording.conflict {
                        rows.push(Row {
                            label: "No tuner will be free when this starts.".into(),
                            chosen: false,
                            works: false,
                            look: Look::Text,
                            detail: None,
                            picture: None,
                        });
                    }
                    return rows;
                }
                let keep = if options.keep == 0 { "All".to_owned() } else { format!("The newest {}", options.keep) };
                vec![
                    link("Record this", String::new()),
                    link("Record every airing", String::new()),
                    link("Start early", minutes(options.early)),
                    link("End late", minutes(options.late)),
                    link("Recordings to keep", keep),
                    switch("New episodes only", options.new_only),
                    switch("Any channel, not only this one", options.any_channel),
                ]
            }
            Some(Panel::Settings) => {
                let named = |kind| {
                    let chosen = self.live_tracks(kind).into_iter().find(|choice| choice.chosen);
                    chosen.map_or("Off".to_owned(), |choice| choice.label)
                };
                let mut rows = vec![
                    link("Audio", named(Kind::Audio)),
                    link("Subtitles", named(Kind::Subtitles)),
                    link("Quality", self.live_wish(watch)),
                    link(
                        "Channel banner",
                        match self.live_banner_seconds() {
                            0 => "Until dismissed".to_owned(),
                            seconds => format!("{seconds} s"),
                        },
                    ),
                    switch("Favorite channels only", self.live_favourites_only()),
                ];
                let on = |key| match key {
                    draw::FAVOURITE => self.live.channel(&watch.key).is_some_and(|channel| channel.favourite),
                    _ => self.live.hushed,
                };
                rows.extend(self.live_rest().into_iter().map(|(key, words)| match key {
                    draw::FAVOURITE | draw::MUTE => switch(words, on(key)),
                    _ => link(words, String::new()),
                }));
                rows
            }
            Some(Panel::Audio) => {
                let mut rows = vec![pick("Automatic".into(), self.live_kept(Kind::Audio).is_none())];
                let own = self.live_kept(Kind::Audio).is_some();
                rows.extend(self.live_tracks(Kind::Audio).into_iter().map(|one| pick(one.label, own && one.chosen)));
                rows
            }
            Some(Panel::Subtitles) => {
                let list = self.live_tracks(Kind::Subtitles);
                let mut rows = vec![pick("Off".into(), !list.iter().any(|one| one.chosen))];
                rows.extend(list.into_iter().map(|one| pick(one.label, one.chosen)));
                rows
            }
            Some(Panel::Quality) => Wish::ALL.into_iter().map(|wish| pick(wish.words(), wish == watch.wish)).collect(),
            Some(Panel::Channels | Panel::Mini | Panel::Info | Panel::Recent) | None => Vec::new(),
        }
    }

    /// What the controls of a small window or a television have no room for, at the end of the Settings panel.
    fn live_rest(&self) -> Vec<(&'static str, &'static str)> {
        if !self.viewport.as_ref().is_some_and(draw::tight) {
            return Vec::new();
        }
        let known = self.live.watch.as_ref().is_some_and(|watch| self.live.channel(&watch.key).is_some());
        [
            (draw::FAVOURITE, "This channel is a favorite", known),
            (draw::MUTE, "Sound off", true),
            (draw::RECENT, "Recent channels", true),
            (draw::LAST, "Last channel", self.live_last().is_some()),
        ]
        .into_iter()
        .filter(|(.., there)| *there)
        .map(|(key, words, _)| (key, words))
        .collect()
    }

    fn live_wish(&self, watch: &Watch) -> String {
        match (watch.wish, guard::height(&watch.choice)) {
            (Wish::Auto, Some(height)) => format!("Automatic ({height}p)"),
            (wish, _) => wish.words(),
        }
    }

    fn live_picked(&mut self, at: usize, ask: &mut Ask) {
        let Some(panel) = self.live.watch.as_ref().and_then(|watch| watch.panel) else { return };
        match panel {
            Panel::Channels if self.live.picking => {
                if let Some((id, _)) = self.live.sets.get(at).cloned() {
                    self.live_choose_set(&id);
                }
                self.live.picking = false;
                if let Some(watch) = &mut self.live.watch {
                    (watch.scrolled, watch.fresh) = (None, true);
                }
                ask.focus(NodeId::of(draw::SET));
            }
            Panel::Record => self.live_record(at, ask),
            Panel::Settings => {
                let next = [Panel::Audio, Panel::Subtitles, Panel::Quality].get(at);
                if let Some(next) = next {
                    self.live_panel(*next, ask);
                } else if at == 3 {
                    let now = self.live_banner_seconds();
                    let next = watch::next_of(&BANNERS, now);
                    self.here.set(self.folder.as_deref(), HERE, "tvBanner", next.into());
                } else if at == 4 {
                    let on = !self.live_favourites_only();
                    self.here.set(self.folder.as_deref(), HERE, "tvFavourites", on.into());
                } else if let Some((key, _)) = at.checked_sub(5).and_then(|at| self.live_rest().get(at).copied()) {
                    self.live_act(key, ask);
                }
            }
            Panel::Audio => {
                let list = self.live_tracks(Kind::Audio);
                let picked = at.checked_sub(1).and_then(|at| list.get(at));
                self.live_keep(Kind::Audio, picked.and_then(|one| one.language.clone()));
                match picked.and_then(|one| one.id) {
                    Some(id) => self.live_select(Kind::Audio, Some(id)),
                    None => self.live_apply(),
                }
            }
            Panel::Subtitles => {
                let list = self.live_tracks(Kind::Subtitles);
                let picked = at.checked_sub(1).and_then(|at| list.get(at));
                self.live_keep(Kind::Subtitles, picked.and_then(|one| one.language.clone()));
                self.live_select(Kind::Subtitles, picked.and_then(|one| one.id));
            }
            Panel::Quality => {
                let Some(wish) = Wish::ALL.get(at).copied() else { return };
                let Some(watch) = &mut self.live.watch else { return };
                watch.wish = wish;
                let (choice, kept) = match wish {
                    Wish::Auto => (watch.auto.choice(), serde_json::Value::Null),
                    Wish::Height(height) => (guard::choice(height), height.into()),
                };
                self.here.set(self.folder.as_deref(), HERE, "tvHeight", kept);
                self.live_quality(choice);
            }
            Panel::Channels | Panel::Mini | Panel::Info | Panel::Recent => {}
        }
    }

    fn live_record(&mut self, at: usize, ask: &mut Ask) {
        if let Some(recording) = self.live.recording().cloned() {
            match at {
                0 => self.live_command("recording.cancel", recording.id.to_string(), json!({})),
                _ => {
                    self.live_back();
                    self.live_back();
                    // Where the server doesn't say which page that is, the guide has the way to it.
                    let to = self.routes.address(MODULE, Role::Recordings);
                    return self.go(&to.unwrap_or_else(|| "native:guide".to_owned()));
                }
            }
        } else {
            let options = &mut self.live.options;
            match at {
                2 => return options.early = watch::next_of(&PADDING, options.early),
                3 => return options.late = watch::next_of(&PADDING, options.late),
                4 => return options.keep = watch::next_of(&KEEP, options.keep),
                5 => return options.new_only = !options.new_only,
                6 => return options.any_channel = !options.any_channel,
                _ => {}
            }
            let options = *options;
            let Some(watch) = &self.live.watch else { return };
            let Some(now) = watch.programme(self.live.channel(&watch.key)) else {
                return self.live_say("Nothing is known of what is on, so it can't be recorded.", true);
            };
            let item = format!("{}@{}", watch.key, now.start);
            let params = json!({
                "what": if at == 0 { "once" } else { "series" },
                "early": options.early.to_string(),
                "late": options.late.to_string(),
                "keep": options.keep.to_string(),
                "newOnly": options.new_only,
                "anyChannel": options.any_channel,
            });
            self.live_command("record", item, params);
        }
        if let Some(watch) = &mut self.live.watch {
            watch.panel = None;
            watch.show();
        }
        ask.focus(NodeId::of(draw::RECORD));
    }

    // ---- Tracks --------------------------------------------------------------------------------------------------

    fn live_tracks(&self, kind: Kind) -> Vec<tracks::Choice> {
        self.player.as_ref().map(|player| tracks::choices(&[], &player.tracks(kind))).unwrap_or_default()
    }

    fn live_track_key(&self, kind: Kind) -> Option<String> {
        let word = if matches!(kind, Kind::Audio) { "tvAudio" } else { "tvSubtitles" };
        Some(format!("{word}/{}", self.live.watch.as_ref()?.key))
    }

    /// The language that was chosen on this channel.
    fn live_kept(&self, kind: Kind) -> Option<String> {
        self.here.get(HERE, &self.live_track_key(kind)?)?.as_str().map(str::to_owned)
    }

    fn live_keep(&mut self, kind: Kind, language: Option<String>) {
        if let Some(key) = self.live_track_key(kind) {
            self.here.set(self.folder.as_deref(), HERE, &key, language.into());
        }
    }

    fn live_select(&mut self, kind: Kind, id: Option<i64>) {
        if let Some(player) = &mut self.player {
            player.select(kind, id);
        }
    }

    /// Puts the tracks to what was chosen on this channel. Each part of a stream brings its own, so this is looked at as
    /// long as it plays.
    fn live_apply(&mut self) {
        for kind in [Kind::Audio, Kind::Subtitles] {
            let list = self.live_tracks(kind);
            if let Some(language) = self.live_kept(kind)
                && let Some(found) = tracks::speaking(&list, &language)
                && !list.iter().any(|one| {
                    one.chosen && one.language.as_deref().is_some_and(|tag| crate::languages::same(tag, &language))
                })
            {
                let id = found.id;
                self.live_select(kind, id);
            }
        }
    }

    // ---- As time passes ------------------------------------------------------------------------------------------

    pub(super) fn live_wake(&mut self, ask: &mut Ask) {
        let now = Instant::now();
        if self.api.is_none() {
            return;
        }
        self.live_settings_closed();
        // A film or a disc took the engine.
        if self.live.watch.is_some() && (self.film.is_some() || self.disc.is_some()) {
            self.live_stop();
        }
        if self.live.typed_at.is_some_and(|at| now.duration_since(at) >= DIAL) {
            self.live_dialled();
            ask.refresh();
        }
        self.live_remind(now, ask);
        self.live_guide_wake(now, ask);
        let Some(watch) = &self.live.watch else { return };
        // Another page than the one it was over: a corner stays with the pages, and nothing else plays unseen.
        if watch.place == Place::Full && matches!(self.screen, Screen::Page) {
            self.live_stop();
            return;
        }
        if let Some(player) = &self.player
            && player.waiting()
        {
            ask.redraw();
            let cues = player.cues().into_iter().filter_map(|cue| match cue {
                Cue::Words(words) => Some(words),
                Cue::Picture { .. } => None,
            });
            let words: Vec<String> = cues.collect();
            if words != watch.captions {
                ask.refresh();
                if let Some(watch) = &mut self.live.watch {
                    watch.captions = words;
                }
            }
        }
        if self.live.watch.as_ref().is_some_and(|watch| watch.tune_at.is_some_and(|at| at <= now)) {
            self.live_tune();
            ask.refresh();
        }
        if self.live.watch.as_ref().is_some_and(|watch| watch.next_tick <= now) {
            self.live_tick(now, ask);
        }
    }

    fn live_tick(&mut self, now: Instant, ask: &mut Ask) {
        let banner_for = self.live_banner_seconds();
        let mut started = None;
        let Some(watch) = &mut self.live.watch else { return };
        fn seen(watch: &Watch) -> (bool, State, bool, bool, Option<Span>, Option<String>) {
            let (up, stopped) = (watch.up_next(), watch.refusal.is_some());
            (watch.started, watch.status.state, stopped, up, watch.break_now(), watch.between())
        }
        let before = seen(watch);
        let full = watch.place == Place::Full;
        let mut show = full && (watch.controls() || !watch.started || watch.panel.is_some());
        for until in [&mut watch.controls_until, &mut watch.banner_until] {
            if until.is_some_and(|until| until <= now) {
                *until = None;
                show = true;
            }
        }
        let mut again = false;
        let mut quality = None;
        let mut tracks = false;
        let mut sound = false;
        if watch.refusal.is_none()
            && watch.tuned.is_some()
            && let Some(player) = &mut self.player
        {
            watch.status = player.status();
            watch.learn(player.live());
            let state = watch.status.state;
            if !watch.started && matches!(state, State::Playing | State::Paused) && watch.status.position > 0.0 {
                (watch.started, watch.asked, watch.retries) = (true, None, 0);
                watch.banner(banner_for);
                started = (watch.place != Place::Preview).then(|| watch.key.clone());
                show = true;
                tracks = true;
            }
            // The stream opened and no picture comes: the same wait as for a film, then the person is told.
            let grew = watch.blank.filling(player.snapshot().buffered);
            if !watch.blank.seen {
                watch.blank.look(player.stats().map(|stats| stats.shown), player.waiting());
            }
            let going = matches!(state, State::Playing | State::Loading) && !again;
            if watch.blank.too_long(going, grew, now) {
                // A station with sound and no picture at all is as it should be.
                let sound_only =
                    player.stats().is_some_and(|stats| stats.video_codec.is_empty() && !stats.audio_codec.is_empty());
                if sound_only {
                    watch.blank.seen = true;
                } else {
                    let words = "No picture came from this channel.";
                    watch.refusal = Some(Refusal::Stopped(words.into()));
                    player.stop();
                    ask.announce(words);
                }
            }
            if watch.started
                && let (Some(at), Some(_)) = (watch.wanted, watch.lag)
                && watch.when.past()
            {
                watch.wanted = None;
                player.seek(watch.stream(at));
            }
            match state {
                State::Ended if watch.window.is_some_and(|window| window.over) && watch.when.past() => {
                    // What was watched from its start is over: on with what is on now.
                    let (key, place) = (watch.key.clone(), watch.place);
                    self.live_watch(&key, When::Now, place);
                    self.live_say("Back to live", false);
                    return ask.refresh();
                }
                // A stream the server can't make is tuned once more, no more.
                State::Ended | State::Failed
                    if watch.retries
                        < if player
                            .snapshot()
                            .error
                            .is_some_and(|words| witty_player::unplayable(&words) || not_there(&words))
                        {
                            1
                        } else {
                            RETRIES
                        } =>
                {
                    watch.retries += 1;
                    again = true;
                }
                State::Ended | State::Failed => {
                    let error = player.snapshot().error.unwrap_or_default();
                    let words = if witty_player::unplayable(&error) {
                        witty_player::UNPLAYABLE
                    } else {
                        "The channel stopped sending its picture."
                    };
                    watch.refusal =
                        Some(if not_there(&error) { Refusal::NotFound } else { Refusal::Stopped(words.into()) });
                    player.stop();
                }
                State::Playing | State::Loading | State::Paused => {}
            }
            let waiting = watch.started && state == State::Loading;
            if watch.started && state != State::Paused && !again {
                if watch.wish == Wish::Auto {
                    quality = watch.auto.look(waiting, now);
                }
                let stats = player.stats().filter(|stats| stats.width > 0 && stats.shown > 0);
                if let Some(stats) = stats {
                    let going = state == State::Playing;
                    match watch.still.look(stats.shown, watch.status.position, going, now) {
                        Some(Do::Silence | Do::Sound) => sound = true,
                        Some(Do::Seek) => player.seek(watch.status.position),
                        Some(Do::Tune) => again = true,
                        None => {}
                    }
                }
                tracks = true;
            }
        }
        if watch.too_late(now) {
            let words = "This channel didn't start in time. Try it again in a moment.";
            watch.refusal = Some(Refusal::Unreachable(words.into()));
            if let Some(player) = &mut self.player {
                player.stop();
            }
        }
        again |= watch.started && watch.runs_out();
        let after = seen(watch);
        show |= before != after;
        watch.next_tick = watch.tune_at.unwrap_or_else(|| watch.due(now));
        if show || (full && watch.up_next()) {
            ask.refresh();
        }
        if let Some(key) = started {
            self.live_remember(&key);
        }
        if sound {
            self.live_sound();
        }
        if tracks {
            self.live_apply();
        }
        if again {
            return self.live_again();
        }
        if let Some(choice) = quality {
            let height = guard::height(&choice).unwrap_or(guard::STEPS[0]);
            self.here.set(self.folder.as_deref(), HERE, "tvSettled", height.into());
            self.live_quality(choice);
        }
        if full {
            self.live_list();
            self.live_times();
        }
        self.live_tell(now);
    }

    /// Asks where the breaks of the programme are, when the picture has come to another one.
    fn live_times(&mut self) {
        let Some(watch) = self.live.watch.as_ref().filter(|watch| watch.started && watch.key.starts_with("lib-"))
        else {
            return;
        };
        let Some(start) = watch.programme(self.live.channel(&watch.key)).map(|now| now.start) else { return };
        let known = watch.timeline().is_some_and(|timeline| timeline.programme.start == start);
        let Some(api) = self.api.clone().filter(|_| !known && self.live.timed != start) else { return };
        let (key, at, serial) = (watch.key.clone(), watch.at() as i64, watch.serial);
        self.live.timed = start;
        self.work.start(move || Done::Live(Box::new(Arrived::Timeline(serial, api.tv_timeline(&key, at)))));
    }

    /// Tells the server how far a title of the library was watched, where the channel counts it.
    fn live_tell(&mut self, now: Instant) {
        let Some(watch) = &mut self.live.watch else { return };
        let Some(tuned) = watch.tuned.as_ref().filter(|tuned| tuned.count_progress && watch.started) else { return };
        if watch.place == Place::Preview || watch.told.is_some_and(|told| now.duration_since(told) < TELL) {
            return;
        }
        let at = watch.at();
        let on = [&tuned.playing, &tuned.now].into_iter().flatten().find(|one| one.on_at(at) && one.item_id > 0);
        let Some((item, start, end)) = on.map(|one| (one.item_id, one.start as f64, one.end as f64)) else { return };
        // The server says how far in the title it was when the channel was tuned to.
        let tuned_at = tuned.server_time as f64;
        let position = if start <= tuned_at { tuned.position_sec + at - tuned_at } else { at - start };
        watch.told = Some(now);
        let Some(api) = self.api.clone().filter(|_| position > 0.0) else { return };
        let (duration, done) = (end - start, end - at < 60.0);
        self.work.start(move || {
            api.tv_watched(item, position, duration, done);
            Done::Saved
        });
    }

    pub(super) fn live_alarm(&self) -> Option<Instant> {
        let watch = self.live.watch.as_ref().map(|watch| watch.next_tick);
        let typed = self.live.typed_at.map(|at| at + DIAL);
        let reminders = self.live.reminded.filter(|_| self.api.is_some()).map(|at| {
            if self.live.reminders.is_empty() { at + REMINDERS } else { Instant::now() + self.live_next_card() }
        });
        let settles = self.live.over.as_ref().map(|(_, at)| *at).filter(|at| *at > Instant::now());
        [watch, typed, reminders, settles, self.live.minute].into_iter().flatten().min()
    }

    /// How long until the next reminder is due, or until they are asked for again.
    fn live_next_card(&self) -> Duration {
        let now = seconds();
        let waits = self.live.reminders.iter().map(|one| one.start as f64 - 60.0 - now).filter(|wait| *wait > 0.0);
        let next = waits.fold(REMINDERS.as_secs_f64(), f64::min);
        Duration::from_secs_f64(next.max(1.0))
    }

    // ---- Reminders -----------------------------------------------------------------------------------------------

    fn live_remind(&mut self, now: Instant, ask: &mut Ask) {
        if self.live.allowed.is_some_and(|allowed| allowed.any())
            && self.live.reminded.is_none_or(|at| now.duration_since(at) >= REMINDERS)
        {
            self.live_reminders();
        }
        let due = self.live.due(seconds()).cloned();
        if due.as_ref().map(|one| one.id) != self.live.card.as_ref().map(|one| one.id) {
            if due.is_some() && self.tv && self.live_carded() {
                ask.focus(NodeId::of(draw::REMINDER_WATCH));
            }
            self.live.card = due;
            ask.refresh();
        }
    }

    /// Whether this is a screen a reminder comes over: not where something is being typed or asked.
    fn live_carded(&self) -> bool {
        matches!(self.screen, Screen::Page | Screen::Live | Screen::Player | Screen::Disc)
    }

    fn live_dismiss(&mut self) {
        let Some(card) = self.live.card.take() else { return };
        self.live.dismissed.insert(card.id);
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || {
            let (words, bad) = api.tv_command("reminder.delete", &card.id.to_string(), json!({}));
            if bad {
                log::warn!("A reminder wasn't taken away: {words}");
            }
            Done::Saved
        });
    }

    /// Puts the reminder over whatever is drawn.
    pub(super) fn live_card(&self, scene: &mut Scene, viewport: &Viewport) {
        let Some(card) = self.live.card.as_ref().filter(|_| self.live_carded()) else { return };
        let theme = screens::comfortable(&viewport.comfort, &self.theme);
        let name = self.live.channel(&card.channel).map(|channel| channel.name.as_str()).unwrap_or_default();
        draw::reminder(scene, viewport, &theme, card, name, seconds());
        if scene.default_focus.is_none() {
            scene.default_focus = Some(NodeId::of(draw::REMINDER_WATCH));
        }
    }

    // ---- Drawing -------------------------------------------------------------------------------------------------

    pub(super) fn live_scene(&mut self, viewport: &Viewport, before: Option<&Scene>) -> Scene {
        let theme = screens::comfortable(&viewport.comfort, &self.theme);
        // Where a list was scrolled to is only in the scene on the screen.
        if let Some(watch) = &mut self.live.watch
            && !std::mem::take(&mut watch.fresh)
            && let Some(before) = before.filter(|before| before.id == NodeId::of(draw::SCENE))
        {
            watch.scrolled = before.scrollers.first().map(|list| list.offset);
        }
        // The system's small window is too small for anything but the picture.
        if self.own.small && self.live.watch.as_ref().is_some_and(|watch| watch.refusal.is_none()) {
            let mut scene = Scene::new(draw::SCENE, viewport.size, &theme);
            scene.background = witty_scene::Rgba::TRANSPARENT;
            let everything = Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
            scene.push("video", everything, None, witty_scene::Paint::Video);
            return scene;
        }
        let rows = self.live_rows();
        let tv = screens::comfortable(&viewport.comfort, &self.live_theme());
        let search = self.routes.address(MODULE, Role::Search).is_some();
        let Some(watch) = &self.live.watch else { return Scene::new(draw::SCENE, viewport.size, &theme) };
        let channel = self.live.channel(&watch.key);
        let tuned = watch.tuned.as_ref();
        let (number, name) = channel
            .map(|one| (one.number.as_str(), one.name.as_str()))
            .or_else(|| tuned.map(|one| (one.number.as_str(), one.name.as_str())))
            .unwrap_or_default();
        let heading = draw::named(number, name);
        let typed_name = if self.live.typed.is_empty() {
            String::new()
        } else {
            // Those whose number begins so, the one it means first.
            let exact = dialled(&self.live.channels, &self.live.typed).map(|channel| channel.key.as_str());
            let mut found: Vec<_> =
                self.live.channels.iter().filter(|one| one.number.starts_with(&self.live.typed)).collect();
            found.sort_by_key(|one| Some(one.key.as_str()) != exact);
            let names: Vec<_> = found.iter().take(3).map(|one| draw::named(&one.number, &one.name)).collect();
            if names.is_empty() { format!("No channel {}", self.live.typed) } else { names.join("  ·  ") }
        };
        let mut badges = Vec::new();
        let tall = self.player.as_ref().and_then(|player| player.stats()).is_some_and(|stats| stats.height >= 720);
        if channel.is_some_and(|one| one.hd) || (watch.started && tall) {
            badges.push("HD".to_owned());
        }
        if watch.started {
            let sound = self.live_tracks(Kind::Audio).into_iter().find(|one| one.chosen).map(|one| one.label);
            // A stream that names no language says "und", which tells a person nothing.
            badges.extend(sound.filter(|label| !label.eq_ignore_ascii_case("und")));
            if !self.live_tracks(Kind::Subtitles).is_empty() {
                badges.push("CC".to_owned());
            }
        }
        if self.live.recording().is_some() {
            badges.push("● REC".to_owned());
        }
        let banner = Banner::of(watch, channel, badges);
        // When it is on again, on any channel that is held.
        let at = watch.server_now();
        let again = watch.programme(channel).map_or_else(String::new, |now| {
            let mut later: Vec<_> = self
                .live
                .channels
                .iter()
                .flat_map(|one| one.programmes.iter().map(move |programme| (programme, one)))
                .filter(|(programme, _)| programme.start as f64 > at && programme.start != now.start)
                .filter(|(programme, _)| programme.title == now.title && programme.sub == now.sub)
                .collect();
            later.sort_by_key(|(programme, _)| programme.start);
            let words: Vec<_> = later
                .iter()
                .take(3)
                .map(|(programme, one)| {
                    let time = crate::livetv::wall(programme.start).unwrap_or_default();
                    format!("{time} on {}", draw::named(&one.number, &one.name))
                })
                .collect();
            if words.is_empty() { String::new() } else { format!("On again: {}", words.join(", ")) }
        });
        let hand = self.tv_hand_now();
        let last = self.live_last().is_some();
        let records = self.live.allowed.is_some_and(|allowed| allowed.record);
        let over = draw::Over {
            tv: &tv,
            watch,
            channel,
            heading: &heading,
            typed: &self.live.typed,
            typed_name: &typed_name,
            banner: &banner,
            pointer: !self.tv && hand == witty_shell::Hand::Pointer,
            again: &again,
            captions: screens::Captions { words: &watch.captions, look: self.viewing.of(&watch.key).look },
            muted: self.live.hushed,
            fullscreen: self.fullscreen,
            last,
            dress: self.tv && self.live_dress().is_some(),
            can_record: records && tuned.is_some_and(|tuned| tuned.can_record),
            recording: self.live.recording().is_some(),
            reminded: self.live.reminder().is_some(),
            toast: self.toast.as_ref().map(|(words, bad, _)| (words.as_str(), *bad)),
        };
        let mut scene = draw::channel(viewport, &theme, &over);
        let title = match watch.panel {
            None => "",
            Some(Panel::Info) => {
                draw::about(&mut scene, viewport, &tv, &over);
                ""
            }
            Some(Panel::Channels) if !self.live.picking => {
                let set = self.live_set();
                let set = self.live.sets.iter().find(|(id, _)| *id == set).map_or("All channels", |(_, name)| name);
                let find = self.live.find.as_str();
                let found: Vec<_> = self.live.channels.iter().filter(|channel| finds(channel, find)).collect();
                let elsewhere = found.is_empty() && !find.is_empty() && !self.live.channels.is_empty();
                let note = match (&self.live.list_problem, self.live.listing) {
                    _ if elsewhere => Some("No channel here has that name or number."),
                    _ if !found.is_empty() => None,
                    (_, true) => Some("The channels are on their way…"),
                    (Some(problem), _) => Some(problem.as_str()),
                    (None, false) if set == "Favourites" || set == "Favorites" => {
                        Some("No favorites yet. ☆ Favorite adds the channel you watch.")
                    }
                    (None, false) => Some("There are no channels here."),
                };
                let list = draw::Channels {
                    set,
                    channels: &found,
                    find,
                    every: found.is_empty() && !find.is_empty() && set != "All channels",
                    search,
                    current: &watch.key,
                    at: watch.server_now(),
                    scrolled: watch.scrolled,
                    note,
                };
                draw::channels(&mut scene, viewport, &tv, &list);
                ""
            }
            Some(Panel::Mini) => {
                let found: Vec<_> = self.live.channels.iter().collect();
                let note = match (&self.live.list_problem, self.live.listing) {
                    _ if !found.is_empty() => None,
                    (_, true) => Some("The channels are on their way…"),
                    (Some(problem), _) => Some(problem.as_str()),
                    (None, false) => Some("There are no channels here."),
                };
                let list = draw::Channels {
                    set: "",
                    channels: &found,
                    find: "",
                    every: false,
                    search: false,
                    current: &watch.key,
                    at: watch.server_now(),
                    scrolled: watch.scrolled,
                    note,
                };
                draw::mini_guide(&mut scene, viewport, &tv, &list);
                ""
            }
            Some(Panel::Recent) => {
                let list = draw::Channels {
                    set: "",
                    channels: &self.live_lately(),
                    find: "",
                    every: false,
                    search: false,
                    current: &watch.key,
                    at: watch.server_now(),
                    scrolled: watch.scrolled,
                    note: None,
                };
                draw::recent(&mut scene, viewport, &tv, &list);
                ""
            }
            Some(Panel::Channels) => "Which channels",
            Some(Panel::Record) => "Record",
            Some(Panel::Settings) => "Settings",
            Some(Panel::Audio) => "Audio",
            Some(Panel::Subtitles) => "Subtitles",
            Some(Panel::Quality) => "Quality",
        };
        if !title.is_empty() {
            screens::list_panel(&mut scene, viewport, &theme, title, &rows, watch.scrolled, draw::CLOSE);
        }
        // With nothing over the picture there is one place for focus, so that a press brings the controls and the
        // arrows are the channel's. The ring isn't drawn round the whole window for it.
        let open = watch.panel.is_none() && watch.refusal.is_none() && !watch.controls();
        let alone = !scene.nodes.iter().any(|node| node.focus.is_some());
        if (open || alone)
            && let Some(node) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of("picture"))
        {
            node.focus = Some(witty_scene::Focus { order: 0, group: None });
            if alone {
                scene.ring = None;
            }
            if alone || scene.default_focus.is_none() {
                scene.default_focus = Some(NodeId::of("picture"));
            }
        }
        if self.cast_offered() && !self.host.casting && watch.panel.is_none() && watch.refusal.is_none() {
            screens::cast::corner(&mut scene, viewport, &theme);
        }
        screens::heavy(&viewport.comfort, &mut scene);
        scene
    }

    /// The picture is on the screen: on its own, in the corner or in the guide.
    pub(super) fn live_seen(&self) -> bool {
        match self.live.place() {
            Some(Place::Full) => matches!(self.screen, Screen::Live),
            Some(Place::Corner | Place::Preview) => matches!(self.screen, Screen::Page),
            None => false,
        }
    }

    pub(super) fn live_in_corner(&self) -> bool {
        // What is cast is on the set, not in a corner of the window.
        self.live.place() == Some(Place::Corner) && !self.host.casting
    }

    /// Moves the guide's line at now, before the page is drawn.
    pub(super) fn live_before(&mut self, text: &mut dyn TextMeasure) {
        let due = self.live.minute.is_none_or(|minute| minute <= Instant::now());
        if !matches!(self.screen, Screen::Page) || !due {
            return;
        }
        let page = self.trail.iter_mut().rev().find_map(|entry| entry.page.as_deref_mut());
        let grid = page.filter(|page| page.grid().is_some());
        self.live.minute = grid.map(|page| {
            page.grid_now(seconds() as i64, text);
            Instant::now() + Duration::from_secs(60)
        });
    }

    /// What the app puts on a page: the channel in the corner, and on the guide its preview and the way through time.
    pub(super) fn live_on_page(&mut self, scene: &mut Scene, viewport: &Viewport, lift: f32) {
        self.live.nodes.clear();
        let theme = screens::comfortable(&viewport.comfort, &self.theme);
        let tv = screens::comfortable(&viewport.comfort, &self.live_theme());
        if let Some(watch) = self.live.watch.as_ref().filter(|watch| watch.place == Place::Corner && !self.host.casting) {
            let name = self.live.channel(&watch.key).map(|channel| draw::named(&channel.number, &channel.name));
            let paused = watch.status.state == State::Paused;
            let title = name.unwrap_or_else(|| "Live TV".into());
            let on = watch.programme(self.live.channel(&watch.key)).map(|now| now.title.as_str());
            self.bar_nodes = draw::mini(scene, viewport, &tv, (&title, on, paused), lift);
        }
        let Some(page) = self.page() else { return };
        let Some(places) = page.grid_places() else { return };
        // The page draws the times' own buttons; the rest of its tools are behind one button beside them.
        let preview = page.grid_preview();
        let mut nodes = vec![NodeId::of(draw::TOOLS)];
        // Where the times' buttons fill their column (a tablet), it goes over the preview's other corner instead,
        // once that is drawn.
        let on_preview = preview
            .as_ref()
            .filter(|preview| !preview.corner && places.head.w >= 200.0 && places.head.w < 260.0)
            .map(|preview| Rect::new(preview.rect.x + 8.0, preview.rect.y + 8.0, 52.0, 36.0));
        if places.head.w < 200.0 {
            draw::tools_button(scene, viewport, &tv);
        } else if on_preview.is_none() {
            // As high as the page's own time buttons it stands beside, which may be taller than the line they're on.
            let head = places.head;
            let beside = scene.nodes.iter().filter(|node| node.focus.is_some()).map(|node| node.rect).find(|rect| {
                let across = rect.x >= head.x - 1.0 && rect.right() <= head.x + head.w + 1.0;
                across && rect.y < head.y + head.h && rect.y + rect.h > head.y
            });
            let (y, high) = beside.map_or((head.y, head.h), |rect| (rect.y, rect.h.max(head.h)));
            let each = (high * 1.4).max(head.w / 4.0);
            let at = Rect::new(head.x + head.w - each, y, each, high);
            let tools = timegrid::Button { key: draw::TOOLS, words: "•••", spoken: "Guide menu", at };
            timegrid::buttons(scene, &tv, "live/guide/times", &[tools]);
        }
        // Its box is empty while something else plays in the corner, which has the engine.
        if let Some(preview) = preview.filter(|_| self.film.is_none() && self.disc.is_none() && !self.live_in_corner())
        {
            let watch = self.live.watch.as_ref().filter(|watch| watch.place == Place::Preview);
            let on = watch.is_some_and(|watch| {
                preview.keep || self.routes.watch(MODULE, &preview.route).is_some_and(|(key, ..)| key == watch.key)
            });
            let name = self.routes.watch(MODULE, &preview.route).and_then(|(key, ..)| self.live.channel(&key));
            let name = name.map_or("this channel", |channel| channel.name.as_str());
            let refused = watch.and_then(|watch| watch.refusal.as_ref()).map(|refusal| refusal.heading().to_owned());
            let words = refused.or_else(|| watch.and_then(|watch| watch.between())).unwrap_or_default();
            let (rect, scroller) = if preview.corner {
                let wide = (viewport.size.0 * 0.26).clamp(220.0, 480.0);
                let high = wide * 9.0 / 16.0;
                let x = viewport.size.0 - viewport.insets.right - wide - 16.0;
                // Never over the bar at the top, however much the foot of the window takes.
                let y = (viewport.size.1 - viewport.insets.bottom.max(lift) - high - 56.0).max(places.head.y);
                (Rect::new(x, y, wide, high), None)
            } else {
                (preview.rect, Some(0))
            };
            if watch.is_some() || !preview.corner {
                let shown = draw::Preview {
                    rect,
                    scroller,
                    playing: on && watch.is_some_and(|watch| watch.started),
                    muted: preview.muted,
                    words: &words,
                    name,
                };
                nodes.splice(0..0, draw::preview(scene, viewport, &tv, &shown));
            }
        }
        self.live.nodes = nodes;
        if self.live.land.is_some() {
            self.waker.wake();
        }
        if let Some(at) = on_preview {
            let tools = timegrid::Button { key: draw::TOOLS, words: "⋯", spoken: "Guide menu", at };
            timegrid::buttons(scene, &tv, "live/guide/corner", &[tools]);
        }
    }

    // ---- The guide -----------------------------------------------------------------------------------------------

    /// The highlighted programme of the guide on the screen.
    fn live_slot(&self) -> Option<timegrid::Slot> {
        self.page()?.grid_slot(self.live.focused?)
    }

    fn live_guide_wake(&mut self, now: Instant, ask: &mut Ask) {
        let grid = self.page().and_then(witty_page::Page::grid);
        let Some(grid) = grid.filter(|_| matches!(self.screen, Screen::Page)) else {
            // On the way there the channel goes on.
            if self.live.to_guide.is_some_and(|asked| asked.elapsed() < Duration::from_secs(8)) {
                return;
            }
            // The preview is the guide's alone: it stops with it, also when Home is shown.
            if self.live.place() == Some(Place::Preview) {
                self.live_stop();
            }
            self.live.over = None;
            return;
        };
        self.live.to_guide = None;
        if let Some(land) = self.live.land.clone()
            && land.from != Some(grid.start)
        {
            self.live.land = None;
            if let Some(id) = self.page().and_then(|page| page.grid_at(&land.channel, land.at)) {
                ask.focus(id);
            }
        }
        let preview = self.page().and_then(witty_page::Page::grid_preview);
        let free = self.film.is_none() && self.disc.is_none() && !self.live_in_corner();
        let Some(preview) = preview.filter(|_| free) else {
            if self.live.place() == Some(Place::Preview) {
                self.live_stop();
            }
            return;
        };
        let Some((key, ..)) = self.routes.watch(MODULE, &preview.route) else { return };
        if self.live.over.as_ref().is_none_or(|(over, _)| *over != key) {
            self.live.over = Some((key.clone(), now + Duration::from_millis(preview.settle_ms)));
        }
        let playing = self.live.watch.as_ref().map(|watch| watch.key.clone());
        let settled = self.live.over.as_ref().is_some_and(|(_, at)| *at <= now);
        if settled && playing.as_deref() != Some(key.as_str()) && !(preview.keep && playing.is_some()) {
            // In the box of the channel watched last, that channel comes first.
            let last = self.here.get(HERE, "tvLast").and_then(serde_json::Value::as_str).map(str::to_owned);
            let key = last.filter(|_| preview.keep).unwrap_or(key);
            self.live_watch(&key, When::Now, Place::Preview);
            ask.refresh();
        }
    }

    /// Shows other times in the guide, in its own place in the trail, with the highlight kept on its channel.
    fn live_shift(&mut self, shift: Shift) {
        let Some(grid) = self.page().and_then(witty_page::Page::grid) else { return };
        let now = seconds() as i64;
        let slot = self.live_slot();
        let start = match shift {
            Shift::By(by) => grid.start + by,
            Shift::Now => now - now.rem_euclid(STEP),
        };
        if start == grid.start {
            return;
        }
        let at = match shift {
            Shift::Now => now,
            Shift::By(STEP) => grid.end,
            Shift::By(by) if by == -STEP => start,
            Shift::By(by) => slot.as_ref().map_or(start, |slot| slot.start.max(grid.start)) + by,
        };
        if let Some(slot) = slot {
            self.live.land = Some(Land { channel: slot.row, at, from: Some(grid.start) });
        }
        let Some(top) = self.trail.last_mut() else { return };
        let at = if matches!(shift, Shift::Now) { "now".to_owned() } else { start.to_string() };
        top.route = timegrid::shifted(&grid.shift, &top.route, &at);
        self.page_again();
    }

    /// Whether an arrow in the guide moves its time, and no focus: past its left and right edge.
    pub(super) fn live_keeps(&self, scene: &Scene, from: NodeId, direction: Direction) -> bool {
        if matches!(self.screen, Screen::Live) {
            // Along the line of time the arrows are its own.
            return from == NodeId::of("seek") && matches!(direction, Direction::Left | Direction::Right);
        }
        if !matches!(direction, Direction::Left | Direction::Right) {
            return false;
        }
        let Some(page) = self.page() else { return false };
        let (Some(grid), Some(slot)) = (page.grid(), page.grid_slot(from)) else { return false };
        if page.next(scene, from, direction).is_some_and(|to| to != from && page.grid_slot(to).is_some()) {
            return false;
        }
        // Left of what is on now is the menu, where there is one at that side.
        let beside = self.chrome.as_ref().is_some_and(|chrome| chrome.is_shown() && chrome.edge() == Some(direction));
        match direction {
            Direction::Left => !(beside && grid.start <= grid.now && slot.start <= grid.start),
            _ => !beside,
        }
    }

    /// Focus among the buttons the app put on the guide, and into them from its first line.
    pub(super) fn live_next(&self, scene: &Scene, from: NodeId, direction: Direction) -> Option<NodeId> {
        if self.live.nodes.is_empty() || !matches!(self.screen, Screen::Page) {
            return None;
        }
        let page = self.page()?;
        let rect = |id: NodeId| scene.node(id).map(|node| scene.on_screen(node).0);
        let own = self.live.nodes.iter().filter(|id| scene.node(**id).is_some());
        if let Some(at) = self.live.nodes.iter().position(|id| *id == from) {
            let here = rect(from)?;
            return match direction {
                Direction::Previous => at.checked_sub(1).map(|at| self.live.nodes[at]),
                Direction::Next => self.live.nodes.get(at + 1).copied(),
                Direction::Left | Direction::Right => {
                    let sign = if direction == Direction::Right { 1.0 } else { -1.0 };
                    let line = own.filter_map(|id| Some((*id, rect(*id)?)));
                    let line = line.filter(|(_, other)| (other.y - here.y).abs() < here.h / 2.0);
                    let ahead = line.map(|(id, other)| (id, (other.x - here.x) * sign)).filter(|(_, far)| *far > 1.0);
                    let near = ahead.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id);
                    near.or_else(|| page.towards(scene, here, direction)).or(Some(from))
                }
                Direction::Up | Direction::Down => {
                    let down = direction == Direction::Down;
                    let others = own.filter_map(|id| Some((*id, rect(*id)?)));
                    let past = others.filter(|(_, other)| {
                        if down { other.y > here.y + here.h / 2.0 } else { other.y < here.y - here.h / 2.0 }
                    });
                    let far = |other: &Rect| (other.y - here.y).abs() * 4.0 + (other.x - here.x).abs();
                    let near = past.min_by(|a, b| far(&a.1).total_cmp(&far(&b.1))).map(|(id, _)| id);
                    near.or_else(|| page.towards(scene, here, direction)).or(Some(from))
                }
            };
        }
        // Up from the first channel: to what stands above it, the page's own buttons for the time, or the menu beside
        // them. A remote is never held in the grid.
        page.grid_slot(from)?;
        if direction != Direction::Up {
            return None;
        }
        let next = page.next(scene, from, direction).filter(|to| *to != from);
        if next.is_some_and(|to| page.grid_slot(to).is_some()) {
            return None;
        }
        next.or_else(|| page.towards(scene, rect(from)?, direction)).or_else(|| {
            let tools = NodeId::of(draw::TOOLS);
            scene.node(tools).map(|_| tools)
        })
    }

    /// The page the highlight's programme is about, or the menu of what can be done with it.
    fn live_menu(&mut self, id: NodeId, ask: &mut Ask) -> bool {
        let Some(slot) = self.page().and_then(|page| page.grid_slot(id)) else { return false };
        // The last thing that can be done is all of them, on a page of their own.
        let Some((_, action)) = slot.actions.last().cloned() else { return false };
        self.acted(action, ask);
        true
    }

    fn live_does(&mut self, starts: &str, ask: &mut Ask) -> bool {
        let found = self.live_slot().and_then(|slot| {
            slot.actions.into_iter().find(|(label, _)| label.starts_with(starts)).map(|(_, action)| action)
        });
        found.map(|action| self.acted(action, ask)).is_some()
    }

    /// A key or a button on the guide's page. `false` when it isn't the guide's.
    fn live_guide_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        if !matches!(self.screen, Screen::Page) || self.page().and_then(witty_page::Page::grid).is_none() {
            return false;
        }
        let slot = self.live_slot();
        match event {
            Event::Left => self.live_shift(Shift::By(-STEP)),
            Event::Right => self.live_shift(Shift::By(STEP)),
            Event::PlayPause if self.film.is_none() && self.disc.is_none() && !self.live_in_corner() => {
                let Some(live) = slot.and_then(|slot| slot.live) else { return false };
                self.go(&live);
            }
            Event::Context(id) => return self.live_menu(*id, ask),
            Event::Button(Button::LeftBumper) => self.live_shift(Shift::By(-DAY)),
            Event::Button(Button::RightBumper) => self.live_shift(Shift::By(DAY)),
            Event::Button(Button::LeftTrigger) => return self.live_paged(-PAGE, ask),
            Event::Button(Button::RightTrigger) => return self.live_paged(PAGE, ask),
            Event::Key { key: Key::Char(digit), ctrl: false, alt: false, .. }
                if digit.is_ascii_digit() || matches!(digit, '.' | '-') =>
            {
                if !self.live_dial(*digit) {
                    return false;
                }
                let typed = format!("Channel {}", self.live.typed);
                self.live_say(typed, false);
            }
            Event::Key { key: Key::Named(key), ctrl: false, .. } => match key {
                NamedKey::PageUp | NamedKey::ChannelUp => return self.live_paged(-PAGE, ask),
                NamedKey::PageDown | NamedKey::ChannelDown => return self.live_paged(PAGE, ask),
                NamedKey::Home => self.live_shift(Shift::Now),
                // The colour keys do what the page says they do.
                NamedKey::Red => return self.live_page_key("red", ask),
                NamedKey::Green => return self.live_page_key("green", ask),
                NamedKey::Yellow => return self.live_page_key("yellow", ask),
                NamedKey::Blue => return self.live_page_key("blue", ask),
                NamedKey::MediaRewind => self.live_shift(Shift::By(-STEP * 4)),
                NamedKey::MediaFastForward => self.live_shift(Shift::By(STEP * 4)),
                NamedKey::Info => {
                    if self.live_page_key("info", ask) {
                        return true;
                    }
                    let Some(id) = self.live.focused else { return false };
                    return self.live_menu(id, ask);
                }
                NamedKey::Record => return self.live_does("Record", ask),
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    /// Does what the guide's page gives a key. `false` when it gives it nothing.
    fn live_page_key(&mut self, key: &str, ask: &mut Ask) -> bool {
        let slot = self.live_slot();
        let Some(page) = self.page() else { return false };
        let Some(grid) = page.grid() else { return false };
        let root = &page.document().root;
        let (row, name) = slot.map_or_else(Default::default, |slot| {
            let name = keys::named(root, &slot.row, slot.start);
            (slot.row, name)
        });
        let does = keys::declared(root, key, &row, &name).and_then(|does| witty_page::action(&does, &grid.node));
        does.map(|does| self.acted(does, ask)).is_some()
    }

    fn live_paged(&mut self, by: i32, ask: &mut Ask) -> bool {
        let to = self.live.focused.and_then(|from| self.page()?.grid_rows_on(from, by));
        to.map(|to| ask.focus(to)).is_some()
    }

    // ---- What the viewer does ------------------------------------------------------------------------------------

    /// A key, a button or a gesture. `false` when it isn't live TV's.
    pub(super) fn live_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let mine = match event {
            Event::Hidden => return self.live_hidden(),
            Event::Shown => return self.live_shown(),
            Event::Back if self.live.card.is_some() && self.live_carded() => {
                self.live_dismiss();
                true
            }
            // The remote's own keys for live TV work on every page.
            Event::Key { key: Key::Named(NamedKey::Guide), .. } if self.live_carded() && self.api.is_some() => {
                self.live_to_guide();
                true
            }
            Event::Key { key: Key::Named(NamedKey::LastChannel), .. } if self.live_carded() => self.live_go_last(),
            Event::PlayPause if self.live_in_corner() && matches!(self.screen, Screen::Page) => {
                self.live_pause();
                true
            }
            _ if matches!(self.screen, Screen::Live) => self.live_key(event, ask),
            _ => self.live_guide_event(event, ask),
        };
        if mine {
            ask.refresh();
            self.waker.wake();
        }
        mine
    }

    fn live_go_last(&mut self) -> bool {
        let kept = || self.here.get(HERE, "tvLast").and_then(serde_json::Value::as_str).map(str::to_owned);
        let on = self.live.watch.is_some();
        let Some(last) = self.live_last().or_else(|| kept().filter(|_| !on)) else { return false };
        self.live_watch(&last, When::Now, Place::Full);
        true
    }

    fn live_to_guide(&mut self) {
        if self.live.watch.is_some() && matches!(self.screen, Screen::Live) {
            if let Some(watch) = &mut self.live.watch {
                watch.panel = None;
            }
            self.live_back();
        }
        if self.live.to_guide.is_some() {
            return;
        }
        if matches!(self.screen, Screen::Page) && self.page().is_some_and(|page| page.grid().is_some()) {
            return;
        }
        self.go("native:guide");
    }

    fn live_key(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let pad = matches!(self.tv_hand_now(), witty_shell::Hand::Pad(_));
        let Some(watch) = &mut self.live.watch else { return false };
        let (panel, controls, refused) = (watch.panel.is_some(), watch.controls(), watch.refusal.is_some());
        let at = watch.at();
        let start =
            draw::span(watch, self.live.channels.iter().find(|one| one.key == watch.key)).map(|(start, _)| start);
        let finding = watch.panel == Some(Panel::Channels) && !self.live.picking;
        let open = !panel && !controls && !refused;
        // Behind what is on, left and right move in time; at what is on they open the channels.
        let behind = watch.behind().is_some() || watch.when.past();
        let mini = watch.panel == Some(Panel::Mini);
        match event {
            Event::Type(id, words) if finding && *id == NodeId::of(draw::FIND) => self.live_find(Some(words), ask),
            Event::Erase(id) if finding && *id == NodeId::of(draw::FIND) => self.live_find(None, ask),
            // Back closes what is over the picture first. With nothing there, it is the app's way back.
            Event::Back if !panel && !refused && (watch.controls_until.is_some() || watch.banner_until.is_some()) => {
                (watch.controls_until, watch.banner_until) = (None, None);
                ask.focus(NodeId::of("picture"));
            }
            Event::PlayPause if refused => self.live_again(),
            Event::PlayPause => {
                self.live_pause();
                if !panel && !controls {
                    ask.focus(NodeId::of(draw::PLAY));
                }
            }
            Event::Up if !panel && !controls => self.live_zap(1),
            Event::Down if !panel && !controls => self.live_zap(-1),
            Event::Left if mini => self.live_to_guide(),
            Event::Left if open && behind => self.live_seek(at - SKIP),
            Event::Right if open && behind => self.live_seek(at + SKIP * 3.0),
            Event::Left if open => self.live_panel(Panel::Mini, ask),
            Event::Right if open => self.live_panel(Panel::Recent, ask),
            Event::Up | Event::Down | Event::Left | Event::Right => watch.show(),
            Event::SetValue(node, to) if *node == NodeId::of("seek") => {
                if let Some(start) = start {
                    self.live_seek(start + to);
                }
            }
            // A controller's left button comes this way too: there it is Info.
            Event::Context(_) if pad => self.live_panel(Panel::Info, ask),
            Event::Context(_) => self.live_options(ask),
            Event::Button(button) => match button {
                Button::LeftBumper => self.live_zap(-1),
                Button::RightBumper => self.live_zap(1),
                Button::LeftTrigger => self.live_seek(at - SKIP),
                Button::RightTrigger => self.live_seek(at + SKIP * 3.0),
                Button::Options => self.live_panel(Panel::Info, ask),
                Button::Search => self.live_panel(Panel::Mini, ask),
                Button::Menu => self.live_options(ask),
                _ => return false,
            },
            Event::Key { key: Key::Char(letter), ctrl: false, alt: false, .. } => match letter {
                '0'..='9' | '.' => return self.live_dial(*letter),
                '-' if !self.live.typed.is_empty() => return self.live_dial(*letter),
                '+' | '=' => self.live_volume(0.05),
                '-' => self.live_volume(-0.05),
                'k' => self.live_pause(),
                'm' => return self.live_act(draw::MUTE, ask),
                'f' => return self.live_act(draw::FULLSCREEN, ask),
                'a' => self.live_panel(Panel::Audio, ask),
                's' => self.live_panel(Panel::Subtitles, ask),
                'i' => self.live_panel(Panel::Info, ask),
                'g' => self.live_panel(Panel::Mini, ask),
                'h' => self.live_panel(Panel::Recent, ask),
                'o' => self.live_options(ask),
                'l' => self.live_now(),
                'n' => return self.live_act(draw::SKIP, ask),
                '[' => self.live_seek(at - SKIP),
                ']' => self.live_seek(at + SKIP * 3.0),
                _ => return false,
            },
            Event::Key { key: Key::Named(key), ctrl: false, .. } => match key {
                NamedKey::PageUp | NamedKey::ChannelUp | NamedKey::MediaNextTrack => self.live_zap(1),
                NamedKey::PageDown | NamedKey::ChannelDown | NamedKey::MediaPreviousTrack => self.live_zap(-1),
                NamedKey::Enter if !self.live.typed.is_empty() => self.live_dialled(),
                NamedKey::Enter => watch.show(),
                NamedKey::Backspace | NamedKey::LastChannel => return self.live_go_last(),
                NamedKey::Info => self.live_panel(Panel::Info, ask),
                NamedKey::ContextMenu => self.live_options(ask),
                NamedKey::Record => return self.live_act(draw::RECORD, ask),
                NamedKey::MediaRewind => self.live_seek(at - SKIP * 3.0),
                NamedKey::MediaFastForward => self.live_seek(at + SKIP * 3.0),
                NamedKey::MediaStop => self.live_stop(),
                NamedKey::VolumeMute => return self.live_act(draw::MUTE, ask),
                NamedKey::VolumeUp => self.live_volume(0.05),
                NamedKey::VolumeDown => self.live_volume(-0.05),
                NamedKey::Green => self.live_next_set(-1),
                NamedKey::Yellow => self.live_next_set(1),
                NamedKey::Blue => self.live_panel(Panel::Channels, ask),
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    /// Types into the list's field, or takes the last letter away.
    fn live_find(&mut self, words: Option<&str>, ask: &mut Ask) {
        match words {
            Some(words) if self.live.find.chars().count() < 60 => {
                self.live.find.extend(words.chars().filter(|letter| !letter.is_control()));
            }
            Some(_) => {}
            None => {
                self.live.find.pop();
            }
        }
        if let Some(watch) = &mut self.live.watch {
            (watch.scrolled, watch.fresh) = (None, true);
        }
        ask.focus(NodeId::of(draw::FIND));
    }

    fn live_volume(&mut self, by: f64) {
        let Some(player) = &mut self.player else { return };
        let volume = (player.volume() + by).clamp(0.0, 1.0);
        player.set_volume(volume);
        self.live_say(format!("Volume {} %", (volume * 100.0).round() as i64), false);
    }

    /// Nothing of the app is seen: the channel stops, so that no tuner is held for nobody, unless it may play on.
    fn live_hidden(&mut self) -> bool {
        self.live.hidden = true;
        let Some(watch) = &self.live.watch else { return false };
        // This device may have its own mind about that, from the guide's settings.
        let goes_on = match self.here.get(MODULE, "guideBackground").and_then(serde_json::Value::as_str) {
            Some("1") => true,
            Some("0") => false,
            _ => watch.tuned.as_ref().is_some_and(|tuned| tuned.background_play),
        };
        // In the system's small window it is still seen.
        if (goes_on || self.own.small) && watch.place != Place::Preview {
            return false;
        }
        if let Some(player) = &mut self.player {
            player.stop();
        }
        self.live_left(watch);
        self.live.away = true;
        if let Some(watch) = &mut self.live.watch {
            watch.next_tick = Instant::now() + Duration::from_secs(86_400);
        }
        false
    }

    fn live_shown(&mut self) -> bool {
        self.live.hidden = false;
        if std::mem::take(&mut self.live.away) {
            self.live_again();
        }
        false
    }

    /// One of live TV's own buttons. `false` when it is another's.
    /// The guide's menu: the tools its page has, and what there is to say about the preview.
    fn live_tools_menu(&mut self, ask: &mut Ask) {
        let mut entries = self.live.tools.clone();
        let shown = self.page().and_then(witty_page::Page::grid_preview).is_some();
        let own: &[(&str, &str)] = if shown {
            &[("Larger preview", "larger"), ("Smaller preview", "smaller"), ("Hide the preview", "hide")]
        } else {
            &[("Show the preview", "show"), ("Hide the preview", "hide")]
        };
        entries.extend(own.iter().map(|(label, what)| {
            let action = witty_screens::Action::command("app.guide", *what);
            ((*label).to_owned(), Deed { action, ..Deed::default() })
        }));
        if self.page().is_some_and(|page| page.document().personal.as_ref().is_some_and(|info| info.editable)) {
            let action = witty_screens::Action::command(super::CUSTOMISE_OP, "");
            entries.push(("Customise this page".into(), Deed { action, ..Deed::default() }));
        }
        let action = witty_screens::Action::command("refresh", "");
        entries.push(("Ask for this page again".into(), Deed { action, ..Deed::default() }));
        self.open_menu("Guide".into(), entries, ask);
    }

    /// An entry of the guide's menu about the preview.
    pub(super) fn live_guide_own(&mut self, what: &str, ask: &mut Ask) {
        let name = match what {
            "larger" => draw::PREVIEW_LARGER,
            "smaller" => draw::PREVIEW_SMALLER,
            "hide" => draw::PREVIEW_HIDE,
            _ => draw::PREVIEW_SHOW,
        };
        self.live_act(name, ask);
    }

    pub(super) fn live_act(&mut self, name: &'static str, ask: &mut Ask) -> bool {
        let full = matches!(self.screen, Screen::Live);
        if full && let Some(at) = screens::numbered_by(name, screens::CHOOSE) {
            self.live_picked(at, ask);
            return true;
        }
        if full && let Some(at) = screens::numbered_by(name, screens::SEEK) {
            let span = self.live.watch.as_ref().and_then(|watch| draw::span(watch, self.live.channel(&watch.key)));
            if let Some((start, end)) = span {
                self.live_seek(start + (end - start) * (at as f64 + 0.5) / screens::SEEK_PARTS as f64);
            }
            return true;
        }
        // A press on a panel, beside what is in it.
        if full && name == screens::SHEET {
            return true;
        }
        if !name.starts_with("live/") {
            return false;
        }
        let at = self.live.watch.as_ref().map_or(0.0, |watch| watch.at());
        match name {
            draw::REMINDER_DISMISS => self.live_dismiss(),
            draw::REMINDER_WATCH => {
                if let Some(channel) = self.live.card.as_ref().map(|card| card.channel.clone()) {
                    self.live_dismiss();
                    self.live_watch(&channel, When::Now, Place::Full);
                }
            }
            draw::TOOLS => self.live_tools_menu(ask),
            draw::PREVIEW_SHOW => self.live_setting("guidePreview", json!("highlight")),
            draw::PREVIEW_HIDE => {
                self.live_stop();
                self.live_setting("guidePreview", json!("off"));
            }
            draw::PREVIEW_SOUND => {
                let muted = self.page().and_then(witty_page::Page::grid_preview).is_some_and(|preview| preview.muted);
                self.live_setting("guidePreviewSound", json!(muted));
            }
            draw::PREVIEW_SMALLER | draw::PREVIEW_LARGER => self.live_resize(name == draw::PREVIEW_LARGER),
            draw::PREVIEW_OPEN | draw::OPEN => {
                let over = self.page().and_then(witty_page::Page::grid_preview).map(|preview| preview.route);
                let key = self.live.watch.as_ref().map(|watch| (watch.key.clone(), watch.when));
                match (key, over) {
                    (Some((key, when)), _) => self.live_watch(&key, when, Place::Full),
                    (None, Some(route)) => self.go(&route),
                    (None, None) => {}
                }
            }
            draw::MINI_PLAY => self.live_pause(),
            draw::STOP => self.live_stop(),
            // OK, a click or a tap. None of them pauses.
            draw::PICTURE => {
                let pointer = !self.tv && self.tv_hand_now() == witty_shell::Hand::Pointer;
                let stays = self.live_banner_seconds();
                if !self.live.typed.is_empty() {
                    self.live_dialled();
                } else if let Some(watch) = &mut self.live.watch {
                    if watch.panel.is_some() {
                        self.live_back();
                    } else if watch.controls() && watch.status.state != State::Paused {
                        watch.controls_until = None;
                        ask.focus(NodeId::of("picture"));
                    } else if pointer || watch.banner_until.is_some() {
                        // With keys, OK again on the banner brings the controls.
                        self.live_options(ask);
                    } else {
                        watch.banner(stays);
                    }
                }
            }
            draw::MINI => self.live_panel(Panel::Mini, ask),
            draw::RECENT => self.live_panel(Panel::Recent, ask),
            draw::TITLE => {
                let item = self.live.watch.as_ref().and_then(|watch| {
                    watch.programme(self.live.channel(&watch.key)).map(|now| now.item_id).filter(|item| *item > 0)
                });
                if let Some(item) = item {
                    self.live_stop();
                    self.go(&format!("/item/{item}"));
                }
            }
            draw::CLOSE => self.live_back(),
            draw::BACK => self.live_back(),
            draw::PLAY => self.live_pause(),
            draw::REWIND => self.live_seek(at - SKIP),
            draw::FORWARD => self.live_seek(at + SKIP_ON),
            draw::OVER => self.live_over(),
            draw::LIVE => self.live_now(),
            draw::SKIP => {
                if let Some(end) = self.live.watch.as_ref().and_then(|watch| watch.break_now()).map(|span| span.end) {
                    self.live_seek(end as f64);
                }
            }
            draw::UP => self.live_zap(1),
            draw::DOWN => self.live_zap(-1),
            draw::LAST => return self.live_go_last(),
            draw::CHANNELS => self.live_panel(Panel::Channels, ask),
            draw::INFO => self.live_panel(Panel::Info, ask),
            draw::FIND => ask.focus(NodeId::of(draw::FIND)),
            draw::EVERY => {
                self.live_choose_set("all");
                ask.focus(NodeId::of(draw::FIND));
            }
            draw::PROGRAMMES => {
                if let Some(search) = self.routes.address(MODULE, Role::Search) {
                    self.live_back();
                    self.live_back();
                    self.go(&search);
                }
            }
            // The remote's own key opens this too, so it is asked here as well.
            draw::RECORD if !self.live.allowed.is_some_and(|allowed| allowed.record) => {
                self.live_say("Recording isn't turned on for this profile.", false);
            }
            draw::RECORD => {
                self.live_recordings();
                self.live_panel(Panel::Record, ask);
            }
            draw::SETTINGS => self.live_panel(Panel::Settings, ask),
            draw::SET_BEFORE => self.live_next_set(-1),
            draw::SET_AFTER => self.live_next_set(1),
            draw::SET => {
                self.live.picking = true;
                if let Some(watch) = &mut self.live.watch {
                    (watch.scrolled, watch.fresh) = (None, true);
                }
                if let Some(first) = self.live_focus() {
                    ask.focus(first);
                }
            }
            draw::GUIDE => self.live_to_guide(),
            draw::DRESS => {
                if let Some(deed) = self.live_dress() {
                    self.run(deed, ask);
                }
            }
            draw::RETRY => {
                // What may be watched is asked again too: that may be what changed.
                if let Some(watch) = &self.live.watch {
                    self.live.wanted = Some((watch.key.clone(), watch.when, Place::Full));
                    self.live_rules();
                }
            }
            draw::INSTEAD => {
                let other = self.live.watch.as_ref().and_then(|watch| match &watch.refusal {
                    Some(Refusal::Encrypted { instead, .. }) => instead.clone(),
                    _ => None,
                });
                if let Some(other) = other {
                    self.live_watch(&other.key, When::Now, Place::Full);
                }
            }
            draw::FAVOURITE => {
                let Some(key) = self.live.watch.as_ref().map(|watch| watch.key.clone()) else { return true };
                let on = !self.live.channel(&key).is_some_and(|channel| channel.favourite);
                if let Some(channel) = self.live.channels.iter_mut().find(|channel| channel.key == key) {
                    channel.favourite = on;
                }
                self.live_command("guide.favourite", key, json!({"on": on}));
            }
            draw::REMIND => {
                let known = self.live.reminder().is_some();
                let next = self.live.watch.as_ref().and_then(|watch| {
                    let next = watch.next(self.live.channel(&watch.key))?;
                    Some(format!("{}.{}", watch.key, next.start))
                });
                if let Some(item) = next {
                    let op = if known { "guide.unremind" } else { "guide.remind" };
                    self.live_command(op, item, json!({}));
                }
            }
            draw::MUTE => {
                self.live.hushed = !self.live.hushed;
                self.live_sound();
                ask.announce(if self.live.hushed { "Sound off" } else { "Sound on" });
            }
            draw::FULLSCREEN => {
                self.fullscreen = !self.fullscreen;
                ask.fullscreen(self.fullscreen);
            }
            draw::CORNER => {
                if let Some(watch) = self.live.watch.as_mut().filter(|_| !self.trail.is_empty()) {
                    (watch.place, watch.panel) = (Place::Corner, None);
                    self.settle();
                }
            }
            _ => return false,
        }
        self.waker.wake();
        ask.refresh();
        true
    }

    /// Keeps one of the guide's settings for this person, and shows the guide with it.
    fn live_setting(&mut self, key: &'static str, value: serde_json::Value) {
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || {
            let kept = api.keep_setting(MODULE, "profile", key, &value);
            let (words, bad) = kept.err().map(|problem| (problem, true)).unwrap_or_default();
            Done::Live(Box::new(Arrived::Said(words, bad)))
        });
    }

    /// The guide's own button for how live TV looks, once a guide page has sent it.
    fn live_dress(&self) -> Option<Deed> {
        self.live.tools.iter().find(|(label, _)| label.eq_ignore_ascii_case("look")).map(|(_, deed)| deed.clone())
    }

    fn live_resize(&mut self, larger: bool) {
        let Some(wide) = self.page().and_then(witty_page::Page::grid_preview).map(|preview| preview.rect.w as i64)
        else {
            return;
        };
        let next = if larger {
            SIZES.iter().find(|size| **size > wide + 10)
        } else {
            SIZES.iter().rev().find(|size| **size < wide - 10)
        };
        if let Some(next) = next {
            self.live_setting("guidePreviewSize", json!(next.to_string()));
        }
    }

    /// Keeps where focus is, for the keys that are about the highlighted programme.
    pub(super) fn live_focus_on(&mut self, id: NodeId) {
        self.live.focused = Some(id);
        if let Some(watch) = &mut self.live.watch
            && matches!(self.screen, Screen::Live)
            && watch.controls_until.is_some()
        {
            watch.show();
        }
        if matches!(self.screen, Screen::Page) && self.live_slot().is_some() {
            // The box may have another channel to play once the highlight has settled.
            self.waker.wake();
        }
    }
}

/// A settings page of the TV module's, which the app shows itself.
fn guide_settings(to: &str) -> Option<&str> {
    let page = to.strip_prefix("/settings/")?;
    let own = page.strip_prefix(MODULE).is_some_and(|rest| rest.starts_with('-'));
    (own && !page.contains(['/', '?'])).then_some(page)
}

/// Whether a page is the TV guide.
pub(super) fn is_guide(document: &witty_screens::Document) -> bool {
    fn guide(node: &witty_screens::Node) -> bool {
        node.component == "TimeGrid" || node.children.iter().any(guide)
    }
    guide(&document.root)
}

/// The channel a preview's stream is of.
fn previewed(address: &str) -> Option<&str> {
    let (_, rest) = address.split_once("/modules/wittytv/tv/")?;
    rest.split_once("/live.m3u8").map(|(key, _)| key).filter(|key| !key.is_empty() && !key.contains('/'))
}

/// A guide page sends its tools as a bar of buttons of its own, which takes rows from the guide: the buttons are taken
/// out of it, to be offered from one menu. `None`: it isn't a guide.
pub(super) fn guide_tools(document: &mut witty_screens::Document) -> Option<Vec<(String, Deed)>> {
    fn take(node: &mut witty_screens::Node, in_dock: bool, tools: &mut Vec<(String, Deed)>) {
        let in_dock = in_dock || node.component == "Dock";
        // A row's preview gives the bare stream a browser plays. The app watches the channel itself.
        if let Some(live) = node.props.get_mut("preview").and_then(|preview| preview.get_mut("live"))
            && let Some(key) = live.as_str().and_then(previewed)
        {
            *live = serde_json::Value::String(format!("/tv/watch/{key}"));
        }
        node.children.retain_mut(|node| {
            take(node, in_dock, tools);
            if node.component == "Dock" {
                return !node.children.is_empty();
            }
            if !in_dock || node.component != "Button" {
                return true;
            }
            let Some(action) = &node.action else { return true };
            let label = node.props.get("label").and_then(serde_json::Value::as_str).unwrap_or_default();
            tools.push((label.to_owned(), Deed { action: (**action).clone(), ..Deed::default() }));
            false
        });
    }
    is_guide(document).then_some(())?;
    let mut tools = Vec::new();
    take(&mut document.root, false, &mut tools);
    Some(tools)
}

/// Whether the player's words say there is nothing at the channel's address.
fn not_there(error: &str) -> bool {
    crate::video::mend::Cause::of(error) == crate::video::mend::Cause::Missing
}
