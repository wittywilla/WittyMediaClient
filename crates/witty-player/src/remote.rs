//! Reading what the server sends, for the engine. The engine reads bytes and seeks in them; it never reaches the network
//! itself (WittyMediaPlayer is built with no network code at all), so this is the one place that does.
//!
//! - A file (direct play, or a copy made on the fly): [`Ranged`] reads it by HTTP `Range` requests, keeps one response
//!   open while reading on, skips short gaps forward on the same response, and asks again from the new place for
//!   anything else.
//! - The server's HLS (what it converts): [`Hls`] reads the playlist (the best rung of a ladder) and hands the engine
//!   the init segment and then the media segments one after the other, as one fragmented MP4. A time far away is a new
//!   [`Hls`] from the segment it falls in (see `Player::seek`), so nothing past what was read has to be known in bytes.
//!
//! Both are lazy: nothing is asked of the server until the engine first reads, which is on its own thread.

use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ureq::Agent;
use ureq::BodyReader;
use url::Url;

/// How long the server may say nothing on an open response.
const SILENCE: Duration = Duration::from_secs(30);
/// A gap forward this short is read through and dropped rather than asked for again.
const SKIP: u64 = 512 * 1024;
/// The most one segment may be: far more than any rung of any ladder, and a limit against a server gone wrong.
const LARGEST_SEGMENT: u64 = 1 << 30;
/// How long a playlist that is still growing may keep the next segment waiting.
const GROWING_WAIT: Duration = Duration::from_secs(90);

/// What the engine's HTTP is made with: the same TLS as the client's own calls.
pub fn agent() -> Agent {
    #[expect(deprecated, reason = "the replacement needs CMake for every target")]
    let tls = rustls::crypto::ring::default_provider();
    // Only the first call anywhere sets it, and they all set the same one.
    let _ = tls.install_default();
    Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(8)))
        .timeout_per_read(Some(SILENCE))
        .http_status_as_error(false)
        .user_agent(concat!("WittyMediaClient/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn failed(what: impl std::fmt::Display) -> io::Error {
    io::Error::other(what.to_string())
}

/// Whether an answer is a playlist: by its type, or, for a server that doesn't say, by its name.
pub fn is_playlist(content_type: Option<&str>, url: &str) -> bool {
    let kind = content_type.unwrap_or_default().to_ascii_lowercase();
    kind.contains("mpegurl") || Url::parse(url).is_ok_and(|url| url.path().to_ascii_lowercase().ends_with(".m3u8"))
}

/// A file on the server, read by `Range` requests.
pub struct Ranged {
    agent: Agent,
    url: String,
    /// Where the next byte read is.
    at: u64,
    len: Option<u64>,
    /// The open response, which is at `at`.
    body: Option<BodyReader<'static>>,
    /// The server answers `Range` (it said 206 once). Until it's known, it is hoped for.
    ranges: bool,
    /// Asked past the end.
    past_end: bool,
    /// What the server said the file is, on its first answer.
    kind: Option<String>,
}

impl Ranged {
    pub fn new(agent: Agent, url: &str) -> Self {
        Self { agent, url: url.to_owned(), at: 0, len: None, body: None, ranges: true, past_end: false, kind: None }
    }

    /// How long the file is, once the server has said.
    pub fn size(&self) -> Option<u64> {
        self.len
    }

    /// Asks the server for the start of the file, and says what it says the file is.
    pub fn kind(&mut self) -> io::Result<Option<&str>> {
        if self.body.is_none() && self.kind.is_none() {
            self.connect()?;
        }
        Ok(self.kind.as_deref())
    }

    /// Asks for the file from `at` on.
    fn connect(&mut self) -> io::Result<()> {
        self.body = None;
        self.past_end = false;
        let answer = self.agent.get(&self.url).header("Range", format!("bytes={}-", self.at)).call().map_err(failed)?;
        let header = |name: &str| answer.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
        if self.kind.is_none() {
            self.kind = header("content-type");
        }
        match answer.status().as_u16() {
            206 => {
                self.ranges = true;
                // `bytes 100-199/1000`
                if let Some(total) = header("content-range")
                    .and_then(|range| range.rsplit('/').next().and_then(|total| total.trim().parse().ok()))
                {
                    self.len = Some(total);
                }
                self.body = Some(answer.into_body().into_reader());
            }
            200 => {
                // The whole file, from its start: what was asked for is further on.
                self.ranges = false;
                self.len = header("content-length").and_then(|len| len.trim().parse().ok());
                let mut body = answer.into_body().into_reader();
                let skipped = io::copy(&mut (&mut body).take(self.at), &mut io::sink())?;
                if skipped < self.at {
                    self.past_end = true;
                    return Ok(());
                }
                self.body = Some(body);
            }
            416 => self.past_end = true,
            status => return Err(failed(format!("The server answered {status} for the film."))),
        }
        Ok(())
    }
}

impl Read for Ranged {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() || self.past_end || self.len.is_some_and(|len| self.at >= len) {
            return Ok(0);
        }
        if self.body.is_none() {
            self.connect()?;
        }
        let Some(body) = &mut self.body else { return Ok(0) };
        let read = body.read(out)?;
        self.at += read as u64;
        Ok(read)
    }
}

