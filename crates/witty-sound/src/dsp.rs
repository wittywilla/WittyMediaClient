//! What is done to the sound between the decoder and the speaker: the equalizer, turning the voice down in a song that
//! has no separate parts, what can be done to a singer's part, and a limiter so that none of it clips.

use biquad::{Biquad, Coefficients, DirectForm2Transposed, ToHertz, Type};
use freeverb::Freeverb;

/// The middle of each of the equalizer's ten bands, in hertz.
pub const BANDS: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

/// The equalizer: decibels for each band, and for all of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Equalizer {
    pub gains: [f32; 10],
    pub preamp: f32,
}

/// What is done to a singer's part, and to the music under it. In the units of karaoke's Voice settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    /// Hertz; 20 is off.
    pub low_cut: f32,
    /// Decibels.
    pub bass: f32,
    pub presence: f32,
    pub air: f32,
    /// From 0 to 1, as all without a unit here.
    pub compress: f32,
    /// From -1 (left) to 1.
    pub pan: f32,
    pub double: f32,
    pub echo: f32,
    /// Seconds.
    pub echo_time: f32,
    pub echo_repeats: f32,
    pub reverb: f32,
    /// Seconds until the room is quiet.
    pub room: f32,
    /// Decibels.
    pub music_bass: f32,
    pub music_treble: f32,
    /// How far the music dips where voices sit, in decibels.
    pub pocket: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            low_cut: 20.0,
            bass: 0.0,
            presence: 0.0,
            air: 0.0,
            compress: 0.0,
            pan: 0.0,
            double: 0.0,
            echo: 0.0,
            echo_time: 0.32,
            echo_repeats: 0.3,
            reverb: 0.0,
            room: 1.6,
            music_bass: 0.0,
            music_treble: 0.0,
            pocket: 0.0,
        }
    }
}

