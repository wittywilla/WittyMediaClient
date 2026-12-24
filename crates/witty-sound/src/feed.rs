//! One file (or one part of a song) being decoded on a thread of its own, into a few seconds of sound that the mixer
//! takes from. Always two channels of `f32` at the output's rate, whatever the file has.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use ffmpeg_next as ffm;
use ffm::format::context::{Input, StreamIo};
use ffm::software::resampling;
use ffm::{ChannelLayout, Dictionary, codec, format, frame, media};
use witty_player::Chapter;
use witty_player::remote::{self, Hls, Playlist, Ranged, Trouble};
use wmp_media::formats::media_formats;
use wmp_media::player::ALLOWED_PROTOCOLS;

pub(crate) fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How loud a file says it is, from its own tags, in decibels to add and the highest sample it has.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loudness {
    pub track_db: Option<f32>,
    pub album_db: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_peak: Option<f32>,
}

/// What is known about a file once it is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub duration: Option<f64>,
    pub chapters: Vec<Chapter>,
    pub loudness: Loudness,
}

#[derive(Default)]
struct State {
    samples: VecDeque<f32>,
    /// The time in the file of the first sample waiting.
    at: f64,
    about: Option<About>,
    ended: bool,
    error: Option<String>,
    seek: Option<f64>,
}

struct Shared {
    state: Mutex<State>,
    /// The decoder waits here for room, or for somewhere else to go.
    room: Condvar,
    /// The mixer waits here for sound.
    ready: Condvar,
    stop: AtomicBool,
    rate: u32,
    /// How many samples may wait.
    most: usize,
}

/// Where the sound comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    /// The sign-in, for an address that carries none itself.
    pub token: Option<String>,
}

impl From<&str> for Source {
    fn from(url: &str) -> Self {
        Self { url: url.to_owned(), token: None }
    }
}

pub(crate) struct Feed(Arc<Shared>);

/// What [`Feed::take`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Took {
    Frames(usize),
    /// Nothing has come yet.
    Nothing,
    End,
}

impl Feed {
    /// Starts reading `source` from `start` seconds, keeping up to `seconds` of it ready.
    pub fn new(source: Source, start: f64, rate: u32, seconds: f64) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State { at: start, ..State::default() }),
            room: Condvar::new(),
            ready: Condvar::new(),
            stop: AtomicBool::new(false),
            rate,
            most: (seconds * f64::from(rate)) as usize * 2,
        });
        let own = shared.clone();
        let spawned = std::thread::Builder::new().name("witty-decode".into()).spawn(move || {
            if let Err(error) = run(&own, &source, start) {
                log::warn!("A sound can't be played: {error}");
                let mut state = lock(&own.state);
                state.error = Some(error);
                state.ended = true;
                own.ready.notify_all();
            }
        });
        if let Err(error) = spawned {
            let mut state = lock(&shared.state);
            state.error = Some(error.to_string());
            state.ended = true;
        }
        Self(shared)
    }

    /// Up to `frames` of what is waiting, put after what `out` has.
    pub fn take(&self, frames: usize, out: &mut Vec<f32>) -> Took {
        let mut state = lock(&self.0.state);
        if state.seek.is_some() {
            return Took::Nothing;
        }
        let n = (frames * 2).min(state.samples.len()) & !1;
        if n == 0 {
            return if state.ended { Took::End } else { Took::Nothing };
        }
        out.extend(state.samples.drain(..n));
        state.at += (n / 2) as f64 / f64::from(self.0.rate);
        self.0.room.notify_all();
        Took::Frames(n / 2)
    }

    /// Frames waiting now, and whether nothing comes after them.
    pub fn waiting(&self) -> (usize, bool) {
        let state = lock(&self.0.state);
        if state.seek.is_some() { (0, false) } else { (state.samples.len() / 2, state.ended) }
    }

    /// Enough waits to start without stopping again at once.
    pub fn is_ready(&self) -> bool {
        let (frames, ended) = self.waiting();
        ended || frames >= (self.0.rate as usize / 2).min(self.0.most / 4)
    }

    pub fn seek(&self, to: f64) {
        let mut state = lock(&self.0.state);
        state.samples.clear();
        state.at = to;
        state.ended = false;
        state.seek = Some(to);
        self.0.room.notify_all();
    }

    pub fn about(&self) -> Option<About> {
        lock(&self.0.state).about.clone()
    }

    pub fn error(&self) -> Option<String> {
        lock(&self.0.state).error.clone()
    }

    /// Waits a moment for more to come.
    pub fn wait(&self) {
        let state = lock(&self.0.state);
        if state.samples.is_empty() && !state.ended {
            let _ = self.0.ready.wait_timeout(state, std::time::Duration::from_millis(40));
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        let state = lock(&self.0.state);
        self.0.stop.store(true, Ordering::Release);
        drop(state);
        self.0.room.notify_all();
    }
}

