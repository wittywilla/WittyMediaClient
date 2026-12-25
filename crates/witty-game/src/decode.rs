//! Packets into pictures, on a thread of its own. Only the newest picture is kept.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use ffmpeg_next::format::Pixel;
use ffmpeg_next::software::scaling;
use ffmpeg_next::util::color;
use ffmpeg_next::{Packet, codec, frame};

use crate::stream::Wake;

#[cfg(target_vendor = "apple")]
#[path = "videotoolbox.rs"]
mod hardware;

/// More packets than this waiting means this device can't keep up: the rest are left out up to a whole picture.
const MOST_WAITING: u64 = 6;

/// A picture of the game: NV12, or RGBA for what came as a JPEG.
#[derive(Debug, Default)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// The whole picture's bytes: the plane of Y and then the plane of U and V, or RGBA. No gaps between rows.
    pub bytes: Vec<u8>,
    pub rgba: bool,
    pub full_range: bool,
    /// Another number for every picture.
    pub serial: u64,
}

impl Picture {
    /// The plane of Y, and that of U and V.
    pub fn planes(&self) -> (&[u8], &[u8]) {
        self.bytes.split_at((self.width as usize * self.height as usize).min(self.bytes.len()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    H264,
    Vp8,
    Jpeg,
}

pub(crate) struct Coded {
    pub kind: Kind,
    pub data: Vec<u8>,
    /// It needs none before it.
    pub key: bool,
    pub came: Instant,
}

/// What the decoder found out, for the numbers on the screen.
#[derive(Default)]
pub(crate) struct Seen {
    newest: Mutex<Option<Arc<Picture>>>,
    waiting: AtomicU64,
    pub shown: AtomicU64,
    pub dropped: AtomicU64,
    /// Thousandths of a millisecond, the last picture's: decoding alone, and from the packet to the picture.
    pub decode_us: AtomicU64,
    pub delay_us: AtomicU64,
    /// A whole picture is needed to go on.
    pub lost: AtomicBool,
    /// Quarter turns, with the clock, that the picture is given.
    pub turns: AtomicU8,
}

impl Seen {
    pub fn newest(&self) -> Option<Arc<Picture>> {
        self.newest.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The bytes of a picture nobody looks at any more come back, to be used again.
    fn put(&self, picture: Picture) -> Option<Vec<u8>> {
        let old = self.newest.lock().unwrap_or_else(PoisonError::into_inner).replace(Arc::new(picture));
        old.and_then(Arc::into_inner).map(|old| old.bytes)
    }
}

/// The way to the decoder's thread, which ends when this is dropped.
pub(crate) struct Decoder {
    to: Sender<Coded>,
    seen: Arc<Seen>,
    /// Pictures are left out until a whole one comes.
    skipping: bool,
}

impl Decoder {
    pub fn new(seen: Arc<Seen>, wake: Wake) -> std::io::Result<Self> {
        wmp_media::init();
        let (to, packets) = channel();
        let its = seen.clone();
        std::thread::Builder::new().name("game-picture".into()).spawn(move || run(&packets, &its, &wake))?;
        Ok(Self { to, seen, skipping: true })
    }

    /// Takes a packet. `false` when a whole picture has to be asked for.
    pub fn take(&mut self, coded: Coded) -> bool {
        if self.seen.lost.swap(false, Ordering::AcqRel) {
            self.skipping = true;
        }
        if !coded.key && self.seen.waiting.load(Ordering::Acquire) > MOST_WAITING {
            self.skipping = true;
        }
        if self.skipping && !coded.key {
            self.seen.dropped.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        self.skipping = false;
        self.seen.waiting.fetch_add(1, Ordering::AcqRel);
        _ = self.to.send(coded);
        true
    }

    /// Packets were lost on the way: nothing is shown until a whole picture comes.
    pub fn broken(&mut self) {
        self.skipping = true;
    }
}

fn run(packets: &Receiver<Coded>, seen: &Seen, wake: &Wake) {
    let mut open: Option<(Kind, codec::decoder::Video)> = None;
    let mut scaler = None;
    // The graphics hardware decodes where it can. After one failure the processor does, for the rest of this stream.
    #[cfg(target_vendor = "apple")]
    let mut software = false;
    let mut spare = Vec::new();
    let mut serial = 0;
    while let Ok(coded) = packets.recv() {
        let left = seen.waiting.fetch_sub(1, Ordering::AcqRel) - 1;
        // A JPEG stands alone: with a newer one there, this one is of no use.
        if coded.kind == Kind::Jpeg && left > 0 {
            seen.dropped.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let started = Instant::now();
        if open.as_ref().is_none_or(|(kind, _)| *kind != coded.kind) {
            #[cfg(target_vendor = "apple")]
            let made = decoder(coded.kind, !software);
            #[cfg(not(target_vendor = "apple"))]
            let made = decoder(coded.kind, false);
            open = made.map(|decoder| (coded.kind, decoder));
        }
        let Some((_, decoder)) = &mut open else { continue };
        let mut packet = Packet::copy(&coded.data);
        if coded.key {
            packet.set_flags(codec::packet::Flags::KEY);
        }
        if let Err(error) = decoder.send_packet(&packet) {
            log::debug!("A picture of the game can't be read: {error}");
            seen.lost.store(true, Ordering::Release);
            #[cfg(target_vendor = "apple")]
            if !software && coded.kind == Kind::H264 {
                (software, open) = (true, None);
                continue;
            }
            decoder.flush();
            continue;
        }
        let mut frame = frame::Video::empty();
        let mut newest = None;
        while decoder.receive_frame(&mut frame).is_ok() {
            newest = Some(std::mem::replace(&mut frame, frame::Video::empty()));
        }
        let Some(frame) = newest else { continue };
        #[cfg(target_vendor = "apple")]
        let Some(frame) = hardware::in_memory(frame) else {
            (software, open) = (true, None);
            seen.lost.store(true, Ordering::Release);
            continue;
        };
        serial += 1;
        let Some(picture) = picture(&frame, &mut scaler, std::mem::take(&mut spare), serial) else { continue };
        let picture = turned(picture, seen.turns.load(Ordering::Relaxed));
        spare = seen.put(picture).unwrap_or_default();
        seen.shown.fetch_add(1, Ordering::Relaxed);
        seen.decode_us.store(started.elapsed().as_micros() as u64, Ordering::Relaxed);
        seen.delay_us.store(coded.came.elapsed().as_micros() as u64, Ordering::Relaxed);
        wake();
    }
}

#[cfg_attr(not(target_vendor = "apple"), allow(unused_variables, unused_mut))]
fn decoder(kind: Kind, graphics: bool) -> Option<codec::decoder::Video> {
    let id = match kind {
        Kind::H264 => codec::Id::H264,
        Kind::Vp8 => codec::Id::VP8,
        Kind::Jpeg => codec::Id::MJPEG,
    };
    let codec = ffmpeg_next::decoder::find(id)?;
    let mut context = codec::Context::new_with_codec(codec);
    context.set_flags(codec::Flags::LOW_DELAY);
    // Threads that share one picture add no delay; threads with a picture each would.
    let count = std::thread::available_parallelism().map_or(2, |cores| cores.get().clamp(1, 4));
    context.set_threading(codec::threading::Config {
        count,
        ..codec::threading::Config::kind(codec::threading::Type::Slice)
    });
    #[cfg(target_vendor = "apple")]
    if graphics && kind == Kind::H264 {
        hardware::use_on(&mut context);
    }
    context.decoder().video().map_err(|error| log::warn!("No decoder for the game's picture: {error}")).ok()
}

type Scaler = Option<scaling::Context>;

/// The decoder's picture with its rows together. What isn't plain 4:2:0 becomes RGBA.
fn picture(frame: &frame::Video, scaler: &mut Scaler, mut bytes: Vec<u8>, serial: u64) -> Option<Picture> {
    let (width, height) = (frame.width(), frame.height());
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return None;
    }
    bytes.clear();
    if frame.format() == Pixel::NV12 {
        let pairs = w.div_ceil(2) * 2;
        bytes.reserve(w * h + pairs * h.div_ceil(2));
        for row in frame.data(0).chunks(frame.stride(0)).take(h) {
            bytes.extend_from_slice(&row[..w]);
        }
        for row in frame.data(1).chunks(frame.stride(1)).take(h.div_ceil(2)) {
            bytes.extend_from_slice(&row[..pairs]);
        }
        let full_range = frame.color_range() == color::Range::JPEG;
        return Some(Picture { width, height, bytes, rgba: false, full_range, serial });
    }
    // A JPEG's colours are those of standard television, which the scaler knows and the window doesn't.
    if frame.format() == Pixel::YUV420P {
        bytes.reserve(w * h + w.div_ceil(2) * h.div_ceil(2) * 2);
        for row in frame.data(0).chunks(frame.stride(0)).take(h) {
            bytes.extend_from_slice(&row[..w]);
        }
        let half = w.div_ceil(2);
        let (u, v) = (frame.data(1).chunks(frame.stride(1)), frame.data(2).chunks(frame.stride(2)));
        for (u, v) in u.zip(v).take(h.div_ceil(2)) {
            bytes.extend(u[..half].iter().zip(&v[..half]).flat_map(|(u, v)| [*u, *v]));
        }
        let full_range = frame.color_range() == color::Range::JPEG;
        return Some(Picture { width, height, bytes, rgba: false, full_range, serial });
    }
    let made = scaler.take().filter(|made| {
        let from = made.input();
        (from.format, from.width, from.height) == (frame.format(), width, height)
    });
    let made = match made {
        Some(made) => made,
        None => scaling::Context::get(
            frame.format(),
            width,
            height,
            Pixel::RGBA,
            width,
            height,
            scaling::Flags::FAST_BILINEAR,
        )
        .ok()?,
    };
    let made = scaler.insert(made);
    let mut out = frame::Video::empty();
    made.run(frame, &mut out).ok()?;
    bytes.reserve(w * h * 4);
    for row in out.data(0).chunks(out.stride(0)).take(h) {
        bytes.extend_from_slice(&row[..w * 4]);
    }
    Some(Picture { width, height, bytes, rgba: true, full_range: true, serial })
}

/// Turns a plane of `w` by `h` things of `N` bytes, by quarters with the clock.
fn turn<const N: usize>(from: &[u8], w: usize, h: usize, quarters: u8, to: &mut Vec<u8>) {
    let (things, _) = from.as_chunks::<N>();
    let (out_w, out_h) = if quarters % 2 == 1 { (h, w) } else { (w, h) };
    for y in 0..out_h {
        for x in 0..out_w {
            let (from_x, from_y) = match quarters {
                1 => (y, h - 1 - x),
                2 => (w - 1 - x, h - 1 - y),
                _ => (w - 1 - y, x),
            };
            to.extend_from_slice(&things[from_y * w + from_x]);
        }
    }
}

/// The picture as the game wants it held: some were made for a screen on its side.
fn turned(picture: Picture, quarters: u8) -> Picture {
    let quarters = quarters % 4;
    if quarters == 0 {
        return picture;
    }
    let (w, h) = (picture.width as usize, picture.height as usize);
    let mut bytes = Vec::with_capacity(picture.bytes.len());
    if picture.rgba {
        turn::<4>(&picture.bytes, w, h, quarters, &mut bytes);
    } else {
        let (y, uv) = picture.planes();
        turn::<1>(y, w, h, quarters, &mut bytes);
        turn::<2>(uv, w.div_ceil(2), h.div_ceil(2), quarters, &mut bytes);
    }
    let (width, height) =
        if quarters % 2 == 1 { (picture.height, picture.width) } else { (picture.width, picture.height) };
    Picture { width, height, bytes, ..picture }
}

/// Whether a picture of H.264 needs none before it: it has an IDR slice.
pub(crate) fn is_whole(annex_b: &[u8]) -> bool {
    annex_b.windows(4).any(|at| at[..3] == [0, 0, 1] && at[3] & 0x1f == 5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_turn_goes_with_the_clock() {
        // 1 2 3        4 1
        // 4 5 6   to   5 2
        //              6 3
        let mut out = Vec::new();
        turn::<1>(&[1, 2, 3, 4, 5, 6], 3, 2, 1, &mut out);
        assert_eq!(out, [4, 1, 5, 2, 6, 3]);
        out.clear();
        turn::<1>(&[1, 2, 3, 4, 5, 6], 3, 2, 3, &mut out);
        assert_eq!(out, [3, 6, 2, 5, 1, 4]);
        out.clear();
        turn::<1>(&[1, 2, 3, 4, 5, 6], 3, 2, 2, &mut out);
        assert_eq!(out, [6, 5, 4, 3, 2, 1]);
    }

    /// Three plain blue pictures, through whatever this computer decodes H.264 with.
    #[test]
    fn a_picture_of_h264_comes_out() {
        wmp_media::init();
        let data = include_bytes!("three-pictures.h264");
        let mut decoder = decoder(Kind::H264, true).expect("a decoder");
        decoder.send_packet(&Packet::copy(data)).expect("read");
        decoder.send_eof().expect("ended");
        let mut frame = frame::Video::empty();
        decoder.receive_frame(&mut frame).expect("a picture");
        #[cfg(target_vendor = "apple")]
        let frame = {
            assert_eq!(frame.format(), Pixel::VIDEOTOOLBOX, "the graphics hardware decodes it");
            hardware::in_memory(frame).expect("brought to memory")
        };
        let picture = picture(&frame, &mut None, Vec::new(), 1).expect("a picture");
        assert_eq!((picture.width, picture.height), (320, 240));
        let (y, uv) = picture.planes();
        assert_eq!((y.len(), uv.len()), (320 * 240, 320 * 120));
        assert!(y[0].abs_diff(98) < 8 && uv[0] > 160 && uv[1] < 110, "blue: {} {} {}", y[0], uv[0], uv[1]);
    }

    #[test]
    fn a_whole_picture_is_told_by_its_slice() {
        assert!(is_whole(&[0, 0, 0, 1, 0x67, 1, 0, 0, 1, 0x65, 9]));
        assert!(!is_whole(&[0, 0, 0, 1, 0x41, 9, 9]));
    }
}
