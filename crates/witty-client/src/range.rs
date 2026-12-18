//! A file on the server read in pieces: what the visualizer needs to decode the music beside the player. The playback
//! address answers `Range` requests when the playback is direct.

use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::sync::Mutex;

use ureq::Agent;
use witty_visualizer::MediaSource;

type Body = BufReader<Box<dyn Read + Send>>;

/// Reads from `url` at a place, asking again at a new place when it is moved, and knowing the length.
pub struct RangeSource {
    agent: Agent,
    url: String,
    length: u64,
    place: u64,
    /// The open answer, and the place its next byte is at.
    body: Mutex<Option<(u64, Body)>>,
}

impl RangeSource {
    pub fn open(agent: Agent, url: String) -> Result<Self, String> {
        let mut source = Self { agent, url, length: 0, place: 0, body: Mutex::new(None) };
        let (length, body) = source.request(0)?;
        source.length = length.ok_or("the server doesn't say how long the file is, so it can't be read in pieces")?;
        *source.body.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((0, body));
        Ok(source)
    }

    /// Asks for the file from `from`. Gives the whole file's length, if the answer says it.
    fn request(&self, from: u64) -> Result<(Option<u64>, Body), String> {
        let answer = self
            .agent
            .get(&self.url)
            .header("Range", format!("bytes={from}-"))
            .call()
            .map_err(|error| error.to_string())?;
        let status = answer.status().as_u16();
        // 206 is the piece asked for. A server that answers 200 sent the whole file: only fine from the start.
        if status != 206 && !(status == 200 && from == 0) {
            return Err(format!("the server answered {status}, so the file can't be read in pieces"));
        }
        let header = |name: &str| answer.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
        let length = header("content-range")
            .and_then(|range| range.rsplit('/').next().and_then(|total| total.parse().ok()))
            .or_else(|| (status == 200).then(|| header("content-length")?.parse().ok()).flatten());
        let reader: Box<dyn Read + Send> = Box::new(answer.into_body().into_reader());
        Ok((length, BufReader::with_capacity(64 * 1024, reader)))
    }
}

impl Read for RangeSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.place >= self.length {
            return Ok(0);
        }
        let place = self.place;
        let slot = self.body.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner());
        if slot.as_ref().is_none_or(|(at, _)| *at != place) {
            let (_, body) = self.request(place).map_err(io::Error::other)?;
            *self.body.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((place, body));
        }
        let slot = self.body.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner());
        let (at, body) = slot.as_mut().expect("opened above");
        let read = body.read(buf)?;
        *at += read as u64;
        self.place += read as u64;
        Ok(read)
    }
}

impl Seek for RangeSource {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::Current(by) => self.place.checked_add_signed(by),
            SeekFrom::End(by) => self.length.checked_add_signed(by),
        };
        self.place = target.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "before the start"))?;
        Ok(self.place)
    }
}

impl MediaSource for RangeSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.length)
    }
}
