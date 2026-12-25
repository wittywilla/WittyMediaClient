//! The app and the system around it: what the system is told of what plays, what it says back, the links and files the
//! app is opened with, and the page of what this device does with the app. What a system can do is in `crate::system`.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::SystemTime;

use super::away::inviting::Source;
use super::*;
use crate::remote::wire::Command as Asked;
use crate::system::links::{self, Link};
use crate::system::prefs::Prefs as OwnPrefs;
use crate::system::{self, Format, Heard, Inbox, Now, Shelf, System};
use crate::updates;
use crate::version::Version;
use witty_shell::{Key, NamedKey, system as around};

/// The page of what this device does with the app.
pub(super) const ROUTE: &str = "native:this-app";
const CLOSE_PAGE: &str = "own/close";
/// The clock went on this much further than the app did: the device slept.
const SLEPT: Duration = Duration::from_secs(45);
/// A computer is held awake this long after playing stops.
const AWAKE_AFTER: Duration = Duration::from_secs(30);
/// How often a television's home screen gets new rows.
const SHELF_EVERY: Duration = Duration::from_secs(900);
/// How often an app that stays open asks whether there is a newer version of it.
const LOOK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// No more links than this are opened outside the app in half a minute, whatever a page asks.
const MOST_LINKS: usize = 5;
const LINKS_WITHIN: Duration = Duration::from_secs(30);

/// What is kept of the system.
pub(super) struct Own {
    pub(super) system: Box<dyn System>,
    pub prefs: OwnPrefs,
    /// What the system was last told plays, and when.
    told: Option<(Now, Instant)>,
    /// The picture of what plays: its number, and the file once it is there.
    art: Option<(String, Option<PathBuf>)>,
    last_art: Option<PathBuf>,
    /// The film goes on in a small window of the system's.
    pub small: bool,
    /// A call or an alarm paused what was playing.
    pub(super) interrupted: bool,
    /// The title that plays and the few words about it.
    about: (String, String),
    /// More time was asked for after the app was left.
    holding: bool,
    /// The system's time is kept until then, so that the last place in a film gets to the server.
    saving_until: Option<Instant>,
    /// What the film was last held on its side as.
    held: bool,
    /// The screen was asked for the game's rate; `Some` while its new rate is still to be told to the server.
    game_screen: Option<Option<Instant>>,
    /// What was counted to find a frame rate: of what, its pictures and where it was.
    counted: Option<(String, i64, f64)>,
    /// What the screen was set to, and for what.
    matched: Option<Format>,
    matched_for: Option<String>,
    /// The app is out of sight.
    away: bool,
    /// The same on a computer: the app's own window, small and over the others.
    pub floating: bool,
    /// Until when the device is still held awake after what played stopped.
    awake_until: Option<Instant>,
    /// Whether this film is held on its side, when that was chosen for it alone.
    turned: Option<bool>,
    clock: Option<(SystemTime, Instant)>,
    /// A link that waits for someone to be signed in.
    waiting: Option<Link>,
    opened: Vec<Instant>,
    shelf_due: Option<Instant>,
    /// Whether the home screen has rows of the app's.
    shelved: bool,
    /// Asks for a newer version of the app, when the app was given a way to.
    look: Option<fn() -> Option<Version>>,
    /// The answer to the question that is out.
    looking: Option<Receiver<Option<Version>>>,
    look_due: Option<Instant>,
    /// The newer version there is, to offer.
    newer: Option<Version>,
}

impl Own {
    pub(super) fn new(waker: &Waker, folder: Option<&std::path::Path>) -> Self {
        Self {
            system: system::open(waker),
            prefs: OwnPrefs::load(folder),
            told: None,
            art: None,
            last_art: None,
            small: false,
            interrupted: false,
            about: Default::default(),
            holding: false,
            saving_until: None,
            held: false,
            game_screen: None,
            counted: None,
            matched: None,
            matched_for: None,
            away: false,
            floating: false,
            awake_until: None,
            turned: None,
            clock: None,
            waiting: None,
            opened: Vec::new(),
            shelf_due: None,
            shelved: false,
            look: None,
            looking: None,
            look_due: None,
            newer: None,
        }
    }

    /// Whether this device can be held on its side.
    pub(super) fn turns(&self) -> bool {
        self.system.has().turns
    }

    pub(super) fn attach(&mut self, window: RawWindowHandle) {
        self.system.attach(window);
        if self.prefs.tray {
            self.system.tray(true);
        }
    }

    /// The window is closing for good.
    pub(super) fn closing(&mut self, at: &witty_shell::Geometry, folder: Option<&std::path::Path>) {
        self.system.now(None);
        self.prefs.closed(at);
        self.prefs.save(folder);
    }
}

/// Where a screen of the app's own is, when the server names it by what it is.
fn place(named: &str) -> Option<String> {
    let place = match named {
        "/you" | "/profiles" => "native:profiles",
        "/pair" | "native:pair" => "native:approve",
        "native:collections" => "/collections",
        _ => {
            let (screen, about) = named.strip_prefix("native:")?.split_once('/')?;
            let at = match screen {
                "reader" => "/read/",
                "game" => "/game/",
                _ => return None,
            };
            return Some(format!("{at}{about}"));
        }
    };
    Some(place.to_owned())
}

