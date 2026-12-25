//! What happens around a title that plays: starting it again when it stops by itself, what is offered when it is over,
//! the sleep timer, screen time, subtitles the client draws itself, the on-screen remote, and holding the seek bar.
//! What each of them decides is in `crate::video`; this puts it to the engine, the server and the screen.

use super::*;
use crate::video::around::{Patience, Said};
use crate::video::limit::{self, Limit};
use crate::video::mend::{Cause, Mending, STALLED_FOR};
use crate::video::pages::{Page as More, Pick as Chosen};
use crate::video::shortcuts::Command;
use crate::video::sleep::Sleep;
use crate::video::viewing::{PAD_SIZES, Pad};
use crate::video::{Beside, Over, Request, Trouble, pace, sidecar};
use witty_client_api::types::{PlaybackWork, ScreenTime};

/// How often the server is asked how it keeps up.
const ASK_WORK: Duration = Duration::from_secs(20);
/// And while something it converts is waited for.
const ASK_WAITING: Duration = Duration::from_secs(5);
/// What it said of its converting counts for this long.
const MAKING_FOR: Duration = Duration::from_secs(12);
/// How often the mark of a skip is drawn while it is up.
const MARK_FRAME: Duration = Duration::from_millis(16);
/// Two taps closer than this are one.
const DOUBLE: Duration = Duration::from_millis(320);
/// Steps by a key closer than this are a key held, or pressed again and again.
const REPEAT: Duration = Duration::from_millis(450);
/// The longest a remote takes to repeat a held arrow for the first time.
const HELD: Duration = Duration::from_millis(700);

/// How far the step in this place of a row of them goes: the step itself at first, then further.
fn grown(step: f64, in_a_row: u32) -> f64 {
    match in_a_row {
        0..3 => step,
        3..8 => step * 2.0,
        8..15 => step * 3.0,
        _ => step * 6.0,
    }
}

/// How many tracks a list has before it can be looked through.
const MANY: usize = 12;
/// The most songs passed over in a row because they would not play.
const MOST_SKIPPED: u8 = 3;

/// What an answer from the server was about.
pub(super) enum Got {
    /// The lines of subtitles beside the film, for this title and the server's number of the track.
    Lines(String, i32, Result<sidecar::Lines, String>),
    Work(String, Result<PlaybackWork, String>),
    /// Whether what was asked for is still being made, from the answer about how fast it is watched.
    Pace(String, Result<bool, String>),
    After(String, Result<Over, String>),
    /// What else there is to watch, asked for near the end of a title.
    Suggest(String, Result<Over, String>),
    /// The picture of what plays, as a file.
    Art(String, Option<std::path::PathBuf>),
    /// A few words about a title that plays.
    About(String, String),
    /// Rows for a television's home screen.
    Shelf(Result<Vec<crate::system::Shelf>, String>),
    /// After how many episodes the account wants to be asked whether it is still watching.
    Patience(Result<i32, String>),
}

/// What is kept of all this between titles.
pub(super) struct Watch {
    pub sleep: Sleep,
    pub patience: Patience,
    /// The title that ended, while "Are you still watching?" is up.
    pub asking: Option<String>,
    pub said: Option<Said>,
    /// The person's own volume, while the sleep timer has it turned down.
    pub faded: Option<f64>,
    mending: Mending,
    /// When and where the on-screen remote was last let go.
    pad_tap: Option<(Instant, f32, f32)>,
    /// Where a corner of the remote was first pulled from, and how big it was then.
    pad_pull: Option<(f32, f32, u16)>,
    limit: Limit,
    work_due: Option<Instant>,
    /// Something the server may be converting is waited for.
    waits: bool,
    /// Up to when what was watched has been counted.
    counted: Option<Instant>,
    /// Where the seek bar is in the window, while it is drawn.
    pub track: Rect,
    /// The part of the timeline the mouse is over, or was let go at.
    pub aim: Option<f32>,
    /// The timeline runs from right to left.
    pub flipped: bool,
    /// Where the last tap on the picture was.
    tapped: Option<(Instant, f32)>,
    /// The last press was a mouse's, or one has moved over the window since, so a press is a click.
    mouse: bool,
    /// The last press was a finger's.
    pub(super) finger: bool,
    /// When to draw the mark of a skip again.
    mark_due: Option<Instant>,
    /// The last step by a key: when, which way, and how many came in a row.
    stepped: Option<(Instant, bool, u32)>,
    /// The languages of this device.
    language: Option<String>,
    /// Where the title's own words of the subtitles were last said, so that a list of them needn't be made again.
    pub window: (f32, f32),
}

/// Which corner of the on-screen remote this is, by its place in [`screens::PAD_CORNERS`].
fn corner_of(id: NodeId) -> Option<usize> {
    screens::PAD_CORNERS.iter().position(|name| NodeId::of(name) == id)
}

/// The size a remote of `size` percent comes to when a corner is pulled this far: outwards is bigger. It keeps to the
/// sizes that can be chosen.
fn pulled(size: u16, corner: usize, (dx, dy): (f32, f32)) -> u16 {
    let across = if corner % 2 == 0 { -dx } else { dx };
    let down = if corner < 2 { -dy } else { dy };
    let to = f32::from(size) + (across + down) / 2.0;
    let near = |one: &u16| (f32::from(*one) - to).abs();
    PAD_SIZES.into_iter().min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(size)
}

impl Watch {
    /// When the server is next asked about its converting: sooner while that is waited for.
    fn next_work(&self) -> Option<Instant> {
        let sooner = if self.waits { ASK_WORK - ASK_WAITING } else { Duration::ZERO };
        self.work_due.map(|due| due.checked_sub(sooner).unwrap_or(due))
    }

