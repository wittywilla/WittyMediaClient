//! `wmp-media`'s player, fed from the server and read in the client's words.
//!
//! Opening an address asks the server what it is on a thread of its own (the window never waits on the network), then
//! hands the engine a [`Ranged`] file or an [`Hls`] stream. Far seeks in HLS open a new stream from the segment the time
//! falls in; the engine counts that stream's time from zero, so its start is added back ([`Opened::base`]).
//!
//! Nothing here runs a timer: the engine's waker says when its state changed, and its frame event when a new picture is
//! waiting. A paused or stopped player costs nothing.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use ureq::Agent;
use wmp_media::{AudioOutput, Event, MediaSource, NullSink, OpenOptions, Status as Engine, VideoFrame};

use crate::live::{self, Live, LiveStart, LiveWindow};
use crate::remote::{self, Hls, Playlist, Ranged};
use crate::{Chapter, Kind, Snapshot, State, Status, Track};

pub use wmp_media::{PlayerStats as Stats, SubtitleCue as Cue};

type Wake = Arc<dyn Fn() + Send + Sync>;

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Files the system handed the app with no path (Android's content addresses), kept open and named by a number only, so
/// that no address from outside can reach a file that wasn't given.
static HANDED: Mutex<Vec<(std::fs::File, String)>> = Mutex::new(Vec::new());

/// Keeps a file the system handed over, and says the address it plays by.
pub fn hand(file: std::fs::File, name: &str) -> String {
    let mut handed = lock(&HANDED);
    handed.push((file, name.replace(['/', '\\'], " ")));
    format!("handed:{}/{}", handed.len() - 1, handed[handed.len() - 1].1)
}

/// The handed file an address names, rewound, and its name.
fn handed(url: &str) -> Option<(std::fs::File, String)> {
    use std::io::Seek;
    let number: usize = url.strip_prefix("handed:")?.split('/').next()?.parse().ok()?;
    let held = lock(&HANDED);
    let (file, name) = held.get(number)?;
    let mut copy = file.try_clone().ok()?;
    copy.rewind().ok()?;
    Some((copy, name.clone()))
}

/// What is in a handed file, for one that isn't played: no more of it than `most`.
pub fn handed_bytes(url: &str, most: u64) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let (file, _) = handed(url).ok_or(std::io::ErrorKind::NotFound)?;
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// What was opened, as far as the client's side of it goes.
#[derive(Default)]
struct Opened {
    /// Counts openings, so an answer for one that was replaced is dropped.
    generation: u64,
    /// The server is being asked what the address is.
    asking: bool,
    /// Why it couldn't be opened, before the engine had it.
    error: Option<String>,
    /// The server's HLS, when that is what plays.
    hls: Option<Arc<Playlist>>,
    /// Where the stream the engine has starts, in seconds of the title.
    base: f64,
    /// Where what the engine reads says why it gave up. The engine takes a read that failed for the end of the film.
    trouble: Option<remote::Trouble>,
    /// The live channel, when that is what plays.
    live: Option<Kept>,
    /// The number of the segment after what the engine was given of it.
    reached: Option<Arc<AtomicU64>>,
    /// The live channel ended, and what was kept of it was played.
    over: bool,
}

/// A live channel for as long as it plays: letting go of it ends the thread that keeps it.
struct Kept(Arc<Live>);

impl Drop for Kept {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// What the engine's threads reach.
#[derive(Default)]
struct Shared {
    wake: Mutex<Option<Wake>>,
    /// A picture the window hasn't taken.
    fresh: AtomicBool,
    opened: Mutex<Opened>,
    /// The live channel that plays, for the engine's threads, which must never wait for `opened`.
    live: Mutex<Option<Arc<Live>>>,
}

impl Shared {
    fn wake(&self) {
        let wake = lock(&self.wake).clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    /// The engine has played what it had: of a live channel there is more.
    fn played(&self) {
        let live = lock(&self.live).clone();
        if let Some(live) = live {
            live.played();
        }
    }
}

/// Hands the engine a live channel from a moment on.
fn give(engine: &wmp_media::Player, opened: &mut Opened, from: LiveStart) {
    let Some((run, base, into)) = opened.live.as_ref().and_then(|live| live.0.run(from)) else { return };
    opened.base = base;
    opened.trouble = Some(run.trouble());
    opened.reached = Some(run.reached());
    opened.over = false;
    engine.open_with(stream(run, "film.mp4".into()), options(into));
}

/// The one player.
///
/// The engine, and with it the sound device, is only made when something is opened, and let go when it stops: a sound
/// device that is open plays silence all the time, which an app with nothing playing mustn't cost.
pub struct Player {
    engine: Option<Arc<wmp_media::Player>>,
    /// Heard on the sound device, or played in silence.
    heard: bool,
    agent: Agent,
    /// For module streams: the start of their addresses, and an agent that signs in.
    signed: Option<(String, Agent)>,
    shared: Arc<Shared>,
    /// The picture last handed to the window.
    frame: Option<Arc<VideoFrame>>,
    volume: f64,
    muted: bool,
    speed: f64,
    equalizer: Option<crate::Equalizer>,
    stalls: AtomicU32,
    was_stalled: AtomicBool,
}

impl Player {
    /// A player that is heard, on this computer's sound device; one that plays in silence when there is none, and says.
    pub fn new() -> Self {
        Self::made(true)
    }

    /// A player that is never heard: for tests and the self-test.
    pub fn silent() -> Self {
        Self::made(false)
    }

    fn made(heard: bool) -> Self {
        Self {
            engine: None,
            heard,
            agent: remote::agent(),
            signed: None,
            shared: Arc::new(Shared::default()),
            frame: None,
            volume: 1.0,
            muted: false,
            speed: 1.0,
            equalizer: None,
            stalls: AtomicU32::new(0),
            was_stalled: AtomicBool::new(false),
        }
    }

    /// The engine, made when it is first wanted, with the speed and sound as they were left.
    fn engine(&mut self) -> Arc<wmp_media::Player> {
        if let Some(engine) = &self.engine {
            return engine.clone();
        }
        let audio = if self.heard {
            AudioOutput::device().unwrap_or_else(|error| {
                log::warn!("No sound: {error}");
                NullSink::new()
            })
        } else {
            NullSink::new()
        };
        let engine = Arc::new(wmp_media::Player::new(audio));
        let events = self.shared.clone();
        engine.set_event_handler(move |event| {
            if event == Event::Frame {
                events.fresh.store(true, Ordering::Release);
            } else if event == Event::Ended {
                events.played();
            }
            events.wake();
        });
        let changes = self.shared.clone();
        engine.set_waker(move || changes.wake());
        engine.set_speed(self.speed);
        engine.set_equalizer(self.equalizer);
        engine.set_volume(if self.muted { 0.0 } else { self.volume });
        self.engine = Some(engine.clone());
        engine
    }

    /// What wakes the window, from any thread, when there is a new picture or something new to read.
    pub fn wake_with(&mut self, wake: Box<dyn Fn() + Send + Sync>) {
        *lock(&self.shared.wake) = Some(Arc::from(wake));
    }

    /// Who is signed in, and where. A module's stream (a live channel) is only given to them, so the sign-in goes
    /// with what is asked of those, and of nothing else.
    pub fn sign_in(&mut self, sign_in: Option<(&str, &str)>) {
        self.signed = sign_in.map(|(server, token)| {
            (format!("{}/api/v2/module-transcodes/", server.trim_end_matches('/')), remote::agent_as(token))
        });
    }

    /// What this address is asked with.
    fn agent_for(&self, url: &str) -> ureq::Agent {
        match &self.signed {
            Some((streams, agent)) if url.starts_with(streams.as_str()) => agent.clone(),
            _ => self.agent.clone(),
        }
    }

    /// Opens an address, `file://` for a copy on this device, and plays it from `start` seconds.
    pub fn open(&mut self, url: &str, start: f64) -> Result<(), String> {
        let engine = self.engine();
        engine.stop();
        engine.set_paused(false);
        self.frame = None;
        self.stalls.store(0, Ordering::Relaxed);
        self.was_stalled.store(false, Ordering::Relaxed);
        let start = start.max(0.0);
        let generation = {
            let mut opened = lock(&self.shared.opened);
            *opened = Opened { generation: opened.generation + 1, ..Opened::default() };
            opened.generation
        };
        if url.starts_with("handed:") {
            let (file, name) = handed(url).ok_or("The file that was handed over can't be read.")?;
            engine.open_with(stream(file, name), options(start));
            return Ok(());
        }
        if url.starts_with("file:") {
            let path = url::Url::parse(url)
                .ok()
                .and_then(|url| url.to_file_path().ok())
                .ok_or("The copy's place can't be read.")?;
            engine.open_with(MediaSource::File(path), options(start));
            return Ok(());
        }
        url::Url::parse(url).map_err(|error| format!("The movie's address is wrong: {error}."))?;
        lock(&self.shared.opened).asking = true;
        let (agent, shared, url) = (self.agent_for(url), self.shared.clone(), url.to_owned());
        std::thread::Builder::new()
            .name("witty-open".into())
            .spawn(move || {
                let answer = ask(&agent, &url);
                let mut opened = lock(&shared.opened);
                if opened.generation != generation {
                    return;
                }
                opened.asking = false;
                match answer {
                    Ok(Asked::File(file)) => {
                        opened.trouble = Some(file.trouble());
                        engine.open_with(stream(file, name(&url)), options(start));
                    }
                    Ok(Asked::Hls(playlist)) => {
                        let playlist = Arc::new(playlist);
                        let hls = Hls::new(agent, playlist.clone(), start);
                        opened.trouble = Some(hls.trouble());
                        opened.base = hls.starts_at();
                        opened.hls = Some(playlist);
                        engine.open_with(stream(hls, "film.mp4".into()), options(start - opened.base));
                    }
                    Err(error) => {
                        log::warn!("{error}");
                        opened.error = Some(error);
                    }
                }
                drop(opened);
                shared.wake();
            })
            .map_err(|error| format!("The movie couldn't be opened: {error}."))?;
        Ok(())
    }

    /// Opens a live channel. It plays until it is stopped, one run of the server's stream after another.
    pub fn open_live(&mut self, url: &str, from: LiveStart) -> Result<(), String> {
        let engine = self.engine();
        engine.stop();
        engine.set_paused(false);
        self.frame = None;
        self.stalls.store(0, Ordering::Relaxed);
        self.was_stalled.store(false, Ordering::Relaxed);
        url::Url::parse(url).map_err(|error| format!("The channel's address is wrong: {error}."))?;
        let generation = {
            let mut opened = lock(&self.shared.opened);
            *opened = Opened { generation: opened.generation + 1, asking: true, ..Opened::default() };
            opened.generation
        };
        let (agent, shared, url) = (self.agent_for(url), self.shared.clone(), url.to_owned());
        std::thread::Builder::new()
            .name("witty-live".into())
            .spawn(move || {
                let answer = Live::open(&agent, &url);
                let live = {
                    let mut opened = lock(&shared.opened);
                    if opened.generation != generation {
                        return;
                    }
                    opened.asking = false;
                    match answer {
                        Ok(live) => {
                            *lock(&shared.live) = Some(live.clone());
                            opened.live = Some(Kept(live.clone()));
                            give(&engine, &mut opened, from);
                            Some(live)
                        }
                        Err(error) => {
                            log::warn!("{error}");
                            opened.error = Some(error);
                            None
                        }
                    }
                };
                shared.wake();
                let Some(live) = live else { return };
                let mine = |opened: &Opened| opened.generation == generation;
                live::keep(
                    &live,
                    || lock(&shared.opened).reached.as_ref().map_or(0, |at| at.load(Ordering::Acquire)),
                    |next| {
                        let mut opened = lock(&shared.opened);
                        // The end of a run that was left since, by a seek, says nothing of this one.
                        if !mine(&opened) || engine.status() != Engine::Ended {
                            return;
                        }
                        match next {
                            Some(at) => give(&engine, &mut opened, LiveStart::At(at)),
                            None => opened.over = true,
                        }
                        drop(opened);
                        shared.wake();
                    },
                    || shared.wake(),
                );
            })
            .map_err(|error| format!("The channel couldn't be opened: {error}."))?;
        Ok(())
    }

    /// What can be played of the live channel, once it is open.
    pub fn live(&self) -> Option<LiveWindow> {
        lock(&self.shared.opened).live.as_ref().map(|live| live.0.window())
    }

    /// Ends playing, lets go of the picture, and closes the sound device. The engine's threads end on a thread of
    /// their own, so the window never waits for a source that is slow to answer.
    /// Whether anyone can see the picture. While nobody can, it isn't decoded and the sound goes on.
    pub fn seen(&mut self, seen: bool) {
        if let Some(engine) = &self.engine {
            engine.set_picture_wanted(seen);
        }
    }

    pub fn stop(&mut self) {
        let mut opened = lock(&self.shared.opened);
        *opened = Opened { generation: opened.generation + 1, ..Opened::default() };
        drop(opened);
        *lock(&self.shared.live) = None;
        self.frame = None;
        self.shared.fresh.store(false, Ordering::Release);
        if let Some(engine) = self.engine.take() {
            engine.stop();
            let _ = std::thread::Builder::new().name("witty-stop".into()).spawn(move || drop(engine));
        }
    }

    pub fn play(&mut self) {
        if let Some(engine) = &self.engine {
            engine.set_paused(false);
        }
    }

    pub fn pause(&mut self) {
        if let Some(engine) = &self.engine {
            engine.set_paused(true);
        }
    }

    /// Goes to a time of the title. In HLS, a time outside the segment in hand is a new stream from its own segment.
    pub fn seek(&mut self, seconds: f64) {
        let Some(engine) = self.engine.clone() else { return };
        let seconds = seconds.max(0.0);
        let mut opened = lock(&self.shared.opened);
        if opened.live.is_some() {
            give(&engine, &mut opened, LiveStart::At(seconds));
            return;
        }
        let Some(playlist) = opened.hls.clone() else {
            drop(opened);
            engine.seek(seconds);
            return;
        };
        let hls = Hls::new(self.agent.clone(), playlist, seconds);
        if (hls.starts_at() - opened.base).abs() < 1e-6 && seconds >= opened.base {
            // In the stream the engine has, which it can seek in.
            let base = opened.base;
            drop(opened);
            engine.seek(seconds - base);
            return;
        }
        opened.base = hls.starts_at();
        opened.trouble = Some(hls.trouble());
        let base = opened.base;
        drop(opened);
        engine.open_with(stream(hls, "film.mp4".into()), options(seconds - base));
    }

    /// Pauses, and moves one picture on, or back.
    pub fn step_frame(&mut self, forward: bool) {
        if let Some(engine) = &self.engine {
            engine.step_frame(forward);
        }
    }

    pub fn mute(&mut self, muted: bool) {
        self.muted = muted;
        if let Some(engine) = &self.engine {
            engine.set_volume(if muted { 0.0 } else { self.volume });
        }
    }

    /// From 0 to 1, apart from [`Player::mute`].
    pub fn volume(&self) -> f64 {
        self.volume
    }

    pub fn set_volume(&mut self, volume: f64) {
        self.volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 1.0 };
        if let Some(engine) = self.engine.as_ref().filter(|_| !self.muted) {
            engine.set_volume(self.volume);
        }
    }

    /// 1 is normal. Kept for the next thing opened.
    pub fn speed(&self) -> f64 {
        self.speed
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.speed = crate::within(speed);
        if let Some(engine) = &self.engine {
            engine.set_speed(self.speed);
        }
    }

    /// The equaliser on the sound, or `None` for the sound as it is. Kept for the next thing opened.
    pub fn set_equalizer(&mut self, equalizer: Option<crate::Equalizer>) {
        self.equalizer = equalizer;
        if let Some(engine) = &self.engine {
            engine.set_equalizer(equalizer);
        }
    }

    /// Where it is, cheaply.
    pub fn status(&self) -> Status {
        let opened = lock(&self.shared.opened);
        let Some(engine) = &self.engine else {
            let state = if opened.error.is_some() { State::Failed } else { State::Loading };
            return Status { state, ..Status::default() };
        };
        if let Some(live) = &opened.live {
            let state = match state(&engine.status()) {
                _ if live.0.error().is_some() => State::Failed,
                State::Ended if !opened.over => State::Loading,
                state => state,
            };
            return Status { position: engine.position() + opened.base, duration: None, state };
        }
        let duration = opened.hls.as_ref().and_then(|hls| hls.total()).or_else(|| {
            let duration = engine.duration();
            (duration > 0.0).then_some(duration)
        });
        let state = if opened.error.is_some() {
            State::Failed
        } else if opened.asking {
            State::Loading
        } else {
            match state(&engine.status()) {
                // The engine ends a film whose source failed, having played what it had: that isn't the film's end.
                State::Ended if opened.trouble.as_ref().is_some_and(|trouble| trouble.said().is_some()) => {
                    State::Failed
                }
                state => state,
            }
        };
        Status { position: engine.position() + opened.base, duration, state }
    }

    /// Everything the controls show. It counts the times the picture waited for data, as it sees them start.
    pub fn snapshot(&self) -> Snapshot {
        let status = self.status();
        let Some(engine) = &self.engine else {
            let error = lock(&self.shared.opened).error.clone();
            return Snapshot { state: status.state, speed: self.speed, error, ..Snapshot::default() };
        };
        let now = engine.state();
        if now.stalled && !self.was_stalled.swap(true, Ordering::Relaxed) {
            self.stalls.fetch_add(1, Ordering::Relaxed);
        } else if !now.stalled {
            self.was_stalled.store(false, Ordering::Relaxed);
        }
        let error = {
            let opened = lock(&self.shared.opened);
            let broke =
                opened.trouble.as_ref().filter(|_| status.state == State::Failed).and_then(remote::Trouble::said);
            let live = opened.live.as_ref().and_then(|live| live.0.error());
            // The engine only knows that its reading failed; what the server answered says why.
            opened.error.clone().or(live).or(broke).or(now.error)
        };
        let tracks = |list: &[wmp_media::TrackInfo], current: i32| {
            list.iter()
                .filter(|track| !track.external)
                .map(|track| Track {
                    id: track.index.into(),
                    language: Some(track.language.clone()).filter(|language| !language.is_empty()),
                    title: Some(track.title.clone()).filter(|title| !title.is_empty()),
                    selected: track.index == current,
                })
                .collect()
        };
        Snapshot {
            position: status.position,
            duration: status.duration,
            buffered: (now.buffered > 0.0).then_some(status.position + now.buffered),
            state: status.state,
            speed: self.speed,
            audio: tracks(&now.audio_tracks, now.current_audio_track),
            subtitles: tracks(&now.subtitle_tracks, now.current_subtitle_track),
            chapters: now
                .chapters
                .iter()
                .map(|chapter| Chapter {
                    title: Some(chapter.title.clone()).filter(|title| !title.is_empty()),
                    start: chapter.start,
                })
                .collect(),
            stalled: now.stalled,
            stalls: self.stalls.load(Ordering::Relaxed),
            error,
        }
    }

    pub fn tracks(&self, kind: Kind) -> Vec<Track> {
        let snapshot = self.snapshot();
        match kind {
            Kind::Audio => snapshot.audio,
            Kind::Subtitles => snapshot.subtitles,
        }
    }

    /// Chooses a track by its id, or `None` for no subtitles, or for the film's own choice of sound.
    pub fn select(&mut self, kind: Kind, track: Option<i64>) {
        let Some(engine) = &self.engine else { return };
        let index = |id: i64| i32::try_from(id).unwrap_or(-1);
        match (kind, track) {
            (Kind::Audio, Some(id)) => engine.set_audio_track(index(id)),
            (Kind::Audio, None) => {
                let list = engine.audio_tracks();
                if let Some(own) = list.iter().find(|track| track.is_default).or(list.first()) {
                    engine.set_audio_track(own.index);
                }
            }
            (Kind::Subtitles, Some(id)) => engine.set_subtitle_track(index(id), false),
            (Kind::Subtitles, None) => engine.set_subtitle_track(-1, false),
        }
    }

    pub fn chapters(&self) -> Vec<Chapter> {
        self.snapshot().chapters
    }

    /// Whether a new picture is waiting, so the window should draw.
    pub fn waiting(&self) -> bool {
        self.shared.fresh.load(Ordering::Acquire)
    }

    /// The newest picture, at the size it was made.
    pub fn frame(&mut self) -> Option<&Arc<VideoFrame>> {
        self.shared.fresh.store(false, Ordering::Release);
        self.frame = self.engine.as_ref().and_then(|engine| engine.latest_frame());
        self.frame.as_ref()
    }

    /// The subtitles to show now, words or pictures.
    pub fn cues(&self) -> Vec<Cue> {
        self.engine.as_ref().map(|engine| engine.active_cues(false)).unwrap_or_default()
    }

    /// What this playing has done so far: pictures shown and dropped, the codecs, hardware decoding.
    pub fn stats(&self) -> Stats {
        self.engine.as_ref().map(|engine| engine.stats()).unwrap_or_default()
    }
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

fn options(start: f64) -> OpenOptions {
    OpenOptions { start_sec: start.max(0.0), ..OpenOptions::default() }
}

fn state(status: &Engine) -> State {
    match status {
        Engine::Idle | Engine::Opening => State::Loading,
        Engine::Playing => State::Playing,
        Engine::Paused => State::Paused,
        Engine::Ended => State::Ended,
        Engine::Failed(_) => State::Failed,
    }
}

fn stream(io: impl wmp_media::ByteSource, name: String) -> MediaSource {
    MediaSource::Stream { io: Box::new(io), name }
}

/// The last part of an address's path, which helps FFmpeg tell what the file is.
fn name(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|url| url.path_segments().and_then(|mut parts| parts.next_back().map(str::to_owned)))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "film".into())
}

/// What an address turned out to be.
enum Asked {
    File(Ranged),
    Hls(Playlist),
}

/// Asks the server for the start of an address, and reads a playlist when that is what it is.
fn ask(agent: &Agent, url: &str) -> Result<Asked, String> {
    use std::io::Read;
    let mut file = Ranged::new(agent.clone(), url);
    let kind = file.kind().map_err(|error| format!("The movie can't be reached: {error}."))?.map(str::to_owned);
    if !remote::is_playlist(kind.as_deref(), url) {
        return Ok(Asked::File(file));
    }
    let mut text = Vec::new();
    file.take(16 << 20)
        .read_to_end(&mut text)
        .map_err(|error| format!("The movie's playlist stopped coming: {error}."))?;
    let url = url::Url::parse(url).map_err(|error| format!("The movie's address is wrong: {error}."))?;
    Playlist::from_text(agent, &url, &text).map(Asked::Hls)
}

#[cfg(test)]
mod tests;