/// A line of the page, and what it does.
#[derive(Clone, Copy, PartialEq)]
enum Line {
    Starts,
    Tray,
    Stay,
    Background,
    Hidden,
    Small,
    Turn,
    Words,
    SystemBar,
    Updates,
    Newer(Version),
}

impl Client {
    /// Whether the system puts the app away when it is left, as a phone does.
    pub(super) fn hides(&self) -> bool {
        self.own.system.has().hides
    }

    fn own_lines(&self) -> Vec<(Row, Line)> {
        let has = self.own.system.has();
        let switch = |label: &str, chosen: bool| Row {
            label: label.into(),
            chosen,
            works: true,
            look: screens::Look::Switch,
            ..Row::default()
        };
        let mut lines = Vec::new();
        if has.starts {
            lines.push((switch("Start with the computer", self.own.system.starts()), Line::Starts));
        }
        if has.tray {
            lines.push((switch("Show an icon in the tray or menu bar", self.own.prefs.tray), Line::Tray));
            if self.own.prefs.tray {
                lines.push((switch("Closing the window keeps the app there", self.own.prefs.stay), Line::Stay));
            }
        }
        if has.hides {
            let words = "A movie's sound goes on when the app is out of sight";
            lines.push((switch(words, self.viewing.background), Line::Background));
        }
        if !has.hides {
            let words = "A movie pauses when the window is out of sight";
            lines.push((switch(words, self.viewing.pause_hidden), Line::Hidden));
        }
        if has.small {
            let words = "Picture in picture when the app is left";
            lines.push((switch(words, self.viewing.small_on_leave), Line::Small));
        }
        if has.frame {
            let words = "The system's title bar, from the next start";
            lines.push((switch(words, self.own.prefs.system_bar), Line::SystemBar));
        }
        if has.updates {
            lines.push((switch("Look for new versions of this app", !self.own.prefs.no_update_check), Line::Updates));
            if let Some(newer) = self.own.newer.filter(|_| !self.own.prefs.no_update_check) {
                let label = format!("Version {} is out: open its download page", newer.shown());
                lines.push((Row { label, works: true, ..Row::default() }, Line::Newer(newer)));
            }
        }
        if has.turns {
            lines.push((switch("Turn on its side for a movie", self.viewing.turn), Line::Turn));
        }
        if lines.is_empty() {
            let label = "This device has nothing to choose here.".to_owned();
            lines.push((Row { label, look: screens::Look::Text, ..Row::default() }, Line::Words));
        }
        lines
    }

    pub(super) fn own_scene(&mut self, viewport: &Viewport, before: Option<&Scene>) -> Scene {
        let rows: Vec<Row> = self.own_lines().into_iter().map(|(row, _)| row).collect();
        let theme = screens::comfortable(&viewport.comfort, &self.theme);
        let mut scene = Scene::new("This app", viewport.size, &theme);
        let scrolled = before
            .filter(|before| before.id == NodeId::of("This app"))
            .and_then(|before| before.scrollers.first())
            .map(|list| list.offset);
        screens::list_panel(&mut scene, viewport, &theme, "This app", &rows, scrolled, CLOSE_PAGE);
        scene
    }