/// What an address turned out to be.
enum Asked {
    Path(PathBuf),
    File,
    Hls(Arc<Playlist>),
}

fn options(protocols: &str) -> Dictionary<'static> {
    let mut options = Dictionary::new();
    options.set("format_whitelist", media_formats());
    options.set("protocol_whitelist", protocols);
    options
}

fn run(shared: &Arc<Shared>, source: &Source, start: f64) -> Result<(), String> {
    ffm::init().map_err(|error| error.to_string())?;
    let agent = source.token.as_deref().map_or_else(remote::agent, remote::agent_as);
    let mut first = None;
    let asked = if source.url.starts_with("file:") {
        let path = url::Url::parse(&source.url).ok().and_then(|url| url.to_file_path().ok());
        Asked::Path(path.ok_or("The copy's place can't be read.")?)
    } else {
        let mut file = Ranged::new(agent.clone(), &source.url);
        let kind = file.kind().map_err(|error| format!("It can't be reached: {error}."))?.map(str::to_owned);
        if remote::is_playlist(kind.as_deref(), &source.url) {
            Asked::Hls(Arc::new(Playlist::fetch(&agent, &source.url)?))
        } else {
            first = Some(file);
            Asked::File
        }
    };
    let mut from = start.max(0.0);
    // HLS is opened again for each place; anything else is opened once, and sought in.
    loop {
        let (mut input, base, trouble): (Input, f64, Option<Trouble>) = match &asked {
            Asked::Path(path) => {
                let stop = shared.clone();
                let input = format::input_with_interrupt_and_dictionary(
                    path,
                    move || stop.stop.load(Ordering::Acquire),
                    options(ALLOWED_PROTOCOLS),
                )
                .map_err(|error| format!("The copy can't be read: {error}."))?;
                (input, 0.0, None)
            }
            Asked::File => {
                let file = first.take().unwrap_or_else(|| Ranged::new(agent.clone(), &source.url));
                let trouble = file.trouble();
                (open(shared, file, &name(&source.url), &trouble)?, 0.0, Some(trouble))
            }
            Asked::Hls(playlist) => {
                let hls = Hls::new(agent.clone(), playlist.clone(), from);
                let (trouble, base) = (hls.trouble(), hls.starts_at());
                (open(shared, hls, "sound.mp4", &trouble)?, base, Some(trouble))
            }
        };
        let hls = match &asked {
            Asked::Hls(playlist) => Some(playlist.total()),
            _ => None,
        };
        publish(shared, &input, hls);
        match decode(shared, &mut input, base, from, hls.is_some(), trouble.as_ref())? {
            Some(again) => from = again,
            None => return Ok(()),
        }
    }
}

/// The last part of an address's path, which helps FFmpeg tell what the file is.
fn name(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|url| url.path_segments().and_then(|mut parts| parts.next_back().map(str::to_owned)))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "sound".into())
}

fn open(
    shared: &Arc<Shared>,
    io: impl std::io::Read + std::io::Seek + Send + 'static,
    name: &str,
    trouble: &Trouble,
) -> Result<Input, String> {
    let stop = shared.clone();
    let io = StreamIo::from_read_seek(io).map_err(|error| error.to_string())?;
    format::input_from_stream_with_interrupt(io, Some(name), Some(options("none")), move || {
        stop.stop.load(Ordering::Acquire)
    })
    .map_err(|error| trouble.said().unwrap_or_else(|| format!("This kind of file can't be played: {error}.")))
}

