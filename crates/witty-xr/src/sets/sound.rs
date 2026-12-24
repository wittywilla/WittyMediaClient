//! What a set with a tube sounds like when it is switched on and off: worked out here, no recording. The switch, the coil that
//! shakes the tube's magnetism out, the high voltage that climbs with a whine, and the static that settles on the glass.

use std::f32::consts::TAU;

use super::Era;

pub const RATE: u32 = 48_000;
/// Nothing is ever louder than this, with the volume all the way up.
pub const LOUDEST: f32 = 0.35;

/// How one set does it.
#[derive(Clone, Copy, Debug)]
struct Manner {
    /// The switch: how deep and how heavy.
    switch: (f32, f32),
    /// The coil: how loud, and how long it takes to die away. The oldest sets have none.
    coil: (f32, f32),
    /// The whine: where it ends, how long it climbs, and how loud it is.
    whine: (f32, f32, f32),
    /// The hum of the mains that stays for a while.
    hum: f32,
    crackle: f32,
    long: f32,
}

const fn manner(era: Era) -> Manner {
    match era {
        Era::Fifties => Manner {
            switch: (95.0, 0.30),
            coil: (0.0, 0.1),
            whine: (15_750.0, 1.7, 0.010),
            hum: 0.075,
            crackle: 0.9,
            long: 2.4,
        },
        Era::Seventies => Manner {
            switch: (110.0, 0.26),
            coil: (0.10, 0.16),
            whine: (15_734.0, 1.2, 0.010),
            hum: 0.050,
            crackle: 1.0,
            long: 2.1,
        },
        Era::Eighties => Manner {
            switch: (140.0, 0.22),
            coil: (0.15, 0.24),
            whine: (15_734.0, 0.8, 0.009),
            hum: 0.022,
            crackle: 1.0,
            long: 1.9,
        },
        Era::Nineties => Manner {
            switch: (120.0, 0.16),
            coil: (0.20, 0.32),
            whine: (15_734.0, 0.7, 0.007),
            hum: 0.012,
            crackle: 0.8,
            long: 1.8,
        },
        // Nothing in it moves, and nothing is charged.
        Era::Today => {
            Manner { switch: (0.0, 0.0), coil: (0.0, 0.1), whine: (0.0, 0.0, 0.0), hum: 0.0, crackle: 0.0, long: 0.0 }
        }
    }
}

struct Luck(u32);