    /// Something on the page was pressed. `false` when it wasn't from there.
    pub(super) fn own_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        if !matches!(self.screen, Screen::Own) {
            return false;
        }
        if name == CLOSE_PAGE {
            self.back();
            return true;
        }
        let Some((row, line)) = screens::numbered_by(name, CHOOSE).and_then(|at| self.own_lines().into_iter().nth(at))
        else {
            return false;
        };
        if let Line::Newer(newer) = line {
            self.outside(&updates::page(newer));
            return true;
        }
        let on = !row.chosen;
        match line {
            Line::Starts => {
                if let Err(problem) = self.own.system.set_starts(on) {
                    log::warn!("Starting with the computer: {problem}");
                    self.toast = Some(("The computer didn't take that.".into(), true, Instant::now() + TOAST));
                }
            }
            Line::Tray => {
                self.own.prefs.tray = self.own.system.tray(on);
                self.own.prefs.stay &= self.own.prefs.tray;
            }
            Line::Stay => self.own.prefs.stay = on,
            Line::Background => self.viewing.background = on,
            Line::Hidden => self.viewing.pause_hidden = on,
            Line::Small => self.viewing.small_on_leave = on,
            Line::Turn => self.viewing.turn = on,
            Line::Words | Line::Newer(_) => {}
            Line::Updates => {
                self.own.prefs.no_update_check = !on;
                if on {
                    self.own.look_due = Some(Instant::now());
                    self.waker.wake();
                }
            }
            Line::SystemBar => self.own.prefs.system_bar = on,
        }
        self.own.prefs.save(self.folder.as_deref());
        self.viewing_changed(ask);
        ask.announce(format!("{} {}", row.label, if on { "on" } else { "off" }));
        true
    }

    /// Lets the app ask, now and once a day, whether there is a newer version of it. It is only offered.
    pub fn look_for_updates(&mut self, ask: fn() -> Option<Version>) {
        self.own.look = Some(ask);
        self.own.look_due = Some(Instant::now());
        self.waker.wake();
    }

    fn may_look(&self) -> bool {
        self.own.system.has().updates && !self.own.prefs.no_update_check
    }

    fn update_wake(&mut self, ask: &mut Ask) {
        let answer = self.own.looking.as_ref().map(Receiver::try_recv);
        if !matches!(answer, None | Some(Err(TryRecvError::Empty))) {
            self.own.looking = None;
        }
        if let Some(Ok(Some(newer))) = answer
            && self.may_look()
            && self.own.newer.replace(newer) != Some(newer)
        {
            let words = format!("Version {} of this app is out. It is under This app in Settings.", newer.shown());
            ask.announce(words.clone());
            self.toast = Some((words, false, Instant::now() + TOAST));
            ask.refresh();
        }
        let due = self.own.look_due.is_some_and(|due| due <= Instant::now());
        if let Some(look) = self.own.look
            && due
            && self.own.looking.is_none()
            && self.may_look()
        {
            self.own.look_due = Some(Instant::now() + LOOK_EVERY);
            let (answer, looking) = channel();
            let waker = self.waker.clone();
            let started = std::thread::Builder::new().name("new-version".into()).spawn(move || {
                // Nobody waits for it once the app has closed.
                let _ = answer.send(look());
                waker.wake();
            });
            match started {
                Ok(_) => self.own.looking = Some(looking),
                Err(error) => log::info!("Whether there is a newer version isn't asked: {error}"),
            }
        }
    }

    /// Whether closing the window closes the app. Otherwise it goes on in the tray.
    pub(super) fn closes(&mut self, ask: &mut Ask) -> bool {
        let stays = self.own.prefs.stay && self.own.prefs.tray && self.own.system.tray(true);
        if stays {
            self.save();
            ask.show_window(false);
        }
        !stays
    }

    /// Everything that goes between the app and the system, each time the window wakes.
    pub(super) fn system_wake(&mut self, ask: &mut Ask) {
        for heard in Inbox::shared().take() {
            self.system_said(heard, ask);
            ask.refresh();
        }
        // A link the app was started with waits for the first page too: some places open only from one.
        // A file needs no server to be looked at, only for the start to be over.
        let ready = self.api.is_some() || self.own.waiting.as_ref().is_some_and(Link::is_file);
        if ready
            && !matches!(self.screen, Screen::Loading)
            && let Some(link) = self.own.waiting.take()
        {
            self.follow(link, ask);
            ask.refresh();
        }
        self.notice_sleep();
        self.update_wake(ask);
        if self.own.saving_until.is_some_and(|until| until <= Instant::now()) {
            self.own.saving_until = None;
        }
        if self.own.holding && self.own.saving_until.is_none() && !self.downloads.snapshot().busy {
            self.hold_on(false);
        }
        self.tell_system();
        self.own.system.fetching(self.downloads.current());
        self.own.system.fetch_later(self.downloads.plan());
        self.fill_shelf();
    }

    pub(super) fn system_alarm(&self) -> Option<Instant> {
        let look =
            self.own.look_due.filter(|_| self.own.look.is_some() && self.own.looking.is_none() && self.may_look());
        [self.own.shelf_due.filter(|_| self.api.is_some()), self.own.awake_until, self.own.saving_until, look]
            .into_iter()
            .flatten()
            .min()
    }

    /// Whether the device slept since the last look. What it was doing is taken up again then.
    fn notice_sleep(&mut self) {
        let now = (SystemTime::now(), Instant::now());
        let Some((clock, then)) = self.own.clock.replace(now) else { return };
        let clock = now.0.duration_since(clock).unwrap_or_default();
        if clock.saturating_sub(now.1.saturating_duration_since(then)) < SLEPT {
            return;
        }
        log::info!("The device slept for {} s", clock.as_secs());
        self.awake_again();
    }

    /// The device woke, or the app came back on the screen: what the network took away is asked for again.
    fn awake_again(&mut self) {
        self.mend_now();
        self.downloads.nudge();
        // The way in from away is looked at again: the network may not be the one it was.
        self.away_lost();
        if let Some(offline) = &mut self.offline {
            offline.next_try = Instant::now();
        }
        if self.api.is_some() {
            self.changed();
        }
    }

    fn system_said(&mut self, heard: Heard, ask: &mut Ask) {
        // Nobody did this, so nobody is there because of it.
        if heard == Heard::Network {
            log::info!("This device is on another network");
            self.awake_again();
            return self.away_look_home();
        }
        self.someone_there();
        if self.game_heard(&heard, ask) || self.live_heard(&heard) || self.disc_heard(&heard, ask) {
            return ask.refresh();
        }
        // Of whichever plays: a call takes the sound from a channel or a disc as it does from a film.
        let state = self.playing_state();
        match heard {
            Heard::PlayPause => drop(self.event(Event::PlayPause, ask)),
            Heard::Play if state == Some(State::Paused) => self.play_pause(),
            Heard::Pause if matches!(state, Some(State::Playing | State::Loading)) => self.play_pause(),
            Heard::Play | Heard::Pause => {}
            Heard::Stop => self.stop_film(),
            Heard::Next => self.next_entry(),
            Heard::Previous => self.previous(),
            Heard::Seek(to) => self.seek_seconds(to),
            Heard::Step(by) => self.step(by),
            Heard::Back => self.step(-self.hear_steps().0),
            Heard::On => self.step(self.hear_steps().1),
            Heard::Speed(speed) => self.set_speed(speed, ask),
            Heard::Front => ask.front(),
            Heard::Quit => ask.quit(),
            Heard::Small(on) => self.own.small = on,
            Heard::Interrupted(true) => {
                self.own.interrupted = matches!(state, Some(State::Playing | State::Loading));
                if self.own.interrupted {
                    self.pause_or_play(ask);
                }
            }
            // It goes on only if it was playing and can be seen or heard by choice.
            Heard::Interrupted(false) => {
                let seen = !self.own.away || self.own.small || self.viewing.background;
                if std::mem::take(&mut self.own.interrupted) && seen && state == Some(State::Paused) {
                    self.pause_or_play(ask);
                }
            }
            Heard::Guide => self.go("native:guide"),
            Heard::Words(by) => self.size_words(by, ask),
            Heard::Full => self.fill_screen(ask),
            Heard::Go(to) => self.go(to),
            Heard::Paste => ask.paste(),
            Heard::Network => {}
            Heard::Servers => self.effect(crate::settings::Effect::ChooseServer, ask),
            Heard::Open(text) => {
                ask.front();
                match links::read(&text) {
                    Some(link) => self.follow(link, ask),
                    None if text.is_empty() => {}
                    None => log::info!("The app was opened with something it doesn't open"),
                }
            }
        }
    }

    /// How what plays stands: a film or music, a channel, or a disc.
    fn playing_state(&self) -> Option<State> {
        let film = self.film.as_ref().map(|film| film.status.state);
        film.or_else(|| self.live_state()).or_else(|| self.disc_state())
    }

    fn pause_or_play(&mut self, ask: &mut Ask) {
        if self.film.is_some() {
            self.play_pause();
        } else if self.live_state().is_some() {
            self.live_pause_or_play();
        } else {
            self.disc_heard(&Heard::PlayPause, ask);
        }
    }

    /// Goes where a link from outside says. What needs a server waits until someone is signed in.
    pub(super) fn follow(&mut self, link: Link, ask: &mut Ask) {
        match link {
            // The kept sign-in, once it is back, would take the screen away from what the file opened.
            link if link.is_file() && matches!(self.screen, Screen::Loading) => self.own.waiting = Some(link),
            Link::Pair(text) => {
                if let Some(link) = crate::connect::scan::parse(&text) {
                    self.scanned(link);
                }
            }
            Link::Invite(text) => self.away_offered(text, ask),
            Link::File(path) => self.play_path(&path),
            Link::Invitation(path) => self.inviting_open(Source::Path(path)),
            Link::Handed(url) if url.to_ascii_lowercase().ends_with(".wittyrelay") => {
                self.inviting_open(Source::Handed(url));
            }
            Link::Handed(url) => {
                let name = url.split_once('/').map_or("", |(_, name)| name).to_owned();
                self.play_file(url, std::path::Path::new(&name));
            }
            link if self.api.is_none() => self.own.waiting = Some(link),
            Link::Route(route) if links::known(&route, &self.routes) => {
                // From one of the app's own screens too: a pressed notice must get through wherever the person was.
                if !matches!(self.screen, Screen::Page | Screen::Player | Screen::Disc) {
                    self.settle();
                }
                self.go(&route);
            }
            Link::Route(_) => log::info!("The app was opened with a place it doesn't have"),
            Link::Play(item) => self.play(item, true, None),
        }
    }

    /// Files the shell gave the app: the first that plays does.
    pub(super) fn open_files(&mut self, paths: Vec<PathBuf>, ask: &mut Ask) {
        match paths.into_iter().find_map(links::file) {
            Some(link) => self.follow(link, ask),
            None => {
                let words = "That isn't a movie, music or an invitation.".to_owned();
                ask.announce(words.clone());
                self.toast = Some((words, true, Instant::now() + TOAST));
            }
        }
    }

    /// Plays a file of this device's, which no server knows of.
    fn play_path(&mut self, path: &std::path::Path) {
        if let Ok(url) = url::Url::from_file_path(path) {
            self.play_file(url.into(), path);
        }
    }

    /// The same, by the address the player opens; `path` gives the title and the kind.
    fn play_file(&mut self, url: String, path: &std::path::Path) {
        use witty_client_api::Secret;
        use witty_client_api::types::{PlaybackKind, PlaybackMethod};
        if self.over_limit() {
            return;
        }
        let ending = path.extension().map(|kind| kind.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let music = ["mp3", "m4a", "m4b", "flac", "ogg", "opus", "wav", "aac", "wma"].contains(&ending.as_str());
        let title = path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let playback = Playback {
            id: String::new(),
            method: PlaybackMethod::Direct,
            reasons: Vec::new(),
            url: Secret::new(url),
            mime_type: String::new(),
            position_ms: 0,
            runtime_ms: None,
            audio_track: None,
            subtitle_track: None,
            audio_tracks: Vec::new(),
            subtitle_tracks: Vec::new(),
            kind: if music { PlaybackKind::Music } else { PlaybackKind::Film },
            has_video: !music,
            next: None,
            segments: Vec::new(),
            max_speed_percent: None,
            volume_milli_db: None,
            filters: None,
            aspect_ratio: None,
            stereo3d: None,
            route: None,
            chapters: Vec::new(),
            source: None,
            ladder: None,
        };
        self.start(String::new(), playback, Named { title, ..Named::default() }, true);
        if let Some(film) = &mut self.film {
            // Its place is nobody's to keep: there is no copy of that name.
            film.local = Some(String::new());
            film.view.served.local = true;
        }
    }

    /// Tells the system what plays, when that is another thing than it was last told, and keeps the device awake for it.
    fn tell_system(&mut self) {
        self.fetch_art();
        self.fetch_about();
        let now = Instant::now();
        let picture = self.own.art.as_ref().and_then(|(_, file)| file.clone());
        let next = self.film.as_ref().is_some_and(|film| {
            film.next.is_some()
                || self
                    .queue
                    .as_ref()
                    .is_some_and(|queue| queue::is_playing(queue, &film.item) && queue::steps(queue).next)
        });
        let queue =
            self.queue.as_ref().zip(self.film.as_ref()).filter(|(queue, film)| queue::is_playing(queue, &film.item));
        let previous = queue.is_some_and(|(queue, _)| queue::steps(queue).previous);
        let queue = queue.and_then(|(queue, _)| {
            Some((u32::try_from(queue::current_index(queue)?).ok()?, u32::try_from(queue.items.len()).ok()?))
        });
        let (spoken, skips) = (self.listening.spoken(), self.hear_steps());
        let of_film = self.film.as_ref().filter(|film| film.view.over.is_none()).map(|film| Now {
            title: if film.title.is_empty() { "Playing".into() } else { film.title.clone() },
            line: film.subtitle.clone().unwrap_or_default(),
            picture,
            duration: film.status.duration.or(film.duration),
            position: film.status.position,
            speed: film.speed,
            playing: film.status.state == State::Playing,
            next,
            film: !film.audio_only,
            description: if self.own.about.0 == film.item { self.own.about.1.clone() } else { String::new() },
            album: self.listening.album(&film.item).unwrap_or_default().to_owned(),
            queue,
            previous,
            spoken,
            live: false,
            game: false,
            skips,
        });
        // Each with whether it is on its own screen, and what names it for the screen's frame rate. Games are told of
        // only where the system keeps a card for them.
        let has = self.own.system.has();
        let found = of_film
            .map(|now| (now, matches!(self.screen, Screen::Player), "film".to_owned()))
            .or_else(|| self.live_on_card())
            .or_else(|| self.disc_on_card())
            .or_else(|| has.session.then(|| self.game_playing()).flatten().map(|now| (now, true, "game".to_owned())));
        let (playing, on_player, source) = match found {
            Some((now, on_player, source)) => (Some(now), on_player, Some(source)),
            None => (None, false, None),
        };
        let same = match (&self.own.told, &playing) {
            (None, None) => true,
            (Some((told, when)), Some(playing)) => {
                // The system counts on by itself from the place it was told.
                let gone =
                    if told.playing { now.saturating_duration_since(*when).as_secs_f64() * told.speed } else { 0.0 };
                (playing.position - told.position - gone).abs() < 2.5
                    && Now { position: told.position, ..playing.clone() } == *told
            }
            _ => false,
        };
        if !same {
            self.own.system.now(playing.as_ref());
            self.own.told = playing.clone().map(|card| (card, now));
        }
        if let Some(film) = &mut self.film {
            film.view.turns = has.turns;
            film.view.pip = has.pip_button && !film.audio_only;
            film.view.airplay = has.airplay && !film.audio_only && film.local.is_none() && !film.playback.is_empty();
        }
        let going = playing.as_ref().is_some_and(|now| now.playing);
        let film = playing.as_ref().is_some_and(|now| now.film);
        let disc = self.disc.is_some() && matches!(self.screen, Screen::Disc);
        // The screen mustn't go dark under a game or live TV, nor on a phone or a tablet under a page a module draws.
        let game = matches!(self.screen, Screen::Game) || self.own.system.has().hides && self.modules.any();
        let live = self.live_awake();
        let other = disc || game || live;
        // A computer isn't put to sleep for half a minute after what played stopped: the next may be a moment away.
        let linger = !self.own.system.has().hides;
        if going && linger {
            self.own.awake_until = Some(now + AWAKE_AFTER);
        }
        self.own.awake_until = self.own.awake_until.filter(|until| *until > now);
        let held = self.own.awake_until.is_some();
        self.own.system.awake(going || held || other, film && going || other);
        let leaves_small = film && going && on_player && self.viewing.small_on_leave;
        // A tablet is wide enough held upright: only a phone turns by itself.
        let tablet = self.playing.window.0.min(self.playing.window.1) >= 600.0;
        let turns = film && on_player && self.viewing.turn && !tablet;
        let shape = self.player.as_ref().filter(|_| leaves_small || turns).and_then(|player| player.stats());
        // A tall picture has its place on a phone held upright, so nothing turns before the picture's shape is known.
        let wide = shape.as_ref().is_some_and(|stats| stats.height > 0 && stats.width >= stats.height);
        if !(film && on_player) {
            self.own.turned = None;
        }
        self.own.held = film && on_player && self.own.turned.unwrap_or(turns && wide);
        self.own.system.sideways(self.own.held);
        // A film with nothing over it, and karaoke, have the whole screen.
        let bare = self.only_picture()
            || self.live_only_picture()
            || on_player && (self.karaoke_on() || film && self.fullscreen);
        self.own.system.bars_hidden(bare);
        let dark = matches!(self.screen, Screen::Game) || film && on_player;
        let [red, green, blue, _] = self.theme.background.0;
        self.own.system.bars_over(if dark { 0 } else { u32::from_be_bytes([0, red, green, blue]) });
        let shape = shape.map(|stats| (stats.width, stats.height)).filter(|(w, h)| *w > 0 && *h > 0);
        self.own.system.small_when_left(leaves_small.then(|| shape.unwrap_or((16, 9))));
        // A small window that the app feeds gets each picture, on screen or not.
        if film && on_player && self.own.system.wants_pictures() {
            if let Some(film) = &self.film {
                self.own.system.picture_words(&film.captions);
            }
            let hidden = self.picture_hidden();
            if let Some(frame) = self.player.as_mut().filter(|_| !hidden).and_then(|player| player.frame()) {
                self.own.system.picture(&frame);
            }
        }
        // A disc's menu loops and stands still, so its pictures say nothing of the disc's rate.
        let counts = film && on_player && going && source.as_deref() != Some("disc menu");
        self.match_screen(source, counts);
        self.match_game();
        // The small window is only for a moving picture.
        if !(film && on_player) {
            self.own.floating = false;
        }
    }

    /// Sets the screen to the frame rate and range of what plays, once enough of it has gone by to count its pictures,
    /// and back when it is left. Another channel is counted again, with the screen left as it is meanwhile.
    fn match_screen(&mut self, source: Option<String>, watching: bool) {
        if !system::matches_display() {
            return;
        }
        let Some(source) = source else {
            (self.own.counted, self.own.matched_for) = (None, None);
            if self.own.matched.take().is_some() {
                self.own.system.match_display(None);
                system::screen_was_set(None);
            }
            return;
        };
        if !watching || self.own.matched_for.as_ref() == Some(&source) {
            return;
        }
        let Some(player) = &self.player else { return };
        let (Some(stats), position) = (player.stats(), player.status().position) else { return };
        let pictures = stats.shown + stats.dropped;
        let counted = self.own.counted.as_ref().filter(|(of, ..)| *of == source);
        let Some(&(_, first, from)) = counted else {
            self.own.counted = Some((source, pictures, position));
            return;
        };
        let (gone, more) = (position - from, pictures - first);
        // A jump starts the count again.
        if gone < 0.0 || gone > 20.0 {
            self.own.counted = Some((source, pictures, position));
        } else if gone >= 4.0
            && let Some(rate) = system::standard_rate(more as f64 / gone)
        {
            let format = Format { rate, range: player.range() };
            if self.own.matched != Some(format) {
                system::screen_was_set(Some(self.own.system.match_display(Some(format))));
                self.own.matched = Some(format);
            }
            (self.own.counted, self.own.matched_for) = (None, Some(source));
        }
    }

    /// On a television, sets the screen to the rate of the game on it, tells the server what the screen then draws
    /// at, and sets it back when the game is left.
    fn match_game(&mut self) {
        if !system::matches_display() || !self.own.system.has().session {
            return;
        }
        let Some(game) = &self.game else {
            if self.own.game_screen.take().is_some() {
                self.own.system.match_display(None);
            }
            return;
        };
        match self.own.game_screen {
            None if matches!(self.screen, Screen::Game) && game.rate() > 1.0 => {
                let rate = system::standard_rate(game.rate()).unwrap_or(game.rate() as f32);
                let taken = self.own.system.match_display(Some(Format { rate, range: system::Range::Sdr }));
                self.own.game_screen = Some(taken.then(Instant::now));
            }
            // The television takes a moment to change.
            Some(Some(asked)) if asked.elapsed() >= Duration::from_secs(3) => {
                if let Some(hz) = self.own.system.screen_rate() {
                    game.report_rate(hz);
                }
                self.own.game_screen = Some(None);
            }
            _ => {}
        }
    }

    /// The few words about what plays, for the system's card.
    fn fetch_about(&mut self) {
        if !self.own.system.has().session {
            return;
        }
        let Some(item) = self.film.as_ref().filter(|film| film.local.is_none()).map(|film| film.item.clone()) else {
            return;
        };
        if item.is_empty() || self.own.about.0 == item {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        self.own.about = (item.clone(), String::new());
        self.work.start(move || {
            let words = api.overview(&item).unwrap_or_default();
            Done::Playing(playing::Got::About(item, words))
        });
    }

    pub(super) fn got_about(&mut self, item: &str, words: String) {
        if self.own.about.0 == item {
            self.own.about.1 = words;
        }
    }

    fn hold_on(&mut self, on: bool) {
        self.own.holding = on;
        self.own.system.holds(on);
    }

    /// The picture of what plays, put in a file for the system.
    fn fetch_art(&mut self) {
        let wanted = self.film.as_ref().and_then(|film| film.picture.clone());
        if self.own.art.as_ref().map(|(id, _)| id) == wanted.as_ref() {
            return;
        }
        self.own.art = wanted.clone().map(|id| (id, None));
        let (Some(id), Some(api), Some(folder)) = (wanted, self.api.clone(), self.folder.clone()) else { return };
        let last = self.own.last_art.clone();
        self.work.start(move || {
            let bytes = api.picture_url(&id).and_then(|url| api.fetch(&url).ok());
            let file = bytes.and_then(|bytes| system::files::put(&folder, last.as_deref(), &bytes));
            Done::Playing(playing::Got::Art(id, file))
        });
    }

    pub(super) fn got_art(&mut self, id: &str, file: Option<PathBuf>) {
        if let Some((_, kept)) = self.own.art.as_mut().filter(|(wanted, _)| wanted == id) {
            self.own.last_art.clone_from(&file);
            *kept = file;
        }
    }

    /// The app went out of sight, or came back. A film stops there, unless its sound is to go on or it went small, and
    /// goes on again only when the person asks. A computer's window that can't be seen plays on unless that was chosen.
    pub(super) fn out_of_sight(&mut self, away: bool) {
        // A Fire TV allows an app out of sight 150 MB: the pictures go, and are fetched again when it is back.
        if away && cfg!(vega) {
            self.artwork.forget();
        }
        // A download that runs is given what time the system has left to give, and a film a moment to save its place.
        self.own.saving_until = (away && self.film.is_some()).then(|| Instant::now() + Duration::from_secs(10));
        let busy = away && (self.downloads.snapshot().busy || self.own.saving_until.is_some());
        if busy != self.own.holding {
            self.hold_on(busy);
        }
        let hides = self.own.system.has().hides;
        if !hides && !self.viewing.pause_hidden {
            return;
        }
        let film = self.film.as_ref().filter(|film| !film.audio_only).map(|film| film.status.state);
        // A channel sees to itself (`live_hidden`). A disc goes on out of sight on a computer.
        let state = film.or_else(|| self.disc_state().filter(|_| hides && self.film.is_none()));
        self.own.away = away;
        let small = self.own.small;
        let goes_small = away && hides && self.viewing.small_on_leave && self.own.system.goes_small();
        // Sound that goes on with nothing to show it on doesn't decode pictures.
        if let Some(player) = &mut self.player {
            player.seen(!away || small || goes_small);
        }
        if away {
            // Locking a phone leaves a film's sound on; leaving the app follows the choice. A television that is switched
            // off stops.
            let plays_on = hides && (self.viewing.background || !self.tv && self.own.system.screen_off());
            if state == Some(State::Playing) && !plays_on && !self.own.small && !goes_small {
                if film.is_some() {
                    self.play_pause();
                } else {
                    self.with_disc(|deck, hands, now| {
                        deck.steer(&Asked { kind: "pause".to_owned(), ..Asked::default() }, hands, now)
                    });
                }
            }
        } else if hides {
            self.awake_again();
        }
    }

    /// Holds this film on its side, or lets it follow how the phone is held.
    pub(super) fn turn_film(&mut self, ask: &mut Ask) {
        if !self.own.system.has().turns {
            return ask.announce("This screen doesn't turn.");
        }
        let on = !self.own.held;
        self.own.turned = Some(on);
        ask.announce(if on { "Held on its side" } else { "Turns as the phone is held" });
    }

    /// The film in a small window over the others, or back.
    pub(super) fn float(&mut self, ask: &mut Ask) {
        if self.own.system.has().hides {
            let film = self.film.as_ref().is_some_and(|film| !film.audio_only);
            if film && self.own.system.has().pip_button && self.own.system.start_small() {
                ask.refresh();
                return ask.announce("Picture in picture");
            }
            return ask.announce("Leave the app while a movie plays for picture in picture.");
        }
        self.own.floating = !self.own.floating;
        ask.small_window(self.own.floating);
        ask.announce(if self.own.floating { "Small window" } else { "The window as it was" });
    }

    /// The places a title's page goes to that aren't pages of the server's.
    pub(super) fn playback_route(&mut self, to: &str) -> bool {
        let (path, query) = to.split_once('?').unwrap_or((to, ""));
        let item = |from: &str| path.strip_prefix(from).filter(|item| !item.is_empty() && !item.contains('/'));
        if let Some(item) = ["/watch/", "/play/", "native:player/"].into_iter().find_map(item) {
            let start = query.split('&').any(|part| matches!(part, "start=1" | "resume=0" | "restart=1"));
            self.play(item.to_owned(), !start, None);
        } else if let Some(item) = item("native:share/") {
            self.share(item.to_owned());
        } else if matches!(path, "/now-playing" | "native:nowPlaying") {
            if self.film.is_some() {
                self.screen = Screen::Player;
                if let Some(film) = &mut self.film {
                    film.view.corner = false;
                }
                self.show_if_music();
            } else {
                self.toast = Some(("Nothing is playing.".into(), false, Instant::now() + TOAST));
            }
        } else if let Some(place) = place(path) {
            self.go(&if query.is_empty() { place } else { format!("{place}?{query}") });
        } else if path == "native:credits" {
            self.open_credits();
        } else if path == ROUTE {
            self.own_under = None;
            self.screen = Screen::Own;
        } else if ["https://", "http://", "mailto:"].iter().any(|scheme| to.starts_with(scheme)) {
            self.outside(to);
        } else {
            return false;
        }
        true
    }

    /// Opens an address in the system's browser or its mail app.
    fn outside(&mut self, to: &str) {
        let now = Instant::now();
        self.own.opened.retain(|then| now.saturating_duration_since(*then) < LINKS_WITHIN);
        if self.own.opened.len() >= MOST_LINKS {
            log::warn!("Too many links in a row: one wasn't opened");
            return;
        }
        self.own.opened.push(now);
        if let Err(problem) = around::open_link(to) {
            log::info!("The browser: {problem}");
            self.toast = Some(("This device has nothing to open that with.".into(), true, now + TOAST));
        }
    }

    /// Hands a title's address on this server to the system's share sheet, or puts it on the clipboard.
    fn share(&mut self, item: String) {
        let Some(api) = &self.api else { return };
        let address = format!("{}/item/{item}", api.server().trim_end_matches('/'));
        let done = if around::can_share() {
            around::share("WittyMediaClient", &address).map(|()| None)
        } else {
            around::copy(&address).map(|()| Some("The title's address is on the clipboard."))
        };
        let until = Instant::now() + TOAST;
        match done {
            Ok(None) => {}
            Ok(Some(words)) => self.toast = Some((words.into(), false, until)),
            Err(problem) => {
                log::info!("Sharing: {problem}");
                self.toast = Some(("This device can't share a title.".into(), true, until));
            }
        }
    }

    /// The rows for a television's home screen, now and then.
    fn fill_shelf(&mut self) {
        if !self.own.system.has().shelf {
            return;
        }
        let Some(api) = self.api.clone() else {
            // Signed out, or the server forgotten: nothing of it stays there.
            if std::mem::take(&mut self.own.shelved) {
                self.own.system.shelf(&[]);
            }
            self.own.shelf_due = None;
            return;
        };
        let now = Instant::now();
        if self.own.shelf_due.is_some_and(|due| due > now) {
            return;
        }
        self.own.shelf_due = Some(now + SHELF_EVERY);
        let Some(folder) = self.folder.clone() else { return };
        self.own.system.shelf_pictures(&folder.join("shelf"));
        self.work.start(move || Done::Playing(playing::Got::Shelf(api.shelf(&folder))));
    }

    pub(super) fn got_shelf(&mut self, rows: Result<Vec<Shelf>, String>) {
        match rows {
            // Someone may have signed out while it was on its way.
            Ok(rows) if self.api.is_some() => {
                self.own.shelved = true;
                self.own.system.shelf(&rows);
            }
            Ok(_) => {}
            Err(problem) => log::info!("No rows for the home screen: {problem}"),
        }
    }

    /// The keys that are the window's, whatever is on screen: the size of the words, and the whole screen.
    pub(super) fn window_key(&mut self, key: &Key, ctrl: bool, ask: &mut Ask) -> bool {
        match key {
            Key::Named(NamedKey::F11) => self.fill_screen(ask),
            Key::Char('+' | '=') if ctrl => self.size_words(1, ask),
            Key::Char('-') if ctrl => self.size_words(-1, ask),
            Key::Char('0') if ctrl => self.size_words(0, ask),
            _ => return false,
        }
        true
    }

    fn fill_screen(&mut self, ask: &mut Ask) {
        self.fullscreen = !self.fullscreen;
        ask.fullscreen(self.fullscreen);
    }

    /// Makes every word a step larger or smaller, or the size the system has.
    fn size_words(&mut self, by: i8, ask: &mut Ask) {
        let now = self.prefs.comfort(witty_shell::Comfort::USUAL).text_scale;
        let text = (by != 0).then(|| (((now + f32::from(by) * 0.1) * 10.0).round() / 10.0).clamp(0.5, 3.0));
        self.keep_prefs(crate::prefs::Prefs { text, ..self.prefs.clone() }, ask);
        ask.announce(match text {
            Some(size) => format!("Words at {:.0}%", size * 100.0),
            None => "Words at the system's size".to_owned(),
        });
    }
}

#[cfg(all(test, any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
mod update_tests {
    use super::*;

    fn newer() -> Option<Version> {
        Version::parse("98.0.0").ok()
    }

    fn client() -> Client {
        Client::new(&witty_shell::Waker::new(|| {}), Err("no movie plays in this test".into()), None)
    }

    fn says_newer(client: &Client) -> bool {
        client.own_lines().iter().any(|(_, line)| matches!(line, Line::Newer(_)))
    }

    #[test]
    fn a_newer_version_is_offered_once_it_is_heard_of_and_not_when_switched_off() {
        let mut client = client();
        if !client.own.system.has().updates {
            return;
        }
        client.own.prefs.no_update_check = true;
        client.look_for_updates(newer);
        client.update_wake(&mut Ask::default());
        assert!(client.own.looking.is_none() && !says_newer(&client));
        client.own.prefs.no_update_check = false;
        client.update_wake(&mut Ask::default());
        let until = Instant::now() + Duration::from_secs(10);
        while !says_newer(&client) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
            client.update_wake(&mut Ask::default());
        }
        assert!(says_newer(&client));
        client.own.prefs.no_update_check = true;
        assert!(!says_newer(&client));
    }
}