/// A number at the start of a tag, such as `-7.35 dB`.
fn number(words: &str) -> Option<f32> {
    let words = words.trim();
    let end = words.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))).unwrap_or(words.len());
    words[..end].parse::<f32>().ok().filter(|number| number.is_finite())
}

/// What the file says of itself. `hls` is the playlist's own length, when it is one.
fn publish(shared: &Shared, input: &Input, hls: Option<Option<f64>>) {
    let mut loudness = Loudness::default();
    let mut read = |key: &str, value: &str| match key.to_ascii_lowercase().as_str() {
        "replaygain_track_gain" => loudness.track_db = number(value),
        "replaygain_album_gain" => loudness.album_db = number(value),
        "replaygain_track_peak" => loudness.track_peak = number(value),
        "replaygain_album_peak" => loudness.album_peak = number(value),
        // Opus counts in 256ths of a decibel, from a level 5 dB lower.
        "r128_track_gain" => loudness.track_db = number(value).map(|gain| gain / 256.0 + 5.0),
        "r128_album_gain" => loudness.album_db = number(value).map(|gain| gain / 256.0 + 5.0),
        _ => {}
    };
    for (key, value) in input.metadata().iter() {
        read(key, value);
    }
    if let Some(stream) = input.streams().best(media::Type::Audio) {
        for (key, value) in stream.metadata().iter() {
            read(key, value);
        }
    }
    let chapters = input
        .chapters()
        .map(|chapter| Chapter {
            title: chapter.metadata().get("title").map(str::to_owned).filter(|title| !title.trim().is_empty()),
            start: (chapter.start() as f64 * f64::from(chapter.time_base())).max(0.0),
        })
        .collect();
    let own = (input.duration() > 0).then(|| input.duration() as f64 / 1e6);
    let about = About { duration: hls.unwrap_or(own), chapters, loudness };
    lock(&shared.state).about = Some(about);
    shared.ready.notify_all();
}