impl Luck {
    /// Between -1 and 1.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// One filter: what passes is around `often`, `narrow` times as narrow as it is high.
struct Around {
    a: [f32; 3],
    x: [f32; 2],
    y: [f32; 2],
}

impl Around {
    fn new(often: f32, narrow: f32) -> Self {
        let w = TAU * often / RATE as f32;
        let wide = w.sin() / (2.0 * narrow);
        Self {
            a: [wide / (1.0 + wide), -2.0 * w.cos() / (1.0 + wide), (1.0 - wide) / (1.0 + wide)],
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }

    fn pass(&mut self, x: f32) -> f32 {
        let y = self.a[0] * (x - self.x[1]) - self.a[1] * self.y[0] - self.a[2] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A clack: a thud under a short bright knock, and the spring behind it.
fn switch(t: f32, (deep, heavy): (f32, f32), noise: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    let knock = noise * (-t * 420.0).exp() * 0.9;
    let thud = (TAU * deep * t * (1.0 + 0.6 * (-t * 60.0).exp())).sin() * (-t * 38.0).exp();
    let spring =
        (TAU * 2_150.0 * t).sin() * (-t * 130.0).exp() * 0.25 + (TAU * 3_420.0 * t).sin() * (-t * 170.0).exp() * 0.15;
    heavy * (knock + thud + spring) * (t * 3_000.0).min(1.0)
}

/// Static: single small sparks, most of them early, each a tick with a little tail.
struct Static {
    luck: Luck,
    left: f32,
    tick: Around,
    air: Around,
}

impl Static {
    fn new(seed: u32) -> Self {
        Self { luck: Luck(seed), left: 0.0, tick: Around::new(3_600.0, 0.8), air: Around::new(6_800.0, 0.6) }
    }

    /// `often`: how many sparks a second.
    fn next(&mut self, often: f32, air: f32) -> f32 {
        if self.luck.next() * 0.5 + 0.5 < often / RATE as f32 {
            let size = self.luck.next().abs();
            self.left = (0.15 + 0.85 * size * size * size) * self.luck.next().signum();
        }
        self.left *= 0.955;
        let noise = self.luck.next();
        self.tick.pass(self.left * (0.4 + 0.6 * noise.abs())) * 1.5 + self.air.pass(noise) * air
    }
}

/// The sound of a set that comes on, one channel at [`RATE`].
///
/// Empty for a set without a tube.
pub fn on(era: Era) -> Vec<f32> {
    if !era.has_tube() {
        return Vec::new();
    }
    let how = manner(era);
    let mut luck = Luck(0x5eed_0001);
    let mut spark = Static::new(0x5eed_0002);
    let mut turn = 0.0_f32;
    settled((how.long * RATE as f32) as usize, |k| {
        let t = k as f32 / RATE as f32;
        let mut out = switch(t - 0.01, how.switch, luck.next());
        // The coil: twice the mains, buzzing, with a boom under it as the picture's shield jumps.
        let from = t - 0.09;
        if from > 0.0 && how.coil.0 > 0.0 {
            let wave = |n: f32| (TAU * 120.0 * n * from).sin();
            let buzz = wave(1.0) + 0.55 * wave(2.0) + 0.38 * wave(3.0) + 0.20 * wave(5.0) + 0.12 * wave(7.0);
            let boom = (TAU * 52.0 * from).sin() * (-from * 9.0).exp() * 1.6;
            out += how.coil.0 * (from * 90.0).min(1.0) * (buzz * (-from / how.coil.1).exp() + boom);
        }
        // The hum of the transformer comes and stays under everything.
        let hum = (TAU * 120.0 * t).sin() + 0.35 * (TAU * 240.0 * t).sin() + 0.4 * (TAU * 60.0 * t).sin();
        out += how.hum * hum * smooth(0.03, 0.35, t) * (1.0 - 0.6 * smooth(0.6, how.long, t));
        // The whine climbs as the voltage does.
        let up = smooth(0.12, 0.12 + how.whine.1, t);
        turn = (turn + (3_200.0 + (how.whine.0 - 3_200.0) * up.powf(0.55)) / RATE as f32).fract();
        out += how.whine.2 * (1.0 + 1.6 * (1.0 - up)) * (TAU * turn).sin() * smooth(0.10, 0.45, t);
        // And then the glass takes its charge.
        let charge = smooth(0.25, 0.60, t) * (-(t - 0.6).max(0.0) * 2.1).exp();
        out + how.crackle
            * spark.next(20.0 + 620.0 * charge, 0.16 * charge)
            * (0.05 + 0.45 * charge)
            * smooth(0.05, 0.3, t)
    })
}

/// The sound of the same set going off: the switch, the whine that falls, and what is left on the glass.
pub fn off(era: Era) -> Vec<f32> {
    if !era.has_tube() {
        return Vec::new();
    }
    let how = manner(era);
    let mut luck = Luck(0x5eed_0003);
    let mut spark = Static::new(0x5eed_0004);
    let mut turn = 0.0_f32;
    settled((1.1 * RATE as f32) as usize, |k| {
        let t = k as f32 / RATE as f32;
        let mut out = switch(t - 0.01, (how.switch.0 * 1.2, how.switch.1 * 0.8), luck.next());
        let hum = (TAU * 120.0 * t).sin() + 0.4 * (TAU * 60.0 * t).sin();
        out += how.hum * 0.4 * hum * (1.0 - smooth(0.0, 0.10, t));
        let down = smooth(0.02, 0.55, t);
        turn = (turn + (how.whine.0 * (1.0 - down) + 700.0 * down) / RATE as f32).fract();
        out += how.whine.2 * 1.6 * (TAU * turn).sin() * (1.0 - smooth(0.10, 0.60, t));
        let charge = smooth(0.02, 0.06, t) * (-(t - 0.06).max(0.0) * 5.5).exp();
        out + how.crackle * spark.next(12.0 + 700.0 * charge, 0.18 * charge) * (0.04 + 0.42 * charge)
    })
}

/// Its start and its end faded, so that neither clicks, and never too loud.
fn settled(count: usize, one: impl FnMut(usize) -> f32) -> Vec<f32> {
    let mut all: Vec<f32> = (0..count).map(one).collect();
    let fade = RATE as usize / 5;
    for (k, x) in all.iter_mut().rev().take(fade).enumerate() {
        *x *= smooth(0.0, fade as f32, k as f32);
    }
    let rise = RATE as usize / 250;
    for (k, x) in all.iter_mut().take(rise).enumerate() {
        *x *= smooth(0.0, rise as f32, k as f32);
    }
    let loud = all.iter().fold(0.0_f32, |most, x| most.max(x.abs()));
    let by = LOUDEST / loud.max(LOUDEST);
    all.iter_mut().for_each(|x| *x *= by);
    all
}

/// As the app's volume (0 to 1) and its mute have it.
pub fn heard(mut samples: Vec<f32>, volume: f32, muted: bool) -> Vec<f32> {
    // Loudness as the ear has it.
    let by = if muted { 0.0 } else { volume.clamp(0.0, 1.0).powi(2) };
    samples.iter_mut().for_each(|x| *x *= by);
    samples
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With `WITTY_TV_SOUNDS` set to a folder it also writes them there, to be listened to.
    #[test]
    fn sets_sound_soft_and_obey() {
        let folder = std::env::var_os("WITTY_TV_SOUNDS").map(std::path::PathBuf::from);
        assert!(on(Era::Today).is_empty() && off(Era::Today).is_empty());
        for era in Era::ALL.into_iter().filter(|era| era.has_tube()) {
            for (name, sound) in [("on", on(era)), ("off", off(era))] {
                assert!(sound.iter().all(|x| x.is_finite() && x.abs() <= LOUDEST + 1e-6));
                assert!(sound.len() < 3 * RATE as usize, "a power sound is short");
                assert!(sound.iter().any(|x| x.abs() > 0.02));
                assert!(sound[0].abs() < 1e-3 && sound[sound.len() - 1].abs() < 1e-3, "no click at its ends");
                assert!(heard(sound.clone(), 1.0, true).iter().all(|x| *x == 0.0));
                assert!(heard(sound.clone(), 0.0, false).iter().all(|x| *x == 0.0));
                let Some(folder) = &folder else { continue };
                let bytes: Vec<u8> = sound.iter().flat_map(|x| ((x * 32767.0) as i16).to_le_bytes()).collect();
                let mut file = b"RIFF".to_vec();
                file.extend((36 + bytes.len() as u32).to_le_bytes());
                file.extend(b"WAVEfmt ");
                file.extend(16_u32.to_le_bytes());
                file.extend(1_u16.to_le_bytes());
                file.extend(1_u16.to_le_bytes());
                file.extend(RATE.to_le_bytes());
                file.extend((RATE * 2).to_le_bytes());
                file.extend(2_u16.to_le_bytes());
                file.extend(16_u16.to_le_bytes());
                file.extend(b"data");
                file.extend((bytes.len() as u32).to_le_bytes());
                file.extend(bytes);
                std::fs::write(folder.join(format!("{}-{name}.wav", era.file())), file).expect("a file on the disk");
            }
        }
    }
}