    pub(super) fn new(folder: Option<&std::path::Path>) -> Self {
        Self {
            sleep: Sleep::Off,
            patience: Patience::default(),
            asking: None,
            said: None,
            faded: None,
            mending: Mending::default(),
            pad_tap: None,
            pad_pull: None,
            limit: folder.map(limit::load).unwrap_or_default(),
            work_due: None,
            waits: false,
            counted: None,
            track: Rect::default(),
            aim: None,
            flipped: false,
            tapped: None,
            mouse: false,
            finger: false,
            mark_due: None,
            stepped: None,
            language: sys_locale::get_locale(),
            window: (0.0, 0.0),
        }
    }
}

/// Days since 1970, where this device is not asked for its time zone: a day's screen time turns with the server's
/// answer long before this matters.
fn today() -> u64 {
    now() / 86_400_000
}

impl Film {
    /// Whether the server made one stream of it, with only the sound it was asked for inside.
    pub(super) fn by_server(&self) -> bool {
        self.local.is_none() && self.view.served.method == video::Method::Transcode
    }

    /// Whether the server may have to make what is waited for: anything but the file as it is.
    fn may_be_made(&self) -> bool {
        self.local.is_none() && self.view.served.method != video::Method::Direct && !self.playback.is_empty()
    }
}

impl Client {
    /// The sound of a film to choose from, the likely ones first.
    pub(super) fn audio_choices(&self) -> Vec<Choice> {
        let (Some(film), Some(player)) = (&self.film, &self.player) else { return Vec::new() };
        let found = player.tracks(Kind::Audio);
        let list = if film.by_server() && film.audio.len() > found.len() {
            tracks::by_server(&film.audio, film.view.asked.audio.or(film.view.served.audio))
        } else {
            tracks::choices(&film.audio, &found)
        };
        tracks::ordered(list, &self.habits.recent_audio, self.playing.language.as_deref())
    }

    /// The subtitles to choose from, the likely ones first.
    pub(super) fn subtitle_choices(&self) -> Vec<Choice> {
        let (Some(film), Some(player)) = (&self.film, &self.player) else { return Vec::new() };
        let mut list = tracks::choices(&film.subtitles, &player.tracks(Kind::Subtitles));
        if film.by_server() {
            // Pictures and styled ones are drawn into the stream by the server.
            let drawn = film.view.asked.subtitles.or(film.view.served.subtitles);
            let there: Vec<Option<i32>> = list.iter().filter(|one| one.works()).map(|one| one.served).collect();
            list.retain(Choice::works);
            list.extend(
                tracks::by_server(&film.subtitles, drawn).into_iter().filter(|one| !there.contains(&one.served)),
            );
        }
        if let Some(beside) = &film.view.beside {
            for one in &mut list {
                one.chosen = one.served == Some(beside.track);
            }
        }
        tracks::ordered(list, &self.habits.recent_subtitles, self.playing.language.as_deref())
    }

    /// Switches to a track, or to no subtitles. `quiet`: what this device likes is put to a new film, and nobody chose.
    pub(super) fn pick_track(&mut self, kind: Kind, choice: Option<&Choice>, quiet: bool, ask: &mut Ask) {
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        let mut wanted = film.view.asked;
        match (kind, choice) {
            (Kind::Audio, Some(Choice { asks: true, served, .. })) => wanted.audio = *served,
            (Kind::Audio, Some(choice)) => player.select(kind, choice.id),
            (Kind::Audio, None) => {}
            (_, None) => {
                player.select(kind, None);
                film.view.beside = None;
                if film.by_server() && film.view.asked.subtitles.or(film.view.served.subtitles).is_some() {
                    wanted.subtitles = None;
                }
            }
            (_, Some(choice)) => {
                film.view.heard.clear();
                film.view.beside = None;
                if let (Some(url), Some(track)) = (&choice.beside, choice.served) {
                    player.select(kind, None);
                    film.view.beside = Some(Beside { track, lines: None });
                    if let Some(api) = self.api.clone() {
                        let (url, item) = (url.clone(), film.item.clone());
                        self.work.start(move || Done::Playing(Got::Lines(item, track, api.subtitle_lines(&url))));
                    }
                } else if choice.asks {
                    wanted.subtitles = choice.served;
                } else {
                    player.select(kind, choice.id);
                }
            }
        }
        // Only the server can switch to these, so the title is asked for again at the place it has got to.
        let again = wanted != film.view.asked;
        if !quiet && kind == Kind::Subtitles {
            // Theirs stay.
            self.playing.said = None;
        }
        if !quiet {
            let language = choice.and_then(|choice| choice.language.clone());
            match (kind, language) {
                (Kind::Audio, Some(language)) => {
                    habits::used(&mut self.habits.recent_audio, &language);
                    self.habits.audio = Some(language);
                }
                (Kind::Subtitles, Some(language)) => {
                    habits::used(&mut self.habits.recent_subtitles, &language);
                    self.habits.subtitles = Subtitles::Language(language);
                }
                (Kind::Subtitles, None) if choice.is_none() => self.habits.subtitles = Subtitles::Off,
                _ => {}
            }
            if let Some(series) = self.film.as_ref().and_then(|film| film.series.clone()) {
                let (audio, subtitles) = (self.habits.audio.clone(), self.habits.subtitles.clone());
                self.habits.chose(&series, |show| match kind {
                    Kind::Audio => show.audio = audio,
                    Kind::Subtitles => show.subtitles = subtitles,
                });
            }
            self.keep_habits();
            ask.announce(choice.map_or_else(|| "Subtitles off".to_owned(), |choice| choice.label.clone()));
        }
        if again {
            self.reopen(wanted);
        }
    }

    /// The tracks of a sheet as they are now.
    pub(super) fn fresh_tracks(&mut self) {
        let (audio, subtitles) = (self.audio_choices(), self.subtitle_choices());
        if let Some(sheet) = self.film.as_mut().and_then(|film| film.sheet.as_mut()) {
            (sheet.audio, sheet.subtitles) = (audio, subtitles);
        }
    }