/// Decodes from `from` until it is stopped (`None`), or a source that can't be sought in has to be opened somewhere
/// else (where).
fn decode(
    shared: &Shared,
    input: &mut Input,
    base: f64,
    from: f64,
    again: bool,
    trouble: Option<&Trouble>,
) -> Result<Option<f64>, String> {
    let (index, unit, parameters, begins) = {
        let stream = input.streams().best(media::Type::Audio).ok_or("There is no sound in it.")?;
        let unit = f64::from(stream.time_base());
        let begins = stream.start_time();
        let begins = if begins == i64::MIN { 0.0 } else { begins as f64 * unit };
        (stream.index(), unit, stream.parameters(), begins)
    };
    let mut decoder = codec::Context::from_parameters(parameters)
        .and_then(|context| context.decoder().audio())
        .map_err(|error| format!("This kind of sound can't be played: {error}."))?;
    let mut resampler: Option<(resampling::Context, format::Sample, u32, u16)> = None;
    // Sound before this is left out, so that a place is exact and not where a packet happens to start.
    let mut until = from;
    // Where the next frame is, when it doesn't say.
    let mut next = base;
    if !again && from > 0.0 {
        let to = ((from + begins) * 1e6) as i64;
        if input.seek(to, ..to).is_err() {
            log::debug!("Seeking to {from} failed, so it is read up to there.");
        } else {
            next = from;
        }
    }
    let mut block: Vec<f32> = Vec::new();
    loop {
        let mut wants: Option<f64> = None;
        let mut frame = frame::Audio::empty();
        let mut ended = false;
        while !ended && wants.is_none() {
            if shared.stop.load(Ordering::Acquire) {
                return Ok(None);
            }
            // The next packet of the sound, or the end.
            match input.packets().find(|(stream, _)| stream.index() == index) {
                Some((_, packet)) => {
                    if decoder.send_packet(&packet).is_err() {
                        continue;
                    }
                }
                None => {
                    ended = true;
                    let _ = decoder.send_eof();
                }
            }
            while decoder.receive_frame(&mut frame).is_ok() {
                if frame.channel_layout().is_empty() {
                    frame.set_channel_layout(ChannelLayout::default(i32::from(frame.channels())));
                }
                let rate = frame.rate().max(1);
                let at = frame.timestamp().map_or(next, |pts| base + pts as f64 * unit - begins);
                next = at + frame.samples() as f64 / f64::from(rate);
                if next <= until {
                    continue;
                }
                let shape = (frame.format(), frame.rate(), frame.channels());
                if resampler.as_ref().is_none_or(|(_, format, rate, channels)| (*format, *rate, *channels) != shape) {
                    resampler = resampling::Context::get(
                        frame.format(),
                        frame.channel_layout(),
                        frame.rate(),
                        format::Sample::F32(format::sample::Type::Packed),
                        ChannelLayout::STEREO,
                        shared.rate,
                    )
                    .ok()
                    .map(|context| (context, shape.0, shape.1, shape.2));
                }
                let Some((context, ..)) = resampler.as_mut() else { continue };
                // Room for all of it at the output's rate, and for what the resampler still holds.
                let room = frame.samples() * shared.rate as usize / rate as usize + 256;
                let mut out =
                    frame::Audio::new(format::Sample::F32(format::sample::Type::Packed), room, ChannelLayout::STEREO);
                if context.run(&frame, &mut out).is_err() {
                    continue;
                }
                block.clear();
                floats(&out, &mut block);
                let mut starts = at;
                if at < until {
                    let early = (((until - at) * f64::from(shared.rate)).round() as usize * 2).min(block.len());
                    block.drain(..early);
                    starts = until;
                }
                until = 0.0;
                wants = give(shared, &block, starts);
                if wants.is_some() || shared.stop.load(Ordering::Acquire) {
                    break;
                }
            }
        }
        if ended && wants.is_none() {
            if let Some(words) = trouble.and_then(Trouble::said) {
                return Err(words);
            }
            if let Some((context, ..)) = resampler.as_mut()
                && context.delay().is_some()
            {
                let mut out =
                    frame::Audio::new(format::Sample::F32(format::sample::Type::Packed), 4096, ChannelLayout::STEREO);
                if context.flush(&mut out).is_ok() {
                    block.clear();
                    floats(&out, &mut block);
                    wants = give(shared, &block, next);
                }
            }
            // At the end: nothing to do until it is asked for somewhere else, or not wanted any more.
            let mut state = lock(&shared.state);
            state.ended = wants.is_none();
            shared.ready.notify_all();
            while wants.is_none() {
                if shared.stop.load(Ordering::Acquire) {
                    return Ok(None);
                }
                wants = state.seek.take();
                if wants.is_none() {
                    state = shared.room.wait(state).unwrap_or_else(PoisonError::into_inner);
                }
            }
        }
        let Some(to) = wants else { return Ok(None) };
        if again {
            return Ok(Some(to));
        }
        let place = ((to + begins) * 1e6) as i64;
        input.seek(place, ..place).map_err(|error| format!("It can't go to that place: {error}."))?;
        decoder.flush();
        resampler = None;
        until = to;
        next = to;
    }
}

fn floats(frame: &frame::Audio, out: &mut Vec<f32>) {
    let bytes = frame.samples() * 8;
    if bytes == 0 {
        return;
    }
    out.extend(frame.data(0)[..bytes].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
}

/// Hands sound to the mixer, waiting for room. Says where to go when it was asked for somewhere else meanwhile.
fn give(shared: &Shared, samples: &[f32], at: f64) -> Option<f64> {
    let mut state = lock(&shared.state);
    loop {
        if shared.stop.load(Ordering::Acquire) {
            return None;
        }
        if let Some(to) = state.seek.take() {
            return Some(to);
        }
        if state.samples.len() < shared.most {
            break;
        }
        state = shared.room.wait(state).unwrap_or_else(PoisonError::into_inner);
    }
    if state.samples.is_empty() {
        state.at = at;
    }
    state.samples.extend(samples);
    shared.ready.notify_all();
    None
}
