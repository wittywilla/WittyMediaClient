//! Playing on other devices, in the app: doing what a remote asks of what plays here, saying what that is, and the
//! screen of the other devices. The rules, the threads and what the screen holds are in `crate::remote`.

use witty_scene::Range;

use super::*;
use crate::remote::channel::Channel;
use crate::remote::pages::{self, Bar, Cx, Handed, View};
use crate::remote::rules::{self, CANT, END, LATE, NO_LINE, NO_TRACK, NOTHING, START, Seen};
use crate::remote::watch::Watch;
use crate::remote::wire::{Command, Device, Info, Sent, State as Said, Status as Doing, Track as Listed, VERSION};
use crate::settings::{Act, Field, Note, Press};
use crate::settings_screens::{self, Show as Shown};

pub(super) use crate::remote::pages::Do as Asked;

/// How often what plays is looked at for a remote, at most, while the window is awake anyway.
const LOOK: Duration = Duration::from_millis(500);
/// How soon after someone did something here.
const SOON: Duration = Duration::from_millis(150);
/// How long a title may take to open before the remote is told it didn't. The server waits a little longer.
const OPENS_WITHIN: Duration = Duration::from_secs(7);
/// How long the tracks and the place that came with a title are kept for a player that can't take them yet.
const WANTED_FOR: Duration = Duration::from_secs(60);
/// A place this close is the same place.
const NEAR: f64 = 3.0;
/// The most tracks of a kind, and the longest name of one, that the server takes.
const MOST_TRACKS: usize = 64;
const LONGEST: usize = 80;
/// How far a finger goes before that is a direction, in points.
const SWIPE: f32 = 24.0;

/// The screen of other devices, and the screen it is over, which Back goes to.
pub(super) struct Over {
    view: View,
    under: Screen,
}

impl Over {
    /// A bar of the page, by its number.
    fn bar(&self, at: usize) -> Option<(String, Bar, Range)> {
        let bars = self.view.drawn.iter().filter_map(|act| match act {
            Act::Press(Press::Remote(Asked::Slide(id, bar, range))) => Some((id.clone(), *bar, *range)),
            _ => None,
        });
        bars.into_iter().nth(at)
    }
}

/// What came back from the server.
pub(super) enum Arrived {
    Info(Result<Info, String>),
    Did(What, Result<Sent, String>),
    Titles(Vec<(String, String)>),
    /// The picture of a title, by its id.
    Picture(String, Option<String>),
}

/// What was asked of another device.
pub(super) enum What {
    Sent,
    /// To play a title from its page.
    Began {
        name: String,
    },
    /// To play this title, which plays here.
    Gave {
        item: String,
        name: String,
    },
    /// To let this device have what it plays.
    Took {
        name: String,
    },
}

/// A place and tracks asked for with a title, given to its player once that can take them.
struct Wanted {
    item: String,
    /// How loud it begins, when the remote says.
    level: Option<f64>,
    position: Option<f64>,
    audio: Option<String>,
    subtitle: Option<String>,
    told_film: bool,
    until: Instant,
}

/// A title a remote asked for that hasn't opened yet.
struct Opening {
    id: String,
    item: String,
    until: Instant,
}

/// The tracks of what plays, read again when something was done or another title plays.
#[derive(Default)]
struct Lists {
    of: (String, bool),
    audio: Vec<Choice>,
    subtitles: Vec<Choice>,
}

/// What is held on the screen of devices.
#[derive(Clone, Copy)]
enum Grip {
    /// A bar, by its number on the page, and where it begins and how long it is.
    Bar(usize, f32, f32),
    /// The surface for a finger, and where that came down once that is known.
    Pad(Option<(f32, f32)>),
}

#[derive(Default)]
pub(super) struct Remote {
    info: Option<Info>,
    channel: Option<Channel>,
    /// The app is not on the screen.
    away: bool,
    told: Option<(Said, Instant)>,
    look_at: Option<Instant>,
    lists: Lists,
    wanted: Option<Wanted>,
    opening: Option<Opening>,
    watch: Option<Watch>,
    devices: Option<Vec<Device>>,
    /// What has focus on the screen of devices.
    pub(super) focus: Option<NodeId>,
    /// What a finger or the mouse holds on the screen of devices.
    grip: std::cell::Cell<Option<Grip>>,
    failed: Option<String>,
    /// How far the server's clock is ahead of this one's, in milliseconds.
    ahead: i64,
    /// Counts the sign-ins, so an answer to one that is over isn't taken for this one's.
    turn: u32,
}

impl Remote {
    /// The person did something here, which a remote may show. While nothing plays there is nothing to show, and what
    /// starts to play is seen when it does.
    pub(super) fn stir(&mut self) {
        if self.told.as_ref().is_some_and(|(told, _)| told.status != Doing::Idle) {
            self.lists.of = Default::default();
            self.look_by(SOON);
        }
    }

    pub(super) fn is_away(&self) -> bool {
        self.away
    }

    /// Whether this profile may play on other devices, for the buttons that offer it.
    pub(super) fn offered(&self) -> bool {
        self.info.is_some_and(|info| info.enabled && info.can_control)
    }

    fn look_by(&mut self, within: Duration) {
        let by = Instant::now() + within;
        self.look_at = Some(self.look_at.map_or(by, |at| at.min(by)));
    }

    /// Where a title that opens now was asked to start.
    pub(super) fn place_of(&mut self, item: &str) -> Option<f64> {
        self.wanted.as_mut().filter(|wanted| wanted.item == item)?.position.take()
    }
}

/// A name no longer than the server takes.
fn short(words: &str) -> String {
    let mut end = words.len().min(LONGEST);
    while !words.is_char_boundary(end) {
        end -= 1;
    }
    words[..end].to_owned()
}

/// The name a track goes by in a remote: the server's number for it where it has one.
fn id_of(choice: &Choice) -> Option<String> {
    choice.id.map(|id| choice.served.map_or_else(|| format!("e{id}"), |served| served.to_string()))
}

