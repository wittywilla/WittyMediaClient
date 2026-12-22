//! Screen time, on this device. The server decides how much a profile may watch, and refuses what is over it. This is
//! what holds while the server can't be asked: what was left when it last answered is counted down here, and when it is
//! gone, playing stops. It is kept with the day it was for, so that starting the app again gives no new time.

use std::path::Path;

use serde::{Deserialize, Serialize};
use witty_client_api::types::ScreenTime;

const FILE: &str = "screen-time.json";

/// What one profile has left, as this device last knew.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limit {
    pub account: String,
    /// The day the seconds are of, as days since 1970.
    pub day: u64,
    /// What a whole day has. `None`: no limit.
    pub allowance: Option<f64>,
    /// What is left of that day. `None`: no limit.
    pub left: Option<f64>,
    /// The server said no, and why. Holds until it says otherwise.
    pub refused: Option<String>,
}

pub const OVER: &str = "Screen time is over for today.";

impl Limit {
    /// What the server answered.
    pub fn heard(&mut self, account: &str, day: u64, answer: &ScreenTime) {
        *self = Self {
            account: account.to_owned(),
            day,
            allowance: answer.allowance_seconds.map(|all| all as f64),
            left: answer.remaining_seconds.map(|left| left.max(0) as f64),
            refused: (!answer.allowed).then(|| answer.message.clone().unwrap_or_else(|| OVER.to_owned())),
        };
    }

    /// `seconds` were watched.
    pub fn watched(&mut self, day: u64, seconds: f64) {
        self.turn(day);
        if let Some(left) = &mut self.left {
            *left = (*left - seconds.max(0.0)).max(0.0);
        }
    }

    /// Why this profile may not watch now, if it may not. A limit that belongs to another profile says nothing of this
    /// one.
    pub fn stops(&mut self, account: &str, day: u64) -> Option<String> {
        if self.account != account {
            return None;
        }
        self.turn(day);
        self.refused.clone().or_else(|| self.left.is_some_and(|left| left <= 0.0).then(|| OVER.to_owned()))
    }

    /// A new day has its whole allowance. A clock set back gives nothing.
    fn turn(&mut self, day: u64) {
        if day > self.day {
            self.day = day;
            self.left = self.allowance;
        }
    }
}

pub fn load(folder: &Path) -> Limit {
    std::fs::read(folder.join(FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

pub fn save(folder: &Path, limit: &Limit) {
    let part = folder.join(format!("{FILE}.part"));
    let kept = serde_json::to_vec(limit)
        .map_err(std::io::Error::from)
        .and_then(|bytes| std::fs::write(&part, bytes))
        .and_then(|()| std::fs::rename(&part, folder.join(FILE)));
    if let Err(error) = kept {
        log::warn!("The screen time wasn't kept: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(allowed: bool, left: Option<i64>) -> ScreenTime {
        ScreenTime {
            allowed,
            reason: None,
            message: None,
            allowance_seconds: left.map(|_| 3600),
            used_seconds: 0,
            extra_seconds: 0,
            remaining_seconds: left,
            until: None,
            next_at: None,
        }
    }

    #[test]
    fn what_is_left_runs_out_without_the_server() {
        let mut limit = Limit::default();
        limit.heard("kid", 10, &answer(true, Some(100)));
        assert_eq!(limit.stops("kid", 10), None);
        limit.watched(10, 100.0);
        assert_eq!(limit.stops("kid", 10).as_deref(), Some(OVER));
        // Neither a clock set back nor another profile changes that.
        assert!(limit.stops("kid", 9).is_some());
        assert_eq!(limit.stops("other", 10), None);
        // A new day has its own.
        assert_eq!(limit.stops("kid", 11), None);
        assert_eq!(limit.left, Some(3600.0));
    }

    #[test]
    fn a_no_from_the_server_holds_and_no_limit_never_runs_out() {
        let mut limit = Limit::default();
        limit.heard("kid", 10, &answer(false, None));
        assert!(limit.stops("kid", 10).is_some() && limit.stops("kid", 12).is_some());
        limit.heard("kid", 12, &answer(true, None));
        limit.watched(12, 1e9);
        assert_eq!(limit.stops("kid", 12), None);
    }
}
