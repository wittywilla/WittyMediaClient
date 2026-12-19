//! `wmp-media`'s player, fed from the server and read in the client's words.
//!
//! Opening an address asks the server what it is on a thread of its own (the window never waits on the network), then
//! hands the engine a [`Ranged`] file or an [`Hls`] stream. Far seeks in HLS open a new stream from the segment the time
//! falls in; the engine counts that stream's time from zero, so its start is added back ([`Opened::base`]).
//!
//! Nothing here runs a timer: the engine's waker says when its state changed, and its frame event when a new picture is
//! waiting. A paused or stopped player costs nothing.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use ureq::Agent;
use wmp_media::{AudioOutput, Event, MediaSource, NullSink, OpenOptions, Status as Engine, VideoFrame};

use crate::remote::{self, Hls, Playlist, Ranged};
use crate::{Chapter, Kind, Snapshot, State, Status, Track};

pub use wmp_media::{PlayerStats as Stats, SubtitleCue as Cue};

type Wake = Arc<dyn Fn() + Send + Sync>;

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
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
}

/// What the engine's threads reach.
#[derive(Default)]
struct Shared {
    wake: Mutex<Option<Wake>>,
    /// A picture the window hasn't taken.
    fresh: AtomicBool,
    opened: Mutex<Opened>,
}

impl Shared {
    fn wake(&self) {
        let wake = lock(&self.wake).clone();
        if let Some(wake) = wake {
            wake();
        }
    }
}

/// The one player.
pub struct Player {
    engine: Arc<wmp_media::Player>,
    agent: Agent,
    shared: Arc<Shared>,
    /// The picture last handed to the window.
    frame: Option<Arc<VideoFrame>>,
    volume: f64,
    muted: bool,
    stalls: AtomicU32,
    was_stalled: AtomicBool,
}

impl Player {
    /// A player that is heard, on this computer's sound device; one that plays in silence when there is none, and says.
    pub fn new() -> Self {
        let audio = AudioOutput::device().unwrap_or_else(|error| {
            log::warn!("No sound: {error}");
            NullSink::new()
        });
        Self::on(audio)
    }

    /// A player that is never heard: for tests and the self-test.
    pub fn silent() -> Self {
        Self::on(NullSink::new())
    }

    fn on(audio: Arc<AudioOutput>) -> Self {
        let shared = Arc::new(Shared::default());
        let engine = Arc::new(wmp_media::Player::new(audio));
        let events = shared.clone();
        engine.set_event_handler(move |event| {
            if event == Event::Frame {
                events.fresh.store(true, Ordering::Release);
            }
            events.wake();
        });
        let changes = shared.clone();
        engine.set_waker(move || changes.wake());
        Self {
            engine,
            agent: remote::agent(),
            shared,
            frame: None,
            volume: 1.0,
            muted: false,
            stalls: AtomicU32::new(0),
            was_stalled: AtomicBool::new(false),
        }
    }

    /// What wakes the window, from any thread, when there is a new picture or something new to read.
    pub fn wake_with(&mut self, wake: Box<dyn Fn() + Send + Sync>) {
        *lock(&self.shared.wake) = Some(Arc::from(wake));
    }