impl Seek for Ranged {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(at) => at,
            SeekFrom::Current(by) => self.at.checked_add_signed(by).ok_or_else(|| failed("Before the start."))?,
            SeekFrom::End(by) => {
                if self.len.is_none() && self.body.is_none() {
                    self.connect()?;
                }
                let len = self.len.ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "No length."))?;
                len.checked_add_signed(by).ok_or_else(|| failed("Before the start."))?
            }
        };
        if target == self.at {
            return Ok(target);
        }
        match &mut self.body {
            Some(body) if target > self.at && target - self.at <= SKIP => {
                let gap = target - self.at;
                let skipped = io::copy(&mut body.take(gap), &mut io::sink())?;
                self.at += skipped;
                if skipped < gap {
                    self.body = None;
                    self.at = target;
                }
            }
            _ => {
                self.body = None;
                self.past_end = false;
                self.at = target;
            }
        }
        Ok(self.at)
    }
}

/// One media segment of a playlist.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub url: Url,
    /// In seconds from the start of the title.
    pub start: f64,
    pub length: f64,
}

/// A media playlist, as read.
#[derive(Clone, Debug, PartialEq)]
pub struct Playlist {
    pub url: Url,
    /// The fMP4 init segment (`EXT-X-MAP`).
    pub init: Option<Url>,
    pub segments: Vec<Segment>,
    /// It has its end (`EXT-X-ENDLIST`): nothing more will be added.
    pub ended: bool,
    /// The longest a segment is, in seconds.
    pub target: f64,
}

impl Playlist {
    /// Reads a playlist, and for a ladder the media playlist of its best rung.
    pub fn fetch(agent: &Agent, url: &str) -> Result<Self, String> {
        let url = Url::parse(url).map_err(|error| format!("The film's address is wrong: {error}."))?;
        let text = text(agent, &url)?;
        Self::from_text(agent, &url, &text)
    }

    /// A playlist read from its text: a ladder's best rung is read in turn.
    pub fn from_text(agent: &Agent, url: &Url, text: &[u8]) -> Result<Self, String> {
        match m3u8_rs::parse_playlist_res(text) {
            Ok(m3u8_rs::Playlist::MasterPlaylist(ladder)) => {
                let best = ladder
                    .variants
                    .iter()
                    .filter(|rung| !rung.is_i_frame)
                    .max_by_key(|rung| rung.bandwidth)
                    .ok_or("The server's playlist has nothing to play.")?;
                let rung = url.join(&best.uri).map_err(|error| format!("A rung's address is wrong: {error}."))?;
                let text = self::text(agent, &rung)?;
                Self::parse(&rung, &text)
            }
            Ok(m3u8_rs::Playlist::MediaPlaylist(_)) => Self::parse(url, text),
            Err(_) => Err("The server's playlist can't be read.".into()),
        }
    }

    /// A media playlist from its text.
    pub fn parse(url: &Url, text: &[u8]) -> Result<Self, String> {
        let Ok(m3u8_rs::Playlist::MediaPlaylist(list)) = m3u8_rs::parse_playlist_res(text) else {
            return Err("The server's playlist can't be read.".into());
        };
        let join = |uri: &str| url.join(uri).map_err(|error| format!("A segment's address is wrong: {error}."));
        let init =
            list.segments.iter().find_map(|segment| segment.map.as_ref()).map(|map| join(&map.uri)).transpose()?;
        let mut start = 0.0;
        let mut segments = Vec::with_capacity(list.segments.len());
        for segment in &list.segments {
            let length = f64::from(segment.duration).max(0.0);
            segments.push(Segment { url: join(&segment.uri)?, start, length });
            start += length;
        }
        Ok(Self { url: url.clone(), init, segments, ended: list.end_list, target: list.target_duration as f64 })
    }

    /// How long the title is, once the playlist has its end.
    pub fn total(&self) -> Option<f64> {
        self.ended.then(|| self.segments.last().map_or(0.0, |last| last.start + last.length))
    }

    /// The segment a time falls in: the last one for a time past the end.
    pub fn at(&self, seconds: f64) -> usize {
        self.segments.iter().rposition(|segment| segment.start <= seconds + 1e-6).unwrap_or(0)
    }
}

fn text(agent: &Agent, url: &Url) -> Result<Vec<u8>, String> {
    let answer = agent.get(url.as_str()).call().map_err(|error| format!("The server can't be reached: {error}."))?;
    if answer.status() != 200 {
        return Err(format!("The server answered {} for the film's playlist.", answer.status().as_u16()));
    }
    answer
        .into_body()
        .into_with_config()
        .limit(16 << 20)
        .read_to_vec()
        .map_err(|error| format!("The film's playlist stopped coming: {error}."))
}

/// Which piece of the stream: the init segment, or a media segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    Init,
    Media(usize),
}