fn named(choices: &[Choice]) -> Vec<Listed> {
    choices
        .iter()
        .filter_map(|choice| {
            Some(Listed { id: id_of(choice)?, label: Some(short(&choice.label)), lang: choice.language.clone() })
        })
        .take(MOST_TRACKS)
        .collect()
}

fn chosen(choices: &[Choice]) -> Option<String> {
    choices.iter().find(|choice| choice.chosen).and_then(id_of)
}

/// This device's clock, in milliseconds.
fn now_ms() -> i64 {
    i64::try_from(now()).unwrap_or(i64::MAX)
}

/// Takes away what was over a screen. What that screen was for may have come to its end meanwhile.
pub(super) fn uncovered(app: &mut Client, under: Screen) {
    match under {
        // What it was opened over may have come to its end.
        Screen::Player if app.film.is_none() => app.settle(),
        Screen::Disc => match &mut app.disc {
            Some(deck) => {
                deck.corner = false;
                app.screen = Screen::Disc;
            }
            None => app.settle(),
        },
        Screen::Player => {
            app.screen = Screen::Player;
            app.show_if_music();
        }
        under => app.screen = under,
    }
}

impl Client {
    /// The sign-in is over: this device leaves everyone's list.
    pub(super) fn remote_signed_out(&mut self) {
        self.remote = Remote { away: self.remote.away, turn: self.remote.turn + 1, ..Remote::default() };
    }

    /// Asks what the server allows, at first and when its settings or the account changed.
    pub(super) fn remote_ask(&mut self) {
        // One that ended for good may be welcome again.
        if self.remote.channel.as_ref().is_some_and(Channel::over) {
            self.remote.channel = None;
        }
        let Some(api) = self.api.clone() else { return };
        let turn = self.remote.turn;
        self.work.start(move || {
            Done::Remote(turn, Box::new(Arrived::Info(api.remote_info().map_err(|failed| failed.words))))
        });
    }

    pub(super) fn remote_away(&mut self, away: bool) {
        self.remote.away = away;
        self.remote_keep();
    }

