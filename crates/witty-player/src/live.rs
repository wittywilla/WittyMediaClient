//! A live channel's HLS: a playlist that keeps growing at its end and is let go of at its start.
//!
//! The server makes a channel in runs (a programme, a break, the next programme), each with an init segment of its own.
//! The engine is handed one run at a time ([`Run`]), and when it has played it, the next is opened ([`keep`]). A thread
//! reads the playlist again as it grows, also while the picture is paused: the server ends a stream nobody asks for,
//! and what was kept is what a viewer can go back to.
//!
//! Times are the stream's own clock, in seconds since 1970, which the playlist says with each run.

use std::io::{self, Read, Seek, SeekFrom};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ureq::Agent;
use url::Url;

use crate::remote::{self, Trouble};

/// How many segments are left between the picture and the end of the playlist, so that one that is late isn't missed.
const HELD_BACK: usize = 3;
/// How long the playlist may fail, or stay as it is, before the channel is given up.
const GIVEN_UP: Duration = Duration::from_secs(45);

/// Where a live stream is opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LiveStart {
    /// What is on now.
    Edge,
    /// The oldest that is kept.
    Oldest,
    /// A moment of the stream's clock, or as near as is kept.
    At(f64),
}

/// What can be played of a live stream now, on its own clock.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveWindow {
    pub start: f64,
    /// As near to now as the picture goes.
    pub end: f64,
    /// The stream is over: nothing comes after its end.
    pub over: bool,
}

/// One segment.
#[derive(Clone, Debug, PartialEq)]
struct Part {
    /// Its number, which it keeps for as long as it is there.
    number: u64,
    /// The number of its run.
    run: u64,
    url: Url,
    init: Option<Url>,
    at: f64,
    length: f64,
}

/// The playlist as last read.
#[derive(Default)]
struct Held {
    parts: Vec<Part>,
    target: f64,
    over: bool,
    /// The app has let go of the stream.
    stopped: bool,
    /// The engine has played its run.
    played: bool,
    /// Why the channel can't go on.
    error: Option<String>,
}

/// A live stream, shared by the thread that keeps it, the engine that reads it and the player.
pub(crate) struct Live {
    agent: Agent,
    url: Url,
    held: Mutex<Held>,
    changed: Condvar,
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64()
}

/// The segments of a playlist. Those that were there before keep their time; the rest have it from the playlist, or
/// follow on from the one before.
fn parts(url: &Url, list: &m3u8_rs::MediaPlaylist, before: &[Part]) -> Result<Vec<Part>, String> {
    let join = |uri: &str| url.join(uri).map_err(|error| format!("A segment's address is wrong: {error}."));
    let whole: f64 = list.segments.iter().map(|segment| f64::from(segment.duration)).sum();
    let mut run = list.discontinuity_sequence;
    let mut init = None;
    let mut at = now() - whole;
    let mut out = Vec::with_capacity(list.segments.len());
    for (index, segment) in list.segments.iter().enumerate() {
        let number = list.media_sequence + index as u64;
        if segment.discontinuity && index > 0 {
            run += 1;
        }
        if let Some(map) = &segment.map {
            init = Some(join(&map.uri)?);
        }
        if let Some(said) = &segment.program_date_time {
            at = said.timestamp_millis() as f64 / 1000.0;
        } else if let Some(known) = before.iter().find(|part| part.number == number) {
            at = known.at;
        }
        let length = f64::from(segment.duration).max(0.0);
        out.push(Part { number, run, url: join(&segment.uri)?, init: init.clone(), at, length });
        at += length;
    }
    Ok(out)
}

/// The segment to begin with.
fn begin(parts: &[Part], over: bool, from: LiveStart) -> Option<&Part> {
    let edge = if over { 0 } else { parts.len().saturating_sub(HELD_BACK) };
    let edge = parts.get(edge).or(parts.last())?;
    match from {
        LiveStart::Oldest => parts.first(),
        LiveStart::Edge => Some(edge),
        LiveStart::At(at) => {
            let found = parts.iter().rev().find(|part| part.at <= at + 1e-3).or(parts.first())?;
            Some(if !over && found.number > edge.number { edge } else { found })
        }
    }
}

