//! What a disc shows and how it goes on: the module's answers, the player's state, the clock and the viewer's keys go in,
//! and orders for the player, the module and the screen come out. It looks at no clock and calls nothing itself.

use std::time::{Duration, Instant};

use witty_player::{State, Status};
use witty_scene::Direction;

use super::plan::{self, Move, Remembered};
use super::remote::{Key, Now};
use super::route::Pick;
use super::stall;
use super::wire::{Act, Answer, Button, Info, Kind, Media, Menu, Poll, Presentation, Stream, Title};

/// A held picture shows for this long at least, however short the disc says.
const SHORTEST_STILL: Duration = Duration::from_millis(300);
/// The disc's own clock is let run out before it's told so.
const CLOCK_SLACK: Duration = Duration::from_millis(150);
/// The shortest a picture of a page's opening shows.
const SHORTEST_PICTURE: f64 = 0.016;
/// How often a disc's programs hear where the film is.
const BDJ_TICK: Duration = Duration::from_secs(1);
/// While a stream opens, or stands still.
const WATCH: Duration = Duration::from_millis(500);
/// How fast a highlight moves on a disc that doesn't say.
const HIGHLIGHT_FPS: f64 = 12.0;

/// Which tracks are being chosen from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tracks {
    Audio,
    Subtitles,
    Angles,
}

/// What is to be done about what happened.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Open a stream, at this many seconds.
    Open(Stream, f64),
    /// There is no moving picture any more.
    Close,
    Seek(f64),
    Play,
    Pause,
    /// Another song, or none.
    Music(Option<Stream>),
    /// Hold the song, or let it go on.
    MusicHeld(bool),
    /// Move this far in the song.
    MusicStep(f64),
    /// Tell the module, and show what it answers.
    Send(Act),
    /// Tell the module, and show what it answers only if the disc went somewhere else.
    Tell(Act),
    /// Tell a disc's programs, which answer through their own calls.
    Java(Act),
    /// Play one of the disc's button sounds.
    Sound(i64),
    /// Say it to someone who can't see it, and for a moment on the screen.
    Say(String),
    Choose(Tracks),
    /// Stop the disc and leave.
    Leave,
}

/// What the address and the viewer's last visit ask of the first title.
#[derive(Clone, Debug, Default)]
pub struct Wants {
    pub audio: Option<Pick>,
    pub subtitle: Option<Pick>,
    pub subtitle_language: Option<String>,
    pub subtitles_off: bool,
    /// The film is played as soon as the disc has said which title it is.
    pub film: bool,
}

#[derive(Default)]
pub struct Show {
    pub on: Presentation,
    pub info: Option<Info>,
    /// The chapters' names, and the title they are of.
    names: Option<(i64, Vec<String>)>,
    /// The token of the stream that plays.
    token: Option<String>,
    pub music: Option<Stream>,
    loops: bool,
    /// Something was shown already.
    begun: bool,
    pub selected: i64,
    pub popup_open: bool,
    /// Stop was pressed: the picture waits for Play.
    pub stopped: bool,
    pub music_held: bool,
    /// The viewer wants the disc's own restrictions obeyed.
    pub obey: bool,
    wants: Option<Wants>,
    since: Option<Instant>,
    /// When the clip's still, or a held picture, is over.
    still: Option<Instant>,
    /// When the disc's own clock runs out.
    clock: Option<Instant>,
    /// When the selection last moved, or the pop-up opened.
    touched: Option<Instant>,
    /// When the page's opening pictures began.
    opened: Option<Instant>,
    tick: Option<Instant>,
    forced: bool,
    ended: bool,
    /// The button that pressed itself when it was reached, so the tap that reached it doesn't press it again.
    reached: Option<i64>,
    /// Where the picture stood, and since when.
    stood: Option<(f64, Instant)>,
    sought: bool,
}

impl Show {
    pub fn new(wants: Wants, obey: bool) -> Self {
        Self { wants: Some(wants), obey, ..Self::default() }
    }

