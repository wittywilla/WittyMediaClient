//! The sleep timer: after some minutes, or at the end of the song or the chapter. The sound goes down over the last
//! seconds instead of stopping short.

use std::time::{Duration, Instant};

pub const MINUTES: [u64; 5] = [15, 30, 45, 60, 90];
/// The last seconds, over which it gets quieter.
const QUIETER: f64 = 12.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sleep {
    #[default]
    Off,
    At(Instant, u64),
    /// When this title ends.
    Title,
    /// When the chapter that began before this second of the title is over: there.
    Chapter(f64),
}

impl Sleep {
    pub fn minutes(minutes: u64) -> Self {
        Self::At(Instant::now() + Duration::from_secs(minutes * 60), minutes)
    }

    /// Seconds until it stops, with where the title is, how long it is, and how fast it goes.
    pub fn left(self, position: f64, duration: Option<f64>, speed: f64) -> Option<f64> {
        let speed = speed.max(0.1);
        match self {
            Self::Off => None,
            Self::At(at, _) => Some(at.saturating_duration_since(Instant::now()).as_secs_f64()),
            Self::Title => duration.map(|all| ((all - position) / speed).max(0.0)),
            Self::Chapter(end) => Some(((end - position) / speed).max(0.0)),
        }
    }

    /// How loud it is with so many seconds left. The end of a song is left as it is: it ends by itself.
    pub fn loud(self, left: Option<f64>) -> f32 {
        match (self, left) {
            (Self::At(..) | Self::Chapter(_), Some(left)) => (left / QUIETER).clamp(0.0, 1.0) as f32,
            _ => 1.0,
        }
    }

    pub fn words(self, left: Option<f64>, spoken: bool) -> String {
        match (self, left) {
            (Self::Off, _) => "Off".to_owned(),
            (Self::Title, _) => if spoken { "After this one" } else { "After this song" }.to_owned(),
            (Self::Chapter(_), _) => "After this chapter".to_owned(),
            (Self::At(..), Some(left)) if left >= 60.0 => format!("{} min left", (left / 60.0).ceil() as u64),
            (Self::At(..), left) => format!("{} s left", left.unwrap_or(0.0).ceil() as u64),
        }
    }
}