impl Live {
    /// Reads the playlist for the first time, on a thread that may wait: the server answers once it has something.
    pub(crate) fn open(agent: &Agent, url: &str) -> Result<Arc<Self>, String> {
        let mut url = Url::parse(url).map_err(|error| format!("The channel's address is wrong: {error}."))?;
        let mut text = remote::text(agent, &url)?;
        // Of a ladder, the best rung.
        if let Ok(m3u8_rs::Playlist::MasterPlaylist(ladder)) = m3u8_rs::parse_playlist_res(&text) {
            let best = ladder.variants.iter().filter(|rung| !rung.is_i_frame).max_by_key(|rung| rung.bandwidth);
            let best = best.ok_or("The channel has nothing to play.")?;
            url = url.join(&best.uri).map_err(|error| format!("A rung's address is wrong: {error}."))?;
            text = remote::text(agent, &url)?;
        }
        let live = Self { agent: agent.clone(), url, held: Mutex::new(Held::default()), changed: Condvar::new() };
        live.take(&text)?;
        Ok(Arc::new(live))
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps a playlist as it is now. Whether anything was new in it.
    fn take(&self, text: &[u8]) -> Result<bool, String> {
        let Ok(m3u8_rs::Playlist::MediaPlaylist(list)) = m3u8_rs::parse_playlist_res(text) else {
            return Err("The channel's playlist can't be read.".into());
        };
        let mut held = self.held();
        let parts = parts(&self.url, &list, &held.parts)?;
        let fresh = parts.last().map(|part| part.number) != held.parts.last().map(|part| part.number)
            || list.end_list != held.over;
        held.parts = parts;
        held.target = (list.target_duration as f64).clamp(1.0, 20.0);
        held.over = list.end_list;
        drop(held);
        self.changed.notify_all();
        Ok(fresh)
    }

    /// The app is done with it: the thread ends, and so does a read that waits.
    pub(crate) fn stop(&self) {
        self.held().stopped = true;
        self.changed.notify_all();
    }

    /// The engine has come to the end of what it was given.
    pub(crate) fn played(&self) {
        self.held().played = true;
        self.changed.notify_all();
    }

    /// The server can't make the channel's stream: nothing more is waited for.
    fn cannot(&self) {
        self.held().error = Some(remote::UNPLAYABLE.into());
        self.changed.notify_all();
    }

    pub(crate) fn error(&self) -> Option<String> {
        self.held().error.clone()
    }

    pub(crate) fn window(&self) -> LiveWindow {
        let held = self.held();
        let end = begin(&held.parts, held.over, LiveStart::Edge);
        let last = held.parts.last();
        LiveWindow {
            start: held.parts.first().map_or(0.0, |part| part.at),
            end: if held.over {
                last.map_or(0.0, |part| part.at + part.length)
            } else {
                end.map_or(0.0, |part| part.at)
            },
            over: held.over,
        }
    }

    /// The run to give the engine for a moment, the time it starts at, and how far into it the moment is.
    pub(crate) fn run(self: &Arc<Self>, from: LiveStart) -> Option<(Run, f64, f64)> {
        let mut held = self.held();
        held.played = false;
        let first = begin(&held.parts, held.over, from)?.clone();
        drop(held);
        let into = match from {
            LiveStart::At(at) => (at - first.at).clamp(0.0, (first.length - 0.1).max(0.0)),
            LiveStart::Edge | LiveStart::Oldest => 0.0,
        };
        Some((Run::new(self.clone(), &first), first.at, into))
    }

    /// The first segment after a run the engine has played, once there is one. `None` when the stream is over.
    fn after(&self, number: u64) -> Option<f64> {
        let mut held = self.held();
        loop {
            if held.stopped || held.error.is_some() {
                return None;
            }
            if let Some(part) = held.parts.iter().find(|part| part.number >= number) {
                return Some(part.at);
            }
            if held.over {
                return None;
            }
            held = self.changed.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// Keeps the playlist fresh until the stream is let go of, and says each time a run was played (`next`, with the time
/// that comes after it, or `None` when the stream is over). Blocks its thread.
pub(crate) fn keep(live: &Arc<Live>, reached: impl Fn() -> u64, next: impl Fn(Option<f64>), wake: impl Fn()) {
    let mut good = Instant::now();
    let mut due = Instant::now() + Duration::from_secs(1);
    loop {
        let mut held = live.held();
        let played = loop {
            if held.stopped {
                return;
            }
            if std::mem::take(&mut held.played) {
                break true;
            }
            let left = due.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break false;
            }
            held = live.changed.wait_timeout(held, left).unwrap_or_else(PoisonError::into_inner).0;
        };
        let (over, target) = (held.over, held.target);
        drop(held);
        if played {
            // Nothing is there yet only at the very end; the next look at the playlist may bring it.
            let number = reached();
            let held = live.held();
            let there = held.parts.iter().any(|part| part.number >= number);
            drop(held);
            if there || over {
                next(live.after(number));
            } else {
                live.held().played = true;
                std::thread::sleep(Duration::from_millis(250));
            }
        }
        if Instant::now() < due {
            continue;
        }
        if over {
            due = Instant::now() + Duration::from_secs(60);
            continue;
        }
        let read = remote::text(&live.agent, &live.url).and_then(|text| live.take(&text));
        match read {
            Ok(fresh) if fresh => {
                good = Instant::now();
                wake();
            }
            Ok(_) => {}
            Err(error) if remote::unplayable(&error) => {
                live.cannot();
                wake();
                return;
            }
            Err(error) => log::warn!("The channel's playlist didn't come: {error}"),
        }
        if good.elapsed() > GIVEN_UP {
            live.held().error = Some("The channel stopped coming from the server.".into());
            live.changed.notify_all();
            wake();
            return;
        }
        due = Instant::now() + Duration::from_secs_f64((target / 2.0).clamp(0.5, 5.0));
    }
}

/// One run of a stream as the bytes of one fragmented MP4, from one segment on.
pub(crate) struct Run {
    live: Arc<Live>,
    run: u64,
    init: Option<Url>,
    /// The next segment to fetch.
    next: u64,
    /// Where the player reads how far this run got, for what comes after it.
    reached: Arc<std::sync::atomic::AtomicU64>,
    /// What was read. Only the beginning and the last pieces are kept: the engine looks back a little while it opens.
    pieces: Vec<(u64, Vec<u8>)>,
    end: u64,
    at: u64,
    done: bool,
    trouble: Trouble,
}

/// How many pieces are held for the engine to go back in.
const PIECES: usize = 4;

impl Run {
    fn new(live: Arc<Live>, first: &Part) -> Self {
        Self {
            live,
            run: first.run,
            init: first.init.clone(),
            next: first.number,
            reached: Arc::new(first.number.into()),
            pieces: Vec::new(),
            end: 0,
            at: 0,
            done: false,
            trouble: Trouble::default(),
        }
    }

    pub(crate) fn trouble(&self) -> Trouble {
        self.trouble.clone()
    }

    pub(crate) fn reached(&self) -> Arc<std::sync::atomic::AtomicU64> {
        self.reached.clone()
    }

    /// The next segment of this run, waiting for the server to make it. `None` when the run, or the stream, is over.
    fn wait(&mut self) -> Option<Url> {
        let mut held = self.live.held();
        loop {
            if held.stopped || held.error.is_some() {
                return None;
            }
            // One that is no longer kept is passed over by ending here: what comes after it is another stream of bytes.
            match held.parts.iter().find(|part| part.number >= self.next) {
                Some(part) if part.number == self.next && part.run == self.run => return Some(part.url.clone()),
                Some(_) => return None,
                None if held.over => return None,
                None => {}
            }
            held = self.live.changed.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Reads one more piece. `false` at the end.
    fn more(&mut self) -> io::Result<bool> {
        if self.done {
            return Ok(false);
        }
        let bytes = if let Some(init) = self.init.take() {
            remote::part(&self.live.agent, &init)
        } else {
            let Some(url) = self.wait() else {
                self.done = true;
                return Ok(false);
            };
            let mut tried = remote::part(&self.live.agent, &url);
            for wait in [300, 1000] {
                if tried.is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(wait));
                tried = remote::part(&self.live.agent, &url);
            }
            self.next += 1;
            self.reached.store(self.next, std::sync::atomic::Ordering::Release);
            if let Err(error) = &tried {
                // A segment that is lost is a hole: the run ends here, and the next begins after it.
                log::warn!("A part of the channel didn't come: {error}");
                if remote::unplayable(&error.to_string()) {
                    self.live.cannot();
                }
                self.done = true;
                return Ok(false);
            }
            tried
        };
        let bytes = bytes.inspect_err(|error| {
            if remote::unplayable(&error.to_string()) {
                self.live.cannot();
            }
            self.trouble.say(error);
        })?;
        let starts = self.end;
        self.end += bytes.len() as u64;
        self.pieces.push((starts, bytes));
        if self.pieces.len() > PIECES + 2 {
            // The first two stay: the init segment, and the first the engine looked at.
            self.pieces.remove(2);
        }
        Ok(true)
    }
}

impl Read for Run {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        while self.at >= self.end {
            if !self.more()? {
                return Ok(0);
            }
        }
        let found =
            self.pieces.iter().find(|(starts, bytes)| (*starts..*starts + bytes.len() as u64).contains(&self.at));
        let (starts, bytes) = found.ok_or_else(|| io::Error::other("That part of the channel is no longer held."))?;
        let from = (self.at - starts) as usize;
        let read = out.len().min(bytes.len() - from);
        out[..read].copy_from_slice(&bytes[from..from + read]);
        self.at += read as u64;
        Ok(read)
    }
}

impl Seek for Run {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(at) => at,
            SeekFrom::Current(by) => {
                self.at.checked_add_signed(by).ok_or_else(|| io::Error::other("Before the start."))?
            }
            SeekFrom::End(_) => return Err(io::Error::new(io::ErrorKind::Unsupported, "No length.")),
        };
        // Far ahead would be a wait for what hasn't been on yet.
        if target > self.end + (1 << 20) {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "Past what has been on."));
        }
        while target > self.end && self.more()? {}
        self.at = target;
        Ok(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(text: &str) -> m3u8_rs::MediaPlaylist {
        match m3u8_rs::parse_playlist_res(text.as_bytes()) {
            Ok(m3u8_rs::Playlist::MediaPlaylist(list)) => list,
            _ => panic!("not a media playlist"),
        }
    }

    const ROLLING: &str = "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:4\n#EXT-X-MEDIA-SEQUENCE:7\n\
        #EXT-X-DISCONTINUITY-SEQUENCE:2\n#EXT-X-MAP:URI=\"r2.mp4\"\n#EXT-X-PROGRAM-DATE-TIME:2023-11-14T22:13:20.000Z\n\
        #EXTINF:4.0,\nr2-3.m4s\n#EXTINF:4.0,\nr2-4.m4s\n#EXT-X-DISCONTINUITY\n#EXT-X-MAP:URI=\"r3.mp4\"\n\
        #EXT-X-PROGRAM-DATE-TIME:2023-11-14T22:13:28.000Z\n#EXTINF:4.0,\nr3-0.m4s\n#EXTINF:4.0,\nr3-1.m4s\n\
        #EXTINF:4.0,\nr3-2.m4s\n";

    #[test]
    fn a_rolling_playlist_is_read() {
        let url = Url::parse("http://server/live/index.m3u8").unwrap();
        let parts = parts(&url, &list(ROLLING), &[]).unwrap();
        assert_eq!(
            parts.iter().map(|part| (part.number, part.run)).collect::<Vec<_>>(),
            [(7, 2), (8, 2), (9, 3), (10, 3), (11, 3)]
        );
        assert_eq!(parts[0].at, 1_700_000_000.0);
        assert_eq!(parts[4].at, 1_700_000_016.0);
        assert!(parts[3].init.as_ref().unwrap().path().ends_with("r3.mp4"));
    }

    #[test]
    fn it_begins_a_little_before_now_and_never_after() {
        let url = Url::parse("http://server/live/index.m3u8").unwrap();
        let parts = parts(&url, &list(ROLLING), &[]).unwrap();
        assert_eq!(begin(&parts, false, LiveStart::Edge).unwrap().number, 9);
        assert_eq!(begin(&parts, false, LiveStart::At(2_000_000_000.0)).unwrap().number, 9);
        assert_eq!(begin(&parts, false, LiveStart::At(1_700_000_005.0)).unwrap().number, 8);
        assert_eq!(begin(&parts, false, LiveStart::At(5.0)).unwrap().number, 7);
        assert_eq!(begin(&parts, false, LiveStart::Oldest).unwrap().number, 7);
    }
}