    pub fn title(&self) -> Option<&Title> {
        self.on.title.as_ref().filter(|_| self.on.kind == Kind::Title)
    }

    pub fn menu(&self) -> Option<&Menu> {
        self.on.menu.as_ref()
    }

    pub fn buttons(&self) -> &[Button] {
        self.menu().map_or(&[], |menu| &menu.buttons)
    }

    pub fn has_clip(&self) -> bool {
        self.on.media.as_ref().is_some_and(Media::is_clip)
    }

    pub fn is_bdj(&self) -> bool {
        self.on.bdj.is_some()
    }

    /// The clip whose stream is open.
    pub fn clip(&self) -> Option<&str> {
        self.token.as_deref()
    }

    pub fn has_popup(&self) -> bool {
        self.title().is_some() && self.menu().is_some_and(|menu| menu.popup && !menu.buttons.is_empty())
    }

    /// Seconds into the clip, or since a picture with no clip came up.
    fn played(&self, status: &Status, now: Instant) -> f64 {
        if self.has_clip() {
            return status.position;
        }
        self.since.map_or(0.0, |since| now.saturating_duration_since(since).as_secs_f64())
    }

    /// Whether the menu's buttons are there to choose from.
    pub fn in_menu(&self, status: &Status, now: Instant) -> bool {
        match self.on.kind {
            Kind::Menu => {
                !self.buttons().is_empty()
                    && self.menu().is_some_and(|menu| plan::buttons_on(menu, self.played(status, now)))
            }
            Kind::Title => self.has_popup() && self.popup_open,
            Kind::Stop => false,
        }
    }

    /// Whether the menu's pictures show: always in a menu, and over a film only while its pop-up menu is open.
    pub fn menu_shows(&self) -> bool {
        self.on.kind != Kind::Title || (self.has_popup() && self.popup_open)
    }

    pub fn chapter_name(&self, chapter: usize) -> Option<&str> {
        let (ttn, names) = self.names.as_ref()?;
        let name = names.get(chapter).filter(|_| self.title().is_some_and(|title| title.ttn == *ttn))?;
        (!name.is_empty()).then_some(name.as_str())
    }

    pub fn locked(&self, what: &str) -> bool {
        plan::is_locked(self.obey, self.title(), what)
    }

    /// The song beside the picture starts over at its end.
    pub fn song_loops(&self) -> bool {
        self.loops
    }

    /// What the remote needs to know.
    pub fn now(&self, status: &Status, now: Instant) -> Now {
        let title = self.title();
        Now {
            bluray: self.info.as_ref().is_some_and(Info::is_bluray),
            in_menu: self.in_menu(status, now),
            bdj: self.is_bdj(),
            popup: self.has_popup(),
            has_menus: self.info.as_ref().is_none_or(|info| info.has_menus),
            playing: self.has_clip() || self.music.is_some(),
            audio: title.map_or(0, |title| title.audio.len()),
            subtitles: title.map_or(0, |title| title.subtitles.len()),
            angles: title.map_or(1, |title| title.angles),
        }
    }