    /// Opens an address, `file://` for a copy on this device, and plays it from `start` seconds.
    pub fn open(&mut self, url: &str, start: f64) -> Result<(), String> {
        self.engine.stop();
        self.frame = None;
        self.stalls.store(0, Ordering::Relaxed);
        self.was_stalled.store(false, Ordering::Relaxed);
        let start = start.max(0.0);
        let generation = {
            let mut opened = lock(&self.shared.opened);
            *opened = Opened { generation: opened.generation + 1, ..Opened::default() };
            opened.generation
        };
        if url.starts_with("file:") {
            let path = url::Url::parse(url)
                .ok()
                .and_then(|url| url.to_file_path().ok())
                .ok_or("The copy's place can't be read.")?;
            self.engine.open_with(MediaSource::File(path), options(start));
            return Ok(());
        }
        url::Url::parse(url).map_err(|error| format!("The film's address is wrong: {error}."))?;
        lock(&self.shared.opened).asking = true;
        let (engine, agent, shared, url) =
            (self.engine.clone(), self.agent.clone(), self.shared.clone(), url.to_owned());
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
                    Ok(Asked::File(file)) => engine.open_with(stream(file, name(&url)), options(start)),
                    Ok(Asked::Hls(playlist)) => {
                        let playlist = Arc::new(playlist);
                        let hls = Hls::new(agent, playlist.clone(), start);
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
            .map_err(|error| format!("The film couldn't be opened: {error}."))?;
        Ok(())
    }

    /// Ends playing and lets go of the picture.
    pub fn stop(&mut self) {
        lock(&self.shared.opened).generation += 1;
        self.engine.stop();
        self.frame = None;
    }

    pub fn play(&mut self) {
        self.engine.set_paused(false);
    }

    pub fn pause(&mut self) {
        self.engine.set_paused(true);
    }

    /// Goes to a time of the title. In HLS, a time outside the segment in hand is a new stream from its own segment.
    pub fn seek(&mut self, seconds: f64) {
        let seconds = seconds.max(0.0);
        let mut opened = lock(&self.shared.opened);
        let Some(playlist) = opened.hls.clone() else {
            drop(opened);
            self.engine.seek(seconds);
            return;
        };
        let hls = Hls::new(self.agent.clone(), playlist, seconds);
        if (hls.starts_at() - opened.base).abs() < 1e-6 && seconds >= opened.base {
            // In the stream the engine has, which it can seek in.
            let base = opened.base;
            drop(opened);
            self.engine.seek(seconds - base);
            return;
        }
        opened.base = hls.starts_at();
        let base = opened.base;
        drop(opened);
        self.engine.open_with(stream(hls, "film.mp4".into()), options(seconds - base));
    }

    pub fn mute(&mut self, muted: bool) {
        self.muted = muted;
        self.engine.set_volume(if muted { 0.0 } else { self.volume });
    }

    /// From 0 to 1, apart from [`Player::mute`].
    pub fn volume(&self) -> f64 {
        self.volume
    }

    pub fn set_volume(&mut self, volume: f64) {
        self.volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 1.0 };
        if !self.muted {
            self.engine.set_volume(self.volume);
        }
    }

    /// 1 is normal. Kept for the next thing opened.
    pub fn speed(&self) -> f64 {
        self.engine.speed()
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.engine.set_speed(crate::within(speed));
    }

    /// Where it is, cheaply.
    pub fn status(&self) -> Status {
        let opened = lock(&self.shared.opened);
        let duration = opened.hls.as_ref().and_then(|hls| hls.total()).or_else(|| {
            let duration = self.engine.duration();
            (duration > 0.0).then_some(duration)
        });
        let state = if opened.error.is_some() {
            State::Failed
        } else if opened.asking {
            State::Loading
        } else {
            state(&self.engine.status())
        };
        Status { position: self.engine.position() + opened.base, duration, state }
    }

    /// Everything the controls show. It counts the times the picture waited for data, as it sees them start.
    pub fn snapshot(&self) -> Snapshot {
        let now = self.engine.state();
        let status = self.status();
        if now.stalled && !self.was_stalled.swap(true, Ordering::Relaxed) {
            self.stalls.fetch_add(1, Ordering::Relaxed);
        } else if !now.stalled {
            self.was_stalled.store(false, Ordering::Relaxed);
        }
        let error = lock(&self.shared.opened).error.clone().or(now.error);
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
            speed: now.speed,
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
        let index = |id: i64| i32::try_from(id).unwrap_or(-1);
        match (kind, track) {
            (Kind::Audio, Some(id)) => self.engine.set_audio_track(index(id)),
            (Kind::Audio, None) => {
                let list = self.engine.audio_tracks();
                if let Some(own) = list.iter().find(|track| track.is_default).or(list.first()) {
                    self.engine.set_audio_track(own.index);
                }
            }
            (Kind::Subtitles, Some(id)) => self.engine.set_subtitle_track(index(id), false),
            (Kind::Subtitles, None) => self.engine.set_subtitle_track(-1, false),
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
    pub fn frame(&mut self) -> Option<&VideoFrame> {
        self.shared.fresh.store(false, Ordering::Release);
        self.frame = self.engine.latest_frame();
        self.frame.as_deref()
    }

    /// The subtitles to show now, words or pictures.
    pub fn cues(&self) -> Vec<Cue> {
        self.engine.active_cues(false)
    }

    /// What this playing has done so far: pictures shown and dropped, the codecs, hardware decoding.
    pub fn stats(&self) -> Stats {
        self.engine.stats()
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
    let kind = file.kind().map_err(|error| format!("The film can't be reached: {error}."))?.map(str::to_owned);
    if !remote::is_playlist(kind.as_deref(), url) {
        return Ok(Asked::File(file));
    }
    let mut text = Vec::new();
    file.take(16 << 20)
        .read_to_end(&mut text)
        .map_err(|error| format!("The film's playlist stopped coming: {error}."))?;
    let url = url::Url::parse(url).map_err(|error| format!("The film's address is wrong: {error}."))?;
    Playlist::from_text(agent, &url, &text).map(Asked::Hls)
}

#[cfg(test)]
mod tests;
