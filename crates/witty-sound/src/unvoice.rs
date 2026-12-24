//! The voice taken out of a song while it plays, by `witty-voice`, which runs behind what it is given. What it gives
//! back still says which place in the song it is, so the words and a video stay with what is heard: the sound is only
//! made further ahead of time.

use std::collections::VecDeque;

use witty_voice::{Strength, VoiceRemover};

/// Sound ready to be heard, with the time on the output's clock of its first sample.
pub(crate) type Timed = Vec<(Vec<f32>, f64)>;

pub(crate) struct Unvoice {
    rate: u32,
    remover: Option<VoiceRemover>,
    /// The blocks still inside it: the clock time of the first sample of each, and how many pairs are left of it.
    stamps: VecDeque<(f64, usize)>,
}

impl Unvoice {
    pub fn new(rate: u32) -> Self {
        Self { rate, remover: None, stamps: VecDeque::new() }
    }

    /// Takes the next block, whose first sample is at `at`. `amount` is from 0 (as it is) to 1.
    pub fn push(&mut self, block: Vec<f32>, at: f64, amount: f32) -> Timed {
        if amount <= 0.0 {
            let mut out = self.finish();
            out.push((block, at));
            return out;
        }
        let rate = self.rate;
        let remover = self.remover.get_or_insert_with(|| VoiceRemover::new(rate, amount, Strength::Normal));
        remover.set_amount(amount);
        self.stamps.push_back((at, block.len() / 2));
        let mut ready = Vec::new();
        remover.push(&block, &mut ready);
        self.stamped(&ready)
    }

    /// Everything still inside, at the end of a song or when nothing is to be taken out any more.
    pub fn finish(&mut self) -> Timed {
        let Some(mut remover) = self.remover.take() else { return Vec::new() };
        let mut ready = Vec::new();
        remover.finish(&mut ready);
        let out = self.stamped(&ready);
        self.stamps.clear();
        out
    }

    /// Forgets the sound inside, as after a seek.
    pub fn reset(&mut self) {
        self.remover = None;
        self.stamps.clear();
    }

    /// Cuts what came out where the blocks that went in were cut.
    fn stamped(&mut self, mut ready: &[f32]) -> Timed {
        let mut out = Timed::new();
        while !ready.is_empty() {
            let Some((at, left)) = self.stamps.front_mut() else { break };
            let pairs = (*left).min(ready.len() / 2);
            let (now, rest) = ready.split_at(pairs * 2);
            out.push((now.to_vec(), *at));
            *at += pairs as f64 / f64::from(self.rate);
            *left -= pairs;
            ready = rest;
            if *left == 0 {
                self.stamps.pop_front();
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 44_100;
    const BLOCK: usize = 1024;

    /// A tone in the middle, which is where a voice is.
    fn block(n: usize) -> Vec<f32> {
        (n * BLOCK..(n + 1) * BLOCK)
            .flat_map(|at| {
                let s = 0.4 * (std::f32::consts::TAU * 1000.0 * at as f32 / RATE as f32).sin();
                [s, s]
            })
            .collect()
    }

    fn time(n: usize) -> f64 {
        (n * BLOCK) as f64 / f64::from(RATE)
    }

    /// Every sample comes out once, each still saying its own place.
    fn lined_up(out: &Timed, blocks: usize) {
        let mut pairs = 0;
        for (samples, at) in out {
            assert!((at - pairs as f64 / f64::from(RATE)).abs() < 1e-6, "{at} at pair {pairs}");
            pairs += samples.len() / 2;
        }
        assert_eq!(pairs, blocks * BLOCK);
    }

    #[test]
    fn nothing_taken_out_is_passed_straight_on() {
        let mut unvoice = Unvoice::new(RATE);
        assert_eq!(unvoice.push(block(0), 0.0, 0.0), vec![(block(0), 0.0)]);
    }

    #[test]
    fn it_runs_behind_but_keeps_each_place_in_the_song() {
        let mut unvoice = Unvoice::new(RATE);
        let mut out = Timed::new();
        assert!(unvoice.push(block(0), time(0), 1.0).is_empty());
        for n in 1..40 {
            out.extend(unvoice.push(block(n), time(n), 1.0));
        }
        let given: usize = out.iter().map(|(samples, _)| samples.len() / 2).sum();
        assert!(40 * BLOCK - given <= witty_voice::DELAY);
        out.extend(unvoice.finish());
        lined_up(&out, 40);
        // The middle tone went.
        let loudest = out.iter().skip(10).take(20).flat_map(|(s, _)| s).fold(0.0f32, |a, s| a.max(s.abs()));
        assert!(loudest < 0.05, "{loudest}");
    }

    #[test]
    fn turned_off_it_gives_what_it_held_first_and_a_seek_drops_it() {
        let mut unvoice = Unvoice::new(RATE);
        let mut out = Timed::new();
        for n in 0..20 {
            out.extend(unvoice.push(block(n), time(n), 1.0));
        }
        out.extend(unvoice.push(block(20), time(20), 0.0));
        lined_up(&out, 21);
        unvoice.push(block(0), time(0), 1.0);
        unvoice.reset();
        assert!(unvoice.finish().is_empty());
    }
}