    /// Asks for the title again, at the place it was last seen playing at.
    fn reopen(&mut self, want: Request) {
        let Some(film) = &mut self.film else { return };
        let place = film.view.place;
        film.status.position = place;
        // A module's stream is no title of the server's to ask for again: its own address is opened once more.
        if film.local.is_some() || film.item.is_empty() {
            let place = film.view.filterer.allowed(place, false, film.duration);
            film.view.sent(film.status.position, place, Instant::now());
            if let Some(player) = &mut self.player {
                super::signs_in(player.as_mut(), self.api.as_ref());
                match player.open(&film.url, place) {
                    Ok(()) => {
                        (film.view.trouble, film.applied) = (None, false);
                        film.view.blank = Default::default();
                    }
                    Err(problem) => {
                        film.view.trouble = None;
                        self.troubled(Some(problem));
                    }
                }
            }
            return;
        }
        let Some(api) = self.api.clone() else { return };
        let item = film.item.clone();
        let named = Named {
            title: film.title.clone(),
            subtitle: film.subtitle.clone(),
            picture: film.picture.clone(),
            series: film.series.clone(),
        };
        film.view.asked = want;
        self.replaying = Some(viewing::Replay { item: item.clone(), want, corner: film.view.corner, note: None });
        let at = (place * 1000.0) as i64;
        self.work.start(move || {
            let playback = api.play(&item, true, want, Some(at)).map(|playback| (playback, named));
            Done::Replayed(item, playback)
        });
    }

    /// The title stopped by itself. It is started again a few times, and then the person is asked.
    pub(super) fn troubled(&mut self, detail: Option<String>) {
        let Some(film) = &mut self.film else { return };
        if film.view.trouble.is_some() || self.replaying.is_some() {
            return;
        }
        let detail = detail.or_else(|| self.player.as_ref().and_then(|player| player.snapshot().error));
        // Once, at the same place, the server is asked to convert it. A module's stream has no such question.
        let again = detail.as_deref().is_some_and(witty_player::unplayable)
            && self.stream_now().is_none()
            && self
                .film
                .as_ref()
                .is_some_and(|film| film.local.is_none() && !film.playback.is_empty() && !film.view.asked.transcode);
        let Some(film) = &mut self.film else { return };
        if again {
            film.view.asked.transcode = true;
            film.view.trouble = Some(Trouble { cause: Cause::Unplayable, detail: None, trying: true });
            film.sheet = None;
            let want = film.view.asked;
            return self.reopen(want);
        }
        let cause = Cause::of(detail.as_deref().unwrap_or_default());
        log::warn!("{} stopped at {:.0} s: {}", film.item, film.view.place, detail.as_deref().unwrap_or("no reason"));
        let detail = detail.filter(|_| cause.tells());
        let trying = self.playing.mending.stopped(cause, Instant::now()).is_some();
        film.status.position = film.view.place;
        film.view.waiting = None;
        film.view.trouble = Some(Trouble { cause, detail, trying });
        film.sheet = None;
        // Music goes on past a song that will not play, unless it is the server or the way to it that is gone. A few in
        // a row, and the person is asked.
        let broken = matches!(
            cause,
            Cause::Missing | Cause::Converting | Cause::Device | Cause::Unplayable | Cause::Server | Cause::NoPicture
        );
        let goes_on = !trying
            && broken
            && film.audio_only
            && self.listening.skipped < MOST_SKIPPED
            && self
                .queue
                .as_ref()
                .is_some_and(|queue| queue::is_playing(queue, &film.item) && queue::steps(queue).next);
        if goes_on {
            self.listening.skipped += 1;
            self.advance(QueueDirection::Next);
        }
    }

    /// The server, asked for the title again, said no.
    pub(super) fn not_replayed(&mut self, problem: &str) -> bool {
        let Some(film) = &mut self.film else { return false };
        if film.view.trouble.take().is_none() {
            return false;
        }
        // Asking to play it already tried the converted one.
        film.view.asked.transcode |= witty_player::unplayable(problem);
        self.troubled(Some(problem.to_owned()));
        true
    }

    /// Starts what stopped at once: someone asked, or the device woke or found its network again.
    pub(super) fn mend_now(&mut self) {
        if self.film.as_ref().is_some_and(|film| film.view.trouble.is_some()) {
            self.playing.mending.at_once();
        }
    }

    /// The title came to its end with nothing after it. A film stays on the screen, with what could be next. `false`
    /// when there is no screen for that, as for music or the small player.
    pub(super) fn stay_over(&mut self) -> bool {
        let on_player = matches!(self.screen, Screen::Player);
        let Some(film) = self.film.as_mut().filter(|film| on_player && !film.audio_only && film.view.over.is_none())
        else {
            return self.film.as_ref().is_some_and(|film| film.view.over.is_some());
        };
        film.view.over = Some(Over::default());
        (film.sheet, film.view.remote, film.up) = (None, false, Up::Cancelled);
        let (item, local) = (film.item.clone(), film.local.is_some());
        self.end();
        if let Some(film) = &mut self.film {
            film.playback.clear();
        }
        if let Some(api) = self.api.clone().filter(|_| !local) {
            self.work.start(move || {
                let after = api.after(&item);
                Done::Playing(Got::After(item, after))
            });
        }
        true
    }

    /// Whether the sleep timer was set to the end of this title, which it is. It is off again after it.
    pub(super) fn sleeps_here(&mut self) -> bool {
        let sleeps = self.playing.sleep == Sleep::End;
        if sleeps {
            self.playing.sleep = Sleep::Off;
            self.unfade();
        }
        sleeps
    }