pub(crate) fn from_db(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// The same filter on both channels.
struct Pair([DirectForm2Transposed<f32>; 2]);

impl Pair {
    /// `None` for a filter that does nothing, or that this rate has no room for.
    fn new(kind: Type<f32>, rate: u32, hertz: f32, q: f32) -> Option<Self> {
        if matches!(kind, Type::PeakingEQ(db) | Type::LowShelf(db) | Type::HighShelf(db) if db.abs() < 0.05) {
            return None;
        }
        let hertz = hertz.min(rate as f32 * 0.45);
        let made = Coefficients::<f32>::from_params(kind, (rate as f32).hz(), hertz.hz(), q).ok()?;
        Some(Self([DirectForm2Transposed::new(made), DirectForm2Transposed::new(made)]))
    }

    fn run(&mut self, block: &mut [f32]) {
        for frame in block.chunks_exact_mut(2) {
            frame[0] = self.0[0].run(frame[0]);
            frame[1] = self.0[1].run(frame[1]);
        }
    }
}

const FLAT: f32 = std::f32::consts::FRAC_1_SQRT_2;

pub(crate) struct Eq {
    set: Equalizer,
    filters: Vec<Pair>,
    gain: f32,
}

impl Eq {
    pub fn new(set: Equalizer, rate: u32) -> Self {
        let filters = BANDS
            .iter()
            .zip(set.gains)
            .filter_map(|(hertz, gain)| Pair::new(Type::PeakingEQ(gain), rate, *hertz, 1.41))
            .collect();
        Self { set, filters, gain: from_db(set.preamp) }
    }

    pub fn is(&self, set: &Equalizer) -> bool {
        self.set == *set
    }

    pub fn run(&mut self, block: &mut [f32]) {
        for filter in &mut self.filters {
            filter.run(block);
        }
        for sample in block {
            *sample *= self.gain;
        }
    }
}

/// Takes out what both channels have in the middle of the range, which is where a voice nearly always is. The bass and
/// the top stay, so that the song keeps its body.
pub(crate) struct VoiceCut {
    low: Option<DirectForm2Transposed<f32>>,
    high: Option<DirectForm2Transposed<f32>>,
    now: f32,
}

impl VoiceCut {
    pub fn new(rate: u32) -> Self {
        let one = |kind, hertz: f32| {
            Coefficients::<f32>::from_params(kind, (rate as f32).hz(), hertz.hz(), FLAT)
                .ok()
                .map(DirectForm2Transposed::new)
        };
        Self { low: one(Type::HighPass, 130.0), high: one(Type::LowPass, 9000.0), now: 0.0 }
    }

    /// `amount` is from 0 (as it is) to 1.
    pub fn run(&mut self, block: &mut [f32], amount: f32) {
        if amount <= 0.0 && self.now < 0.001 {
            return;
        }
        let (Some(low), Some(high)) = (self.low.as_mut(), self.high.as_mut()) else { return };
        for frame in block.chunks_exact_mut(2) {
            self.now += (amount - self.now) * 0.001;
            let middle = high.run(low.run((frame[0] + frame[1]) / 2.0)) * self.now;
            frame[0] -= middle;
            frame[1] -= middle;
        }
    }
}

/// Listens for whether both channels are the same, which leaves no way to take the voice out.
#[derive(Default)]
pub(crate) struct MonoCheck {
    middle: f64,
    side: f64,
    frames: u64,
}

impl MonoCheck {
    pub fn hear(&mut self, block: &[f32]) {
        for frame in block.chunks_exact(2) {
            let (middle, side) = (f64::from(frame[0] + frame[1]), f64::from(frame[0] - frame[1]));
            self.middle += middle * middle;
            self.side += side * side;
        }
        self.frames += block.len() as u64 / 2;
    }

    /// `None` until enough was heard.
    pub fn is_mono(&self, rate: u32) -> Option<bool> {
        (self.frames > u64::from(rate) * 6 && self.middle > 1.0).then(|| self.side < self.middle * 0.0008)
    }
}

/// Evens out loud and quiet lines.
struct Compressor {
    threshold: f32,
    ratio: f32,
    gain: f32,
    level: f32,
    attack: f32,
    release: f32,
}

impl Compressor {
    fn new(amount: f32, rate: u32) -> Option<Self> {
        let per = |seconds: f32| (-1.0 / (seconds * rate as f32)).exp();
        (amount > 0.0).then(|| Self {
            threshold: -40.0 * amount,
            ratio: 1.0 + 7.0 * amount,
            gain: 6.0 * amount,
            level: 0.0,
            attack: per(0.005),
            release: per(0.15),
        })
    }

    fn run(&mut self, block: &mut [f32]) {
        for frame in block.chunks_exact_mut(2) {
            let peak = frame[0].abs().max(frame[1].abs());
            let keep = if peak > self.level { self.attack } else { self.release };
            self.level = peak + (self.level - peak) * keep;
            let over = 20.0 * self.level.max(1e-6).log10() - self.threshold;
            let gain = from_db(self.gain - over.max(0.0) * (1.0 - 1.0 / self.ratio));
            frame[0] *= gain;
            frame[1] *= gain;
        }
    }
}

struct Delay {
    line: Vec<[f32; 2]>,
    at: usize,
}

impl Delay {
    fn new(seconds: f32, rate: u32) -> Self {
        Self { line: vec![[0.0; 2]; ((seconds * rate as f32) as usize).max(1)], at: 0 }
    }

    /// What went in as long ago as this is, taking `sound` in with `again` of that.
    fn run(&mut self, sound: [f32; 2], again: f32) -> [f32; 2] {
        let old = self.line[self.at];
        self.line[self.at] = [sound[0] + old[0] * again, sound[1] + old[1] * again];
        self.at = (self.at + 1) % self.line.len();
        old
    }
}

/// The Voice settings for the singer's part.
pub(crate) struct VoiceChain {
    set: Voice,
    filters: Vec<Pair>,
    compressor: Option<Compressor>,
    double: Option<Delay>,
    echo: Option<Delay>,
    reverb: Option<Freeverb>,
}

impl VoiceChain {
    pub fn new(set: Voice, rate: u32) -> Self {
        let cut = (set.low_cut > 20.0).then(|| Pair::new(Type::HighPass, rate, set.low_cut, FLAT)).flatten();
        let reverb = (set.reverb > 0.0).then(|| {
            let mut reverb = Freeverb::new(rate as usize);
            reverb.set_dry(0.0);
            reverb.set_wet(f64::from(set.reverb) * 0.9 / 3.0);
            reverb.set_width(1.0);
            reverb.set_dampening(0.4);
            reverb.set_room_size(f64::from((set.room / 5.0).clamp(0.05, 1.0)).sqrt() * 0.98);
            reverb
        });
        Self {
            set,
            filters: cut
                .into_iter()
                .chain(Pair::new(Type::LowShelf(set.bass), rate, 200.0, FLAT))
                .chain(Pair::new(Type::PeakingEQ(set.presence), rate, 3000.0, 0.9))
                .chain(Pair::new(Type::HighShelf(set.air), rate, 10_000.0, FLAT))
                .collect(),
            compressor: Compressor::new(set.compress, rate),
            double: (set.double > 0.0).then(|| Delay::new(0.024, rate)),
            echo: (set.echo > 0.0).then(|| Delay::new(set.echo_time.clamp(0.02, 2.0), rate)),
            reverb,
        }
    }

    pub fn is(&self, set: &Voice) -> bool {
        self.set == *set
    }

    pub fn run(&mut self, block: &mut [f32]) {
        for filter in &mut self.filters {
            filter.run(block);
        }
        if let Some(compressor) = &mut self.compressor {
            compressor.run(block);
        }
        let set = self.set;
        let (left, right) = ((1.0 - set.pan).min(1.0), (1.0 + set.pan).min(1.0));
        for frame in block.chunks_exact_mut(2) {
            let dry = [frame[0] * left, frame[1] * right];
            let mut sum = dry;
            if let Some(double) = &mut self.double {
                let late = double.run(dry, 0.0);
                sum[0] += late[0] * set.double * 0.7;
                sum[1] += late[1] * set.double * 0.7;
            }
            if let Some(echo) = &mut self.echo {
                let late = echo.run(dry, set.echo_repeats.min(0.9));
                sum[0] += late[0] * set.echo * 0.8;
                sum[1] += late[1] * set.echo * 0.8;
            }
            if let Some(reverb) = &mut self.reverb {
                let (l, r) = reverb.tick((f64::from(dry[0]), f64::from(dry[1])));
                sum[0] += l as f32;
                sum[1] += r as f32;
            }
            (frame[0], frame[1]) = (sum[0], sum[1]);
        }
    }
}

/// The Voice settings for the music under it.
pub(crate) struct MusicChain {
    set: Voice,
    filters: Vec<Pair>,
}

impl MusicChain {
    pub fn new(set: Voice, rate: u32) -> Self {
        Self {
            set,
            filters: Pair::new(Type::LowShelf(set.music_bass), rate, 120.0, FLAT)
                .into_iter()
                .chain(Pair::new(Type::HighShelf(set.music_treble), rate, 6000.0, FLAT))
                .chain(Pair::new(Type::PeakingEQ(-set.pocket.abs()), rate, 2500.0, 0.7))
                .collect(),
        }
    }

    pub fn is(&self, set: &Voice) -> bool {
        self.set == *set
    }

    pub fn run(&mut self, block: &mut [f32]) {
        for filter in &mut self.filters {
            filter.run(block);
        }
    }
}

/// Holds the sound under full scale: turns it down at once where it would clip, and slowly up again.
pub(crate) struct Limiter {
    gain: f32,
    release: f32,
}

impl Limiter {
    pub fn new(rate: u32) -> Self {
        Self { gain: 1.0, release: 1.0 / (0.25 * rate as f32) }
    }

    pub fn run(&mut self, block: &mut [f32]) {
        const MOST: f32 = 0.985;
        for frame in block.chunks_exact_mut(2) {
            let peak = frame[0].abs().max(frame[1].abs());
            self.gain = (self.gain + (1.0 - self.gain) * self.release).min(1.0);
            if peak * self.gain > MOST {
                self.gain = MOST / peak;
            }
            frame[0] *= self.gain;
            frame[1] *= self.gain;
        }
    }
}