    /// The module answered. Its serial says whether this is another screen of the disc, and the stream's token whether
    /// it's another stream: the same one carries on, and only its place or the highlight changes.
    pub fn take(&mut self, answer: Answer, status: &Status, now: Instant) -> Vec<Order> {
        let mut orders = Vec::new();
        // An answer that was overtaken: what came after it is on the screen already.
        if self.begun && answer.presentation.serial < self.on.serial {
            return orders;
        }
        let on = answer.presentation;
        let song = |music: &Option<Stream>| music.as_ref().map(|music| music.url.clone());
        // A song goes on while its address is the same, whatever its token.
        if song(&answer.music) != song(&self.music) {
            orders.push(Order::Music(answer.music.clone()));
            self.music = answer.music;
        }
        // An answer that has the song says how it ends; what the disc's programs did says nothing of it.
        if on.music.is_some() || self.music.is_none() {
            self.loops = on.music.as_ref().is_some_and(|song| song.looping);
        }
        // The names belong to a title, and are only said again when they change.
        match (answer.chapter_names, &on.title) {
            (Some(names), Some(title)) => self.names = Some((title.ttn, names)),
            _ if on.kind != Kind::Title => self.names = None,
            _ => {}
        }
        if let Some(info) = answer.info {
            self.info = Some(info);
        }
        let clip = on.media.as_ref().is_some_and(Media::is_clip);
        let token = match &answer.stream {
            Some(stream) => Some(stream.token.clone()),
            None if clip => self.token.clone(),
            None => None,
        };
        let same_stream = token == self.token;
        let was_title = self.title().is_some();
        if self.begun && on.serial == self.on.serial && same_stream {
            if let Some(menu) = &on.menu {
                if menu.selected != self.selected {
                    self.touched = Some(now);
                }
                self.selected = menu.selected;
                self.popup_open &= !menu.closed;
            }
            orders.extend(self.held(on.pause));
            self.on = on;
            return orders;
        }

        self.begun = true;
        (self.popup_open, self.stopped, self.forced, self.ended) = (false, false, false, false);
        (self.still, self.clock, self.tick, self.stood, self.reached) = (None, None, None, None, None);
        (self.since, self.touched, self.opened) = (Some(now), Some(now), Some(now));
        self.selected = on.menu.as_ref().map_or(0, |menu| menu.selected);
        self.token = token;
        if on.pause.is_none() {
            self.music_held = false;
        }
        let from = on
            .title
            .as_ref()
            .filter(|_| on.kind == Kind::Title)
            .map(|title| on.media.as_ref().and_then(|media| media.start_at).unwrap_or(title.start_sec));
        match (answer.stream, same_stream) {
            (Some(stream), false) => {
                self.sought = true;
                orders.push(Order::Open(stream, from.unwrap_or(0.0)));
            }
            (None, false) => orders.push(Order::Close),
            // The same stream from another place: a pop-up menu chose a chapter.
            (_, true) => {
                if let Some(from) = from.filter(|from| was_title && (status.position - from).abs() > 1.5) {
                    orders.push(self.seek(from));
                }
            }
        }
        orders.extend(self.held(on.pause));
        // A disc's programs keep their own time.
        let still = on.media.as_ref().filter(|_| on.bdj.is_none());
        if let Some(media) = still.filter(|media| !media.is_clip() && media.still_sec >= 0.0) {
            self.still = Some(now + seconds(media.still_sec).max(SHORTEST_STILL));
        }
        if on.timer_sec > 0.0 {
            self.clock = Some(now + seconds(on.timer_sec) + CLOCK_SLACK);
        }
        if on.bdj.is_some() {
            self.tick = Some(now + BDJ_TICK);
        }
        // The same stream standing at its end has nothing left to say of this screen: only a new one, or a seek, does.
        self.ended = same_stream && clip && status.state == State::Ended && orders.is_empty();
        self.on = on;
        if let (Some(true), Some(main)) =
            (self.wants.as_ref().map(|wants| wants.film), self.info.as_ref().and_then(|info| info.main_title))
        {
            if let Some(wants) = &mut self.wants {
                wants.film = false;
            }
            orders.push(Order::Send(Act::Title { ttn: plan::film_title(Some(main)) }));
        } else if self.title().is_some()
            && let Some(wants) = self.wants.take()
            && let Some(title) = self.title()
        {
            let remembered = Remembered {
                subtitle_language: wants.subtitle_language.as_deref(),
                subtitles_off: wants.subtitles_off,
            };
            let at = from.unwrap_or(status.position);
            let tracks = plan::first_tracks(title, &remembered, wants.audio.as_ref(), wants.subtitle.as_ref(), at);
            orders.extend(tracks.into_iter().map(Order::Send));
        }
        orders
    }

    /// A disc's own programs did something. What they say has nothing of the song, so that goes on.
    pub fn heard(&mut self, poll: Poll, status: &Status, now: Instant) -> Vec<Order> {
        let mut orders = Vec::new();
        if let Some(presentation) = poll.presentation {
            let answer = Answer { presentation, music: self.music.clone(), ..Answer::default() };
            orders.extend(self.take(answer, status, now));
        }
        orders.extend(poll.sounds.into_iter().map(Order::Sound));
        orders.extend(self.held(poll.pause));
        orders.extend(poll.seek.map(|to| self.seek(to)));
        orders
    }