    pub(super) fn got_playing(&mut self, got: Got, ask: &mut Ask) {
        match got {
            Got::Lines(item, track, result) => {
                let Some(film) = self.film.as_mut().filter(|film| film.item == item) else { return };
                let Some(beside) = film.view.beside.as_mut().filter(|beside| beside.track == track) else { return };
                match result {
                    Ok(lines) => beside.lines = Some(std::sync::Arc::new(lines)),
                    Err(problem) => {
                        film.view.beside = None;
                        film.view.note = Some((problem.clone(), Instant::now() + Duration::from_secs(5)));
                        ask.announce(problem);
                    }
                }
            }
            Got::Work(playback, Ok(work)) => self.got_work(&playback, work, ask),
            Got::Suggest(item, Ok(over)) => {
                if let Some(film) = self.film.as_mut().filter(|film| film.item == item && !over.next.is_empty()) {
                    film.view.suggest = Some(over);
                }
            }
            Got::After(item, Ok(over)) => {
                if let Some(film) = self.film.as_mut().filter(|film| film.item == item && film.view.over.is_some()) {
                    film.view.over = Some(over);
                }
            }
            Got::Art(id, file) => self.got_art(&id, file),
            Got::About(item, words) => self.got_about(&item, words),
            Got::Shelf(rows) => self.got_shelf(rows),
            // Heard without drawing anything: the next look at the player shows what it changes.
            Got::Pace(playback, pace) => return self.got_pace(&playback, pace),
            Got::Patience(Ok(most)) => self.playing.patience.set(most),
            Got::Patience(Err(problem)) => log::info!("The server didn't say when to ask: {problem}"),
            Got::Work(_, Err(problem)) | Got::After(_, Err(problem)) | Got::Suggest(_, Err(problem)) => {
                log::info!("The player asked, and the server didn't answer: {problem}");
            }
        }
        ask.refresh();
    }

    /// The server heard how fast the title is watched, and said whether what was asked for is still being made.
    fn got_pace(&mut self, playback: &str, pace: Result<bool, String>) {
        match pace {
            Ok(true) => {
                if let Some(film) = self.film.as_mut().filter(|film| film.playback == playback) {
                    film.view.making = Some(Instant::now());
                }
            }
            Ok(false) => {}
            Err(problem) => log::info!("The server didn't hear how fast it is watched: {problem}"),
        }
    }

    /// The server said how its converting goes. Behind, it is said; still behind the next time, the size goes down, and
    /// with no smaller size left, the speed.
    fn got_work(&mut self, playback: &str, work: PlaybackWork, ask: &mut Ask) {
        let speed = self.film.as_ref().map_or(1.0, |film| film.speed);
        let drops = self.viewing.auto_drop;
        let Some(film) = self.film.as_mut().filter(|film| film.playback == playback) else { return };
        film.view.making = work.work.running.then(Instant::now);
        // Before it plays there is no pace to judge.
        if film.status.state != State::Playing {
            return;
        }
        let was = film.view.work.as_ref().is_some_and(|work| pace::falling_behind(work, speed).is_some());
        let lower = film.view.guard.asking().lower().filter(|_| drops);
        let words = pace::falling_behind(&work, speed);
        let step = pace::answer(&work, speed, was, lower.is_some(), &SPEEDS);
        film.view.work = Some(work);
        if let (Some(words), false) = (&words, was) {
            film.view.note = Some((words.clone(), Instant::now() + Duration::from_secs(8)));
            ask.announce(words.clone());
        }
        match (step, lower) {
            (Some(pace::Step::Smaller), Some(to)) => {
                let want = Request { quality: to, ..film.view.asked };
                let words = format!("The server can't keep up. Now at {}.", to.words());
                ask.announce(words.clone());
                self.replay_saying(want, words);
            }
            (Some(pace::Step::Speed(to)), _) => {
                // Only for this title: the speed that is kept is the one the person chose.
                if let Some(player) = &mut self.player {
                    player.set_speed(to);
                }
                film.speed = to;
                let words = format!("The server can't keep up. Now at {}.", screens::speed_words(to));
                film.view.note = Some((words.clone(), Instant::now() + Duration::from_secs(8)));
                ask.announce(words);
                self.tell_rate();
            }
            _ => {}
        }
    }

    fn keep_limit(&self) {
        if let Some(folder) = &self.folder {
            limit::save(folder, &self.playing.limit);
        }
    }

    /// Stops what plays when this profile's screen time is over, server or none.
    fn enforce_limit(&mut self) {
        let account = self.api.as_ref().and_then(Api::account).map(str::to_owned);
        // With no server to say who is signed in, the last profile this device knew of is who it is.
        let account = account.unwrap_or_else(|| self.playing.limit.account.clone());
        let Some(why) = self.playing.limit.stops(&account, today()) else { return };
        if self.film.is_some() {
            // With what the server last said, the page has a parent to ask on it.
            if self.api.is_some() && self.time.last.is_some() {
                return self.time_over();
            }
            self.stop_film();
            self.screen = Screen::Message(why);
        }
    }

    /// Whether a title may not start now, because screen time is over. The screen says so.
    pub(super) fn over_limit(&mut self) -> bool {
        let account = self.api.as_ref().and_then(Api::account).map(str::to_owned);
        let account = account.unwrap_or_else(|| self.playing.limit.account.clone());
        let Some(why) = self.playing.limit.stops(&account, today()) else { return false };
        // It may have been given more time since: the server is asked again.
        self.time.refused();
        if self.api.is_some() && self.time.last.is_some() {
            self.time_over();
        } else {
            self.screen = Screen::Message(why);
        }
        true
    }

    /// The server said how the time stands: that is what is counted down here while it can't be asked.
    pub(super) fn limit_heard(&mut self, account: &str, time: &ScreenTime) {
        self.playing.limit.heard(account, today(), time);
        self.keep_limit();
    }

