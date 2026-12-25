//! Music, books and podcasts in the app: which engine plays them, how one title goes into the next, the words, karaoke,
//! the sleep timer and everything the full player's panels choose. What each of those decides is in `crate::music`;
//! this puts it to the engine and the server. The screen itself is `crate::screens::music`.

use std::path::Path;

use serde::{Deserialize, Serialize};
use witty_client_api::types::RepeatMode;
use witty_sound::{BANDS, Parts, Sound};

use super::*;
use crate::engine::State as Going;
use crate::api::extras::Beside;
use crate::api::music::{Claimed, Known};
use crate::music::karaoke::{self, Levels};
use crate::music::lyrics::{self, FURTHEST, Lyrics, Match, NUDGE, Tapping};
use crate::music::sleep::{self, Sleep};
use crate::music::sound::{self as tone, Level};
use crate::music::voice;
use crate::screens::music::{self as drawn, Behind, Chip, Following, Item, Kind as Look, Listening, Middle, Pressed};
use crate::spectrum::Style;
use crate::system::conditions::{self, Conditions as _};

/// Shuffled play from a page: the list goes to the queue in another order. Not a command of the server's.
const SHUFFLED: &str = witty_page::SHUFFLED;
/// What this device keeps about listening, in `device.json`.
const KEPT: &str = "listening";
/// How long before a title ends the next one is asked for, beside the time the two are heard together.
const AHEAD: f64 = 25.0;
/// A song counts as listened to after this long.
const COUNTS: f64 = 5.0;
/// Where this device keeps how loud the songs it measured are.
const LOUDNESS: &str = "loudness";
/// The fastest it plays, when the server says nothing lower.
const FASTEST: f64 = 4.0;
/// How often the battery, the connection and the memory are asked after while a moving picture plays.
const CONDITIONS: Duration = Duration::from_secs(30);
/// The largest moving picture that is fetched.
const CLIP: u64 = 64 << 20;
/// How long something said stays over the buttons.
const SAID: Duration = Duration::from_secs(5);
/// How long karaoke's controls stay when nothing is pressed.
const STAY: Duration = Duration::from_secs(5);
/// How long the words stay where someone scrolled them, before they follow the song again.
const HELD: Duration = Duration::from_secs(6);
/// How far down a finger pulls the full player to close it, in points.
const PULL_CLOSED: f32 = 96.0;
/// How far the buttons go in a book or a podcast.
const BACK: f64 = 15.0;
const ON: f64 = 30.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Face {
    #[default]
    Cover,
    Lyrics,
    /// For this song only: another starts with its words and its singer.
    #[serde(skip)]
    Karaoke,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Backdrop {
    Cover,
    #[default]
    Visualizer,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    sound: tone::Sound,
    face: Face,
    backdrop: Backdrop,
    /// A song's moving artwork was turned off.
    still: bool,
    /// Timed words are read as a whole text rather than followed.
    read: bool,
    /// Which of the app's own visualisers is shown, where the server has none.
    style: Style,
    /// One of the built-in styles was picked: only then does it move behind the cover.
    own: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Levelled {
    levels: Levels,
    voice: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    Queue,
    Sleep,
    Speed,
    Sound,
    Equalizer,
    Backdrop,
    Chapters,
    More,
    Mix,
    Voice,
    VoiceMore,
    Playlists,
    SaveQueue,
    Words,
    Extras,
    Versions,
    Edit,
    Tap,
    About,
}

/// What a level in a panel moves.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Knob {
    /// How much of the voice this device takes out.
    Cut,
    Volume,
    Band(usize),
    Preamp,
    Speed,
    Key,
    Voice,
    Music,
    Track,
    Effect(usize),
    Offset,
}

/// What a line of a panel does.
#[derive(Clone, Debug, PartialEq)]
enum Do {
    Nothing,
    Open(Panel),
    Knob(Knob),
    Field(usize),
    Entry(usize),
    Seek(f64),
    Shuffle,
    Repeat,
    ClearComing,
    StopAll,
    MakeList(bool),
    AddTo(String),
    Preset(&'static str),
    Equalizer,
    Level(Level),
    Gapless,
    Fade(f64),
    FadeAlbums,
    Speed(f64),
    SleepOff,
    SleepIn(u64),
    SleepTitle,
    SleepChapter,
    Behind(Backdrop),
    /// One of the app's own visualisers behind the song.
    Own(Style),
    /// The visualizer alone, filling the screen, until something is pressed.
    Alone,
    /// Moving artwork on or off.
    Moving,
    Way(usize),
    Sing,
    Guide,
    MixReset,
    VoicePreset(usize),
    Like,
    Station,
    AllMusic,
    Go(String),
    PlayOn,
    /// Opens a file from beside the song.
    Beside(String),
    Fullscreen,
    Video(String, bool),
    Songs(String),
    ReadWords,
    /// Follow timed words, or read them all.
    Read(bool),
    CopyWords,
    /// The page of where the words came from.
    Source(String),
    LookAgain,
    NoWords,
    DropWords,
    FindWords,
    Use(usize),
    SaveEdit,
    AddLine,
    TapNow,
    TapUndo,
    TapAgain,
    TapSave,
}

/// The title that is to follow, with its sound already on its way.
struct Ahead {
    /// The entries of the queue it goes from and to.
    from: String,
    to: String,
    item: String,
    named: Named,
    playback: Box<Playback>,
    /// How the engine knows it.
    turn: u64,
}

/// How long the title that plays was listened to.
struct Heard {
    item: String,
    seconds: f64,
    last: Option<Instant>,
    position: f64,
    duration: Option<f64>,
}

/// What came back for something asked.
#[derive(Default)]
enum Reply<T> {
    #[default]
    No,
    Asked,
    Here(T),
    Failed(String),
}

/// What is known of the title that plays. All of it goes when another one starts.
#[derive(Default)]
struct About {
    item: String,
    known: Option<Known>,
    lyrics: Reply<Lyrics>,
    /// The booklet, notes and scans beside it.
    beside: Vec<Beside>,
    karaoke: Reply<karaoke::Status>,
    /// The way of taking the voice out that was chosen for this song; empty leaves it to the server.
    way: String,
    /// The parts the engine was given, by the version of them.
    parts: Option<String>,
    poll: Option<Instant>,
    /// Without separate parts: how much of the voice this device takes out, from 0 to 1.
    cut: f32,
    key: i32,
    versions: Reply<Vec<Match>>,
    /// It was asked for again after it failed.
    again: bool,
    /// That is on its way.
    asking: bool,
    /// The next one was asked for.
    asked: Option<String>,
}

/// The moving artwork of what plays. It outlives a song: the next one may show the same clip.
struct Moving {
    id: String,
    file: Reply<Option<tempfile::TempPath>>,
    plays: bool,
}

pub(super) struct State {
    moving: Option<Moving>,
    sound: Option<Sound>,
    /// The engine that isn't in use: the one with pictures while music plays, and the other way round.
    spare: Option<Box<dyn Engine>>,
    on: bool,
    /// Only the visualizer is seen.
    alone: bool,
    /// How far a finger has pulled the full player down, and when it last did.
    pub(super) pulled: Option<(f32, Instant)>,
    /// Songs passed over in a row because they would not play.
    pub(super) skipped: u8,
    kept: Kept,
    levels: Levels,
    voice: voice::Values,
    face: Face,
    panels: Vec<Panel>,
    lines: Vec<Do>,
    /// Where the panel's list and the words were scrolled to when they were drawn.
    panel_at: Option<f32>,
    words_at: Option<f32>,
    words_held: Option<(f32, Instant)>,
    /// When something was last pressed, and whether karaoke's controls are put away on the screen.
    stirred: Instant,
    bare: bool,
    /// What is typed: a name, words to look for, or the lines of a song.
    typed: Vec<String>,
    tapping: Tapping,
    sleep: Sleep,
    dim: f32,
    going: bool,
    about: About,
    ahead: Option<Ahead>,
    heard: Option<Heard>,
    lists: Reply<Vec<(String, String)>>,
    said: Option<(String, Instant)>,
    look: Option<Instant>,
    slide: Option<Slide>,
    /// Where a title that is about to start goes first.
    place: Option<(String, f64)>,
    /// What the device said of itself, and when it was asked.
    conditions: conditions::State,
    asked_conditions: Option<Instant>,
    /// Which title each of the sound's last turns was, for what is measured of them.
    turns: Vec<(u64, String)>,
}

/// Something about listening came back.
pub(super) enum Arrived {
    Known(String, Result<Known, String>),
    Lyrics(String, Result<Lyrics, String>),
    Beside(String, Vec<Beside>),
    WordsKept(String, Result<(), String>, &'static str),
    Versions(String, Result<Vec<Match>, String>),
    Karaoke(String, Result<karaoke::Status, String>),
    Clip(String, Result<Option<tempfile::TempPath>, String>),
    Ahead { from: String, to: String, item: String, named: Named, result: Result<Box<Playback>, String> },
    Claimed(Result<Claimed, String>),
    Again { item: String, at: f64, named: Named, result: Result<Box<Playback>, String> },
    Lists(Result<Vec<(String, String)>, String>),
    Liked(String, bool, Result<(), String>),
    /// An album's songs, all liked or all no longer.
    LikedAll(Vec<String>, bool, Result<(), String>),
    /// Titles to make the queue of, and whether in another order.
    Songs(Result<Vec<String>, String>, bool, Then),
    Said(Result<String, String>),
    Conditions(conditions::State),
    /// What the server says of the loudness of the title of this turn of the sound.
    Loudness(u64, Option<witty_sound::Loudness>),
}

/// How often a turning record is drawn anew, and how long it takes to go round: 33 turns a minute.
const FRAME: f64 = 1.0 / 30.0;
const ONE_TURN: f64 = 60.0 / 33.0;
/// How long the record takes to slide out of its sleeve, or back in, in seconds.
const SLIDE: f32 = 0.5;

/// The record on its way out of its sleeve or back in: whose it is, from where to where, and since when.
struct Slide {
    item: String,
    from: f32,
    to: f32,
    since: Instant,
}

/// How far round the record is at this place in the song, so that it stops where the song stops. It stays at the top
/// where less motion is asked for.
fn hear_turn(viewport: &Viewport, position: f64) -> f32 {
    if viewport.comfort.reduce_motion { 0.0 } else { (position / ONE_TURN).fract() as f32 }
}

impl State {
    pub(super) fn new(here: &Here) -> Self {
        let mut kept: Kept = here
            .get(HERE, KEPT)
            .and_then(|kept| serde_json::from_value(kept.clone()).ok())
            .unwrap_or_default();
        kept.sound = kept.sound.sane();
        Self {
            moving: None,
            sound: None,
            spare: None,
            on: false,
            alone: false,
            pulled: None,
            // Each profile's own: taken up with the first song.
            levels: Levels::default(),
            voice: voice::sane(&[]),
            skipped: 0,
            face: kept.face,
            kept,
            panels: Vec::new(),
            slide: None,
            lines: Vec::new(),
            panel_at: None,
            words_at: None,
            words_held: None,
            stirred: Instant::now(),
            bare: false,
            typed: Vec::new(),
            tapping: Tapping::default(),
            sleep: Sleep::Off,
            dim: 1.0,
            going: false,
            about: About::default(),
            ahead: None,
            heard: None,
            lists: Reply::No,
            said: None,
            look: None,
            place: None,
            conditions: conditions::State::default(),
            asked_conditions: None,
            turns: Vec::new(),
        }
    }

    /// Whether no panel is open.
    pub(super) fn panels_closed(&self) -> bool {
        self.panels.is_empty()
    }

    /// What a host is told of the song that plays: its words and what is known of it, and whether a music video is
    /// behind it.
    pub(super) fn seen(&self, item: &str) -> (Option<&Lyrics>, Option<&Known>, bool) {
        let about = Some(&self.about).filter(|about| about.item == item);
        let lyrics = about.and_then(|about| match &about.lyrics {
            Reply::Here(lyrics) => Some(lyrics),
            _ => None,
        });
        (lyrics, about.and_then(|about| about.known.as_ref()), self.moving.as_ref().is_some_and(|moving| moving.plays))
    }

    /// Whether the visualizer is wanted behind the player.
    pub(super) fn visualizes(&self) -> bool {
        self.kept.backdrop == Backdrop::Visualizer
    }

    /// The sound itself, while it is what plays.
    pub(super) fn sound(&self) -> Option<Sound> {
        self.sound.clone().filter(|_| self.on)
    }

    pub(super) fn spoken(&self) -> bool {
        self.about.known.as_ref().is_some_and(|known| known.spoken)
    }

    /// The album or the book the title that plays is in.
    pub(super) fn album(&self, item: &str) -> Option<&str> {
        let known = self.about.known.as_ref().filter(|_| self.about.item == item)?;
        known.album.as_ref().map(|(_, name)| name.as_str())
    }

    /// The engine that shows the moving picture, while it does.
    pub(super) fn clip(&mut self) -> Option<&mut Box<dyn Engine>> {
        self.spare.as_mut().filter(|_| self.moving.as_ref().is_some_and(|moving| moving.plays))
    }

    fn volume(&self) -> f64 {
        self.sound.as_ref().map_or(1.0, Sound::volume)
    }
}

fn answered<T>(result: Result<T, String>) -> Reply<T> {
    match result {
        Ok(here) => Reply::Here(here),
        Err(why) => Reply::Failed(why),
    }
}

/// Writes the moving picture where the engine can open it. The file goes when it is no longer wanted.
pub(super) fn on_disk(bytes: &[u8]) -> Result<tempfile::TempPath, String> {
    let mut file = tempfile::Builder::new()
        .prefix("witty-clip")
        .suffix(".mp4")
        .tempfile()
        .map_err(|error| error.to_string())?;
    std::io::Write::write_all(&mut file, bytes).map_err(|error| error.to_string())?;
    Ok(file.into_temp_path())
}

fn file_url(path: &Path) -> Option<String> {
    url::Url::from_file_path(path).ok().map(String::from)
}

impl Client {
    /// Gives music, books and podcasts an engine of their own.
    pub fn set_sound(&mut self, sound: Sound) {
        sound.set_volume(self.listening.kept.sound.volume);
        sound.mute(self.muted);
        let waker = self.waker.clone();
        sound.wake_with(Box::new(move || waker.wake()));
        self.listening.spare = Some(Box::new(crate::engine::Heard(sound.clone())));
        self.listening.sound = Some(sound);
    }

    /// Puts the right engine in place for what is about to play.
    pub(super) fn hear_engine(&mut self, sound: bool) {
        if self.listening.on == sound || self.listening.sound.is_none() {
            return;
        }
        self.hear_clip_off();
        if let Some(player) = &mut self.player {
            player.stop();
        }
        std::mem::swap(&mut self.player, &mut self.listening.spare);
        self.listening.on = sound;
    }

    /// Nothing plays any more, or something else does.
    pub(super) fn hear_ended(&mut self) {
        self.hear_measured();
        self.hear_left();
        self.hear_forget_ahead();
        self.hear_engine(false);
        self.spectrum = None;
        self.listening.about = About::default();
        self.listening.moving = None;
        self.listening.panels.clear();
        (self.listening.look, self.listening.sleep) = (None, Sleep::Off);
        self.listening.alone = false;
        self.listening.slide = None;
        self.hear_dim(1.0);
    }

    /// Where the karaoke levels of this profile on this server are kept.
    fn hear_levels_key(&self) -> String {
        let api = self.api.as_ref();
        let server = api.map(Api::server).unwrap_or_default();
        format!("{KEPT} levels {server} {}", api.and_then(Api::account).unwrap_or_default())
    }

    /// Takes up this profile's karaoke levels, or the usual ones.
    fn hear_levels(&mut self) {
        let kept: Levelled = self
            .here
            .get(HERE, &self.hear_levels_key())
            .and_then(|kept| serde_json::from_value(kept.clone()).ok())
            .unwrap_or_default();
        self.listening.levels = kept.levels.sane();
        self.listening.voice = voice::sane(&kept.voice);
    }

    fn hear_keep(&mut self) {
        let levelled = Levelled { levels: self.listening.levels, voice: self.listening.voice.to_vec() };
        let key = self.hear_levels_key();
        match serde_json::to_value(&levelled) {
            Ok(levelled) => self.here.set(self.folder.as_deref(), HERE, &key, levelled),
            Err(error) => log::warn!("The karaoke levels weren't kept: {error}"),
        }
        let state = &mut self.listening;
        match serde_json::to_value(&state.kept) {
            Ok(kept) => self.here.set(self.folder.as_deref(), HERE, KEPT, kept),
            Err(error) => log::warn!("The sound settings weren't kept: {error}"),
        }
    }

    /// Puts every sound setting to the engine.
    fn hear_apply(&mut self) {
        let state = &self.listening;
        let Some(sound) = &state.sound else { return };
        let karaoke = state.face == Face::Karaoke;
        let playing = matches!(sound.parts_now(), Parts::Coming | Parts::Playing);
        let gains = match &state.about.karaoke {
            Reply::Here(status) if karaoke && status.is_ready() => status.gains(&state.levels),
            _ => Default::default(),
        };
        let cut = if karaoke && !playing { state.about.cut } else { 0.0 };
        let voice = if karaoke { voice::wanted(&state.voice) } else { witty_sound::Voice::default() };
        sound.change(|settings| {
            settings.equalizer = state.kept.sound.equalizer();
            settings.leveling = state.kept.sound.level.wanted();
            settings.key = f64::from(state.about.key);
            settings.parts = gains;
            settings.voice_cut = cut;
            settings.voice = voice;
        });
    }

    fn hear_dim(&mut self, dim: f32) {
        if (self.listening.dim - dim).abs() > 0.001 {
            self.listening.dim = dim;
            if let Some(sound) = &self.listening.sound {
                sound.change(|settings| settings.dim = dim);
            }
        }
    }

    /// Tells someone, on the player or over the page.
    fn hear_say(&mut self, words: impl Into<String>, bad: bool, ask: &mut Ask) {
        let words = words.into();
        ask.announce(words.clone());
        if matches!(self.screen, Screen::Player) {
            self.listening.said = Some((words, Instant::now() + SAID));
        } else {
            self.toast = Some((words, bad, Instant::now() + TOAST));
        }
        ask.refresh();
    }

    /// A title has started, of whatever kind.
    pub(super) fn hear_started(&mut self) {
        self.hear_left();
        self.hear_forget_ahead();
        let Some(film) = &self.film else { return self.hear_ended() };
        let (item, audio) = (film.item.clone(), film.audio_only);
        // Where it was to start, when a song and its video were lined up or it is played again.
        let place = self.listening.place.take().filter(|(of, _)| *of == item).map(|(_, at)| at);
        if let Some(at) = place {
            self.seek_seconds(at);
        }
        if audio {
            self.hear_new(item);
        }
    }

    fn hear_fastest(&self) -> f64 {
        self.listening.about.known.as_ref().and_then(|known| known.max_speed).map_or(FASTEST, |most| most.min(FASTEST))
    }

    /// Whether moving artwork is to stay still here: turned off, or the device holds back.
    /// Whether canvas videos are wanted, as the settings and the player both have it.
    pub(super) fn hear_canvas_wanted(&self) -> bool {
        !self.listening.kept.still
    }

    pub(super) fn hear_canvas_set(&mut self, on: bool) {
        self.listening.kept.still = !on;
        self.hear_keep();
        self.hear_clip_fetch();
    }

    pub(super) fn hear_art_still(&self) -> bool {
        self.listening.kept.still || self.listening.conditions.holds_back().is_some()
    }

    /// What the bar over a page has on a wide window, for music that plays from the queue.
    pub(super) fn hear_bar_extras(&self) -> Option<screens::BarExtras> {
        let film = self.film.as_ref().filter(|film| film.audio_only && !self.listening.spoken())?;
        let queue = self.queue.as_ref().filter(|queue| queue::is_playing(queue, &film.item))?;
        let known = self.listening.about.known.as_ref().filter(|_| self.listening.about.item == film.item);
        let clock = screens::clock(film.status.position);
        let all = film.status.duration.or(film.duration);
        Some(screens::BarExtras {
            shuffle: queue.shuffle,
            repeat: queue::repeat_words(queue.repeat),
            liked: known.map(|known| known.liked),
            time: all.map_or_else(|| clock.clone(), |all| format!("{clock} / {}", screens::clock(all))),
        })
    }

    /// Asks the device how its battery, connection and memory are.
    pub(super) fn hear_conditions(&mut self) {
        self.listening.asked_conditions = Some(Instant::now());
        self.work.start(|| Done::Listening(Box::new(Arrived::Conditions(conditions::here().read()))));
    }

    /// Keeps what was measured of the titles that were heard.
    fn hear_measured(&mut self) {
        let Some(sound) = &self.listening.sound else { return };
        for (turn, loudness) in sound.measured() {
            let found = self.listening.turns.iter().find(|(one, _)| *one == turn);
            if let (Some((_, item)), Some(db), Some(peak)) = (found, loudness.track_db, loudness.track_peak) {
                self.here.set(self.folder.as_deref(), LOUDNESS, item, serde_json::json!([db, peak]));
            }
        }
    }

    /// Tells the sound how loud this title was found to be before.
    fn hear_level(&mut self, item: &str, turn: u64) {
        let kept = self.here.get(LOUDNESS, item).and_then(|kept| serde_json::from_value::<[f32; 2]>(kept.clone()).ok());
        if let (Some([db, peak]), Some(sound)) = (kept, &self.listening.sound) {
            let loudness =
                witty_sound::Loudness { track_db: Some(db), track_peak: Some(peak), ..Default::default() };
            sound.level_by(turn, loudness);
        }
        // The server's own facts come after what was measured here, and take its place.
        if let Some(api) = self.api.clone().filter(|_| !item.is_empty()) {
            let item = item.to_owned();
            self.work.start(move || Done::Listening(Box::new(Arrived::Loudness(turn, api.loudness(&item)))));
        }
    }

    /// Another title is heard from now on.
    fn hear_new(&mut self, item: String) {
        let again = self.listening.about.item == item && self.listening.about.again;
        self.hear_measured();
        if let Some(turn) = self.listening.sound.as_ref().map(Sound::turn) {
            self.listening.turns.retain(|(one, _)| *one != turn);
            self.listening.turns.push((turn, item.clone()));
            let over = self.listening.turns.len().saturating_sub(8);
            self.listening.turns.drain(..over);
            self.hear_level(&item, turn);
        }
        self.hear_conditions();
        self.hear_levels();
        let duration = self.film.as_ref().and_then(|film| film.duration);
        let state = &mut self.listening;
        state.heard = Some(Heard { item: item.clone(), seconds: 0.0, last: None, position: 0.0, duration });
        if state.face == Face::Karaoke {
            if let Some(sound) = &state.sound {
                sound.parts(None);
            }
        }
        state.about = About { item: item.clone(), again, ..About::default() };
        state.words_held = None;
        state.panels.retain(|panel| {
            !matches!(panel, Panel::Chapters | Panel::Words | Panel::Extras | Panel::Versions | Panel::Edit | Panel::Tap | Panel::About)
        });
        (state.words_held, state.look) = (None, Some(Instant::now()));
        if matches!(state.sleep, Sleep::Chapter(_)) {
            state.sleep = Sleep::Off;
        }
        let speed = state.kept.sound.speed(false);
        self.hear_pace(speed);
        self.hear_apply();
        if let Some(api) = self.api.clone() {
            self.work.start(move || {
                let known = api.about(&item);
                Done::Listening(Box::new(Arrived::Known(item, known)))
            });
        }
        self.hear_words();
        self.hear_karaoke(false);
    }

    /// How fast it plays from now on.
    fn hear_pace(&mut self, speed: f64) {
        if let (true, Some(player), Some(film)) = (self.listening.on, &mut self.player, &mut self.film) {
            player.set_speed(speed);
            film.speed = speed;
        }
    }

    /// A speed was chosen. `false` when it isn't for something that is only heard.
    pub(super) fn hear_speed(&mut self, speed: f64, ask: &mut Ask) -> bool {
        if !self.listening.on {
            return false;
        }
        let speed = speed.clamp(0.25, self.hear_fastest());
        let spoken = self.listening.spoken();
        let sound = &mut self.listening.kept.sound;
        *(if spoken { &mut sound.book_speed } else { &mut sound.music_speed }) = speed;
        self.hear_pace(speed);
        self.hear_keep();
        ask.announce(screens::speed_words(speed));
        ask.refresh();
        true
    }

    /// Tells the server how long the title that is over was listened to.
    fn hear_left(&mut self) {
        let Some(heard) = self.listening.heard.take() else { return };
        if heard.seconds < COUNTS || self.listening.spoken() {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        let completed = heard.duration.is_some_and(|all| heard.position >= all - 6.0);
        self.work.start(move || {
            if let Err(error) = api.listened(&heard.item, heard.seconds, completed) {
                log::info!("The server didn't hear what was listened to: {error}");
            }
            Done::Saved
        });
    }

    /// Asks for the words when they are on the screen.
    fn hear_words(&mut self) {
        let about = &self.listening.about;
        let wanted = self.listening.face != Face::Cover && matches!(about.lyrics, Reply::No) && !about.item.is_empty();
        if wanted {
            self.hear_ask_words(true, false);
        }
    }

    fn hear_ask_words(&mut self, fetch: bool, again: bool) {
        let Some(api) = self.api.clone() else {
            self.listening.about.lyrics = Reply::Failed("The words come from the server, which isn't there.".into());
            return;
        };
        self.listening.about.lyrics = Reply::Asked;
        let item = self.listening.about.item.clone();
        self.work.start(move || {
            let words = api.lyrics(&item, fetch, again);
            Done::Listening(Box::new(Arrived::Lyrics(item, words)))
        });
    }

    /// Whether the words are being sung along to.
    pub(super) fn karaoke_on(&self) -> bool {
        self.listening.on && self.listening.face == Face::Karaoke
    }

    /// Asks how a song's separate parts are doing, while karaoke is on. `poll` asks again.
    fn hear_karaoke(&mut self, poll: bool) {
        let about = &mut self.listening.about;
        let wanted = self.listening.face == Face::Karaoke && (poll || matches!(about.karaoke, Reply::No));
        let Some(api) = self.api.clone().filter(|_| wanted && !about.item.is_empty()) else { return };
        if !poll {
            about.karaoke = Reply::Asked;
        }
        about.poll = None;
        let (item, way) = (about.item.clone(), about.way.clone());
        self.work.start(move || {
            let status = api.karaoke(&item, !poll, &way);
            Done::Listening(Box::new(Arrived::Karaoke(item, status)))
        });
    }

    fn hear_karaoke_here(&mut self, result: Result<karaoke::Status, String>) {
        if self.listening.face != Face::Karaoke {
            self.listening.about.karaoke = Reply::No;
            return;
        }
        if let (Ok(status), Some(api), Some(sound)) = (&result, &self.api, &self.listening.sound) {
            let waits = status.state == "preparing" || status.improving;
            let after = Duration::from_secs_f64(status.poll_seconds.clamp(2.0, 60.0));
            self.listening.about.poll = waits.then(|| Instant::now() + after);
            let version = format!("{}/{}/{}", status.version, status.quality, status.way);
            // Another way that isn't made yet: the parts of the one before are put away.
            if !status.is_ready() && self.listening.about.parts.take().is_some() {
                sound.parts(None);
            }
            if status.is_ready() && self.listening.about.parts.as_ref() != Some(&version) {
                let item = &self.listening.about.item;
                let parts = status
                    .played()
                    .into_iter()
                    .map(|(stem, role)| witty_sound::Part {
                        name: stem.name.clone(),
                        role,
                        source: api.stem(item, &stem.name, &status.way),
                    })
                    .collect();
                sound.parts(Some(parts));
                self.listening.about.parts = Some(version);
            }
        }
        self.listening.about.karaoke = answered(result);
        self.hear_apply();
    }

    /// Whether the music is shown as something to look at: words being followed, or a picture that moves.
    pub(super) fn hear_watched(&self) -> bool {
        matches!(self.screen, Screen::Player) && (self.listening.face != Face::Cover || self.show.is_some())
    }

    fn hear_face(&mut self, face: Face, ask: &mut Ask) {
        let before = std::mem::replace(&mut self.listening.face, face);
        if before == face {
            return;
        }
        if before == Face::Karaoke {
            if let Some(sound) = &self.listening.sound {
                sound.parts(None);
            }
            let about = &mut self.listening.about;
            (about.karaoke, about.parts, about.poll) = (Reply::No, None, None);
        }
        if face != Face::Karaoke {
            self.listening.kept.face = face;
            self.hear_keep();
        } else {
            self.listening.levels.sing = true;
            self.listening.stirred = Instant::now();
        }
        self.listening.words_held = None;
        self.hear_words();
        self.hear_karaoke(false);
        self.hear_apply();
        self.listening.look = Some(Instant::now());
        ask.announce(match face {
            Face::Cover => "Cover",
            Face::Lyrics => "Lyrics",
            Face::Karaoke => "Karaoke",
        });
    }

    /// Why the moving picture can't show here, when it can't.
    fn hear_clip_not(&self) -> Option<&'static str> {
        if self.viewport.as_ref().is_some_and(|viewport| viewport.comfort.reduce_motion) {
            Some("Off, because this device asks for less motion")
        } else if !self.api.as_ref().is_some_and(|api| address::at_home(api.server())) {
            // Away, the connection is taken to be counted whatever the device says or doesn't.
            Some("Only on the server's own network, because it is a video")
        } else {
            self.listening.conditions.holds_back()
        }
    }

    /// Puts away the last song's clip when this one has another, and asks for this one's. Until it is known what this
    /// song has, the last one's goes on.
    fn hear_clip_fetch(&mut self) {
        let Some(known) = &self.listening.about.known else { return };
        let canvas = known.canvas.clone();
        let same = |moving: &Moving| canvas.as_ref().is_some_and(|canvas| canvas.id == moving.id);
        if self.listening.moving.as_ref().is_some_and(|moving| !same(moving)) {
            self.hear_clip_off();
            self.listening.moving = None;
        }
        if self.listening.kept.still || self.listening.moving.is_some() || self.hear_clip_not().is_some() {
            return;
        }
        let Some((id, Some(url))) = canvas.map(|canvas| (canvas.id, canvas.url)) else { return };
        let Some(api) = self.api.clone() else { return };
        self.listening.moving = Some(Moving { id: id.clone(), file: Reply::Asked, plays: false });
        self.work.start(move || {
            let clip = api.moving(&url, CLIP).and_then(|bytes| on_disk(&bytes).map(Some));
            Done::Listening(Box::new(Arrived::Clip(id, clip)))
        });
    }

    fn hear_clip_off(&mut self) {
        if let Some(moving) = &mut self.listening.moving
            && std::mem::take(&mut moving.plays)
            && let Some(engine) = &mut self.listening.spare
        {
            engine.stop();
        }
    }

    /// Starts, repeats and stops the moving picture, and says whether there is a new one of it to draw.
    fn hear_clip_run(&mut self) -> bool {
        let shown = matches!(self.screen, Screen::Player)
            && self.listening.on
            && !self.listening.kept.still
            && self.hear_clip_not().is_none();
        if !shown {
            self.hear_clip_off();
            return false;
        }
        let state = &mut self.listening;
        let (Some(moving), Some(engine)) = (&mut state.moving, &mut state.spare) else { return false };
        let Reply::Here(Some(path)) = &moving.file else { return false };
        if !moving.plays {
            let Some(url) = file_url(path) else { return false };
            // The server's copy has no sound at all; muted as well, since only the song is listened to.
            engine.mute(true);
            engine.set_speed(1.0);
            if let Err(why) = engine.open(&url, 0.0) {
                log::warn!("The moving picture couldn't be shown: {why}");
                moving.file = Reply::Here(None);
                return false;
            }
            engine.mute(true);
            moving.plays = true;
            return true;
        }
        match engine.status().state {
            Going::Ended => {
                engine.seek(0.0);
                engine.play();
            }
            Going::Failed => {
                engine.stop();
                (moving.file, moving.plays) = (Reply::Here(None), false);
                return true;
            }
            _ => {}
        }
        engine.waiting()
    }

    /// The entry that follows the one that plays without anyone doing anything, when it can go on without a gap.
    fn hear_after(&self) -> Option<(&QueueEntry, &QueueEntry)> {
        let state = &self.listening;
        let (film, queue) = (self.film.as_ref()?, self.queue.as_ref()?);
        let sound = &state.kept.sound;
        // A book or a podcast is over when it is over, and its place is kept until then.
        if !state.on
            || state.spoken()
            || film.advancing
            || film.local.is_some()
            || film.up == Up::Cancelled
            || queue.repeat == RepeatMode::One
            || state.sleep == Sleep::Title
            || !(sound.gapless || sound.crossfade > 0.0)
            || !queue::is_playing(queue, &film.item)
        {
            return None;
        }
        let at = queue::current_index(queue)?;
        let next = queue.items.get(at + 1).filter(|next| !next.has_video)?;
        Some((&queue.items[at], next))
    }

    /// Lets go of the title that was to follow.
    fn hear_forget_ahead(&mut self) {
        self.listening.about.asked = None;
        let Some(ahead) = self.listening.ahead.take() else { return };
        if let Some(sound) = &self.listening.sound {
            sound.prepare(None);
        }
        self.hear_end_playing(ahead.playback.id);
    }

    fn hear_end_playing(&self, playback: String) {
        let Some(api) = self.api.clone().filter(|_| !playback.is_empty()) else { return };
        self.work.start(move || {
            if let Err(error) = api.stop(&playback) {
                log::warn!("The server didn't hear that the title is over: {error}");
            }
            Done::Saved
        });
    }

    /// Asks for the next title shortly before this one ends, and drops it when something else is to follow after all.
    fn hear_ahead(&mut self) {
        // In a party the room says what comes next.
        let next = self.hear_after().filter(|_| !self.in_party()).map(|(from, to)| {
            (from.entry_id.clone(), to.entry_id.clone(), to.item_id.clone(), Named::of(to), from.picture == to.picture)
        });
        if let Some(ahead) = &self.listening.ahead
            && next.as_ref().is_none_or(|next| next.1 != ahead.to || next.0 != ahead.from)
        {
            self.hear_forget_ahead();
        }
        let (Some((from, to, item, named, album)), Some(film)) = (next, &self.film) else { return };
        let Some(all) = film.status.duration.or(film.duration) else { return };
        let left = (all - film.status.position) / film.speed.max(0.1);
        let about = &mut self.listening.about;
        if left > AHEAD + self.listening.kept.sound.fade(album) || about.asked.as_ref() == Some(&to) {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        about.asked = Some(to.clone());
        let want = Session::request(self.viewing.of(&item), &self.viewing);
        self.work.start(move || {
            let result = api.play(&item, false, want, None).map(Box::new);
            Done::Listening(Box::new(Arrived::Ahead { from, to, item, named, result }))
        });
    }

    /// The sound went on into the next title by itself. The film becomes that one, and the queue is moved on: by this
    /// device, or not at all when another one of the same sign-in was first.
    fn hear_moved_on(&mut self) {
        let Some(ahead) = self.listening.ahead.take() else { return };
        // It was heard to its end.
        if let Some(heard) = &mut self.listening.heard {
            heard.position = heard.duration.unwrap_or(heard.position);
        }
        self.hear_left();
        let Some(film) = &mut self.film else { return };
        let old = std::mem::replace(&mut film.playback, ahead.playback.id.clone());
        let done = (film.item.clone(), film.status.duration.or(film.duration));
        let playback = *ahead.playback;
        film.view = Session::open(&playback, &self.viewing, &ahead.item, false, Default::default());
        film.item = ahead.item.clone();
        film.url = playback.url.expose().to_owned();
        (film.audio, film.subtitles) = (playback.audio_tracks, playback.subtitle_tracks);
        film.duration = playback.runtime_ms.map(|all| all as f64 / 1000.0);
        (film.title, film.subtitle, film.picture) = (ahead.named.title, ahead.named.subtitle, ahead.named.picture);
        (film.next, film.up, film.view_at, film.saved) = (playback.next, Up::Waiting, None, Instant::now());
        film.next_tick = Instant::now() + TICK;
        if let Some(player) = &self.player {
            film.status = player.status();
        }
        self.hear_end_playing(old);
        let version = self.queue.as_ref().map_or(0, |queue| queue.version);
        if let Some(queue) = &mut self.queue {
            queue.current = Some(ahead.to.clone());
        }
        if let Some(api) = self.api.clone() {
            self.work.start(move || {
                // The place in what is over is its end, so that the server knows it was heard.
                if let Some(all) = done.1
                    && let Err(error) = api.progress(&done.0, all, None)
                {
                    log::warn!("The end of a song wasn't saved: {error}");
                }
                Done::Listening(Box::new(Arrived::Claimed(api.move_on(&ahead.from, &ahead.to, version))))
            });
        }
        self.hear_new(ahead.item);
        // The visualizer listens to the sound itself, which goes on.
    }

    /// It is over: whether that is the end of listening, as the sleep timer says.
    pub(super) fn hear_finished(&mut self) -> bool {
        if !self.listening.on || self.listening.sleep != Sleep::Title {
            return false;
        }
        self.listening.sleep = Sleep::Off;
        self.stop_film();
        true
    }

    /// It couldn't be played. Once, the server is asked to convert it instead, from where it was.
    pub(super) fn hear_failed(&mut self) -> bool {
        let Some(film) = &mut self.film else { return false };
        if self.listening.about.asking {
            return true;
        }
        // What is kept on this device has nothing to be converted.
        if self.listening.on && film.local.is_some() {
            self.listening.about.again = true;
        }
        if !self.listening.on {
            return false;
        }
        // After that it is started again as any title is, and then the person is asked.
        if std::mem::replace(&mut self.listening.about.again, true) {
            return false;
        }
        let Some(api) = self.api.clone() else { return false };
        let (item, at) = (film.item.clone(), film.status.position);
        let named = Named { title: film.title.clone(), subtitle: film.subtitle.clone(), picture: film.picture.clone(), series: film.series.clone() };
        log::warn!("A title failed at {at:.0} s and is asked for again");
        let mut want = Session::request(self.viewing.of(&item), &self.viewing);
        want.quality = crate::video::quality::Quality::P480;
        film.view.asked = want;
        self.listening.about.asking = true;
        self.work.start(move || {
            let result = api.play(&item, true, want, Some((at * 1000.0) as i64)).map(Box::new);
            Done::Listening(Box::new(Arrived::Again { item, at, named, result }))
        });
        true
    }

    pub(super) fn hear_arrived(&mut self, arrived: Arrived, ask: &mut Ask) {
        let now = self.listening.about.item.clone();
        match arrived {
            Arrived::Known(item, Ok(known)) if item == now => self.hear_known(known, ask),
            Arrived::Known(item, Err(why)) => {
                if item == now {
                    self.hear_clip_off();
                    self.listening.moving = None;
                }
                log::info!("Nothing more is known of what plays: {why}");
            }
            Arrived::Lyrics(item, result) if item == now => {
                self.listening.about.lyrics = answered(result);
                self.listening.look = Some(Instant::now());
            }
            Arrived::Beside(item, files) if item == now => {
                self.listening.about.beside = files;
                self.listening.look = Some(Instant::now());
            }
            Arrived::WordsKept(item, result, words) => {
                let bad = result.is_err();
                if item == now && !bad {
                    self.listening.panels.clear();
                    self.hear_ask_words(false, false);
                }
                self.hear_say(result.err().unwrap_or_else(|| words.to_owned()), bad, ask);
            }
            Arrived::Versions(item, result) if item == now => {
                let found = answered(result);
                ask.announce(match &found {
                    Reply::Here(all) if all.is_empty() => "Nothing was found".to_owned(),
                    Reply::Here(all) => format!("{} found", all.len()),
                    Reply::Failed(why) => why.clone(),
                    _ => String::new(),
                });
                self.listening.about.versions = found;
            }
            Arrived::Karaoke(item, result) if item == now => self.hear_karaoke_here(result),
            Arrived::Clip(id, result) => {
                let Some(moving) = self.listening.moving.as_mut().filter(|moving| moving.id == id) else { return };
                moving.file = match result {
                    Ok(clip) => Reply::Here(clip),
                    Err(why) => {
                        log::info!("No moving picture: {why}");
                        Reply::Here(None)
                    }
                };
            }
            Arrived::Ahead { from, to, item, named, result } => return self.hear_ahead_here(from, to, item, named, result),
            Arrived::Claimed(Ok(Claimed::Ours(queue))) => self.take_queue(*queue),
            Arrived::Claimed(Ok(Claimed::Theirs(queue))) => {
                // Two devices of one sign-in came to the end together. The other one goes on with the queue.
                self.take_queue(*queue);
                self.stop_film();
                self.hear_say("Another of your devices went on with the queue, so it stopped here.", false, ask);
            }
            Arrived::Claimed(Err(why)) => {
                log::warn!("The queue wasn't moved on: {why}");
                self.pull_queue();
            }
            Arrived::Again { item, at, named, result } => {
                if item != now {
                    if let Ok(playback) = result {
                        self.hear_end_playing(playback.id);
                    }
                    return;
                }
                self.listening.about.asking = false;
                match result {
                    Ok(playback) => {
                        if playback.position_ms == 0 {
                            self.listening.place = Some((item.clone(), at));
                        }
                        self.start(item, *playback, named, false);
                    }
                    Err(why) => self.troubled(Some(why)),
                }
            }
            Arrived::Loudness(turn, found) => {
                if let (Some(found), Some(sound)) = (found, &self.listening.sound) {
                    sound.level_by(turn, found);
                }
            }
            Arrived::Conditions(said) => {
                self.listening.conditions = said;
                self.hear_clip_fetch();
            }
            Arrived::Lists(result) => self.listening.lists = answered(result),
            Arrived::Liked(item, liked, result) => {
                let bad = result.is_err();
                if let Some(known) = self.listening.about.known.as_mut().filter(|_| bad && item == now) {
                    known.liked = !liked;
                }
                let words = if liked { "Added to liked songs" } else { "Removed from liked songs" };
                self.hear_say(result.err().unwrap_or_else(|| words.to_owned()), bad, ask);
            }
            Arrived::LikedAll(items, liked, result) => {
                let bad = result.is_err();
                if let Some(known) = self.listening.about.known.as_mut().filter(|_| !bad && items.contains(&now)) {
                    known.liked = liked;
                }
                let words = if liked { "Added to liked songs" } else { "Removed from liked songs" };
                self.hear_say(result.err().unwrap_or_else(|| words.to_owned()), bad, ask);
                // The page's hearts are the server's to say: also after a failure, when some may have changed.
                self.page_again();
            }
            Arrived::Songs(Ok(items), shuffle, then) => {
                self.listening.panels.clear();
                self.edit_queue(Edit::Start { items, start: 0, shuffle }, then);
                if then == Then::Nothing {
                    self.hear_say("Songs like this one come after it.", false, ask);
                }
            }
            Arrived::Songs(Err(why), ..) => self.hear_say(why, true, ask),
            Arrived::Said(result) => {
                let bad = result.is_err();
                let (Ok(words) | Err(words)) = result;
                self.hear_say(words, bad, ask);
            }
            // About a title that isn't the one that plays any more.
            _ => return,
        }
        ask.refresh();
    }

    fn hear_ahead_here(
        &mut self,
        from: String,
        to: String,
        item: String,
        named: Named,
        result: Result<Box<Playback>, String>,
    ) {
        let playback = match result {
            Ok(playback) => playback,
            // The end of this one asks once more, and says what is wrong if it still is.
            Err(why) => return log::info!("The next title couldn't be had early: {why}"),
        };
        let still = self
            .hear_after()
            .filter(|(now, next)| now.entry_id == from && next.entry_id == to)
            .map(|(now, next)| now.picture == next.picture);
        let turn = still.filter(|_| !playback.has_video && playback.route.is_none()).and_then(|album| {
            let fade = self.listening.kept.sound.fade(album);
            self.listening.sound.as_ref()?.prepare(Some((playback.url.expose().into(), fade)))
        });
        match turn {
            Some(turn) => {
                self.hear_level(&item, turn);
                self.listening.ahead = Some(Ahead { from, to, item, named, playback, turn });
            }
            None => self.hear_end_playing(playback.id.clone()),
        }
    }

    fn hear_known(&mut self, known: Known, ask: &mut Ask) {
        let (spoken, place) = (known.spoken, known.place);
        let finished = known.finished.clone();
        self.listening.about.known = Some(known);
        self.hear_clip_fetch();
        if !spoken {
            self.hear_beside();
        }
        // A kept speed may be over what this server allows.
        let fastest = self.hear_fastest();
        if self.film.as_ref().is_some_and(|film| film.speed > fastest) {
            self.hear_pace(fastest);
        }
        // Playing a book from its first chapter goes to the first one that isn't finished.
        if let Some(queue) = self.queue.as_ref().filter(|_| spoken && !finished.is_empty())
            && queue::current_index(queue) == Some(0)
            && let Some(at) = queue.items.iter().position(|entry| !finished.contains(&entry.item_id))
            && at > 0
        {
            self.entry_pressed(EntryButton::Play, at, ask);
            self.hear_say("From the first chapter you haven't finished.", false, ask);
            return;
        }
        if !spoken {
            return;
        }
        let speed = self.listening.kept.sound.speed(true).min(fastest);
        self.hear_pace(speed);
        if self.listening.face != Face::Cover {
            self.listening.face = Face::Cover;
            self.hear_apply();
        }
        // A song of the queue starts at its start, but a book goes on where it was left.
        let started = self.film.as_ref().is_some_and(|film| film.status.position < 8.0);
        if let Some(at) = place.filter(|at| started && *at > 30.0) {
            self.seek_seconds(at);
            let words = format!("From where you left off, at {}. More has Start over.", screens::clock(at));
            self.hear_say(words, false, ask);
        }
    }

    /// Asks what there is to read beside the song that plays.
    fn hear_beside(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let item = self.listening.about.item.clone();
        let album = self.listening.about.known.as_ref().and_then(|known| known.album.as_ref()).map(|(id, _)| id.clone());
        self.work.start(move || {
            let files = api.beside_song(&item, album.as_deref());
            Done::Listening(Box::new(Arrived::Beside(item, files)))
        });
    }

    /// The chapters there are, by the server or in the file, with their names.
    fn hear_chapters(&self) -> Vec<(String, f64)> {
        let Some(film) = &self.film else { return Vec::new() };
        let served = &film.view.served.scenes;
        if !served.is_empty() {
            return served.iter().enumerate().map(|(at, scene)| (scene.words(at), scene.start)).collect();
        }
        let own = self.player.as_ref().filter(|_| self.listening.on).map(|player| player.chapters()).unwrap_or_default();
        let name = |at: usize, title: Option<String>| {
            title.filter(|title| !title.trim().is_empty()).unwrap_or_else(|| format!("Chapter {}", at + 1))
        };
        own.into_iter().enumerate().map(|(at, chapter)| (name(at, chapter.title), chapter.start)).collect()
    }

    /// To the next chapter, or to the start of this one and then the one before.
    fn hear_chapter(&mut self, on: bool, ask: &mut Ask) {
        let position = self.film.as_ref().map_or(0.0, |film| film.status.position);
        let chapters = self.hear_chapters();
        let to = if on {
            chapters.iter().find(|(_, start)| *start > position + 0.5)
        } else {
            chapters.iter().rev().find(|(_, start)| *start < position - 3.0).or(chapters.first())
        };
        match to.cloned() {
            Some((name, start)) => {
                self.seek_seconds(start);
                ask.announce(name);
            }
            None => ask.announce("No chapter after this one"),
        }
    }

    /// Looks at the sound: how long it was listened to, what follows, whether it is time to sleep.
    pub(super) fn hear_wake(&mut self, ask: &mut Ask) {
        if !self.listening.on || self.film.is_none() {
            return;
        }
        if self.hear_clip_run() {
            ask.redraw();
        }
        self.hear_measured();
        if self.listening.moving.as_ref().is_some_and(|moving| moving.plays)
            && self.listening.asked_conditions.is_none_or(|at| at.elapsed() >= CONDITIONS)
        {
            self.hear_conditions();
        }
        let turn = self.listening.sound.as_ref().map_or(0, Sound::turn);
        if self.listening.ahead.as_ref().is_some_and(|ahead| ahead.turn == turn) {
            self.hear_moved_on();
            ask.refresh();
        }
        let now = Instant::now();
        // It was paused, or went on: what is looked at next isn't what it was.
        let going = self.film.as_ref().is_some_and(|film| film.status.state == Going::Playing);
        let turned = std::mem::replace(&mut self.listening.going, going) != going;
        if !turned && self.listening.look.is_some_and(|look| look > now) {
            return;
        }
        let on_player = matches!(self.screen, Screen::Player);
        let Some((film, player)) = self.film.as_mut().zip(self.player.as_ref()) else { return };
        let status = player.status();
        if status.state == Going::Playing {
            film.status = status;
        }
        let (position, duration) = (film.status.position, film.status.duration.or(film.duration));
        let (speed, playing) = (film.speed, status.state == Going::Playing);
        if let Some(heard) = &mut self.listening.heard {
            if let Some(last) = heard.last.filter(|_| playing) {
                heard.seconds += now.duration_since(last).as_secs_f64();
            }
            heard.last = playing.then_some(now);
            (heard.position, heard.duration) = (position, duration.or(heard.duration));
        }
        if self.listening.said.as_ref().is_some_and(|(_, until)| *until <= now) {
            self.listening.said = None;
        }
        // A text that is read stays where it was scrolled to.
        if self.listening.words_held.is_some_and(|(_, until)| until <= now) && !self.listening.kept.read {
            self.listening.words_held = None;
        }
        // The volume can be changed from anywhere, and is kept.
        let volume = self.listening.volume();
        if (volume - self.listening.kept.sound.volume).abs() > 0.001 {
            self.listening.kept.sound.volume = volume;
            self.hear_keep();
        }
        if self.listening.about.poll.is_some_and(|poll| poll <= now) {
            self.hear_karaoke(true);
        }
        let sleep = self.listening.sleep;
        let left = sleep.left(position, duration, speed);
        self.hear_dim(sleep.loud(left));
        if matches!(sleep, Sleep::At(..) | Sleep::Chapter(_)) && left.is_some_and(|left| left <= 0.0) {
            self.listening.sleep = Sleep::Off;
            if let Some(player) = self.player.as_mut().filter(|_| playing) {
                player.pause();
            }
            self.hear_dim(1.0);
            self.save();
            self.hear_say("The sleep timer paused it. Good night.", false, ask);
        }
        if playing {
            self.hear_ahead();
        }
        self.listening.look = Some(now + self.hear_next_look(on_player, playing, position, duration, speed, left));
        if on_player {
            ask.refresh();
        }
    }

    /// How far the record is out of its sleeve now. It comes out when a song starts or the sleeve is first shown, and
    /// goes back in when playback stops; while it moves, the next picture is asked for.
    fn hear_slide(&mut self, viewport: &Viewport) -> f32 {
        let sleeve = self.listening.face == Face::Cover && self.prefs.art.unwrap_or_default() == crate::prefs::ArtLook::Sleeve;
        let Some(film) = self.film.as_ref().filter(|_| sleeve) else {
            self.listening.slide = None;
            return 0.0;
        };
        let going = matches!(film.status.state, Going::Loading | Going::Playing | Going::Paused);
        let to = if going { 1.0 } else { 0.0 };
        if viewport.comfort.reduce_motion {
            self.listening.slide = None;
            return to;
        }
        let now = Instant::now();
        let held = self.listening.slide.take().filter(|slide| slide.item == film.item);
        let mut slide = held.unwrap_or_else(|| Slide { item: film.item.clone(), from: 0.0, to, since: now });
        let at = |slide: &Slide| {
            let part = (now.saturating_duration_since(slide.since).as_secs_f32() / SLIDE).min(1.0);
            (slide.from + (slide.to - slide.from) * part * part * (3.0 - 2.0 * part), part < 1.0)
        };
        if slide.to != to {
            (slide.from, slide.to, slide.since) = (at(&slide).0, to, now);
        }
        let (out, moving) = at(&slide);
        if moving {
            self.listening.look = Some(now + Duration::from_secs_f64(FRAME));
        }
        self.listening.slide = Some(slide);
        out
    }

    /// Whether a record is on the screen and turning.
    fn hear_turning(&self) -> bool {
        let state = &self.listening;
        state.face == Face::Cover
            && state.panels.is_empty()
            && screens::sleeve::turns(self.prefs.art.unwrap_or_default())
            && self.viewport.as_ref().is_some_and(|viewport| !viewport.comfort.reduce_motion)
    }

    /// How long nothing changes that has to be looked at.
    fn hear_next_look(
        &self,
        on_player: bool,
        playing: bool,
        position: f64,
        duration: Option<f64>,
        speed: f64,
        sleep: Option<f64>,
    ) -> Duration {
        let state = &self.listening;
        let mut wait = if on_player { 1.0 } else { 10.0_f64 };
        if !playing {
            wait = if on_player { 2.0 } else { 30.0 };
        }
        // It gets quieter over the last seconds.
        if let Some(sleep) = sleep.filter(|_| state.sleep != Sleep::Title) {
            wait = wait.min(if sleep < 13.0 { 0.25 } else { sleep - 12.0 });
        }
        if let Some(poll) = state.about.poll {
            wait = wait.min(poll.saturating_duration_since(Instant::now()).as_secs_f64());
        }
        if playing && let Some(all) = duration {
            let ahead = (all - position) / speed.max(0.1) - AHEAD - state.kept.sound.crossfade;
            if ahead > 0.0 {
                wait = wait.min(ahead);
            }
        }
        if playing
            && on_player
            && state.panels.is_empty()
            && let Reply::Here(lyrics) = &state.about.lyrics
            && lyrics.synced
        {
            match state.face {
                Face::Karaoke => wait = wait.min(0.08),
                Face::Lyrics => {
                    let next = lyrics.next_in(position).map_or(1.0, |next| next / speed.max(0.1));
                    wait = wait.min(next + 0.02);
                }
                Face::Cover => {}
            }
        }
        if playing && on_player && self.hear_turning() {
            return Duration::from_secs_f64(wait.clamp(0.0, FRAME));
        }
        Duration::from_secs_f64(wait.max(0.05))
    }

    pub(super) fn hear_alarm(&self) -> Option<Instant> {
        self.listening.look.filter(|_| self.listening.on)
    }

    /// The sheet of a film was asked for: music has panels of its own.
    pub(super) fn hear_sheet(&mut self, tab: Tab) -> bool {
        if !self.film.as_ref().is_some_and(|film| film.audio_only) {
            return false;
        }
        self.hear_open(match tab {
            Tab::Queue => Panel::Queue,
            Tab::Audio => Panel::Sound,
            Tab::Speed => Panel::Speed,
            Tab::Subtitles => Panel::Words,
            Tab::More => Panel::More,
        });
        true
    }

    fn hear_open(&mut self, panel: Panel) {
        self.listening.panel_at = None;
        if self.listening.panels.last() != Some(&panel) {
            self.listening.panels.push(panel);
        }
        match panel {
            Panel::Backdrop => self.hear_conditions(),
            Panel::Playlists => {
                if let Some(api) = self.api.clone() {
                    self.listening.lists = Reply::Asked;
                    self.work.start(move || Done::Listening(Box::new(Arrived::Lists(api.playlists()))));
                }
                self.listening.typed = vec![String::new()];
            }
            Panel::SaveQueue | Panel::Versions => self.listening.typed = vec![String::new()],
            Panel::Edit => {
                let text = match &self.listening.about.lyrics {
                    Reply::Here(lyrics) => lyrics.text(),
                    _ => String::new(),
                };
                self.listening.typed = text.lines().map(str::to_owned).collect();
                if self.listening.typed.is_empty() {
                    self.listening.typed.push(String::new());
                }
            }
            Panel::Tap => {
                let text = match &self.listening.about.lyrics {
                    Reply::Here(lyrics) => lyrics.text(),
                    _ => String::new(),
                };
                self.listening.tapping = Tapping::new(&text);
            }
            Panel::Words if matches!(self.listening.about.lyrics, Reply::No) => self.hear_ask_words(true, false),
            _ => {}
        }
    }

    /// Back closes a panel first.
    /// Whether a panel of the music player is open.
    pub(super) fn hear_panel_open(&self) -> bool {
        !self.listening.panels.is_empty()
    }

    pub(super) fn hear_back(&mut self) -> bool {
        if !matches!(self.screen, Screen::Player) || !self.film.as_ref().is_some_and(|film| film.audio_only) {
            return false;
        }
        self.listening.panel_at = None;
        self.listening.panels.pop().is_some()
    }

    /// The player comes back over the visualizer.
    fn hear_back_from_alone(&mut self, ask: &mut Ask) {
        self.listening.alone = false;
        ask.fullscreen(self.fullscreen);
        ask.refresh();
    }

    /// Something was pressed or moved: karaoke's controls stay a while longer. `true` when they were away.
    pub(super) fn hear_stir(&mut self) -> bool {
        self.listening.stirred = Instant::now();
        std::mem::take(&mut self.listening.bare)
    }

    /// The focus went somewhere. Onto what stands in for controls that are away is nobody's doing.
    pub(super) fn hear_focused(&mut self, id: NodeId) {
        if !self.listening.bare && id != NodeId::of(drawn::WAKE) {
            self.listening.stirred = Instant::now();
        }
    }

    /// Typing in a panel, and the arrows while one is open. `true` when it was for here.
    pub(super) fn hear_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        if self.listening.alone && !matches!(event, Event::Hidden | Event::Shown | Event::PlayPause) {
            self.hear_back_from_alone(ask);
            return true;
        }
        if self.visual_event(event, ask) {
            return true;
        }
        let audio = self.film.as_ref().is_some_and(|film| film.audio_only);
        // The arrows only bring back controls that are away; what else was pressed does what it does as well.
        let user = matches!(self.screen, Screen::Player) && audio && !matches!(event, Event::Hidden | Event::Shown);
        if user && self.hear_stir() {
            ask.refresh();
            if matches!(event, Event::Left | Event::Right | Event::Up | Event::Down) {
                return true;
            }
        }
        if !matches!(self.screen, Screen::Player) || !audio || self.listening.panels.is_empty() {
            return false;
        }
        match event {
            // They would move the song, which can't be seen under the panel.
            Event::Left | Event::Right | Event::Up | Event::Down => true,
            Event::Type(node, words) => {
                let Some(at) = self.hear_field(*node) else { return false };
                let Some(field) = self.listening.typed.get_mut(at) else { return false };
                field.push_str(words);
                ask.refresh();
                true
            }
            Event::Erase(node) => {
                let Some(at) = self.hear_field(*node) else { return false };
                let Some(field) = self.listening.typed.get_mut(at) else { return false };
                // A line of a song with nothing left in it goes.
                if field.pop().is_none() && self.listening.panels.last() == Some(&Panel::Edit) && at > 0 {
                    self.listening.typed.remove(at);
                    if let Some(line) = self.listening.lines.iter().position(|each| *each == Do::Field(at - 1)) {
                        ask.focus(NodeId::of(drawn::do_name(line)));
                    }
                }
                ask.refresh();
                true
            }
            _ => false,
        }
    }

    fn hear_field(&self, node: NodeId) -> Option<usize> {
        self.listening.lines.iter().enumerate().find_map(|(at, does)| match does {
            Do::Field(field) if NodeId::of(drawn::do_name(at)) == node => Some(*field),
            _ => None,
        })
    }

    /// A finger pulls the full player down: it closes, as its button does. `true` while it does.
    pub(super) fn hear_pulled(&mut self, dx: f32, dy: f32, ask: &mut Ask) -> bool {
        let now = Instant::now();
        let before = self.listening.pulled.filter(|(_, last)| now - *last < Duration::from_millis(400));
        // What is left of the pull that closed it isn't for the page under it.
        if before.is_some_and(|(far, _)| far.is_infinite()) {
            self.listening.pulled = Some((f32::INFINITY, now));
            return true;
        }
        let full = matches!(self.screen, Screen::Player)
            && self.film.as_ref().is_some_and(|film| film.audio_only && !film.options)
            && !self.listening.alone
            && self.listening.panels.is_empty();
        if !full || dy <= 0.0 || dx.abs() > dy {
            return false;
        }
        let far = before.map_or(0.0, |(far, _)| far) + dy;
        self.listening.pulled = Some((far, now));
        if far > PULL_CLOSED {
            self.listening.pulled = Some((f32::INFINITY, now));
            self.hear_act(&Action::App(drawn::COLLAPSE), ask);
        }
        true
    }

    /// How far the buttons go back and on.
    pub(super) fn hear_steps(&self) -> (f64, f64) {
        if self.listening.spoken() { (BACK, ON) } else { (self.habits.back, self.habits.forward) }
    }

    /// Something was pressed. `false` when it isn't from here.
    pub(super) fn hear_act(&mut self, action: &Action, ask: &mut Ask) -> bool {
        match action {
            Action::Command { op, item, .. } if op == witty_page::STATION => {
                ask.announce("Looking for songs like this…");
                self.edit_queue(Edit::Station { item: item.clone() }, Then::Play { resume: false });
                return true;
            }
            Action::Command { op, params, .. } if op == witty_page::LIKE_ALL => {
                self.hear_like_all(params);
                return true;
            }
            Action::Command { op, params, .. } if op == SHUFFLED => {
                let items: Vec<String> = serde_json::from_str(params).unwrap_or_default();
                if !items.is_empty() {
                    self.edit_queue(Edit::Start { items, start: 0, shuffle: true }, Then::Play { resume: false });
                }
                return true;
            }
            Action::App(name @ (screens::BAR_QUIETER | screens::BAR_LOUDER)) => {
                let louder = *name == screens::BAR_LOUDER;
                self.player_command(if louder { Command::VolumeUp } else { Command::VolumeDown }, ask);
                self.listening.look = Some(Instant::now());
                ask.refresh();
                return true;
            }
            Action::App(screens::BAR_SHUFFLE) => {
                self.act(Action::App(SHUFFLE), ask);
                return true;
            }
            Action::App(screens::BAR_REPEAT) => {
                self.act(Action::App(REPEAT), ask);
                return true;
            }
            Action::App(screens::BAR_LIKE) => {
                self.hear_do(Do::Like, ask);
                ask.refresh();
                return true;
            }
            Action::App(name @ (screens::BAR_QUEUE | screens::BAR_MORE)) => {
                let panel = if *name == screens::BAR_QUEUE { Panel::Queue } else { Panel::More };
                self.act(Action::App(screens::BAR_OPEN), ask);
                self.hear_open(panel);
                ask.refresh();
                return true;
            }
            _ => {}
        }
        let Action::App(name) = action else { return false };
        if !matches!(self.screen, Screen::Player) || !self.film.as_ref().is_some_and(|film| film.audio_only) {
            return false;
        }
        self.hear_stir();
        match *name {
            drawn::WAKE => {}
            drawn::LINE_BACK | drawn::LINE_ON => self.hear_line(*name == drawn::LINE_ON),
            drawn::READ => self.hear_do(Do::Read(!self.listening.kept.read), ask),
            ALONE => self.hear_back_from_alone(ask),
            drawn::COLLAPSE => drop(self.back()),
            drawn::FULL => drop(self.player_command(Command::Fullscreen, ask)),
            drawn::FACE_ART => self.hear_face(Face::Cover, ask),
            drawn::FACE_LYRICS => self.hear_face(Face::Lyrics, ask),
            drawn::FACE_KARAOKE => self.hear_face(Face::Karaoke, ask),
            drawn::LIKE => self.hear_do(Do::Like, ask),
            drawn::SING => self.hear_do(Do::Sing, ask),
            drawn::QUEUE => self.hear_open(Panel::Queue),
            drawn::EXTRAS => self.hear_open(Panel::Extras),
            drawn::SLEEP => self.hear_open(Panel::Sleep),
            drawn::SPEED => self.hear_open(Panel::Speed),
            drawn::SOUND => self.hear_open(Panel::Sound),
            screens::HUSH => drop(self.player_command(Command::Mute, ask)),
            drawn::BACKDROP => self.hear_open(Panel::Backdrop),
            drawn::CHAPTERS => self.hear_open(Panel::Chapters),
            drawn::MORE => self.hear_open(Panel::More),
            drawn::MIX => self.hear_open(Panel::Mix),
            drawn::CHAPTER_BACK | drawn::CHAPTER_ON => self.hear_chapter(*name == drawn::CHAPTER_ON, ask),
            drawn::PANEL_CLOSE => drop(self.hear_back()),
            REWIND if self.listening.spoken() => self.step(-BACK),
            FORWARD if self.listening.spoken() => self.step(ON),
            other if self.visual_act(other, ask) => {}
            other => {
                let Some(pressed) = drawn::pressed(other) else { return false };
                let does = |at: usize| self.listening.lines.get(at).cloned().unwrap_or(Do::Nothing);
                match pressed {
                    Pressed::Words(at) => {
                        let to = match &self.listening.about.lyrics {
                            Reply::Here(lyrics) => lyrics.second(at),
                            _ => None,
                        };
                        if let Some(to) = to {
                            self.seek_seconds(to);
                            self.listening.words_held = None;
                        }
                    }
                    Pressed::Line(at) => {
                        let does = does(at);
                        self.hear_do(does, ask);
                    }
                    Pressed::Less(at) | Pressed::Plus(at) => {
                        let by = if matches!(pressed, Pressed::Plus(_)) { 1 } else { -1 };
                        match does(at) {
                            Do::Knob(knob) => self.hear_turn(knob, by, ask),
                            Do::Entry(entry) => {
                                let button = if by < 0 { EntryButton::Up } else { EntryButton::Down };
                                self.entry_pressed(button, entry, ask);
                            }
                            _ => {}
                        }
                    }
                    Pressed::Drop(at) => {
                        if let Do::Entry(entry) = does(at) {
                            self.entry_pressed(EntryButton::Remove, entry, ask);
                        }
                    }
                }
            }
        }
        self.listening.look = Some(Instant::now());
        ask.refresh();
        true
    }

    /// Karaoke goes to the line before, or the next one.
    fn hear_line(&mut self, on: bool) {
        let Reply::Here(lyrics) = &self.listening.about.lyrics else { return };
        let Some(position) = self.film.as_ref().map(|film| film.status.position) else { return };
        let Some(to) = lyrics.step(lyrics.at(position), on).and_then(|to| lyrics.second(to)) else { return };
        // A hair past its start, so that it counts as that line.
        self.seek_seconds(to + 0.001);
    }

    /// A level went a step up or down.
    fn hear_turn(&mut self, knob: Knob, by: i32, ask: &mut Ask) {
        let step = by as f32;
        let state = &mut self.listening;
        match knob {
            Knob::Volume => {
                let command = if by > 0 { Command::VolumeUp } else { Command::VolumeDown };
                self.player_command(command, ask);
                return;
            }
            Knob::Speed => {
                let now = self.film.as_ref().map_or(1.0, |film| film.speed);
                let to = ((now * 20.0).round() + f64::from(by)) / 20.0;
                self.hear_speed(to, ask);
                return;
            }
            Knob::Offset => return self.hear_nudge(by, ask),
            Knob::Band(at) => state.kept.sound.band(at, step),
            Knob::Preamp => {
                state.kept.sound.preamp = (state.kept.sound.preamp + step).clamp(-12.0, 12.0);
                state.kept.sound.eq_on = true;
            }
            Knob::Key => {
                state.about.key = (state.about.key + by).clamp(-12, 12);
                ask.announce(karaoke::key_words(state.about.key));
            }
            Knob::Voice => {
                (state.levels.voice, state.levels.sing) = (karaoke::stepped(state.levels.voice, by), false);
            }
            Knob::Cut => state.about.cut = karaoke::stepped(state.about.cut, by),
            Knob::Music => state.levels.music = karaoke::stepped(state.levels.music, by),
            Knob::Track => state.levels.track = karaoke::stepped(state.levels.track, by),
            Knob::Effect(at) => {
                voice::step(&mut state.voice, at, by);
                ask.announce(voice::words(at, state.voice[at]));
            }
        }
        self.hear_apply();
        self.hear_keep();
    }

    /// The words go sooner or later, for this person.
    fn hear_nudge(&mut self, by: i32, ask: &mut Ask) {
        let Reply::Here(lyrics) = &mut self.listening.about.lyrics else { return };
        let to = if by == 0 { 0 } else { (lyrics.offset_ms + i64::from(by) * NUDGE).clamp(-FURTHEST, FURTHEST) };
        lyrics.offset_ms = to;
        ask.announce(lyrics::offset_words(to));
        let (Some(api), item) = (self.api.clone(), self.listening.about.item.clone()) else { return };
        self.work.start(move || match api.move_lyrics(&item, (to != 0).then_some(to)) {
            Ok(()) => Done::Saved,
            Err(why) => Done::Listening(Box::new(Arrived::Said(Err(why)))),
        });
    }

    fn hear_like(&mut self) {
        let item = self.listening.about.item.clone();
        let (Some(api), Some(known)) = (self.api.clone(), self.listening.about.known.as_mut()) else { return };
        known.liked = !known.liked;
        let liked = known.liked;
        self.work.start(move || {
            let result = api.like(&item, liked);
            Done::Listening(Box::new(Arrived::Liked(item, liked, result)))
        });
    }

    fn hear_like_all(&mut self, params: &str) {
        let params: serde_json::Value = serde_json::from_str(params).unwrap_or_default();
        let items: Vec<String> = serde_json::from_value(params["items"].clone()).unwrap_or_default();
        let liked = params["on"].as_bool().unwrap_or(true);
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || {
            let result = items.iter().try_for_each(|item| api.like(item, liked));
            Done::Listening(Box::new(Arrived::LikedAll(items, liked, result)))
        });
    }

    fn hear_keep_words(&mut self, words: serde_json::Value, said: &'static str) {
        let Some(api) = self.api.clone() else { return };
        let item = self.listening.about.item.clone();
        self.work.start(move || {
            let result = api.keep_lyrics(&item, &words);
            Done::Listening(Box::new(Arrived::WordsKept(item, result, said)))
        });
    }

    /// Chooses the visualizer behind the song, for a host.
    pub(super) fn hear_visualizer(&mut self) {
        self.hear_do(Do::Behind(Backdrop::Visualizer), &mut Ask::default());
    }

    /// What a line of a panel does.
    fn hear_do(&mut self, does: Do, ask: &mut Ask) {
        let item = self.listening.about.item.clone();
        let api = self.api.clone();
        let state = &mut self.listening;
        match does {
            Do::Nothing | Do::Knob(_) => {}
            Do::Open(panel) => self.hear_open(panel),
            Do::Field(at) => match self.listening.panels.last() {
                // Return goes on to a new line, or does what the field is for.
                Some(Panel::Edit) => {
                    self.listening.typed.insert((at + 1).min(self.listening.typed.len()), String::new());
                    if let Some(line) = self.listening.lines.iter().position(|each| *each == Do::Field(at)) {
                        ask.focus(NodeId::of(drawn::do_name(line + 1)));
                    }
                }
                Some(Panel::Versions) => self.hear_do(Do::FindWords, ask),
                Some(Panel::Playlists) => self.hear_do(Do::MakeList(false), ask),
                Some(Panel::SaveQueue) => self.hear_do(Do::MakeList(true), ask),
                _ => {}
            },
            Do::Entry(at) => self.entry_pressed(EntryButton::Play, at, ask),
            Do::Seek(to) => {
                self.seek_seconds(to);
                self.listening.panels.clear();
            }
            Do::Shuffle => self.act(Action::App(SHUFFLE), ask),
            Do::Repeat => self.act(Action::App(REPEAT), ask),
            Do::ClearComing => {
                if let Some(queue) = &self.queue
                    && let Some(at) = queue::current_index(queue)
                {
                    let items = queue.items[..=at].iter().map(|entry| entry.item_id.clone()).collect();
                    self.edit_queue(Edit::Start { items, start: at, shuffle: false }, Then::Nothing);
                    ask.announce("Nothing comes after this one now");
                }
            }
            Do::StopAll => {
                let entries: Vec<String> =
                    self.queue.iter().flat_map(|queue| &queue.items).map(|entry| entry.entry_id.clone()).collect();
                self.stop_film();
                for entry in entries {
                    self.edit_queue(Edit::Remove { entry }, Then::Nothing);
                }
            }
            Do::MakeList(whole) => {
                let name = state.typed.first().map(|name| name.trim().to_owned()).unwrap_or_default();
                if name.is_empty() {
                    return self.hear_say("Give the playlist a name first.", true, ask);
                }
                let items = match (&self.queue, whole) {
                    (Some(queue), true) => queue.items.iter().map(|entry| entry.item_id.clone()).collect(),
                    _ => vec![item],
                };
                self.listening.panels.clear();
                let Some(api) = api else { return };
                self.work.start(move || {
                    let made = api.new_playlist(&name, items).map(|()| format!("Kept in {name}"));
                    Done::Listening(Box::new(Arrived::Said(made)))
                });
            }
            Do::AddTo(list) => {
                let name = match &state.lists {
                    Reply::Here(lists) => lists.iter().find(|(id, _)| *id == list).map(|(_, name)| name.clone()),
                    _ => None,
                };
                state.panels.clear();
                let (Some(api), Some(name)) = (api, name) else { return };
                self.work.start(move || {
                    let added = api.add_to_playlist(&list, vec![item]).map(|()| format!("Added to {name}"));
                    Done::Listening(Box::new(Arrived::Said(added)))
                });
            }
            Do::Preset(id) => {
                state.kept.sound.preset(id);
                self.hear_settled();
            }
            Do::Equalizer => {
                state.kept.sound.eq_on = !state.kept.sound.eq_on;
                self.hear_settled();
            }
            Do::Level(level) => {
                state.kept.sound.level = level;
                self.hear_settled();
            }
            Do::Gapless => {
                state.kept.sound.gapless = !state.kept.sound.gapless;
                self.hear_settled();
            }
            Do::Fade(seconds) => {
                state.kept.sound.crossfade = seconds;
                self.hear_settled();
            }
            Do::FadeAlbums => {
                state.kept.sound.crossfade_albums = !state.kept.sound.crossfade_albums;
                self.hear_settled();
            }
            Do::Speed(speed) => drop(self.hear_speed(speed, ask)),
            Do::SleepOff => self.hear_sleep(Sleep::Off, ask),
            Do::SleepIn(minutes) => self.hear_sleep(Sleep::minutes(minutes), ask),
            Do::SleepTitle => self.hear_sleep(Sleep::Title, ask),
            Do::SleepChapter => {
                let position = self.film.as_ref().map_or(0.0, |film| film.status.position);
                let next = self.hear_chapters().into_iter().map(|(_, start)| start).find(|start| *start > position + 1.0);
                self.hear_sleep(next.map_or(Sleep::Title, Sleep::Chapter), ask);
            }
            Do::Alone => {
                state.alone = true;
                self.listening.panels.clear();
                ask.fullscreen(true);
                ask.announce("Only the visualizer. Press anything to bring the player back.");
                ask.focus(NodeId::of(ALONE));
            }
            Do::Behind(backdrop) => {
                state.kept.backdrop = backdrop;
                self.hear_keep();
                if backdrop == Backdrop::Visualizer {
                    if let Some(film) = &mut self.film {
                        film.declined = false;
                    }
                    self.visual_chosen();
                    self.show_if_music();
                } else {
                    self.show = None;
                }
            }
            Do::Own(style) => {
                (state.kept.backdrop, state.kept.style) = (Backdrop::Visualizer, style);
                state.kept.own = true;
                self.hear_keep();
                if let Some(film) = &mut self.film {
                    film.declined = false;
                }
            }
            Do::Moving => {
                state.kept.still = !state.kept.still;
                self.hear_keep();
                self.hear_clip_fetch();
            }
            Do::Way(at) => {
                let Reply::Here(status) = &state.about.karaoke else { return };
                let Some(way) = status.ways.get(at) else { return };
                if !way.available {
                    return ask.announce(way.reason.clone());
                }
                let (item, way, name) = (state.about.item.clone(), way.id.clone(), way.name.clone());
                state.about.way.clone_from(&way);
                state.about.poll = None;
                ask.announce(name);
                // What is shown stays until the answer is here, so the choice keeps the focus.
                if let Some(api) = api {
                    self.work.start(move || {
                        let status = api.karaoke(&item, true, &way);
                        Done::Listening(Box::new(Arrived::Karaoke(item, status)))
                    });
                }
            }
            Do::Sing => {
                state.levels.sing = !state.levels.sing;
                if matches!(state.about.karaoke, Reply::Here(ref status) if status.is_ready()) {
                    if !state.levels.sing && state.levels.voice < 0.05 {
                        state.levels.voice = 1.0;
                    }
                } else {
                    state.about.cut = if state.about.cut > 0.0 { 0.0 } else { 1.0 };
                }
                ask.announce(if state.levels.sing { "You sing" } else { "With the singer" });
                self.hear_apply();
            }
            Do::Guide => {
                state.levels.toggle_guide();
                self.hear_settled();
            }
            Do::MixReset => {
                (state.levels, state.about.key, state.voice) = (Levels::default(), 0, voice::off());
                state.levels.sing = false;
                self.hear_settled();
            }
            Do::VoicePreset(at) => {
                state.voice = voice::PRESETS[at.min(voice::PRESETS.len() - 1)].1;
                self.hear_settled();
            }
            Do::Like => self.hear_like(),
            Do::Station => {
                ask.announce("Looking for songs like this one…");
                self.edit_queue(Edit::Station { item }, Then::Nothing);
            }
            Do::AllMusic => {
                let Some(api) = api else { return };
                self.work.start(move || {
                    let then = Then::Play { resume: false };
                    Done::Listening(Box::new(Arrived::Songs(api.all_music(), true, then)))
                });
            }
            Do::Go(to) => {
                state.panels.clear();
                self.settle();
                self.go(&to);
            }
            Do::Beside(to) => {
                // A booklet is read in the app, so the player is left for it; anything else the device opens over it.
                if to.to_ascii_lowercase().ends_with(".pdf") {
                    state.panels.clear();
                    self.settle();
                }
                self.reader_route(&to);
            }
            Do::PlayOn => {
                state.panels.clear();
                let handed = self.handed();
                self.open_remote(handed);
            }
            Do::Fullscreen => drop(self.player_command(Command::Fullscreen, ask)),
            Do::Video(video, here) => {
                let at = self.film.as_ref().map_or(0.0, |film| film.status.position);
                let sync = state.about.known.as_ref().and_then(|known| known.video.as_ref()?.1).unwrap_or(0);
                let place = here.then(|| (video.clone(), (at + sync as f64 / 1000.0).max(0.0)));
                state.place = place;
                state.panels.clear();
                self.play(video, false, None);
            }
            Do::Songs(song) => self.play(song, false, None),
            Do::ReadWords => self.hear_face(Face::Lyrics, ask),
            Do::Read(read) => {
                state.kept.read = read;
                state.words_held = None;
                self.hear_keep();
                ask.announce(if read { "The whole text" } else { "Following the song" });
            }
            Do::CopyWords => {
                let Reply::Here(lyrics) = &state.about.lyrics else { return };
                ask.copy(lyrics.words_only());
                self.hear_say("The words are copied.", false, ask);
            }
            Do::Source(url) => {
                if let Err(why) = witty_shell::system::open_link(&url) {
                    self.hear_say(format!("The browser couldn't be opened: {why}"), true, ask);
                }
            }
            Do::LookAgain => {
                self.hear_ask_words(true, true);
                self.hear_back();
            }
            Do::NoWords => self.hear_keep_words(serde_json::json!({"instrumental": true}), "Marked as having no words"),
            Do::DropWords => {
                let Some(api) = api else { return };
                self.work.start(move || {
                    let result = api.drop_lyrics(&item);
                    Done::Listening(Box::new(Arrived::WordsKept(item, result, "Your own words were taken away")))
                });
            }
            Do::FindWords => {
                let Some(api) = api else { return };
                let words = state.typed.first().cloned().unwrap_or_default();
                state.about.versions = Reply::Asked;
                self.work.start(move || {
                    let found = api.find_lyrics(&item, &words);
                    Done::Listening(Box::new(Arrived::Versions(item, found)))
                });
            }
            Do::Use(at) => {
                let Reply::Here(found) = &state.about.versions else { return };
                let Some(chosen) = found.get(at) else { return };
                let words = serde_json::json!({"provider": chosen.provider, "id": chosen.id});
                self.hear_keep_words(words, "The song has these words now");
            }
            Do::AddLine => state.typed.push(String::new()),
            Do::SaveEdit => {
                let text = state.typed.join("\n");
                if text.trim().is_empty() {
                    return self.hear_say("There are no words to save.", true, ask);
                }
                self.hear_keep_words(serde_json::json!({"text": text}), "Lyrics saved on the server");
            }
            Do::TapNow => {
                let position = self.player.as_ref().map_or(0.0, |player| player.status().position);
                self.listening.tapping.tap(position);
            }
            Do::TapUndo => drop(state.tapping.times.pop()),
            Do::TapAgain => {
                state.tapping.times.clear();
                self.seek_seconds(0.0);
            }
            Do::TapSave => {
                let text = state.tapping.text();
                self.hear_keep_words(serde_json::json!({"text": text}), "Timing saved");
            }
        }
    }

    /// A sound setting was changed: it is heard and kept. What was to follow is made ready again with it.
    fn hear_settled(&mut self) {
        self.hear_apply();
        self.hear_keep();
        self.hear_forget_ahead();
    }

    fn hear_sleep(&mut self, sleep: Sleep, ask: &mut Ask) {
        self.listening.sleep = sleep;
        self.listening.panels.clear();
        self.hear_dim(1.0);
        let words = match sleep {
            Sleep::Off => "The sleep timer is off".to_owned(),
            Sleep::At(_, minutes) => format!("It pauses in {minutes} minutes"),
            Sleep::Title => "It stops after this one".to_owned(),
            Sleep::Chapter(_) => "It pauses at the end of this chapter".to_owned(),
        };
        self.hear_say(words, false, ask);
    }
}

type Lines = Vec<(Item, Do)>;

/// Where a level is between its ends.
fn part(value: f32, low: f32, high: f32) -> f32 {
    ((value - low) / (high - low)).clamp(0.0, 1.0)
}

/// Making the lines of a panel.
fn add(lines: &mut Lines, look: Look, label: impl Into<String>, does: Do) {
    lines.push((Item::new(look, label), does));
}

fn with(lines: &mut Lines, look: Look, label: impl Into<String>, detail: impl Into<String>, does: Do) {
    lines.push((Item::new(look, label).detail(detail), does));
}

impl Client {
    fn hear_lines(&self, panel: Panel) -> (&'static str, Lines) {
        let mut lines = Lines::new();
        let state = &self.listening;
        let sound = &state.kept.sound;
        let spoken = state.spoken();
        let known = state.about.known.as_ref();
        let out = &mut lines;
        let title = match panel {
            Panel::Queue => {
                self.hear_queue_lines(out);
                "Queue"
            }
            Panel::Sleep => {
                let position = self.film.as_ref().map_or(0.0, |film| film.status.position);
                let duration = self.film.as_ref().and_then(|film| film.status.duration.or(film.duration));
                let speed = self.film.as_ref().map_or(1.0, |film| film.speed);
                if state.sleep != Sleep::Off {
                    let left = state.sleep.words(state.sleep.left(position, duration, speed), spoken);
                    with(out, Look::Button, "Turn it off", left, Do::SleepOff);
                }
                for minutes in sleep::MINUTES {
                    let on = matches!(state.sleep, Sleep::At(_, set) if set == minutes);
                    let words = if minutes == 60 { "In 1 hour".to_owned() } else { format!("In {minutes} minutes") };
                    add(out, Look::Choice(on), words, Do::SleepIn(minutes));
                }
                if self.hear_chapters().len() > 1 {
                    let on = matches!(state.sleep, Sleep::Chapter(_));
                    add(out, Look::Choice(on), "At the end of this chapter", Do::SleepChapter);
                }
                let words = if spoken { "After this one" } else { "After this song" };
                add(out, Look::Choice(state.sleep == Sleep::Title), words, Do::SleepTitle);
                "Sleep timer"
            }
            Panel::Speed => {
                let now = self.film.as_ref().map_or(1.0, |film| film.speed);
                let words = screens::speed_words(now);
                with(out, Look::Level(part(now as f32, 0.5, 3.0)), "Speed", words, Do::Knob(Knob::Speed));
                for speed in tone::SPEEDS.into_iter().filter(|speed| *speed <= self.hear_fastest()) {
                    let on = (now - speed).abs() < 0.01;
                    add(out, Look::Choice(on), screens::speed_words(speed), Do::Speed(speed));
                }
                let words = "Voices keep their pitch. Music and books each keep a speed of their own.";
                add(out, Look::Words, words, Do::Nothing);
                "Playback speed"
            }
            Panel::Sound => {
                self.hear_sound_lines(out);
                "Sound"
            }
            Panel::Equalizer => {
                add(out, Look::Switch(sound.eq_on), "Use the equalizer", Do::Equalizer);
                let gain = |value: f32| Look::Level(part(value, -12.0, 12.0));
                let words = tone::decibels(sound.preamp);
                with(out, gain(sound.preamp), "Overall level", words, Do::Knob(Knob::Preamp));
                for (at, (band, value)) in BANDS.iter().zip(sound.eq_gains).enumerate() {
                    with(out, gain(value), tone::hertz(*band), tone::decibels(value), Do::Knob(Knob::Band(at)));
                }
                add(out, Look::Heading, format!("Presets: {}", sound.preset_name()), Do::Nothing);
                for (id, name, _) in tone::PRESETS {
                    add(out, Look::Choice(sound.eq_on && sound.eq_preset == id), name, Do::Preset(id));
                }
                "Equalizer"
            }
            Panel::Backdrop => {
                self.hear_backdrop_lines(out);
                "Behind the player"
            }
            Panel::Chapters => {
                let position = self.film.as_ref().map_or(0.0, |film| film.status.position);
                let chapters = self.hear_chapters();
                let now = chapters.iter().rposition(|(_, start)| *start <= position + 0.01);
                for (at, (name, start)) in chapters.into_iter().enumerate() {
                    with(out, Look::Choice(now == Some(at)), name, screens::clock(start), Do::Seek(start));
                }
                "Chapters"
            }
            Panel::More => {
                self.hear_more_lines(out);
                "More"
            }
            Panel::Extras => {
                for file in &state.about.beside {
                    with(out, Look::Button, file.name.clone(), file.kind, Do::Beside(file.to.clone()));
                }
                "Read"
            }
            Panel::Mix => {
                self.hear_mix_lines(out);
                "Karaoke"
            }
            Panel::Voice => {
                add(out, Look::Words, "How the singer sounds. For songs with separate parts.", Do::Nothing);
                for (at, (name, values)) in voice::PRESETS.iter().enumerate() {
                    add(out, Look::Choice(*values == state.voice), *name, Do::VoicePreset(at));
                }
                with(out, Look::Button, "Advanced", voice::preset_name(&state.voice), Do::Open(Panel::VoiceMore));
                "Voice"
            }
            Panel::VoiceMore => {
                let mut group = "";
                for (at, control) in voice::CONTROLS.iter().enumerate() {
                    if control.group != group {
                        group = control.group;
                        add(out, Look::Heading, group, Do::Nothing);
                    }
                    let value = state.voice[at];
                    let look = Look::Level(part(value, control.min, control.max));
                    with(out, look, control.label, voice::words(at, value), Do::Knob(Knob::Effect(at)));
                    add(out, Look::Words, control.help, Do::Nothing);
                }
                add(out, Look::Button, "As recorded", Do::VoicePreset(0));
                "Voice, advanced"
            }
            Panel::Playlists => {
                match &state.lists {
                    Reply::Here(lists) => {
                        for (id, name) in lists {
                            add(out, Look::Button, name.clone(), Do::AddTo(id.clone()));
                        }
                    }
                    Reply::Failed(why) => add(out, Look::Words, why.clone(), Do::Nothing),
                    _ => add(out, Look::Words, "Loading…", Do::Nothing),
                }
                let name = state.typed.first().cloned().unwrap_or_default();
                with(out, Look::Field, "New playlist", name, Do::Field(0));
                add(out, Look::Button, "Make it, with this song in it", Do::MakeList(false));
                "Add to a playlist"
            }
            Panel::SaveQueue => {
                let name = state.typed.first().cloned().unwrap_or_default();
                with(out, Look::Field, "Name", name, Do::Field(0));
                add(out, Look::Button, "Save", Do::MakeList(true));
                "Save the queue as a playlist"
            }
            Panel::Words => {
                self.hear_words_lines(out);
                "Lyrics"
            }
            Panel::Versions => {
                let words = state.typed.first().cloned().unwrap_or_default();
                with(out, Look::Field, "Search under another name", words, Do::Field(0));
                add(out, Look::Button, "Search for lyrics", Do::FindWords);
                match &state.about.versions {
                    Reply::Here(found) if found.is_empty() => add(out, Look::Words, "Nothing was found.", Do::Nothing),
                    Reply::Here(found) => {
                        for (at, found) in found.iter().enumerate() {
                            let kind = match (found.instrumental, found.synced) {
                                (true, _) => "No words",
                                (_, true) => "Timed",
                                _ => "Words only",
                            };
                            let long = found.duration_ms.map(|ms| screens::clock(ms as f64 / 1000.0));
                            let parts = [Some(found.artist.clone()), found.album.clone(), long, Some(kind.into())];
                            let detail: Vec<String> = parts.into_iter().flatten().filter(|part| !part.is_empty()).collect();
                            with(out, Look::Button, found.title.clone(), detail.join(" · "), Do::Use(at));
                        }
                    }
                    Reply::Failed(why) => add(out, Look::Words, why.clone(), Do::Nothing),
                    Reply::Asked => add(out, Look::Words, "Searching…", Do::Nothing),
                    Reply::No => {}
                }
                "Other versions"
            }
            Panel::Edit => {
                add(out, Look::Button, "Save", Do::SaveEdit);
                for (at, line) in state.typed.iter().enumerate() {
                    with(out, Look::Field, format!("Line {}", at + 1), line.clone(), Do::Field(at));
                }
                add(out, Look::Button, "Add a line", Do::AddLine);
                "Edit the lyrics"
            }
            Panel::Tap => {
                let tapping = &state.tapping;
                let (done, all) = (tapping.times.len(), tapping.lines.len());
                if all == 0 {
                    add(out, Look::Words, "Add the words under Edit first.", Do::Nothing);
                } else if tapping.is_done() {
                    add(out, Look::Button, "Save", Do::TapSave);
                } else {
                    with(out, Look::Button, "This line starts now", format!("{} of {all}", done + 1), Do::TapNow);
                    add(out, Look::Heading, tapping.lines[done].clone(), Do::Nothing);
                    if let Some(next) = tapping.lines.get(done + 1) {
                        add(out, Look::Words, format!("Then: {next}"), Do::Nothing);
                    }
                }
                if done > 0 {
                    add(out, Look::Button, "Undo the last one", Do::TapUndo);
                }
                if all > 0 {
                    add(out, Look::Button, "Start again", Do::TapAgain);
                }
                "Tap along"
            }
            Panel::About => {
                let about = known.and_then(|known| known.about.clone());
                if let Some(photo) = known.and_then(|known| known.photo.clone()) {
                    add(out, Look::Picture, photo, Do::Nothing);
                }
                add(out, Look::Words, about.unwrap_or_else(|| "The server has nothing about them.".into()), Do::Nothing);
                "About the artist"
            }
        };
        (title, lines)
    }

    fn hear_queue_lines(&self, out: &mut Lines) {
        let playing = self.film.as_ref().map(|film| film.item.as_str()).unwrap_or_default();
        let Some(queue) = self.queue.as_ref().filter(|queue| queue::is_playing(queue, playing)) else {
            add(out, Look::Words, "This one plays by itself. Play an album or a list to have a queue.", Do::Nothing);
            return;
        };
        let now = queue::current_index(queue).unwrap_or(0);
        let coming = queue.items.len().saturating_sub(now + 1);
        let mut words = if coming == 0 { "Nothing comes after this one".to_owned() } else { format!("{coming} to come") };
        // How long it all still takes, where every length is known.
        let here = self.film.as_ref().and_then(|film| {
            let all = film.status.duration.or(film.duration)?;
            Some((all - film.status.position).max(0.0))
        });
        if let Some(left) = here.and_then(|here| queue::left(queue, here)) {
            words = format!("{words}, {} left", crate::music::spoken(left));
        }
        add(out, Look::Words, words, Do::Nothing);
        if let Some(note) = &self.queue_note {
            add(out, Look::Words, note.clone(), Do::Nothing);
        }
        add(out, Look::Switch(queue.shuffle), "Shuffle", Do::Shuffle);
        let repeat = match queue.repeat {
            RepeatMode::All => "The whole queue",
            RepeatMode::One => "This one",
            _ => "Off",
        };
        with(out, Look::Button, "Repeat", repeat, Do::Repeat);
        for (at, entry) in queue.items.iter().enumerate() {
            let look = Look::Entry { now: at == now, up: at > 0, down: at + 1 < queue.items.len() };
            let mut line = Item::new(look, entry.title.clone());
            line.detail = entry.subtitle.clone().filter(|sub| !sub.is_empty());
            out.push((line, Do::Entry(at)));
        }
        if coming > 0 {
            add(out, Look::Button, "Clear what's to come", Do::ClearComing);
        }
        add(out, Look::Button, "Save the queue as a playlist", Do::Open(Panel::SaveQueue));
        add(out, Look::Button, "Stop and clear the queue", Do::StopAll);
    }

    fn hear_sound_lines(&self, out: &mut Lines) {
        let sound = &self.listening.kept.sound;
        let volume = self.listening.volume();
        let words = format!("{}%", (volume * 100.0).round());
        with(out, Look::Level(volume as f32), "Volume", words, Do::Knob(Knob::Volume));
        let words = if sound.eq_on { sound.preset_name() } else { "Off" };
        with(out, Look::Button, "Equalizer", words, Do::Open(Panel::Equalizer));
        let key = self.listening.about.key;
        let look = Look::Level(part(key as f32, -12.0, 12.0));
        with(out, look, "Key, for this song", karaoke::key_words(key), Do::Knob(Knob::Key));
        add(out, Look::Heading, "Volume leveling", Do::Nothing);
        for level in Level::ALL {
            add(out, Look::Choice(sound.level == level), level.words(), Do::Level(level));
        }
        add(out, Look::Heading, "From one song to the next", Do::Nothing);
        add(out, Look::Switch(sound.gapless), "No gaps", Do::Gapless);
        add(out, Look::Heading, "Crossfade", Do::Nothing);
        for seconds in tone::FADES {
            let on = (sound.crossfade - seconds).abs() < 0.01;
            add(out, Look::Choice(on), tone::fade_words(seconds), Do::Fade(seconds));
        }
        add(out, Look::Switch(sound.crossfade_albums), "Also within an album", Do::FadeAlbums);
    }

    fn hear_backdrop_lines(&self, out: &mut Lines) {
        let now = self.listening.kept.backdrop;
        add(out, Look::Choice(now == Backdrop::Cover), "Album art", Do::Behind(Backdrop::Cover));
        match self.hear_clip_not() {
            Some(why) => with(out, Look::Words, format!("Moving artwork. {why}."), "", Do::Nothing),
            None => add(out, Look::Switch(!self.listening.kept.still), "Moving artwork, where a song has it", Do::Moving),
        }
        if self.pack.is_none() {
            for style in Style::ALL {
                let on = now == Backdrop::Visualizer && self.listening.kept.style == style;
                add(out, Look::Choice(on), style.words(), Do::Own(style));
            }
            return;
        }
        add(out, Look::Choice(now == Backdrop::Visualizer), "Visualizer", Do::Behind(Backdrop::Visualizer));
        if now == Backdrop::Visualizer {
            add(out, Look::Button, "Show only the visualizer", Do::Alone);
        }
    }

    fn hear_more_lines(&self, out: &mut Lines) {
        let known = self.listening.about.known.as_ref();
        let spoken = self.listening.spoken();
        add(out, Look::Button, "Start over", Do::Seek(0.0));
        if let Some(known) = known {
            let to = |id: &str| Do::Go(format!("/item/{id}"));
            if let Some((id, name)) = &known.album {
                let words = if spoken { "Go to book" } else { "Go to album" };
                with(out, Look::Button, words, name.clone(), to(id));
            }
            if let Some((id, name)) = &known.artist {
                let words = if spoken { "Go to author" } else { "Go to artist" };
                with(out, Look::Button, words, name.clone(), to(id));
            }
            if known.about.is_some() || known.photo.is_some() {
                add(out, Look::Button, "About the artist", Do::Open(Panel::About));
            }
            if let Some((video, sync)) = &known.video {
                add(out, Look::Button, "Watch the video", Do::Video(video.clone(), false));
                if sync.is_some() {
                    add(out, Look::Button, "Watch the video, from here", Do::Video(video.clone(), true));
                }
            }
            if let Some(song) = &known.song {
                add(out, Look::Button, "Play the song", Do::Songs(song.clone()));
            }
        }
        if self.api.is_some() {
            if !spoken {
                let liked = known.is_some_and(|known| known.liked);
                let words = if liked { "Remove from liked songs" } else { "Add to liked songs" };
                add(out, Look::Button, words, Do::Like);
                add(out, Look::Button, "Add to a playlist", Do::Open(Panel::Playlists));
                add(out, Look::Button, "Start a station from this song", Do::Station);
                if let Some((album, _)) = known.and_then(|known| known.album.as_ref()) {
                    add(out, Look::Button, "The album, with its booklet", Do::Go(format!("/item/{album}")));
                }
                add(out, Look::Button, "Lyrics", Do::Open(Panel::Words));
                add(out, Look::Button, "Play all my music", Do::AllMusic);
            }
            let item = &self.listening.about.item;
            add(out, Look::Button, "Download", Do::Go(format!("native:download/{item}")));
            if self.remote.offered() {
                add(out, Look::Button, "Play on another device", Do::PlayOn);
            }
        }
        add(out, Look::Button, "Full screen", Do::Fullscreen);
    }

    fn hear_mix_lines(&self, out: &mut Lines) {
        let state = &self.listening;
        let (levels, about) = (&state.levels, &state.about);
        let parts = state.sound.as_ref().map(Sound::parts_now).unwrap_or_default();
        let ready = matches!(&about.karaoke, Reply::Here(status) if status.is_ready());
        let broken = matches!(parts, Parts::Failed(_));
        add(out, Look::Words, self.hear_karaoke_words(), Do::Nothing);
        if let Reply::Here(status) = &about.karaoke {
            // The one chosen, else the one the answer is about.
            let chosen = if about.way.is_empty() { &status.way } else { &about.way };
            for (at, way) in status.ways.iter().enumerate() {
                if way.available {
                    add(out, Look::Choice(way.id == *chosen), way.name.as_str(), Do::Way(at));
                } else {
                    with(out, Look::Off, way.name.as_str(), way.reason.as_str(), Do::Way(at));
                }
            }
        }
        if ready && !broken {
            add(out, Look::Switch(levels.sing), "Sing: the voice is off", Do::Sing);
            add(out, Look::Switch(levels.guided()), "Keep the singer quietly, as a guide", Do::Guide);
            let voice = if levels.sing { 0.0 } else { levels.voice };
            for (label, value, knob) in [
                ("Voice", voice, Knob::Voice),
                ("Background music", levels.music, Knob::Music),
                ("Track", levels.track, Knob::Track),
            ] {
                with(out, Look::Level(value), label, karaoke::percent(value), Do::Knob(knob));
            }
            with(out, Look::Button, "Voice", voice::preset_name(&state.voice), Do::Open(Panel::Voice));
        } else {
            let look = Look::Level(about.cut);
            with(out, look, "Take out the voice", karaoke::percent(about.cut), Do::Knob(Knob::Cut));
            if about.cut > 0.0 && state.sound.as_ref().and_then(Sound::is_mono) == Some(true) {
                add(out, Look::Words, karaoke::MONO, Do::Nothing);
            }
        }
        let look = Look::Level(part(about.key as f32, -12.0, 12.0));
        with(out, look, "Key", karaoke::key_words(about.key), Do::Knob(Knob::Key));
        if let Reply::Here(lyrics) = &about.lyrics
            && lyrics.synced
        {
            self.hear_offset_line(out, lyrics);
        }
        add(out, Look::Button, "Reset every level", Do::MixReset);
    }

    fn hear_offset_line(&self, out: &mut Lines, lyrics: &Lyrics) {
        let at = part(lyrics.offset_ms as f32, -(FURTHEST as f32), FURTHEST as f32);
        let words = lyrics::offset_words(lyrics.offset_ms);
        with(out, Look::Level(at), "Words sooner or later", words, Do::Knob(Knob::Offset));
    }

    fn hear_words_lines(&self, out: &mut Lines) {
        add(out, Look::Button, "Show the lyrics", Do::ReadWords);
        match &self.listening.about.lyrics {
            Reply::Here(lyrics) => {
                let kind = match (lyrics.instrumental, lyrics.is_empty(), lyrics.synced) {
                    (true, ..) => "This song has no words",
                    (_, true, _) => "No lyrics were found",
                    (.., true) => "Timed",
                    _ => "Words only",
                };
                let credit = lyrics.credit_name.clone().unwrap_or_else(|| lyrics.source.clone());
                let words = if credit.is_empty() { kind.to_owned() } else { format!("{kind}. From {credit}.") };
                add(out, Look::Words, words, Do::Nothing);
                // A television has no browser to open it in.
                if let Some(url) = lyrics.credit_url.as_ref().filter(|url| !url.is_empty() && !self.tv) {
                    add(out, Look::Button, "Open the source", Do::Source(url.clone()));
                }
                // Nothing here, so the way to what decides where words are looked for.
                if lyrics.is_empty() && !lyrics.instrumental && self.api.as_ref().is_some_and(Api::admin) {
                    add(out, Look::Button, "Lyrics settings", Do::Go("/settings/lyrics".into()));
                }
                if lyrics.synced {
                    let read = self.listening.kept.read;
                    add(out, Look::Choice(!read), "Follow along", Do::Read(false));
                    add(out, Look::Choice(read), "Read the whole text", Do::Read(true));
                    self.hear_offset_line(out, lyrics);
                }
                // A television has nowhere to paste them.
                if !lyrics.is_empty() && !self.tv {
                    add(out, Look::Button, "Copy the words", Do::CopyWords);
                }
                if lyrics.online {
                    add(out, Look::Button, "Look online again", Do::LookAgain);
                } else if lyrics.is_empty() {
                    add(out, Look::Words, "Looking online for lyrics is off on this server.", Do::Nothing);
                }
                if lyrics.can_edit {
                    add(out, Look::Button, "Other versions", Do::Open(Panel::Versions));
                    add(out, Look::Button, "Edit", Do::Open(Panel::Edit));
                    add(out, Look::Button, "Tap along", Do::Open(Panel::Tap));
                    add(out, Look::Button, "This song has no words", Do::NoWords);
                    add(out, Look::Button, "Use the file's own words again", Do::DropWords);
                }
            }
            Reply::Failed(why) => {
                add(out, Look::Words, why.clone(), Do::Nothing);
                add(out, Look::Button, "Try again", Do::LookAgain);
            }
            _ => add(out, Look::Words, "Loading…", Do::Nothing),
        }
    }

    /// How karaoke is doing, in words.
    fn hear_karaoke_words(&self) -> String {
        let state = &self.listening;
        if matches!(state.sound.as_ref().map(Sound::parts_now), Some(Parts::Failed(_))) {
            return karaoke::BROKEN.to_owned();
        }
        match &state.about.karaoke {
            Reply::Here(status) => status.words(),
            Reply::Failed(why) => why.clone(),
            _ => "Looking for the song's separate parts…".to_owned(),
        }
    }

    fn hear_chips(&self, viewport: &Viewport) -> Vec<Chip> {
        let state = &self.listening;
        let spoken = state.spoken();
        let chip = |name, words: &str, on| Chip { name, words: words.to_owned(), spoken: None, on, count: None };
        let mut chips = Vec::new();
        if self.film.as_ref().and_then(|film| film.view.trouble.as_ref()).is_some_and(|trouble| !trouble.trying) {
            chips.push(chip(screens::TRY_AGAIN, "Try again", None));
        }
        if !spoken {
            chips.push(chip(drawn::FACE_ART, "Cover", Some(state.face == Face::Cover)));
            chips.push(chip(drawn::FACE_LYRICS, "Lyrics", Some(state.face == Face::Lyrics)));
            chips.push(chip(drawn::FACE_KARAOKE, "Karaoke", Some(state.face == Face::Karaoke)));
        }
        let timed = matches!(&state.about.lyrics, Reply::Here(lyrics) if lyrics.synced && !lyrics.lines.is_empty());
        if state.face == Face::Lyrics && timed {
            chips.push(chip(drawn::READ, "Whole text", Some(state.kept.read)));
        }
        if state.face == Face::Karaoke {
            if timed {
                chips.push(chip(drawn::LINE_BACK, "Previous line", None));
                chips.push(chip(drawn::LINE_ON, "Next line", None));
            }
            let ready = matches!(&state.about.karaoke, Reply::Here(status) if status.is_ready());
            let on = if ready { state.levels.sing } else { state.about.cut > 0.0 };
            let spoken = Some("Sing: take the singer out, or put them back".to_owned());
            chips.push(Chip { name: drawn::SING, words: "Sing".into(), spoken, on: Some(on), count: None });
            chips.push(chip(drawn::MIX, "Mix", None));
        }
        if let Some(known) = state.about.known.as_ref().filter(|_| !spoken) {
            let (words, said) =
                if known.liked { ("Liked", "Remove from liked songs") } else { ("Like", "Add to liked songs") };
            chips.push(Chip {
                name: drawn::LIKE,
                words: words.into(),
                spoken: Some(said.into()),
                on: Some(known.liked),
                count: None,
            });
        }
        let files = state.about.beside.len();
        if !spoken && files > 0 {
            let said = if files == 1 { "Read: 1 file".to_owned() } else { format!("Read: {files} files") };
            chips.push(Chip { name: drawn::EXTRAS, words: "Read".into(), spoken: Some(said), on: None, count: Some(files) });
        }
        if self.hear_chapters().len() > 1 {
            if spoken {
                chips.push(chip(drawn::CHAPTER_BACK, "Chapter back", None));
                chips.push(chip(drawn::CHAPTER_ON, "Next chapter", None));
            }
            chips.push(chip(drawn::CHAPTERS, "Chapters", None));
        }
        chips.push(chip(drawn::QUEUE, "Queue", None));
        let film = self.film.as_ref();
        let speed = film.map_or(1.0, |film| film.speed);
        let sleep = match (state.sleep, film) {
            (Sleep::Off, _) | (_, None) => "Sleep".to_owned(),
            (sleep, Some(film)) => {
                let left = sleep.left(film.status.position, film.status.duration.or(film.duration), speed);
                format!("Sleep: {}", sleep.words(left, spoken))
            }
        };
        chips.push(chip(drawn::SLEEP, &sleep, Some(state.sleep != Sleep::Off)));
        let words = if (speed - 1.0).abs() < 0.01 { "Speed".to_owned() } else { screens::speed_words(speed) };
        chips.push(chip(drawn::SPEED, &words, None));
        chips.push(chip(drawn::SOUND, "Sound", None));
        // On a TV and on a small window the system owns how loud it is.
        if !viewport.tv && viewport.size.0.min(viewport.size.1) >= 600.0 {
            let hushed = self.film.as_ref().is_some_and(|film| film.hushed);
            chips.push(chip(screens::HUSH, "Mute", Some(hushed)));
        }
        chips.push(chip(drawn::BACKDROP, "Background", None));
        chips.push(chip(drawn::MORE, "More", None));
        chips
    }

    /// The full player of something that is only heard.
    pub(super) fn hear_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        // Where the lists were scrolled to is only in the scene on the screen.
        if let Some(before) = before.filter(|before| before.id == NodeId::of(drawn::SCENE)) {
            let at = |name: &str| before.scrollers.iter().find(|list| list.id == NodeId::of(name)).map(|list| list.offset);
            if self.listening.panel_at.is_some() {
                self.listening.panel_at = at("hear/panel/list");
            }
            if let (Some(now), Some(drawn)) = (at("hear/lyrics"), self.listening.words_at)
                && (now - drawn).abs() > 1.0
            {
                self.listening.words_held = Some((now, Instant::now() + HELD));
            } else if let (Some(now), Some((held, _))) = (at("hear/lyrics"), &mut self.listening.words_held) {
                *held = now;
            }
        }
        let visual_scroll = before
            .and_then(|before| before.scrollers.iter().find(|list| list.id == NodeId::of(screens::visualizer::SHEET)))
            .map_or(0.0, |list| list.offset);
        let panel = self.listening.panels.last().copied();
        let (heading, lines) = panel.map(|panel| self.hear_lines(panel)).unwrap_or_default();
        let (items, does): (Vec<Item>, Vec<Do>) = lines.into_iter().unzip();
        self.listening.lines = does;
        let chips = self.hear_chips(viewport);
        let chapters = self.hear_chapters();
        let out = self.hear_slide(viewport);
        let shapes = if self.listening.kept.own { self.spectrum_shapes(viewport, self.listening.kept.style) } else { None };
        // Karaoke that follows a playing song has only its words once nothing was pressed for a while.
        let state = &mut self.listening;
        state.bare = state.face == Face::Karaoke
            && state.panels.is_empty()
            && state.stirred.elapsed() >= STAY
            && matches!(&state.about.lyrics, Reply::Here(lyrics) if lyrics.synced && !lyrics.lines.is_empty() && !lyrics.instrumental)
            && self
                .film
                .as_ref()
                .is_some_and(|film| film.status.state == Going::Playing && film.view.trouble.is_none());
        let state = &self.listening;
        let Some(film) = &self.film else {
            return screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                screens::message(viewport, theme, text, "Loading…", false, false)
            });
        };
        let position = film.status.position;
        let duration = film.status.duration.or(film.duration);
        let small = || film.picture.as_deref().and_then(|id| self.api.as_ref()?.picture_url(id));
        let cover = state.about.known.as_ref().and_then(|known| known.cover.clone()).or_else(small);
        let slot = self.show.as_ref().map(|_| visualizer::SLOT.to_owned());
        let behind = match (state.moving.as_ref().is_some_and(|moving| moving.plays), &slot) {
            (true, _) => Behind::Video,
            (_, Some(slot)) => Behind::View(slot.clone()),
            _ => shapes.map_or(Behind::Cover, Behind::Shapes),
        };
        let trouble = film.view.trouble.as_ref();
        let mut note = state.said.as_ref().map(|(words, _)| words.clone());
        if let Some(trouble) = trouble {
            let then = if trouble.trying { " Trying again…" } else { "" };
            note = Some(format!("{}{then}", trouble.cause.words()));
        } else if film.view.waiting.is_some() && note.is_none() {
            note = Some("Waiting for the server…".to_owned());
        }
        if note.is_none() && state.face == Face::Karaoke {
            let untimed = matches!(&state.about.lyrics,
                Reply::Here(lyrics) if !lyrics.synced && !lyrics.instrumental && !lyrics.is_empty());
            note = Some(if untimed { UNTIMED.to_owned() } else { self.hear_karaoke_words() });
        }
        let middle = match (state.face, &state.about.lyrics) {
            (Face::Cover, _) => Middle::Cover,
            (_, Reply::Here(lyrics)) if lyrics.instrumental => Middle::Note("This song has no words."),
            (_, Reply::Here(lyrics)) if lyrics.is_empty() => {
                Middle::Note("No lyrics were found for this song. More, Lyrics has what can be done.")
            }
            (face, Reply::Here(lyrics)) => Middle::Words(Following {
                lyrics,
                ms: lyrics.at(position),
                karaoke: face == Face::Karaoke,
                scrolled: state.words_held.map(|(at, _)| at),
                read: face == Face::Lyrics && state.kept.read,
            }),
            (_, Reply::Failed(why)) => Middle::Note(why),
            _ => Middle::Note("Looking for the words…"),
        };
        let ticks: Vec<f32> = duration
            .filter(|all| *all > 0.0)
            .map(|all| chapters.iter().skip(1).map(|(_, start)| (start / all) as f32).collect())
            .unwrap_or_default();
        let chapter = chapters.iter().rev().find(|(_, start)| *start <= position + 0.01).map(|(name, _)| name.as_str());
        let queue = self.queue.as_ref().filter(|queue| queue::is_playing(queue, &film.item));
        let from = state.about.known.as_ref().and_then(|known| known.album.as_ref()).map(|(_, name)| {
            format!("{} \u{b7} {name}", if state.spoken() { "Book" } else { "Album" })
        });
        let shown = Listening {
            title: if film.title.is_empty() { "Playing" } else { &film.title },
            line: film.subtitle.as_deref(),
            cover: cover.as_deref(),
            art: self.prefs.art.unwrap_or_default(),
            rtl: super::space(viewport, 0).right_to_left,
            turn: hear_turn(viewport, position),
            out,
            full: (!viewport.tv && !crate::host::in_headset() && viewport.size.0.min(viewport.size.1) >= 600.0)
                .then_some(self.fullscreen),
            behind,
            middle,
            loading: film.status.state == Going::Loading || trouble.is_some_and(|trouble| trouble.trying),
            paused: film.status.state == Going::Paused,
            position,
            duration,
            ticks: &ticks,
            chapter: chapter.or(from.as_deref()),
            spoken: state.spoken(),
            shuffle: queue.map(|queue| queue.shuffle),
            repeat: queue.map(|queue| queue::repeat_words(queue.repeat)),
            steps: queue.map(queue::steps),
            chips: &chips,
            note: note.as_deref(),
            panel: panel.map(|panel| drawn::Panel {
                title: heading,
                inner: state.panels.len() > 1,
                items: &items,
                scrolled: state.panel_at,
                first: (panel == Panel::Tap).then_some(0),
            }),
            bare: state.bare,
        };
        if state.alone
            && let Behind::View(slot) = &shown.behind
        {
            return alone_scene(viewport, &self.theme, slot);
        }
        let show = self.show.as_mut().filter(|_| matches!(shown.behind, Behind::View(_)) && !shown.bare);
        let visual = show.map(|show| drawn::Visual { show, scrolled: visual_scroll });
        let scene = screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            drawn::scene(viewport, theme, text, &shown, visual)
        });
        let at = |name: &str| scene.scrollers.iter().find(|list| list.id == NodeId::of(name)).map(|list| list.offset);
        (self.listening.panel_at, self.listening.words_at) = (at("hear/panel/list"), at("hear/lyrics"));
        scene
    }
}

/// What karaoke says of words that have no times.
const UNTIMED: &str = "These words aren't timed, so they can't follow the song.";

/// The node that fills the screen while only the visualizer is seen: a press on it brings the player back.
const ALONE: &str = "hear/alone";

fn alone_scene(viewport: &Viewport, theme: &Theme, slot: &str) -> Scene {
    let everything = Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
    let mut scene = Scene::new("WittyMediaClient", viewport.size, theme);
    let ground = Paint::Box { fill: Fill::Solid(witty_scene::Rgba([0, 0, 0, 255])), radius: 0.0, border: None };
    scene.push("ground", everything, None, ground);
    scene.push("visualizer", everything, None, Paint::View { slot: slot.to_owned() });
    let node = scene.push(ALONE, everything, None, Paint::None);
    node.action = Some(Action::App(ALONE));
    node.focus = Some(witty_scene::Focus { order: 0, group: None });
    node.access = Some(witty_scene::Access::new(witty_scene::Role::Button, "Bring the player back"));
    scene.default_focus = Some(NodeId::of(ALONE));
    scene
}