    fn held(&mut self, pause: Option<bool>) -> Vec<Order> {
        let Some(pause) = pause else { return Vec::new() };
        self.music_held = pause;
        vec![if pause { Order::Pause } else { Order::Play }, Order::MusicHeld(pause)]
    }

    fn seek(&mut self, to: f64) -> Order {
        (self.sought, self.stood) = (true, None);
        Order::Seek(to.max(0.0))
    }

    /// The clip came to its end. The disc hears it once, after the time its last picture is held for; and not at all
    /// while that is until the viewer acts.
    fn clip_ended(&mut self, now: Instant) {
        let Some(media) = self.on.media.as_ref().filter(|media| media.is_clip() && !media.looping) else { return };
        if self.ended || media.still_sec < 0.0 {
            return;
        }
        self.ended = true;
        self.still = Some(now + seconds(media.still_sec));
    }

    /// Looks at the player and the clock.
    pub fn look(&mut self, status: &Status, buffered: &[(f64, f64)], now: Instant) -> Vec<Order> {
        let mut orders = Vec::new();
        let clip = self.has_clip();
        if clip && status.state == State::Ended {
            if self.on.media.as_ref().is_some_and(|media| media.looping) {
                orders.extend([Order::Seek(0.0), Order::Play]);
            } else {
                self.clip_ended(now);
            }
        }
        orders.extend(self.watch(status, buffered, now));
        let due = |at: Option<Instant>| at.is_some_and(|at| at <= now);
        if due(self.still) {
            self.still = None;
            orders.push(Order::Send(Act::Ended));
        }
        if due(self.clock) {
            self.clock = None;
            orders.push(Order::Send(Act::Tick { position_sec: 0.0 }));
        }
        if let Some((button, at)) = self.forced_action()
            && self.played(status, now) >= at
        {
            self.forced = true;
            orders.extend(self.press(button, status));
        }
        if due(self.popup_until()) {
            self.popup_open = false;
        }
        if due(self.tick) {
            self.tick = Some(now + BDJ_TICK);
            if clip && status.state == State::Playing {
                orders.push(Order::Java(Act::Tick { position_sec: status.position }));
            }
        }
        orders
    }

    /// The button the disc presses by itself, and when, until it has.
    fn forced_action(&self) -> Option<(i64, f64)> {
        let menu = self.menu().filter(|menu| !self.forced && menu.forced_action > 0 && menu.action_at_sec > 0.0)?;
        Some((menu.forced_action, menu.action_at_sec))
    }

    /// When an open pop-up menu goes away by itself, if nobody touches it.
    fn popup_until(&self) -> Option<Instant> {
        let menu = self.menu().filter(|menu| self.popup_open && menu.user_timeout_sec > 0.0)?;
        Some(self.touched? + seconds(menu.user_timeout_sec))
    }

    /// Whether the picture stands still, and what to do about it.
    fn watch(&mut self, status: &Status, buffered: &[(f64, f64)], now: Instant) -> Option<Order> {
        let media = self.on.media.as_ref().filter(|media| media.is_clip() && !media.looping)?;
        if !matches!(status.state, State::Playing | State::Loading) {
            self.stood = None;
            return None;
        }
        let end = match self.title() {
            Some(title) if title.duration_sec > 0.0 => title.duration_sec,
            _ => status.duration.filter(|all| *all > 0.0).unwrap_or(media.duration_sec),
        };
        let since = match self.stood {
            Some((at, since)) if (status.position - at).abs() <= 0.05 => since,
            before => {
                // It moved, so whatever it was sent to has loaded.
                self.sought &= before.is_none();
                self.stood = Some((status.position, now));
                return None;
            }
        };
        let still = now.saturating_duration_since(since).as_secs() as u32;
        match stall::step(still, status.position, end, self.sought, buffered) {
            stall::Step::Wait => None,
            stall::Step::Ended => {
                self.stood = None;
                self.clip_ended(now);
                None
            }
            stall::Step::Nudge(to) => Some(self.seek(to)),
        }
    }