    /// Everything here that goes by the clock, looked at whenever the window wakes.
    pub(super) fn playing_wake(&mut self, ask: &mut Ask) {
        let now = Instant::now();
        // The mark of a skip moves; one more drawing after it has gone takes it away.
        if self.playing.mark_due.is_some_and(|due| due <= now) {
            let up = self.film.as_ref().is_some_and(|film| film.taps.mark(now).is_some());
            self.playing.mark_due = up.then(|| now + MARK_FRAME);
            ask.refresh();
        }
        let Some(film) = &mut self.film else {
            self.playing.mending = Mending::default();
            (self.playing.counted, self.playing.work_due, self.playing.waits) = (None, None, false);
            if self.playing.sleep.due(now) || self.playing.sleep == Sleep::End {
                self.playing.sleep = Sleep::Off;
            }
            (self.playing.asking, self.playing.said) = (None, None);
            self.unfade();
            return;
        };
        let playing = film.status.state == State::Playing;
        let mut waits = false;
        if playing {
            film.view.place = film.status.position;
        }
        // While the scenes are looked through, the film waits.
        let scenes = film.view.page == More::Scenes && film.sheet.as_ref().is_some_and(|sheet| sheet.tab == Tab::More);
        if let Some(player) = &mut self.player {
            if scenes && playing && !film.view.paused_for_scenes {
                film.view.paused_for_scenes = true;
                player.pause();
            } else if !scenes && std::mem::take(&mut film.view.paused_for_scenes) {
                player.play();
            }
            // Paused is not stuck, and nor is what is being asked for again.
            let going = film.view.trouble.is_none()
                && film.view.over.is_none()
                && self.replaying.is_none()
                && matches!(film.status.state, State::Playing | State::Loading);
            let (fresh, snapshot) = (player.waiting(), player.snapshot());
            let grew = film.view.blank.filling(snapshot.buffered);
            if !film.audio_only && !film.view.blank.seen {
                film.view.blank.look(player.stats().map(|stats| stats.shown), fresh);
            }
            // Pictures that come say it isn't waiting.
            let stalled = going && !fresh && snapshot.stalled;
            // Nothing of it has come yet, or nothing more: while the server says it is converting it, that is no fault.
            let nothing = !film.audio_only && !film.view.blank.seen && snapshot.buffered.is_none();
            waits = going && (nothing || stalled) && self.api.is_some() && film.may_be_made();
            let preparing =
                waits && film.view.making.is_some_and(|said| now.saturating_duration_since(said) < MAKING_FOR);
            if preparing != film.view.preparing {
                film.view.preparing = preparing;
                if preparing && !film.audio_only {
                    ask.announce(screens::PREPARING);
                }
                ask.refresh();
            }
            let grew = grew || preparing;
            if stalled != film.view.waiting.is_some() {
                film.view.waiting = stalled.then_some(now);
                ask.refresh();
            } else if stalled && grew {
                film.view.waiting = Some(now);
            }
            // No first picture: the person is asked, and nothing is started again by itself.
            if !film.audio_only && film.view.blank.too_long(going, grew, now) {
                player.pause();
                let cause = Cause::NoPicture;
                log::warn!("{} showed no picture.", film.item);
                film.view.waiting = None;
                film.view.trouble = Some(Trouble { cause, detail: None, trying: false });
                self.playing.mending.due = None;
                ask.announce(cause.words());
                ask.refresh();
            }
        }
        // Before the first picture the wait above counts instead, where there is a picture to come.
        if film.view.waiting.is_some_and(|since| now.saturating_duration_since(since) >= STALLED_FOR)
            && (film.audio_only || film.view.blank.seen)
        {
            film.view.waiting = None;
            self.troubled(Some("Nothing came for a quarter of a minute.".into()));
            ask.refresh();
        }
        if self.playing.mending.take(now)
            && let Some(want) = self.film.as_mut().map(|film| {
                if let Some(trouble) = &mut film.view.trouble {
                    trouble.trying = true;
                }
                film.view.asked
            })
        {
            self.reopen(want);
            ask.refresh();
        }
        if self.playing.sleep.due(now) {
            self.playing.sleep = Sleep::Off;
            // Also while it loads or is being started again, or it would play on once it comes back.
            self.playing.mending = Mending::default();
            if self.film.as_ref().is_some_and(|film| matches!(film.status.state, State::Playing | State::Loading)) {
                self.play_pause();
                ask.announce("The sleep timer stopped what was playing.");
                ask.refresh();
            }
            self.unfade();
        }
        self.sleep_fade();
        self.said_wake(ask);
        self.count_time(playing, now);
        self.playing.waits = waits;
        self.ask_work(playing || waits, now);
    }

    /// Counts what is watched against the profile's screen time, and asks the server now and then.
    fn count_time(&mut self, playing: bool, now: Instant) {
        if playing {
            let since = self.playing.counted.map_or(Duration::ZERO, |then| now.saturating_duration_since(then));
            if self.playing.counted.is_none() || since >= Duration::from_secs(5) {
                self.playing.counted = Some(now);
                self.playing.limit.watched(today(), since.as_secs_f64());
                if self.playing.limit.left.is_some() && !since.is_zero() {
                    self.keep_limit();
                }
                self.enforce_limit();
            }
        } else {
            self.playing.counted = None;
        }
    }

