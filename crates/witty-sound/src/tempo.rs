//! Playing faster or slower with the voice as high as it was, and higher or lower at the speed it was: FFmpeg's
//! `atempo`, on sound that is told to have another rate when the key is changed.

use std::collections::VecDeque;

use ffmpeg_next as ffm;
use ffm::{ChannelLayout, filter, format, frame};

pub(crate) struct Tempo {
    graph: filter::Graph,
    pub speed: f64,
    pub key: f64,
    rate: u32,
    fed: i64,
    /// The time of the media at some of the frames that went in.
    marks: VecDeque<(f64, f64)>,
    /// How many of the frames that went in have come out.
    done: f64,
}

/// A stretch of sound that came out, and the time in the media of its first frame.
pub(crate) type Piece = (Vec<f32>, f64);

impl Tempo {
    /// `None` when this FFmpeg can't.
    pub fn new(speed: f64, key: f64, rate: u32) -> Option<Self> {
        let made = Self::graph(speed, key, rate);
        if let Err(error) = &made {
            log::warn!("The speed can't be changed: {error}");
        }
        Some(Self { graph: made.ok()?, speed, key, rate, fed: 0, marks: VecDeque::new(), done: 0.0 })
    }

    fn graph(speed: f64, key: f64, rate: u32) -> Result<filter::Graph, ffm::Error> {
        let higher = 2f64.powf(key / 12.0);
        let told = (f64::from(rate) * higher).round() as u32;
        let mut graph = filter::Graph::new();
        let missing = ffm::Error::FilterNotFound;
        let args = format!(
            "time_base=1/{told}:sample_rate={told}:sample_fmt=flt:channel_layout=0x{:x}",
            ChannelLayout::STEREO.bits()
        );
        graph.add(&filter::find("abuffer").ok_or(missing)?, "in", &args)?;
        graph.add(&filter::find("abuffersink").ok_or(missing)?, "out", "")?;
        let mut spec = String::new();
        if told != rate {
            spec.push_str(&format!("aresample={rate},"));
        }
        let mut rest = speed / higher;
        while rest < 0.5 {
            spec.push_str("atempo=0.5,");
            rest /= 0.5;
        }
        spec.push_str(&format!("atempo={rest:.6},aformat=sample_fmts=flt:channel_layouts=stereo"));
        graph.output("in", 0)?.input("out", 0)?.parse(&spec)?;
        graph.validate()?;
        Ok(graph)
    }

    /// Takes a block in whose first frame is at `at`, and gives back what is ready.
    pub fn push(&mut self, block: &[f32], at: f64) -> Vec<Piece> {
        let n = block.len() / 2;
        self.marks.push_back((self.fed as f64, at));
        let mut frame =
            frame::Audio::new(format::Sample::F32(format::sample::Type::Packed), n, ChannelLayout::STEREO);
        frame.set_rate((f64::from(self.rate) * 2f64.powf(self.key / 12.0)).round() as u32);
        frame.set_pts(Some(self.fed));
        self.fed += n as i64;
        for (to, sample) in frame.data_mut(0)[..n * 8].chunks_exact_mut(4).zip(block) {
            to.copy_from_slice(&sample.to_le_bytes());
        }
        let added = self.graph.get("in").is_some_and(|mut input| input.source().add(&frame).is_ok());
        if added { self.drain() } else { Vec::new() }
    }

    /// What it still holds, at the end.
    pub fn finish(&mut self) -> Vec<Piece> {
        if let Some(mut input) = self.graph.get("in") {
            let _ = input.source().flush();
        }
        self.drain()
    }

    fn drain(&mut self) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let mut frame = frame::Audio::empty();
        loop {
            let got = self.graph.get("out").is_some_and(|mut out| out.sink().frame(&mut frame).is_ok());
            if !got {
                return pieces;
            }
            let bytes = frame.samples() * 8;
            let mut sound: Vec<f32> = frame.data(0)[..bytes]
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect();
            // One title can end inside this and the next begin, so it is cut where a mark is.
            while !sound.is_empty() {
                while self.marks.len() > 1 && self.marks[1].0 <= self.done + 0.5 {
                    self.marks.pop_front();
                }
                let (from, at) = self.marks.front().copied().unwrap_or((self.done, 0.0));
                let frames = sound.len() / 2;
                let until = self.marks.get(1).map_or(f64::INFINITY, |mark| (mark.0 - self.done) / self.speed);
                let take = (until.ceil().max(1.0)).min(frames as f64) as usize;
                let rest = sound.split_off(take * 2);
                pieces.push((sound, at + (self.done - from).max(0.0) / f64::from(self.rate)));
                self.done += take as f64 * self.speed;
                sound = rest;
            }
        }
    }
}