    fn remote_kind(&self) -> &'static str {
        let small = self.viewport.as_ref().is_some_and(|view| view.size.0.min(view.size.1) < 600.0);
        match () {
            () if self.tv || cfg!(any(target_os = "tvos", vega)) => "tv",
            () if !cfg!(any(target_os = "android", any(target_os = "ios", target_os = "visionos"))) => "desktop",
            () if small => "phone",
            () => "tablet",
        }
    }

    fn remote_target(&self) -> bool {
        self.prefs.steered != Some(false)
    }

    /// The channel is open while others may play here, and the app is on the screen or plays something.
    fn remote_keep(&mut self) {
        let playing = self.film.is_some() || self.disc.is_some();
        let want =
            self.remote.info.is_some_and(|info| info.enabled) && self.remote_target() && (!self.remote.away || playing);
        match (&self.api, &self.remote.channel) {
            (Some(api), None) if want => {
                let api = api.clone();
                let state = self.remote_state();
                self.remote.channel = Some(Channel::start(&api, self.remote_kind(), state.clone(), &self.waker));
                self.remote.told = Some((state, Instant::now()));
            }
            (_, Some(_)) if !want => (self.remote.channel, self.remote.told) = (None, None),
            _ => {}
        }
    }

    /// What plays here, by its number in the library.
    pub(super) fn playing_item(&self) -> Option<&str> {
        match (&self.disc, &self.film) {
            (Some(deck), _) => Some(deck.item()),
            (None, Some(film)) => Some(film.item.as_str()).filter(|item| !item.is_empty()),
            (None, None) => None,
        }
    }

    /// The queue it plays in here, and where in it. One title is no queue.
    pub(super) fn playing_queue(&self) -> Option<(Vec<String>, usize)> {
        let (queue, item) = (self.queue.as_ref()?, self.playing_item()?);
        let at = queue::current_index(queue).filter(|_| queue::is_playing(queue, item) && queue.items.len() > 1)?;
        let all: Vec<String> = queue.items.iter().map(|entry| entry.item_id.clone()).collect();
        Some(rules::part_of(&all, at))
    }

    /// What this device does, as others are told it.
    fn remote_state(&mut self) -> Said {
        let Some(item) = self.playing_item().map(str::to_owned) else {
            return Said { v: VERSION, ..Said::default() };
        };
        let (queue, queue_index) = self.playing_queue().map_or((Vec::new(), None), |(queue, at)| (queue, Some(at)));
        let status = self.player.as_ref().map(|player| player.status()).unwrap_or_default();
        let sound = self.player.as_ref().map(|player| (player.volume(), player.speed()));
        let mut said = match (&self.disc, &self.film) {
            (Some(deck), _) => deck.said(&status),
            (None, Some(film)) => {
                let of = (film.playback.clone() + &film.item, film.applied);
                if self.remote.lists.of != of
                    && let Some(player) = &self.player
                {
                    self.remote.lists = Lists {
                        of,
                        audio: tracks::choices(&film.audio, &player.tracks(Kind::Audio)),
                        subtitles: tracks::choices(&film.subtitles, &player.tracks(Kind::Subtitles)),
                    };
                }
                let lists = &self.remote.lists;
                let duration = status.duration.or(film.duration).filter(|all| *all > 0.0);
                let picture = !film.audio_only;
                Said {
                    status: match status.state {
                        State::Playing => Doing::Playing,
                        State::Loading => Doing::Buffering,
                        State::Paused | State::Ended | State::Failed => Doing::Paused,
                    },
                    position_sec: duration.map(|_| status.position.max(0.0)),
                    duration_sec: duration,
                    muted: Some(film.hushed),
                    audio: chosen(&lists.audio).filter(|_| picture),
                    subtitle: picture.then(|| chosen(&lists.subtitles).unwrap_or_else(|| "off".into())),
                    audio_tracks: if picture { named(&lists.audio) } else { Vec::new() },
                    subtitle_tracks: if picture { named(&lists.subtitles) } else { Vec::new() },
                    ..Said::default()
                }
            }
            (None, None) => Said::default(),
        };
        (said.v, said.item_id, said.queue, said.queue_index) = (VERSION, Some(item), queue, queue_index);
        (said.volume, said.rate) = (sound.map(|(volume, _)| volume), sound.map(|(_, speed)| speed));
        if self.disc.is_some() {
            said.muted = Some(self.disc_hushed);
        }
        said
    }

    // ---- What a remote asks of this device ------------------------------------------------------------------------

    pub(super) fn remote_wake(&mut self, ask: &mut Ask) {
        let now = Instant::now();
        self.remote_keep();
        while let Some(command) = self.remote.channel.as_ref().and_then(Channel::heard) {
            log::debug!("A remote asks: {}", command.kind);
            match self.carry_out(&command, ask) {
                Ok(true) => self.remote_answer(command.id, Ok(())),
                // Answered once its player is here.
                Ok(false) => {}
                Err(words) => self.remote_answer(command.id, Err(words)),
            }
            self.remote.stir();
            ask.refresh();
        }
        self.remote_opened(now);
        self.remote_watch(ask);
        // An app where nothing plays has nothing to look at, and sleeps until something wakes it.
        let idle = self.playing_item().is_none()
            && self.remote.told.as_ref().is_none_or(|(told, _)| told.status == Doing::Idle);
        if self.remote.wanted.is_none() && (idle || self.remote.channel.is_none()) {
            self.remote.look_at = None;
        } else if self.remote.look_at.is_some_and(|at| at <= now) {
            self.remote.look_at = None;
            self.remote_settle(now, ask);
            self.remote_tell();
        } else {
            // Whatever woke the window may have changed what plays. This is the one more look that takes.
            self.remote.look_by(LOOK);
        }
    }

    fn remote_answer(&self, id: String, result: Result<(), String>) {
        if let Some(channel) = &self.remote.channel {
            channel.answer(id, result);
        }
    }

    fn remote_tell(&mut self) {
        let state = self.remote_state();
        let news = self
            .remote
            .told
            .as_ref()
            .is_none_or(|(told, since)| rules::is_news(told, since.elapsed().as_secs_f64(), &state));
        if let Some(channel) = self.remote.channel.as_ref().filter(|_| news) {
            channel.tell(state.clone());
            self.remote.told = Some((state, Instant::now()));
        }
    }

    /// Does what a remote asked. `false` when the answer comes once the title has opened.
    fn carry_out(&mut self, command: &Command, ask: &mut Ask) -> Result<bool, String> {
        self.someone_there();
        match command.kind.as_str() {
            "play" => return self.remote_play(command),
            "navigate" => return self.remote_key(command.key.as_deref().unwrap_or_default(), ask).map(|()| true),
            "type" => self.remote_type(command.text.as_deref().unwrap_or_default(), ask)?,
            "stop" => {
                (self.remote.wanted, self.remote.opening) = (None, None);
                self.end_disc(false);
                self.stop_film();
                self.live_stop();
                return Ok(true);
            }
            _ => {}
        }
        if self.playing_item().is_none() {
            return Err(NOTHING.into());
        }
        match command.kind.as_str() {
            "next" => self.remote_step(true)?,
            "previous" => self.remote_step(false)?,
            "volume" => {
                let level = command.level.filter(|level| level.is_finite()).ok_or(CANT)?.clamp(0.0, 1.0);
                if let Some(player) = &mut self.player {
                    player.set_volume(level);
                }
                if level > 0.0 {
                    self.hush(false);
                }
            }
            "mute" => {
                let now =
                    if self.disc.is_some() { self.disc_hushed } else { self.film.as_ref().is_some_and(|f| f.hushed) };
                self.hush(command.muted.unwrap_or(!now));
            }
            "rate" => {
                let rate = command.rate.filter(|rate| rate.is_finite()).ok_or(CANT)?;
                let rate = witty_player::within(rate);
                if self.disc.is_some() {
                    if let Some(player) = &mut self.player {
                        player.set_speed(rate);
                    }
                } else {
                    self.set_speed(rate, ask);
                }
            }
            _ if self.disc.is_some() => {
                let command = command.clone();
                self.with_disc(|deck, hands, now| deck.steer(&command, hands, now)).unwrap_or(Ok(()))?;
                self.disc_asked(ask);
            }
            "resume" | "pause" => self.set_paused(command.kind == "pause"),
            "seek" => {
                let status = self.player.as_ref().map(|player| player.status()).unwrap_or_default();
                let length = status.duration.or(self.film.as_ref().and_then(|film| film.duration));
                self.seek_seconds(rules::seek_to(command, status.position, length).ok_or(CANT)?);
            }
            "audio" => self.remote_track(Kind::Audio, command.audio.as_deref())?,
            "subtitle" => self.remote_track(Kind::Subtitles, command.subtitle.as_deref())?,
            _ => return Err(CANT.into()),
        }
        Ok(true)
    }

    /// Sound off, or on again, for what plays now.
    pub(super) fn hush(&mut self, off: bool) {
        let mut filtered = false;
        match (&mut self.disc, &mut self.film) {
            (Some(deck), _) => {
                deck.hush(self.muted || off);
                self.disc_hushed = off;
            }
            (None, Some(film)) => (film.hushed, filtered) = (off, film.view.muted),
            (None, None) => return,
        }
        if let Some(player) = &mut self.player {
            player.mute(self.muted || off || filtered);
        }
    }

    fn set_paused(&mut self, paused: bool) {
        let (Some(film), Some(player)) = (&mut self.film, &self.player) else { return };
        film.status = player.status();
        if (film.status.state == State::Paused) != paused {
            self.play_pause();
        }
    }

    /// Another track of the film's. Not kept as what this device likes: whoever holds the remote may be someone else.
    fn remote_track(&mut self, kind: Kind, id: Option<&str>) -> Result<(), String> {
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return Err(NOTHING.into()) };
        if film.audio_only {
            return Err(CANT.into());
        }
        let served = if kind == Kind::Audio { &film.audio } else { &film.subtitles };
        let list = tracks::choices(served, &player.tracks(kind));
        let track = match id {
            Some("off") if kind == Kind::Subtitles => None,
            Some(id) => {
                let found = list.iter().find(|choice| id_of(choice).as_deref() == Some(id));
                Some(found.and_then(|choice| choice.id).ok_or(NO_TRACK)?)
            }
            None => return Err(CANT.into()),
        };
        player.select(kind, track);
        self.remote.lists.of = Default::default();
        // The sheet that is open shows what was chosen.
        if let Some(tab) = self.film.as_ref().and_then(|film| film.sheet.as_ref()).map(|sheet| sheet.tab) {
            self.open_sheet(tab);
        }
        Ok(())
    }

    /// Next and previous step the queue; with none, a disc has its chapters and a film what the server says follows it.
    fn remote_step(&mut self, forward: bool) -> Result<(), String> {
        let position = self.player.as_ref().map_or(0.0, |player| player.status().position);
        let item = self.playing_item().unwrap_or_default();
        let steps = self
            .queue
            .as_ref()
            .filter(|queue| queue::is_playing(queue, item) && queue.items.len() > 1)
            .map(queue::steps);
        let Some(steps) = steps else {
            if self.disc.is_some() {
                let command = Command::new(if forward { "next" } else { "previous" });
                return self.with_disc(|deck, hands, now| deck.steer(&command, hands, now)).unwrap_or(Ok(()));
            }
            if !forward {
                self.seek_seconds(0.0);
            } else if self.film.as_ref().is_some_and(|film| film.next.is_some()) {
                self.next_now();
            } else {
                return Err(END.into());
            }
            return Ok(());
        };
        if !forward && queue::previous_or_restart(position) == queue::Previous::Restart {
            if self.disc.is_some() {
                let command = Command { position_sec: Some(0.0), ..Command::new("seek") };
                return self.with_disc(|deck, hands, now| deck.steer(&command, hands, now)).unwrap_or(Ok(()));
            }
            self.seek_seconds(0.0);
        } else if forward && steps.next {
            self.save();
            self.advance(QueueDirection::Next);
        } else if !forward && steps.previous {
            self.advance(QueueDirection::Previous);
        } else {
            return Err(if forward { END } else { START }.into());
        }
        Ok(())
    }

    fn remote_key(&mut self, key: &str, ask: &mut Ask) -> Result<(), String> {
        use witty_shell::NamedKey;
        ask.press(match key {
            "up" => NamedKey::ArrowUp,
            "down" => NamedKey::ArrowDown,
            "left" => NamedKey::ArrowLeft,
            "right" => NamedKey::ArrowRight,
            "select" => NamedKey::Enter,
            "back" => NamedKey::Escape,
            "menu" => NamedKey::ContextMenu,
            "home" => {
                // Out of whatever is over the pages, as Back would go, and then Home.
                for _ in 0..8 {
                    if matches!(self.screen, Screen::Page | Screen::Loading | Screen::Failed) || !self.back() {
                        break;
                    }
                }
                self.go("/");
                return Ok(());
            }
            "playpause" => {
                if self.playing_item().is_none() {
                    return Err(NOTHING.into());
                }
                if self.disc.is_some() {
                    let _ = self.with_disc(|deck, hands, now| deck.event(&Event::PlayPause, hands, now));
                    self.disc_asked(ask);
                } else {
                    self.play_pause();
                }
                return Ok(());
            }
            _ => return Err(CANT.into()),
        });
        Ok(())
    }

    /// A remote's words for the line in focus, in place of what is in it.
    fn remote_type(&mut self, words: &str, ask: &mut Ask) -> Result<(), String> {
        // On a television's search the focus is on a key of the drawn keyboard, and the words are for the field.
        let field = self.types_into(self.remote.focus, words).or(self.remote.focus).ok_or(NO_LINE)?;
        if !self.event(Event::Erase(field), ask) {
            return Err(NO_LINE.into());
        }
        // Lines are erased a letter at a time.
        for _ in 1..pages::MOST_TYPED {
            self.event(Event::Erase(field), ask);
        }
        let words: String = words.chars().filter(|letter| !letter.is_control()).take(pages::MOST_TYPED).collect();
        if !words.is_empty() {
            self.event(Event::Type(field, words), ask);
        }
        ask.refresh();
        Ok(())
    }

    fn remote_play(&mut self, command: &Command) -> Result<bool, String> {
        let (items, start) = if command.queue.is_empty() {
            (command.item_id.iter().cloned().collect::<Vec<_>>(), 0)
        } else {
            (command.queue.clone(), command.queue_index.unwrap_or(0))
        };
        let item = items.get(start).filter(|item| !item.is_empty()).cloned().ok_or(CANT)?;
        if let Some(before) = self.remote.opening.take() {
            self.remote_answer(before.id, Err(LATE.into()));
        }
        let now = Instant::now();
        self.remote.wanted = Some(Wanted {
            item: item.clone(),
            level: command.level.filter(|level| level.is_finite()).map(|level| level.clamp(0.0, 1.0)),
            position: command.position_sec.filter(|at| at.is_finite()).map(|at| at.max(0.0)),
            audio: command.audio.clone(),
            subtitle: command.subtitle.clone(),
            told_film: false,
            until: now + WANTED_FOR,
        });
        // Words about an earlier title would be taken for this one's.
        if matches!(self.screen, Screen::Message(_)) {
            self.back();
        }
        let many = items.len() > 1;
        if self.playing_item() == Some(item.as_str()) {
            // Already here: it goes to the place asked for, and plays. How loud comes before the sound does.
            self.remote_loudness(&item);
            if many {
                self.edit_queue(Edit::Start { items, start, shuffle: false }, Then::Nothing);
            }
            if self.disc.is_some() {
                let resume = Command::new("resume");
                let _ = self.with_disc(|deck, hands, now| deck.steer(&resume, hands, now));
            } else {
                self.set_paused(false);
            }
            return Ok(true);
        }
        let resume = command.position_sec.is_none();
        if many {
            self.edit_queue(Edit::Start { items, start, shuffle: false }, Then::Play { resume });
        } else {
            self.play(item.clone(), resume, None);
        }
        self.remote.opening = Some(Opening { id: command.id.clone(), item, until: now + OPENS_WITHIN });
        Ok(false)
    }

    /// Sets how loud this title begins, if a remote said so: before any of its sound.
    pub(super) fn remote_loudness(&mut self, item: &str) {
        let wanted = self.remote.wanted.as_mut().filter(|wanted| wanted.item == item);
        let Some(level) = wanted.and_then(|wanted| wanted.level.take()) else { return };
        if let Some(player) = &mut self.player {
            player.set_volume(level);
        }
    }

    /// The remote is told that a title plays once its player is here, not when it was asked for.
    /// What the sign-in screen says when the server ended the sign-in: what it cut off, when that was the remote.
    pub(super) fn signed_out_words(&self) -> &'static str {
        if matches!(self.screen, Screen::Remote(_)) {
            "Sign in again to use remote control."
        } else {
            "You were signed out. Sign in again."
        }
    }

    fn remote_opened(&mut self, now: Instant) {
        let Some(opening) = &self.remote.opening else { return };
        let result = if self.playing_item() == Some(opening.item.as_str()) {
            Ok(())
        } else if let Screen::Message(words) = &self.screen {
            Err(short(words))
        } else if let Some(words) = &self.queue_note {
            Err(short(words))
        } else if opening.until <= now {
            Err(LATE.into())
        } else {
            return;
        };
        if result.is_err() {
            self.remote.wanted = None;
        }
        if let Some(opening) = self.remote.opening.take() {
            self.remote_answer(opening.id, result);
        }
    }

    /// Gives the player what came with its title, once it can take it.
    fn remote_settle(&mut self, now: Instant, ask: &mut Ask) {
        let Some(mut wanted) = self.remote.wanted.take() else { return };
        let here = self.playing_item() == Some(wanted.item.as_str());
        if wanted.until <= now || !here && self.remote.opening.is_none() {
            return;
        }
        let more = if !here {
            true
        } else if self.disc.is_some() {
            self.settle_disc(&mut wanted, ask)
        } else if self.film.as_ref().is_some_and(|film| film.applied) {
            for (kind, id) in [(Kind::Audio, wanted.audio.take()), (Kind::Subtitles, wanted.subtitle.take())] {
                if let Some(id) = id
                    && let Err(error) = self.remote_track(kind, Some(&id))
                {
                    log::debug!("Not the track that was asked for: {error}");
                }
            }
            let position = self.player.as_ref().map_or(0.0, |player| player.status().position);
            if let Some(to) = wanted.position.take().filter(|to| (to - position).abs() > NEAR) {
                self.seek_seconds(to);
            }
            false
        } else {
            true
        };
        if more {
            self.remote.wanted = Some(wanted);
            self.remote.look_by(LOOK);
        }
    }

    /// The same for a disc, which takes one thing at a time: a new track may start its stream again. `true` while there is
    /// more to give. What it refuses is let go: it plays, which is what was asked.
    fn settle_disc(&mut self, wanted: &mut Wanted, ask: &mut Ask) -> bool {
        let Some(deck) = &self.disc else { return false };
        let status = self.player.as_ref().map(|player| player.status()).unwrap_or_default();
        let said = deck.said(&status);
        match said.status {
            Doing::Idle => return false,
            Doing::Buffering => return true,
            Doing::Playing | Doing::Paused => {}
        }
        let mut next = None;
        if said.duration_sec.is_none() {
            // In a menu. Only what goes on from a place leaves it.
            if wanted.position.is_none() || std::mem::replace(&mut wanted.told_film, true) {
                return wanted.position.is_some();
            }
            let _ = self.with_disc(|deck, hands, now| deck.to_film(hands, now));
            return true;
        }
        if let Some(audio) = wanted.audio.take() {
            if said.audio.as_ref() != Some(&audio) {
                next = Some(Command { audio: Some(audio), ..Command::new("audio") });
            }
        } else if let Some(subtitle) = wanted.subtitle.take() {
            if said.subtitle.as_ref() != Some(&subtitle) {
                next = Some(Command { subtitle: Some(subtitle), ..Command::new("subtitle") });
            }
        } else if let Some(to) = wanted.position.take()
            && (to - said.position_sec.unwrap_or(0.0)).abs() > NEAR
        {
            next = Some(Command { position_sec: Some(to), ..Command::new("seek") });
        }
        if let Some(command) = next {
            let _ = self.with_disc(|deck, hands, now| deck.steer(&command, hands, now));
            self.disc_asked(ask);
        }
        wanted.audio.is_some() || wanted.subtitle.is_some() || wanted.position.is_some()
    }

    // ---- The other devices ----------------------------------------------------------------------------------------

    pub(super) fn remote_route(&mut self, to: &str) -> bool {
        if !matches!(to, "/remote" | "native:remote") {
            return false;
        }
        self.open_remote(None);
        true
    }

    /// What plays here, to play on another device.
    pub(super) fn handed(&self) -> Option<Handed> {
        let item = self.playing_item()?.to_owned();
        Some(match (&self.disc, &self.film) {
            (None, Some(film)) => {
                Handed { item, title: film.title.clone(), kind: if film.audio_only { "audio" } else { "video" }, send: None }
            }
            _ => {
                let title = self.disc.as_ref().map(|deck| deck.heading()).unwrap_or_default();
                Handed { item, title, kind: "video", send: None }
            }
        })
    }

    /// Opens the list of other devices over what is on the screen, with what plays here to give to one of them.
    pub(super) fn open_remote(&mut self, handed: Option<Handed>) {
        if let Screen::Remote(over) = &mut self.screen {
            over.view = View::new(handed);
        } else {
            // The disc goes on meanwhile, as it does under a page.
            if let (Screen::Disc, Some(deck)) = (&self.screen, &mut self.disc) {
                deck.corner = true;
            }
            let under = std::mem::replace(&mut self.screen, Screen::Loading);
            self.screen = Screen::Remote(Box::new(Over { view: View::new(handed), under }));
        }
        if self.remote.watch.is_none()
            && let Some(api) = &self.api
        {
            self.remote.watch = Some(Watch::start(api, &self.waker));
        }
    }

    /// Back from the devices: from a remote to the list, and from there to the screen they were opened over.
    pub(super) fn remote_back(&mut self) -> bool {
        let Screen::Remote(over) = &mut self.screen else { return false };
        if over.view.open.is_some() {
            over.view.go(None);
        } else {
            self.leave_remote();
        }
        true
    }

    fn leave_remote(&mut self) {
        if !matches!(self.screen, Screen::Remote(_)) {
            return;
        }
        let Screen::Remote(over) = std::mem::replace(&mut self.screen, Screen::Loading) else { return };
        uncovered(self, over.under);
    }

    /// The others, from the server's stream, while the screen shows them.
    fn remote_watch(&mut self, ask: &mut Ask) {
        let Screen::Remote(over) = &mut self.screen else {
            (self.remote.watch, self.remote.devices, self.remote.failed) = (None, None, None);
            return;
        };
        let mut changed = over.view.tick.is_some_and(|tick| tick <= Instant::now());
        while let Some(heard) = self.remote.watch.as_ref().and_then(Watch::heard) {
            changed = true;
            match heard {
                Ok(seen) => {
                    self.remote.failed = None;
                    if let Seen::All(_, server) = &seen
                        && *server > 0
                    {
                        self.remote.ahead = server - now_ms();
                    }
                    rules::follow(self.remote.devices.get_or_insert_default(), seen);
                }
                // The list there is stays, for the short while it takes to hear again.
                Err(words) => self.remote.failed = Some(words),
            }
        }
        if changed {
            ask.refresh();
        }
    }

    /// The devices but this one.
    fn others_here(&self) -> Option<Vec<Device>> {
        let me = self.remote.channel.as_ref().and_then(Channel::id);
        let all = self.remote.devices.as_ref()?.iter();
        Some(all.filter(|one| !one.this_session && Some(&one.id) != me.as_ref()).cloned().collect())
    }

    pub(super) fn remote_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let others = self.others_here();
        let cx = Cx {
            allowed: self.remote.info.map(|info| info.enabled && info.can_control),
            off: self.remote.info.is_some_and(|info| !info.enabled),
            signed_in: self.api.is_some(),
            devices: others.as_deref(),
            failed: self.remote.failed.as_deref(),
            now: now_ms() + self.remote.ahead,
            target: self.remote_target(),
            low: self.prefs.play_on_bar == Some(true),
            hides: self.hides(),
        };
        let touch = !viewport.tv && cfg!(any(target_os = "android", any(target_os = "ios", target_os = "visionos")));
        let Screen::Remote(over) = &mut self.screen else { unreachable!("only asked for while it is open") };
        let view = &mut over.view;
        view.touch = touch;
        let playing = view.open.as_ref().and_then(|id| others.as_ref()?.iter().find(|device| device.id == *id));
        let playing = playing.filter(|device| !device.hidden).and_then(|device| device.state.item_id.clone());
        if view.picture.as_ref().map(|(item, _)| item) != playing.as_ref() {
            view.picture = playing.clone().map(|item| (item, None));
            if let (Some(item), Some(api)) = (playing, self.api.clone()) {
                let turn = self.remote.turn;
                self.work.start(move || {
                    let url = api.poster_of(&item);
                    Done::Remote(turn, Box::new(Arrived::Picture(item, url)))
                });
            }
        }
        let (items, title) = (pages::items(view, &cx), pages::title(view, &cx));
        view.drawn = crate::settings::acts_of(&items);
        let moves = |device: &Device| device.state.status == Doing::Playing && device.state.position_sec.is_some();
        let open = view.open.as_ref().and_then(|id| cx.devices?.iter().find(|device| device.id == *id));
        view.tick = open.filter(|device| moves(device)).map(|_| Instant::now() + TICK);
        let fresh = std::mem::take(&mut view.fresh);
        if let Some(before) = before
            && !fresh
            && before.id == NodeId::of(&title)
        {
            view.scrolled = before.scrollers.first().map(|list| list.offset);
        }
        let show = Shown {
            title: &title,
            items: &items,
            note: view.note.as_ref(),
            busy: view.busy,
            scrolled: view.scrolled,
            fresh,
            names: &self.page_theme,
            over: "",
            leaving: "Back",
        };
        screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            settings_screens::page(viewport, theme, text, &show)
        })
    }

    /// A button of the screen of devices. `true` when it was one.
    pub(super) fn remote_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        if name == screens::PLAY_ON {
            let now = self.handed();
            self.open_remote(now);
            ask.refresh();
            return true;
        }
        let Screen::Remote(over) = &self.screen else { return false };
        if name == settings_screens::BACK {
            return self.back();
        }
        if let Some((bar, along)) = settings_screens::slid(name) {
            if let Some((id, bar, range)) = over.bar(bar) {
                self.remote_slide(id, bar.to(range.min + (range.max - range.min) * along));
                ask.refresh();
            }
            return true;
        }
        let Some(at) = settings_screens::which(name) else { return false };
        match over.view.drawn.get(at).cloned() {
            Some(Act::Press(Press::Remote(what))) => self.remote_do(what),
            // Enter in the line sends it.
            Some(Act::Field(Field::RemoteText)) => {
                if let Some(id) = over.view.open.clone() {
                    let words = Command { text: Some(over.view.typed.clone()), ..Command::new("type") };
                    self.remote_do(Asked::Send(id, words));
                }
            }
            _ => return true,
        }
        ask.refresh();
        true
    }

    /// Typed into the line of words for the other screen, or its last letter taken away.
    pub(super) fn remote_typed(&mut self, id: NodeId, words: Option<&str>) -> bool {
        let Screen::Remote(over) = &mut self.screen else { return false };
        let is_line = over.view.drawn.iter().enumerate().any(|(at, act)| {
            matches!(act, Act::Field(Field::RemoteText)) && settings_screens::act_name(at).is_some_and(|name| NodeId::of(name) == id)
        });
        if !is_line {
            return false;
        }
        let typed = &mut over.view.typed;
        match words {
            Some(words) => {
                let more = words.chars().filter(|letter| !letter.is_control());
                *typed = typed.chars().chain(more).take(pages::MOST_TYPED).collect();
            }
            None => drop(typed.pop()),
        }
        true
    }

    /// Left, right or a number for the bar that has focus, or that a screen reader names. `false` when none has.
    pub(super) fn remote_bar(&mut self, event: &Event) -> bool {
        let Screen::Remote(over) = &self.screen else { return false };
        let id = if let Event::SetValue(id, _) = event { Some(*id) } else { self.remote.focus };
        let bar = over.view.drawn.iter().enumerate().find_map(|(at, act)| match act {
            Act::Press(Press::Remote(Asked::Slide(device, bar, range)))
                if settings_screens::act_name(at).map(NodeId::of) == id =>
            {
                Some((device.clone(), *bar, *range))
            }
            _ => None,
        });
        let Some((device, bar, range)) = bar else { return false };
        let command = match event {
            Event::Left => bar.step(range, false),
            Event::Right => bar.step(range, true),
            Event::SetValue(_, to) => bar.to(to.clamp(range.min, range.max)),
            _ => return false,
        };
        self.remote_slide(device, command);
        true
    }

    /// Whether a press on this holds on to it: a bar, to move along it, or the surface for a finger.
    pub(super) fn remote_grabs(&self, scene: &Scene, id: NodeId) -> bool {
        let Screen::Remote(over) = &self.screen else { return false };
        let grip = if id == NodeId::of(settings_screens::PAD) {
            Some(Grip::Pad(None))
        } else {
            settings_screens::bar_of(scene, id)
                .filter(|(bar, _)| over.bar(*bar).is_some())
                .map(|(bar, rect)| Grip::Bar(bar, rect.x, rect.w))
        };
        self.remote.grip.set(grip);
        grip.is_some()
    }

    /// What is held is here now. It is sent once it is let go: until then the number beside the bar moves with it.
    /// `false` when nothing of this screen is held.
    pub(super) fn remote_grabbed(&mut self, x: f32, y: f32, done: bool, ask: &mut Ask) -> bool {
        let Some(grip) = self.remote.grip.get() else { return false };
        if done {
            self.remote.grip.set(None);
        }
        let Screen::Remote(over) = &mut self.screen else { return true };
        match grip {
            Grip::Bar(at, left, width) => {
                let Some((id, bar, range)) = over.bar(at) else { return true };
                let along = f64::from(((x - left) / width.max(1.0)).clamp(0.0, 1.0));
                let to = range.min + (range.max - range.min) * along;
                over.view.held = (!done).then_some((bar, to));
                if done {
                    self.remote_slide(id, bar.to(to));
                }
                ask.refresh();
            }
            Grip::Pad(from) => {
                let (from_x, from_y) = from.unwrap_or((x, y));
                if !done {
                    self.remote.grip.set(Some(Grip::Pad(Some((from_x, from_y)))));
                    return true;
                }
                let (dx, dy) = (x - from_x, y - from_y);
                let key = match (dx.abs().max(dy.abs()) < SWIPE, dx.abs() > dy.abs()) {
                    (true, _) => "select",
                    (false, true) if dx > 0.0 => "right",
                    (false, true) => "left",
                    (false, false) if dy > 0.0 => "down",
                    (false, false) => "up",
                };
                if let Some(id) = over.view.open.clone() {
                    self.remote_do(Asked::Send(id, Command { key: Some(key.into()), ..Command::new("navigate") }));
                }
            }
        }
        true
    }

    /// The loudness is shown at once, so that the next step goes on from it.
    fn remote_slide(&mut self, id: String, command: Command) {
        let device = self.remote.devices.iter_mut().flatten().find(|device| device.id == id);
        if let (Some(device), Some(level)) = (device, command.level) {
            (device.state.volume, device.state.muted) = (Some(level), Some(false));
        }
        self.remote_do(Asked::Send(id, command));
    }

    pub(super) fn remote_do(&mut self, what: Asked) {
        let device = |id: &str| self.remote.devices.as_ref()?.iter().find(|device| device.id == id).cloned();
        match what {
            Asked::Show => self.open_remote(None),
            Asked::Allow(on) => {
                self.prefs.steered = (!on).then_some(false);
                self.prefs.store(&mut self.here, self.folder.as_deref());
                self.remote_keep();
            }
            Asked::PlaceButton(low) => {
                self.prefs.play_on_bar = low.then_some(true);
                self.prefs.store(&mut self.here, self.folder.as_deref());
            }
            Asked::Open(id) => {
                if let Screen::Remote(over) = &mut self.screen {
                    over.view.go(Some(id));
                }
            }
            Asked::Queue => self.remote_queue(),
            // The bar itself: it is moved with the arrows, or pressed where it is to be.
            Asked::Slide(..) => {}
            Asked::Send(id, command) => {
                self.remote_ask_of(What::Sent, move |api| api.send_remote(&id, &command));
            }
            Asked::Give(id) if self.remote_sending().is_some() => {
                let Some((device, (items, start))) = device(&id).zip(self.remote_sending()) else { return };
                let Some(item) = items.get(start).cloned() else { return };
                let many = items.len() > 1;
                // No place is sent: the other device begins where this profile left off, as it would by itself.
                let command = Command {
                    item_id: (!many).then(|| item.clone()),
                    queue: if many { items } else { Vec::new() },
                    queue_index: many.then_some(start),
                    ..Command::new("play")
                };
                self.remote_ask_of(What::Began { name: device.name }, move |api| api.send_remote(&id, &command));
            }
            Asked::Give(id) => {
                let Some((device, now)) = device(&id).zip(self.handed()) else {
                    return self.remote_say(Some(("Nothing plays here any more.".into(), true)));
                };
                let state = self.remote_state();
                let command = Command {
                    item_id: state.queue.is_empty().then(|| now.item.clone()),
                    queue: state.queue,
                    queue_index: state.queue_index,
                    position_sec: state.position_sec,
                    // A single track is no choice, and the other device may number an engine's own otherwise.
                    audio: state.audio.filter(|id| state.audio_tracks.len() > 1 && !id.starts_with('e')),
                    subtitle: state.subtitle.filter(|id| !state.subtitle_tracks.is_empty() && !id.starts_with('e')),
                    ..Command::new("play")
                };
                self.remote_ask_of(What::Gave { item: now.item, name: device.name }, move |api| {
                    api.send_remote(&id, &command)
                });
            }
            Asked::Take(id) => {
                let Some(device) = device(&id) else { return };
                let took = What::Took { name: device.name.clone() };
                if let Some(me) = self.remote.channel.as_ref().and_then(Channel::id) {
                    // The server hands it over whole: the place, the tracks and the queue.
                    let command = Command { from: Some(id), ..Command::new("cast") };
                    return self.remote_ask_of(took, move |api| api.send_remote(&me, &command));
                }
                // Nothing can be sent to this device, so it opens the title itself.
                let Some(item) = device.state.item_id.clone() else { return };
                let position = rules::place_now(&device, now_ms() + self.remote.ahead);
                self.remote.wanted = Some(Wanted {
                    item: item.clone(),
                    level: None,
                    position: Some(position),
                    audio: device.state.audio.clone(),
                    subtitle: device.state.subtitle.clone(),
                    told_film: false,
                    until: Instant::now() + WANTED_FOR,
                });
                self.remote.opening =
                    Some(Opening { id: String::new(), item: item.clone(), until: Instant::now() + OPENS_WITHIN });
                self.play(item, false, None);
                self.remote_ask_of(took, move |api| api.send_remote(&id, &Command::new("stop")));
            }
        }
    }

    /// What the open list sends to the device that is chosen, when that isn't what plays here.
    fn remote_sending(&self) -> Option<(Vec<String>, usize)> {
        let Screen::Remote(over) = &self.screen else { return None };
        over.view.handed.as_ref()?.send.clone()
    }

    fn remote_ask_of(&mut self, what: What, ask: impl FnOnce(&Api) -> Result<Sent, String> + Send + 'static) {
        let Some(api) = self.api.clone() else { return };
        if let Screen::Remote(over) = &mut self.screen {
            over.view.busy = !matches!(what, What::Sent);
            over.view.note = None;
        }
        let turn = self.remote.turn;
        self.work.start(move || Done::Remote(turn, Box::new(Arrived::Did(what, ask(&api)))));
    }

    /// Shows the device's queue or puts it away, and asks what its titles are called.
    fn remote_queue(&mut self) {
        let Screen::Remote(over) = &mut self.screen else { return };
        let view = &mut over.view;
        view.queue = !view.queue;
        let open = view.open.as_ref().and_then(|id| self.remote.devices.as_ref()?.iter().find(|one| one.id == *id));
        let (true, Some(device), Some(api)) = (view.queue, open, self.api.clone()) else { return };
        let mut unknown: Vec<String> = Vec::new();
        for id in &device.state.queue {
            if id != "0" && !view.titles.contains_key(id) && !unknown.contains(id) {
                unknown.push(id.clone());
            }
        }
        // On a thread of its own, a few at a time: pictures and pages aren't kept waiting for a long queue.
        let (tell, waker, turn) = (self.work.sender(), self.waker.clone(), self.remote.turn);
        std::thread::spawn(move || {
            for some in unknown.chunks(10) {
                let titles = some
                    .iter()
                    .map(|id| (id.clone(), api.title(id).unwrap_or_else(|| "A title that is gone".into())))
                    .collect();
                if tell.send(Done::Remote(turn, Box::new(Arrived::Titles(titles)))).is_err() {
                    return;
                }
                waker.wake();
            }
        });
    }

    /// Words about what was asked, on the screen of devices while it is there, and else over the page.
    fn remote_say(&mut self, said: Option<(String, bool)>) {
        match (&mut self.screen, said) {
            (Screen::Remote(over), said) => over.view.note = said.map(|(words, bad)| Note { words, bad }),
            (_, Some((words, bad))) => self.toast = Some((words, bad, Instant::now() + TOAST)),
            (_, None) => {}
        }
    }

    pub(super) fn remote_arrived(&mut self, turn: u32, arrived: Arrived, ask: &mut Ask) {
        if turn != self.remote.turn {
            return;
        }
        match arrived {
            Arrived::Info(Ok(info)) => {
                self.remote.info = Some(info);
                self.remote_keep();
            }
            // A server without it, or one that is away for a moment: what was known goes on.
            Arrived::Info(Err(problem)) => log::info!("No playing on other devices: {problem}"),
            Arrived::Picture(item, url) => {
                if let Screen::Remote(over) = &mut self.screen
                    && over.view.picture.as_ref().is_some_and(|(wanted, _)| *wanted == item)
                {
                    over.view.picture = Some((item, url));
                }
            }
            Arrived::Titles(titles) => {
                if let Screen::Remote(over) = &mut self.screen {
                    over.view.titles.extend(titles);
                }
            }
            Arrived::Did(what, result) => {
                if let Screen::Remote(over) = &mut self.screen {
                    over.view.busy = false;
                }
                let said = match (what, result) {
                    (_, Err(problem)) => Some((problem, true)),
                    (What::Sent, Ok(_)) => None,
                    (What::Began { name }, Ok(_)) => {
                        self.leave_remote();
                        Some((format!("Playing on {name}"), false))
                    }
                    (What::Gave { item, name }, Ok(_)) => {
                        // Only once it plays there: a device that refuses leaves it playing here.
                        self.leave_remote();
                        if self.playing_item() == Some(item.as_str()) {
                            self.end_disc(false);
                            self.stop_film();
                        }
                        Some((format!("Playing on {name}"), false))
                    }
                    (What::Took { name }, Ok(Sent { source_stopped: Some(false) })) => {
                        Some((format!("It plays here now, but {name} didn't stop."), true))
                    }
                    (What::Took { .. }, Ok(_)) => None,
                };
                if let Some((words, _)) = &said {
                    ask.announce(words.clone());
                }
                self.remote_say(said);
            }
        }
        ask.refresh();
    }

    pub(super) fn remote_alarm(&self) -> Option<Instant> {
        let tick = if let Screen::Remote(over) = &self.screen { over.view.tick } else { None };
        let opening = self.remote.opening.as_ref().map(|opening| opening.until);
        [self.remote.look_at, opening, tick].into_iter().flatten().min()
    }
}