    /// Asks how the server does at converting what plays, or is waited for, while it does.
    fn ask_work(&mut self, going: bool, now: Instant) {
        let waits = self.playing.waits;
        let made = |film: &&Film| going && (waits || film.by_server()) && !film.playback.is_empty();
        let Some(film) = self.film.as_ref().filter(made) else { return };
        if self.playing.next_work().is_some_and(|due| due > now) {
            return;
        }
        self.playing.work_due = Some(now + ASK_WORK);
        let playback = film.playback.clone();
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || {
            let work = api.playback_work(&playback);
            Done::Playing(Got::Work(playback, work))
        });
    }

    /// Tells the server how fast the title is watched now, when it is the one that makes it.
    pub(super) fn tell_rate(&mut self) {
        let Some(film) = self.film.as_ref().filter(|film| film.by_server() && !film.playback.is_empty()) else {
            return;
        };
        let (playback, speed) = (film.playback.clone(), film.speed);
        let Some(api) = self.api.clone() else { return };
        self.playing.work_due = Some(Instant::now() + Duration::from_secs(5));
        self.work.start(move || {
            let preparing = api.playback_rate(&playback, speed);
            Done::Playing(Got::Pace(playback, preparing))
        });
    }

    pub(super) fn playing_alarm(&self) -> Option<Instant> {
        let film = self.film.as_ref();
        let counting = film.filter(|film| film.status.state == State::Playing);
        [
            self.sleep_alarm(),
            self.said_alarm(),
            self.filter_alarm(),
            self.playing.mark_due,
            film.and(self.playing.mending.due),
            film.filter(|film| film.audio_only || film.view.blank.seen)
                .and_then(|film| film.view.waiting)
                .map(|since| since + STALLED_FOR),
            film.and_then(|film| film.view.blank.due()),
            film.filter(|_| self.playing.waits).and(self.playing.next_work()),
            // The last seconds of a day's screen time are counted closely.
            counting
                .and(self.playing.limit.left)
                .filter(|left| *left < 60.0)
                .map(|left| Instant::now() + Duration::from_secs_f64(left.clamp(5.0, 60.0))),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// The subtitles' words now, moved as the viewer asked, from the film or from beside it.
    pub(super) fn words_now(&mut self, inside: Vec<String>) -> Vec<String> {
        let position = self.player.as_ref().map_or(0.0, |player| player.status().position);
        let Some(film) = &mut self.film else { return inside };
        let delay = self.viewing.of(&film.item).delay;
        film.view.said(inside, position, delay)
    }

    fn set_volume(&mut self, volume: f64, ask: &mut Ask) {
        let Some(player) = &mut self.player else { return };
        let volume = volume.clamp(0.0, 1.0);
        player.set_volume(volume);
        ask.announce(format!("Volume {}%", (volume * 100.0).round()));
        self.playing_wake(ask);
    }

    /// Left and right on the volume's slider, or a screen reader setting it. `true` when it was for the slider.
    pub(super) fn volume_bar(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let id = if let Event::SetValue(id, _) = event { Some(*id) } else { self.remote.focus };
        if id != Some(NodeId::of(screens::VOLUME)) {
            return false;
        }
        match event {
            Event::Left | Event::Right => {
                let step = if *event == Event::Left { -0.1 } else { 0.1 };
                let now = self.player.as_ref().map_or(1.0, |player| player.volume());
                self.set_volume(now + step, ask);
            }
            Event::SetValue(_, to) => self.set_volume(*to / 100.0, ask),
            _ => return false,
        }
        true
    }

    /// One of the buttons here. `true` when it was.
    pub(super) fn playing_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        match name {
            screens::TRY_AGAIN => {
                // From the beginning of the tries: as it is first, then converted.
                if let Some(film) = &mut self.film {
                    film.view.asked.transcode = false;
                }
                self.mend_now();
                self.playing_wake(ask);
            }
            screens::WATCH_AGAIN => {
                let Some(film) = &mut self.film else { return true };
                if let (true, Some(player)) = (film.local.is_some(), &mut self.player) {
                    film.view.over = None;
                    film.up = Up::Waiting;
                    let from = film.view.filterer.allowed(0.0, false, film.duration);
                    film.view.sent(film.status.position, from, Instant::now());
                    if let Err(problem) = player.open(&film.url, from) {
                        self.troubled(Some(problem));
                    }
                    return true;
                }
                let named = Named {
                    title: film.title.clone(),
                    subtitle: film.subtitle.clone(),
                    picture: film.picture.clone(),
                    series: film.series.clone(),
                };
                let item = film.item.clone();
                self.play(item, false, Some(named));
            }
            screens::HUSH => drop(self.player_command(Command::Mute, ask)),
            // The slider itself only brings the controls; a place along it sets how loud.
            screens::VOLUME => self.playing_wake(ask),
            step if screens::VOLUME_STEPS.contains(&step) => {
                let at = screens::VOLUME_STEPS.iter().position(|one| *one == step).unwrap_or_default();
                self.set_volume(at as f64 / 10.0, ask);
            }
            screens::FULL => drop(self.player_command(Command::Fullscreen, ask)),
            screens::OPEN_AUDIO => self.open_sheet(Tab::Audio),
            screens::OPEN_SUBTITLES => self.open_sheet(Tab::Subtitles),
            screens::OPEN_SPEED => self.open_sheet(Tab::Speed),
            screens::OPEN_QUALITY => self.open_page(More::Quality),
            screens::OPEN_SCENES => self.open_page(More::Scenes),
            screens::FRAME_BACK => self.step_frame(false),
            screens::FRAME_ON => self.step_frame(true),
            screens::OPEN_INFO => self.open_page(More::Info),
            screens::OPEN_KEYS => self.open_page(More::Shortcuts),
            screens::ROTATE => self.turn_film(ask),
            screens::SMALL => self.float(ask),
            screens::AIRPLAY => {
                if let Some(film) = &mut self.film {
                    film.sheet = None;
                }
                self.air(ask);
            }
            screens::PAD_CARD | screens::FIND => {}
            _ if screens::PAD_CORNERS.contains(&name) => {}
            screens::PAD_NUMBERS => self.viewing.pad.numbers = !self.viewing.pad.numbers,
            screens::SAID => self.what_was_said(ask),
            screens::KEEP_WATCHING => self.keep_watching(),
            screens::STOP_HERE => self.stop_here(),
            _ => {
                if let Some(command) = screens::pad_command(name) {
                    self.player_command(command, ask);
                } else if let Some(at) = screens::numbered_by(name, screens::OFFERED) {
                    let over = self.film.as_ref().and_then(|film| film.view.over.as_ref());
                    let Some(one) = over.and_then(|over| over.next.get(at)).cloned() else { return true };
                    self.play(one.item, true, Some(Named { title: one.title, ..Named::default() }));
                } else {
                    return false;
                }
            }
        }
        true
    }

    /// What was typed into, or erased from, the field for words to look for. `true` when it was that field.
    pub(super) fn typed_in_find(&mut self, field: NodeId, words: Option<&str>) -> bool {
        if field != NodeId::of(screens::FIND) || !matches!(self.screen, Screen::Player) {
            return false;
        }
        let Some(film) = &mut self.film else { return false };
        match words {
            Some(words) => film.view.find.push_str(words),
            None => drop(film.view.find.pop()),
        }
        true
    }

    /// A picture on or back. It stays paused there.
    pub(super) fn step_frame(&mut self, forward: bool) {
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        player.step_frame(forward);
        film.status = player.status();
        film.show_controls();
        film.next_tick = Instant::now() + Duration::from_millis(100);
    }

    /// The keys the player's commands of its own go by.
    pub(super) fn own_command(&mut self, command: Command, ask: &mut Ask) -> bool {
        match command {
            Command::MinuteBack => self.step(-60.0),
            Command::MinuteOn => self.step(60.0),
            Command::Start => self.seek_seconds(0.0),
            Command::End => {
                let all = self.film.as_ref().and_then(|film| film.status.duration.or(film.duration));
                if let Some(all) = all {
                    self.seek_seconds(all - 10.0);
                }
            }
            Command::Remote => {
                let Some(film) = self.film.as_mut().filter(|film| !film.audio_only) else { return false };
                film.view.remote = !film.view.remote;
                film.sheet = None;
                ask.announce(if film.view.remote { "Remote" } else { "Remote put away" });
            }
            Command::Scenes => {
                if self.film.as_ref().is_some_and(|film| film.view.served.scenes.is_empty()) {
                    ask.announce("This title has no scenes marked.");
                } else {
                    self.open_page(More::Scenes);
                }
            }
            Command::Said => self.what_was_said(ask),
            Command::Stop => self.stop_film(),
            Command::Small => self.float(ask),
            Command::Turn => self.turn_film(ask),
            Command::Leaving => self.go(super::system::ROUTE),
            _ => return false,
        }
        true
    }

    /// A line of the settings that is this file's. What to say of it, if something else than its label.
    pub(super) fn choose_playing(&mut self, pick: Chosen, ask: &mut Ask) {
        let kept = &mut self.viewing;
        match pick {
            Chosen::Sleep(sleep) => {
                self.playing.sleep = sleep;
                ask.announce(format!("Sleep timer: {}", sleep.words(Instant::now())));
                return;
            }
            Chosen::Streaming(way) => kept.streaming = way,
            Chosen::Measure(on) => kept.measure = on,
            Chosen::Background(on) => kept.background = on,
            Chosen::SmallOnLeave(on) => kept.small_on_leave = on,
            Chosen::Turn(on) => kept.turn = on,
            Chosen::PadSize(size) => kept.pad.size = size,
            Chosen::PadClear(clear) => kept.pad.clear = clear,
            Chosen::PadHome => kept.pad.at = None,
            _ => return,
        }
        self.viewing_changed(ask);
    }

    /// Whether what was pressed is held on to until it is let go: the seek bar, and the edge of the remote.
    pub(super) fn holds(&self, id: NodeId) -> bool {
        matches!(self.screen, Screen::Player)
            && self.film.as_ref().is_some_and(|film| film.sheet.is_none())
            && (screens::is_seek(id) || id == NodeId::of(screens::PAD_CARD) || corner_of(id).is_some())
    }

    /// What is held is at this place of the window.
    pub(super) fn held(&mut self, id: NodeId, x: f32, y: f32, done: bool, ask: &mut Ask) {
        if screens::is_seek(id) {
            let track = self.playing.track;
            let Some(film) = &mut self.film else { return };
            let Some(all) = film.status.duration.or(film.duration).filter(|_| track.w > 0.0) else { return };
            let along = ((x - track.x) / track.w).clamp(0.0, 1.0);
            let to = f64::from(if self.playing.flipped { 1.0 - along } else { along }) * all;
            film.view.held = (!done).then_some(to);
            // A mouse stays where it let go; a finger is gone.
            self.playing.aim = (done && self.playing.mouse).then_some((to / all) as f32);
            film.show_controls();
            if done {
                self.seek_seconds(to);
                ask.announce(screens::clock(to));
            }
        } else if let Some(corner) = corner_of(id) {
            let (from_x, from_y, size) = *self.playing.pad_pull.get_or_insert((x, y, self.viewing.pad.size));
            self.viewing.pad.size = pulled(size, corner, (x - from_x, y - from_y));
            if done {
                self.playing.pad_pull = None;
                ask.announce(format!("Remote size {}%", self.viewing.pad.size));
                if let Some(folder) = &self.folder {
                    video::viewing::save(folder, &self.viewing);
                }
            }
        } else {
            let (width, height) = self.playing.window;
            if width > 0.0 && height > 0.0 {
                self.viewing.pad.at = Some(((x / width).clamp(0.0, 1.0), (y / height).clamp(0.0, 1.0)));
                // Two taps on it put it back where and as it was at first.
                if done {
                    let now = Instant::now();
                    let twice = self.playing.pad_tap.is_some_and(|(then, tx, ty)| {
                        now.saturating_duration_since(then) <= DOUBLE && (x - tx).hypot(y - ty) < 24.0
                    });
                    self.playing.pad_tap = (!twice).then_some((now, x, y));
                    if twice {
                        (self.viewing.pad.at, self.viewing.pad.size) = (None, Pad::default().size);
                        ask.announce("The remote is back in its place");
                    }
                }
                if done && let Some(folder) = &self.folder {
                    video::viewing::save(folder, &self.viewing);
                }
            }
        }
        ask.refresh();
    }

    /// Whether Left and Right stay with the film: an arrow held down goes on stepping it, although its first press
    /// brought the controls and they took focus.
    pub(super) fn steps_keep(&self, direction: Direction) -> bool {
        self.tv
            && matches!(self.screen, Screen::Player)
            && matches!(direction, Direction::Left | Direction::Right)
            && self.film.as_ref().is_some_and(|film| !film.audio_only && film.sheet.is_none())
            && self.playing.stepped.is_some_and(|(then, ..)| then.elapsed() <= HELD)
    }

    /// A step back or on by a key or a remote, which goes further the longer it is held.
    pub(super) fn key_step(&mut self, on: bool) {
        let now = Instant::now();
        let row = match self.playing.stepped {
            Some((then, way, row)) if way == on && now.saturating_duration_since(then) <= REPEAT => row + 1,
            _ => 0,
        };
        self.playing.stepped = Some((now, on, row));
        let by = grown(if on { self.habits.forward } else { self.habits.back }, row);
        self.step(if on { by } else { -by });
    }

    /// A tap on the picture. A finger's second of two at a side skips ([`screens::skip_mark`]); a mouse's steps that
    /// way, and in the middle takes the whole screen.
    pub(super) fn picture_tapped(&mut self, id: NodeId, (x, y): (f32, f32), ask: &mut Ask) -> bool {
        let film = self.film.as_ref().is_some_and(|film| film.sheet.is_none() && !film.audio_only);
        if !matches!(self.screen, Screen::Player) || !film {
            return false;
        }
        // Controls a finger has just brought up let its second tap through to the picture.
        let through =
            !self.playing.mouse && self.film.as_ref().is_some_and(|film| film.taps.lets_through(Instant::now()));
        if id != NodeId::of("picture") && !through {
            return false;
        }
        if !self.playing.mouse {
            return self.finger_tapped((x, y), ask);
        }
        let now = Instant::now();
        let second = self
            .playing
            .tapped
            .take()
            .is_some_and(|(then, there)| now.saturating_duration_since(then) <= DOUBLE && (there - x).abs() < 60.0);
        if !second {
            self.playing.tapped = Some((now, x));
            return false;
        }
        let part = x / self.playing.window.0.max(1.0);
        match part {
            _ if part < 0.33 => self.step(-self.habits.back),
            _ if part > 0.67 => self.step(self.habits.forward),
            _ => drop(self.player_command(Command::Fullscreen, ask)),
        }
        ask.refresh();
        true
    }

    /// A finger's or a pen's tap, at a point of the window.
    fn finger_tapped(&mut self, (x, y): (f32, f32), ask: &mut Ask) -> bool {
        use screens::skip_mark::Step;
        let Some(viewport) = self.viewport else { return false };
        let at = (x / viewport.size.0.max(1.0), y / viewport.size.1.max(1.0));
        let rtl = space(&viewport, 0).right_to_left;
        let steps = (self.habits.back, self.habits.forward);
        let Some(film) = &mut self.film else { return false };
        let now = Instant::now();
        let paused = film.status.state == State::Paused;
        match film.taps.tap(now, at, rtl, paused, film.controls_until.is_none(), steps) {
            Step::Nothing => {}
            Step::ToggleControls => self.acted(Action::App("controls"), ask),
            Step::Skip { seconds, hide_controls, .. } => {
                // A step brings the controls up, so they are put back.
                let was = film.controls_until;
                self.step(seconds);
                if let Some(film) = &mut self.film {
                    film.controls_until = if hide_controls { None } else { was };
                }
                self.playing.mark_due = Some(now + MARK_FRAME);
            }
        }
        ask.refresh();
        true
    }

    /// What the press that is beginning is made with: only a mouse's is a click, a finger or a pen taps.
    pub(super) fn pointed(&mut self, pointer: witty_shell::Pointer) {
        self.playing.mouse = pointer == witty_shell::Pointer::Mouse;
        self.playing.finger = pointer == witty_shell::Pointer::Touch;
    }

    /// The mouse moved: the controls come, and stay while it does.
    pub(super) fn mouse_moved(&mut self, ask: &mut Ask) {
        // A finger never stirs the pointer; a press says for itself ([`Self::pointed`]).
        self.playing.mouse = true;
        self.playing.finger = false;
        if !matches!(self.screen, Screen::Player) {
            return;
        }
        if self.hear_stir() {
            ask.refresh();
        }
        let Some(film) = self.film.as_mut().filter(|film| film.sheet.is_none() && !film.audio_only) else { return };
        let hidden = !film.visible();
        film.show_controls();
        film.next_tick = film.next_tick.min(Instant::now() + film.view.stay);
        if hidden {
            ask.refresh();
        }
    }

    /// Whether there is only a picture to see.
    pub(super) fn only_picture(&self) -> bool {
        matches!(self.screen, Screen::Player)
            && self.film.as_ref().is_some_and(|film| {
                !film.audio_only
                    && film.sheet.is_none()
                    && !film.visible()
                    && !film.view.remote
                    && film.view.trouble.is_none()
                    && film.view.over.is_none()
            })
    }

    /// The places in a list of tracks that are shown: all, or those with what was typed.
    pub(super) fn shown_tracks(film: &Film, list: &[Choice]) -> Vec<usize> {
        if list.len() < MANY { (0..list.len()).collect() } else { tracks::found(list, &film.view.find) }
    }

    /// The field at the head of a long list of tracks.
    pub(super) fn find_row(film: &Film, list: &[Choice]) -> Option<Row> {
        (list.len() >= MANY).then(|| Row {
            label: "Find a language".into(),
            look: screens::Look::Field,
            detail: Some(film.view.find.clone()),
            ..Row::default()
        })
    }
}

/// Whether a route is a title's own page.
pub(super) fn is_title(route: &str) -> bool {
    ["/item/", "/show/", "/album/"].iter().any(|kind| route.starts_with(kind))
}

#[cfg(test)]
mod steps {
    #[test]
    fn a_key_held_steps_further_and_further() {
        let steps: Vec<f64> = [0, 2, 3, 7, 8, 15].map(|row| super::grown(10.0, row)).to_vec();
        assert_eq!(steps, [10.0, 10.0, 20.0, 20.0, 30.0, 60.0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_pulled_outwards_makes_the_remote_bigger() {
        assert_eq!(pulled(100, 3, (40.0, 40.0)), 130);
        assert_eq!(pulled(100, 0, (40.0, 40.0)), 60);
        assert_eq!(pulled(100, 1, (-2.0, 2.0)), 100);
        assert_eq!(pulled(160, 2, (-500.0, 500.0)), 160);
    }
}