    /// When to look again, if nothing else happens. `None`: nothing here changes by itself.
    pub fn due(&self, status: &Status, now: Instant) -> Option<Instant> {
        let mut dues: Vec<Instant> =
            [self.still, self.clock, self.tick, self.popup_until()].into_iter().flatten().collect();
        let clip = self.has_clip();
        // Places in what is shown: in a clip they come as it plays, and without one with the clock.
        let mut places = Vec::new();
        if let Some(menu) = self.menu() {
            places.extend([menu.buttons_from_sec, menu.buttons_until_sec]);
        }
        places.extend(self.forced_action().map(|(_, at)| at));
        let into = self.played(status, now);
        if !clip || status.state == State::Playing {
            let next = places.into_iter().filter(|at| *at > into).min_by(f64::total_cmp);
            dues.extend(next.map(|at| now + seconds(at - into)));
        }
        if clip {
            match status.state {
                State::Playing => {
                    let all = status.duration.filter(|all| *all > 0.0);
                    let left = all.map(|all| (all - status.position).max(0.0) + 0.3);
                    // Past where it should have ended, it's looked at each half second until it has.
                    dues.push(now + left.map_or(Duration::from_secs(1), seconds).max(WATCH));
                }
                State::Loading => dues.push(now + WATCH),
                State::Paused | State::Ended | State::Failed => {}
            }
        }
        dues.into_iter().chain(self.picture_due(status, now)).min()
    }

    /// Which picture of the page's opening shows. `None` once it's over, or when there is none.
    pub fn opening(&self, now: Instant) -> Option<usize> {
        self.opening_at(now).map(|(at, _)| at)
    }

    fn opening_at(&self, now: Instant) -> Option<(usize, Instant)> {
        let menu = self.menu().filter(|_| self.menu_shows())?;
        let mut until = self.opened?;
        menu.in_effect.iter().enumerate().find_map(|(at, long)| {
            until += seconds(long.max(SHORTEST_PICTURE));
            (now < until).then_some((at, until))
        })
    }

    /// Which picture of the selected button's highlight shows, and how many there are.
    pub fn highlight(&self, status: &Status, now: Instant) -> (i64, i64) {
        self.highlight_at(status, now).map_or((0, 1), |(at, frames, _)| (at, frames))
    }

    fn highlight_at(&self, status: &Status, now: Instant) -> Option<(i64, i64, Instant)> {
        let button = self.buttons().iter().find(|button| button.n == self.selected && button.frames > 1)?;
        if !self.in_menu(status, now) {
            return None;
        }
        let each = 1.0 / if button.fps > 0.0 { button.fps.max(1.0) } else { HIGHLIGHT_FPS };
        let since = self.touched?;
        let turns = (now.saturating_duration_since(since).as_secs_f64() / each + 1e-6).floor();
        Some((turns as i64 % button.frames, button.frames, since + seconds((turns + 1.0) * each)))
    }

    /// When a picture that moves by itself next changes.
    fn picture_due(&self, status: &Status, now: Instant) -> Option<Instant> {
        let opening = self.opening_at(now).map(|(_, until)| until);
        opening.into_iter().chain(self.highlight_at(status, now).map(|(.., until)| until)).min()
    }

    /// Presses a button of the disc's menu. It carries the place in the film: a pop-up menu's buttons act on it.
    pub fn press(&mut self, button: i64, status: &Status) -> Vec<Order> {
        let sound = self.buttons().iter().find(|each| each.n == button).map_or(0, |each| each.sound_press);
        let act = Act::Press { button, position_sec: self.position(status) };
        [sound_of(sound), Some(Order::Send(act))].into_iter().flatten().collect()
    }

    /// The button that was tapped, or that Enter was pressed on.
    pub fn pressed(&mut self, button: i64, status: &Status) -> Vec<Order> {
        if self.reached.take() == Some(button) {
            return Vec::new();
        }
        self.press(button, status)
    }

