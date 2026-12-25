//! The game's sound: decoded as it comes and played at once. It never runs far behind the picture: what would is dropped.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ffmpeg_next::format::{Sample, sample::Type};
use ffmpeg_next::software::resampling;
use ffmpeg_next::{ChannelLayout, Packet, codec, frame};
use wmp_media::{AudioOutput, NullSink};

/// How far behind sound may fall before some of it is left out, beyond what is held on purpose.
const BEHIND: f64 = 0.12;
/// The least that is held, so that packets a little apart don't leave holes.
const LEAST: f64 = 0.02;

pub(crate) struct Sound {
    out: Arc<AudioOutput>,
    opus: Option<codec::decoder::Audio>,
    resampler: Option<(u32, resampling::Context)>,
    /// How much is held before it plays, in seconds: more is smoother and later.
    hold: f64,
    over: AtomicBool,
    /// The time of the next sample, which the output's clock wants.
    at: f64,
}

impl Sound {
    /// `quiet` plays into nothing, for tests and a device without a speaker.
    pub fn new(quiet: bool, hold_ms: u32) -> Self {
        wmp_media::init();
        let out = if quiet {
            NullSink::new()
        } else {
            AudioOutput::device().unwrap_or_else(|error| {
                log::warn!("No sound for the game: {error}");
                NullSink::new()
            })
        };
        let opus = ffmpeg_next::decoder::find(codec::Id::OPUS).and_then(|codec| {
            let mut context = codec::Context::new_with_codec(codec);
            // SAFETY: the context isn't open yet, and these are plain fields of it.
            unsafe {
                (*context.as_mut_ptr()).sample_rate = 48_000;
                ffmpeg_next::ffi::av_channel_layout_default(&mut (*context.as_mut_ptr()).ch_layout, 2);
            }
            context.decoder().audio().map_err(|error| log::warn!("No Opus: {error}")).ok()
        });
        Self {
            out,
            opus,
            resampler: None,
            hold: f64::from(hold_ms) / 1000.0,
            over: AtomicBool::new(false),
            at: 0.0,
        }
    }

    pub fn set_volume(&self, volume: f32) {
        self.out.set_volume(f64::from(volume.clamp(0.0, 1.0)));
    }

    /// How long sound waits before it is heard, in milliseconds.
    pub fn waiting_ms(&self) -> f64 {
        self.out.queued_sec() * 1000.0
    }

    /// One packet of Opus.
    pub fn opus(&mut self, data: &[u8]) {
        let Some(decoder) = &mut self.opus else { return };
        if decoder.send_packet(&Packet::copy(data)).is_err() {
            return;
        }
        let mut frames = Vec::new();
        let mut frame = frame::Audio::empty();
        while decoder.receive_frame(&mut frame).is_ok() {
            frames.push(std::mem::replace(&mut frame, frame::Audio::empty()));
        }
        for frame in frames {
            self.play(&frame);
        }
    }

    /// Samples as they are: 16 bits, left and right in turn.
    pub fn pcm(&mut self, rate: u32, data: &[u8]) {
        let frames = data.len() / 4;
        if frames == 0 || !(8_000..=192_000).contains(&rate) {
            return;
        }
        let mut frame = frame::Audio::new(Sample::I16(Type::Packed), frames, ChannelLayout::STEREO);
        frame.set_rate(rate);
        frame.data_mut(0)[..frames * 4].copy_from_slice(&data[..frames * 4]);
        self.play(&frame);
    }

    fn play(&mut self, frame: &frame::Audio) {
        let (rate, channels) = (self.out.sample_rate(), self.out.channels());
        // Behind: this packet is left out, and the next one is heard on time.
        if self.out.queued_sec() > self.hold.max(LEAST) + BEHIND {
            return;
        }
        if self.resampler.as_ref().is_none_or(|(from, _)| *from != frame.rate()) {
            let layout = if frame.channel_layout().is_empty() { ChannelLayout::STEREO } else { frame.channel_layout() };
            let to = Sample::I16(Type::Packed);
            match resampling::Context::get(
                frame.format(),
                layout,
                frame.rate(),
                to,
                ChannelLayout::default(channels as i32),
                rate,
            ) {
                Ok(made) => self.resampler = Some((frame.rate(), made)),
                Err(error) => return log::warn!("The game's sound can't be converted: {error}"),
            }
        }
        let Some((_, resampler)) = &mut self.resampler else { return };
        // Room for all of it at the output's rate, so nothing stays behind in the resampler.
        let most = (frame.samples() as u64 * u64::from(rate)).div_ceil(u64::from(frame.rate().max(1))) as usize + 64;
        let layout = ChannelLayout::default(channels as i32);
        let mut out = frame::Audio::new(Sample::I16(Type::Packed), most, layout);
        out.set_rate(rate);
        if resampler.run(frame, &mut out).is_err() || out.samples() == 0 {
            return;
        }
        let samples: Vec<i16> = out.data(0)[..out.samples() * channels * 2]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_ne_bytes(*pair))
            .collect();
        // It ran dry, or has only started: a little silence first, so that the next packet comes in time.
        if self.out.queued_sec() <= 0.0 {
            let silence = (self.hold.max(LEAST) * f64::from(rate)) as usize;
            self.write(&vec![0; silence * channels], channels, rate);
        }
        self.write(&samples, channels, rate);
    }

    fn write(&mut self, samples: &[i16], channels: usize, rate: u32) {
        self.out.write(samples, self.at, 0, &self.over);
        self.at += (samples.len() / channels) as f64 / f64::from(rate);
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Release);
        self.out.stop();
    }
}