/// The server's HLS as one stream of bytes, from one segment on.
pub struct Hls {
    agent: Agent,
    playlist: Arc<Playlist>,
    /// The first segment this stream has.
    first: usize,
    /// Each piece read so far, and where in the stream it starts.
    pieces: Vec<(Piece, u64)>,
    /// The piece in hand, and where it starts.
    held: Vec<u8>,
    held_at: u64,
    held_piece: Option<Piece>,
    at: u64,
    /// The stream has no more.
    done: bool,
}

impl Hls {
    /// The stream of a playlist from the segment that `seconds` falls in.
    pub fn new(agent: Agent, playlist: Arc<Playlist>, seconds: f64) -> Self {
        let first = playlist.at(seconds);
        Self {
            agent,
            playlist,
            first,
            pieces: Vec::new(),
            held: Vec::new(),
            held_at: 0,
            held_piece: None,
            at: 0,
            done: false,
        }
    }

    /// Where the stream starts, in seconds of the title.
    pub fn starts_at(&self) -> f64 {
        self.playlist.segments.get(self.first).map_or(0.0, |segment| segment.start)
    }

    /// The piece after one.
    fn after(&self, piece: Option<Piece>) -> Piece {
        match piece {
            None if self.playlist.init.is_some() => Piece::Init,
            None | Some(Piece::Init) => Piece::Media(self.first),
            Some(Piece::Media(at)) => Piece::Media(at + 1),
        }
    }

    /// Fetches a piece, waiting a while for a playlist that is still growing. `None` past the end.
    fn fetch(&mut self, piece: Piece) -> io::Result<Option<Vec<u8>>> {
        let url = match piece {
            Piece::Init => self.playlist.init.clone(),
            Piece::Media(at) => {
                let since = Instant::now();
                while at >= self.playlist.segments.len() && !self.playlist.ended {
                    if since.elapsed() > GROWING_WAIT {
                        return Err(failed("The server stopped making the film."));
                    }
                    // A converting server adds a segment every few seconds: look again in half that.
                    std::thread::sleep(Duration::from_secs_f64((self.playlist.target / 2.0).clamp(0.5, 5.0)));
                    let fresh = Playlist::fetch(&self.agent, self.playlist.url.as_str()).map_err(failed)?;
                    self.playlist = Arc::new(fresh);
                }
                self.playlist.segments.get(at).map(|segment| segment.url.clone())
            }
        };
        let Some(url) = url else { return Ok(None) };
        let answer = self.agent.get(url.as_str()).call().map_err(failed)?;
        if answer.status() != 200 {
            return Err(failed(format!("The server answered {} for a part of the film.", answer.status().as_u16())));
        }
        let bytes = answer.into_body().into_with_config().limit(LARGEST_SEGMENT).read_to_vec().map_err(failed)?;
        Ok(Some(bytes))
    }

    /// Holds the next piece after the one in hand. `false` at the end.
    fn next_piece(&mut self) -> io::Result<bool> {
        if self.done {
            return Ok(false);
        }
        let piece = self.after(self.held_piece);
        let starts = self.held_at + self.held.len() as u64;
        match self.fetch(piece)? {
            Some(bytes) => {
                if !self.pieces.iter().any(|(known, _)| *known == piece) {
                    self.pieces.push((piece, starts));
                }
                (self.held, self.held_at, self.held_piece) = (bytes, starts, Some(piece));
                Ok(true)
            }
            None => {
                self.done = true;
                Ok(false)
            }
        }
    }

    /// Holds a piece read before, again.
    fn again(&mut self, piece: Piece, starts: u64) -> io::Result<()> {
        let bytes = self.fetch(piece)?.ok_or_else(|| failed("A part of the film went away."))?;
        (self.held, self.held_at, self.held_piece, self.done) = (bytes, starts, Some(piece), false);
        Ok(())
    }
}

impl Read for Hls {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        loop {
            let end = self.held_at + self.held.len() as u64;
            if self.at >= self.held_at && self.at < end {
                let from = (self.at - self.held_at) as usize;
                let read = out.len().min(self.held.len() - from);
                out[..read].copy_from_slice(&self.held[from..from + read]);
                self.at += read as u64;
                return Ok(read);
            }
            if out.is_empty() || !self.next_piece()? {
                return Ok(0);
            }
        }
    }
}

impl Seek for Hls {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(at) => at,
            SeekFrom::Current(by) => self.at.checked_add_signed(by).ok_or_else(|| failed("Before the start."))?,
            // How long the whole stream is in bytes isn't known until it has all been read.
            SeekFrom::End(_) => return Err(io::Error::new(io::ErrorKind::Unsupported, "No length.")),
        };
        if target < self.held_at {
            // Back into a piece read before.
            let Some(&(piece, starts)) = self.pieces.iter().rev().find(|(_, starts)| *starts <= target) else {
                return Err(failed("Before the start."));
            };
            self.again(piece, starts)?;
        }
        // On, through what isn't held yet.
        while target >= self.held_at + self.held.len() as u64 && self.next_piece()? {}
        self.at = target;
        Ok(target)
    }
}

#[cfg(test)]
pub(crate) mod tests;