    /// The highlight goes to a button: at once here, and the disc hears of it behind that. One that is pressed by
    /// being reached is pressed.
    pub fn reach(&mut self, button: i64, status: &Status, now: Instant) -> Vec<Order> {
        let Some(found) = self.buttons().iter().find(|each| each.n == button && button != self.selected) else {
            return Vec::new();
        };
        if found.auto {
            self.reached = Some(button);
            return self.press(button, status);
        }
        let sound = found.sound_select;
        (self.selected, self.touched, self.reached) = (button, Some(now), None);
        [sound_of(sound), Some(Order::Tell(Act::Select { button }))].into_iter().flatten().collect()
    }

    /// Where an arrow leads from the highlighted button, by the disc's own links. `None` leads out of the menu.
    pub fn towards(&self, direction: Direction) -> Option<i64> {
        let buttons = self.buttons();
        let from = buttons.iter().find(|button| button.n == self.selected).or(buttons.first())?;
        plan::neighbour(buttons, from, direction).map(|button| button.n)
    }

    fn position(&self, status: &Status) -> f64 {
        if self.title().is_some() { status.position } else { 0.0 }
    }

    pub fn title_menu(&self, status: &Status) -> Order {
        Order::Send(Act::Menu { menu: "title".into(), position_sec: self.position(status) })
    }

    /// Menu: the pop-up menu while a film that has one plays, or else the disc's menu.
    fn menu_key(&mut self, status: &Status, now: Instant) -> Vec<Order> {
        if self.has_popup() {
            self.popup_open = !self.popup_open;
            (self.touched, self.opened) = (Some(now), Some(now));
            return Vec::new();
        }
        vec![Order::Send(Act::Menu { menu: "root".into(), position_sec: self.position(status) })]
    }

    /// The film, from its start.
    pub fn play_film(&self) -> Order {
        Order::Send(Act::Title { ttn: plan::film_title(self.info.as_ref().and_then(|info| info.main_title)) })
    }

    fn refused() -> Vec<Order> {
        vec![Order::Say("The disc doesn't allow that here.".into())]
    }

    /// Goes to a place in the film.
    pub fn seek_to(&mut self, to: f64) -> Vec<Order> {
        if self.locked("seek") || self.locked("chapter") { Self::refused() } else { vec![self.seek(to)] }
    }

    /// Moves in the film, or in the song that plays under a still picture.
    pub fn step(&mut self, by: f64, status: &Status) -> Vec<Order> {
        if self.locked("seek") {
            return Self::refused();
        }
        if !self.has_clip() {
            return self.music.iter().map(|_| Order::MusicStep(by)).collect();
        }
        vec![self.seek(status.position + by)]
    }

    pub fn chapter(&mut self, forward: bool, status: &Status) -> Vec<Order> {
        let Some(title) = self.title() else {
            return vec![Order::Send(Act::Chapter { chapter: if forward { 1 } else { -1 } })];
        };
        if self.locked("skip") {
            return Self::refused();
        }
        match plan::step_chapter(&title.chapters, status.position, forward) {
            Some(Move::Seek(to)) => self.seek_to(to),
            Some(Move::Ended) => vec![Order::Send(Act::Ended)],
            Some(Move::Previous) => {
                vec![Order::Send(Act::Key { key: "prev".into(), position_sec: status.position })]
            }
            None => Vec::new(),
        }
    }

    /// Play, or pause. A picture with a song and no clip has only the song to hold.
    pub fn toggle(&mut self, status: &Status) -> Vec<Order> {
        let going = if self.has_clip() { status.state != State::Paused } else { !self.music_held };
        if self.stopped || !going { self.play() } else { self.pause() }
    }

    pub fn play(&mut self) -> Vec<Order> {
        self.stopped = false;
        self.held(Some(false))
    }

    pub fn pause(&mut self) -> Vec<Order> {
        if self.locked("pause") { Self::refused() } else { self.held(Some(true)) }
    }

