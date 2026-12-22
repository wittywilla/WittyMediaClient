//! The drive's sounds in the insert animation, made here rather than shipped: the tray's motor, its clicks, and the disc
//! spinning up. One channel of 16-bit samples, as a WAV file.

/// How long the animation and its sounds take, in seconds.
pub const LONG: f32 = 3.0;
const RATE: u32 = 22_050;
const LOUD: f32 = 0.35;

/// Noise that is the same each time.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        // Marsaglia's xorshift.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

struct Track {
    samples: Vec<f32>,
    noise: Noise,
}

/// Rises, holds and falls: `edge` seconds at each end.
fn swell(at: f32, long: f32, edge: f32) -> f32 {
    (at / edge).min((long - at) / edge).clamp(0.0, 1.0)
}

impl Track {
    fn add(&mut self, from: f32, long: f32, mut sound: impl FnMut(f32, &mut Noise) -> f32) {
        let start = (from * RATE as f32) as usize;
        let count = (long * RATE as f32) as usize;
        for (at, sample) in self.samples.iter_mut().skip(start).take(count).enumerate() {
            *sample += sound(at as f32 / RATE as f32, &mut self.noise);
        }
    }

    /// The tray's motor: noise around 900 Hz, over a low hum.
    fn motor(&mut self, from: f32, long: f32) {
        let turn = std::f32::consts::TAU * 900.0 / RATE as f32;
        let (mut low, mut band) = (0.0_f32, 0.0_f32);
        self.add(from, long, |at, noise| {
            low += turn * band;
            band += turn * (noise.next() - low - band * 0.4);
            let hum = if (at * 70.0).fract() < 0.5 { 0.05 } else { -0.05 };
            (band * 0.35 + hum) * swell(at, long, 0.06)
        });
    }

    fn click(&mut self, from: f32, loud: f32) {
        let mut last = 0.0;
        self.add(from, 0.03, |at, noise| {
            let now = noise.next();
            let sharp = (now - last) * 0.5;
            last = now;
            sharp * loud * (-at * 230.0).exp()
        });
    }

    /// The disc spins up: a whine that rises.
    fn spin(&mut self, from: f32, long: f32) {
        let (mut turned, mut soft) = (0.0_f32, 0.0_f32);
        self.add(from, long, |at, _| {
            turned += 60.0 * (520.0_f32 / 60.0).powf(at / long) / RATE as f32;
            let through = (400.0 + 1200.0 * at / long) * std::f32::consts::TAU / RATE as f32;
            soft += (turned.fract() * 2.0 - 1.0 - soft) * through.min(1.0);
            soft * 0.12 * swell(at, long, 0.3)
        });
    }
}

/// The whole of it: the tray opens, the disc lands in it, it closes, and the disc spins up.
pub fn drive() -> Vec<u8> {
    let mut track = Track { samples: vec![0.0; (LONG * RATE as f32) as usize], noise: Noise(0x2545_F491) };
    track.click(0.0, 0.5);
    track.motor(0.02, 0.55);
    track.click(0.6, 0.8);
    track.click(1.15, 0.6);
    track.motor(1.35, 0.55);
    track.click(1.92, 0.8);
    track.spin(1.98, 1.0);
    wav(&track.samples)
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    // Plain samples, one channel.
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&(((sample * LOUD).clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drives_sounds_last_as_long_as_the_animation_and_never_clip() {
        let made = drive();
        assert_eq!(&made[..4], b"RIFF");
        let samples: Vec<i16> = made[44..].as_chunks::<2>().0.iter().map(|pair| i16::from_le_bytes(*pair)).collect();
        assert_eq!(samples.len(), (LONG * RATE as f32) as usize);
        let loudest = samples.iter().map(|sample| sample.unsigned_abs()).max().unwrap();
        assert!((1_000..32_000).contains(&loudest), "{loudest}");
        let heard = |from: f32, to: f32| {
            samples[(from * RATE as f32) as usize..(to * RATE as f32) as usize].iter().any(|s| s.unsigned_abs() > 50)
        };
        assert!(heard(0.1, 0.5) && heard(1.4, 1.8) && heard(2.2, 2.8), "the motor twice, and the disc");
        assert!(!heard(0.8, 1.1), "quiet while the disc comes down");
    }
}