    /// A key of the remote.
    pub fn key(&mut self, key: Key, status: &Status, now: Instant) -> Vec<Order> {
        if self.is_bdj()
            && let Some(name) = key.java()
        {
            return vec![Order::Java(Act::Key { key: name.into(), position_sec: status.position })];
        }
        let now_shown = self.now(status, now);
        match key {
            Key::Eject => vec![Order::Leave],
            Key::TopMenu => vec![self.title_menu(status)],
            Key::Menu => self.menu_key(status, now),
            Key::Return if self.popup_open => {
                self.popup_open = false;
                Vec::new()
            }
            Key::Return => {
                vec![Order::Send(Act::Key { key: "return".into(), position_sec: self.position(status) })]
            }
            Key::Up => self.moved(Direction::Up, status, now),
            Key::Down => self.moved(Direction::Down, status, now),
            Key::Left => self.moved(Direction::Left, status, now),
            Key::Right => self.moved(Direction::Right, status, now),
            Key::Enter if now_shown.in_menu && self.selected > 0 => self.press(self.selected, status),
            Key::Audio if self.locked("audio") => Self::refused(),
            Key::Subtitle if self.locked("subtitle") => Self::refused(),
            Key::Angle if self.locked("angle") => Self::refused(),
            Key::Audio if now_shown.audio > 1 => vec![Order::Choose(Tracks::Audio)],
            Key::Subtitle if now_shown.subtitles > 0 => vec![Order::Choose(Tracks::Subtitles)],
            Key::Angle if now_shown.angles > 1 => vec![Order::Choose(Tracks::Angles)],
            Key::Audio => vec![Order::Say("There's no other sound here.".into())],
            Key::Subtitle => vec![Order::Say("There are no subtitles here.".into())],
            Key::Angle => vec![Order::Say("There's no other angle here.".into())],
            Key::Previous => self.chapter(false, status),
            Key::Next => self.chapter(true, status),
            Key::Rewind => self.step(-10.0, status),
            Key::Forward => self.step(30.0, status),
            Key::Play => self.play(),
            Key::Pause => self.pause(),
            Key::Stop => {
                self.stopped = true;
                self.held(Some(true))
            }
            Key::Digit(digit) if now_shown.in_menu => {
                let button = plan::numbered(self.buttons(), digit.into()).map(|button| button.n);
                button.map(|button| self.press(button, status)).unwrap_or_default()
            }
            Key::Digit(digit) => {
                let chapter = usize::from(digit).checked_sub(1);
                let start = chapter.and_then(|at| self.title()?.chapters.get(at).copied());
                start.map(|start| self.seek_to(start)).unwrap_or_default()
            }
            Key::Enter | Key::Red | Key::Green | Key::Yellow | Key::Blue => Vec::new(),
        }
    }

    fn moved(&mut self, direction: Direction, status: &Status, now: Instant) -> Vec<Order> {
        let to = if self.in_menu(status, now) { self.towards(direction) } else { None };
        to.map(|to| self.reach(to, status, now)).unwrap_or_default()
    }

    /// Picks one of the tracks. The module makes another stream for another sound or angle, from this place on.
    pub fn choose(&mut self, kind: Tracks, stream: i64, status: &Status) -> Vec<Order> {
        let position_sec = status.position;
        vec![Order::Send(match kind {
            Tracks::Audio => Act::Audio { stream, position_sec },
            Tracks::Angles => Act::Angle { stream, position_sec },
            Tracks::Subtitles => Act::Subtitle { stream: stream.max(0), on: stream >= 0 },
        })]
    }
}

/// A menu counts its sounds from one, so that none is silent. The module counts them from zero.
fn sound_of(sound: i64) -> Option<Order> {
    (sound > 0).then(|| Order::Sound(sound - 1))
}

fn seconds(seconds: f64) -> Duration {
    Duration::from_secs_f64(if seconds.is_finite() { seconds.clamp(0.0, 86_400.0) } else { 0.0 })
}

#[cfg(test)]
#[path = "show_tests.rs"]
mod tests;
