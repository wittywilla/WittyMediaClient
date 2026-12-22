//! What the player asks of the server while a title plays, beside the playing itself.

use std::time::Instant;

use witty_client_api::types::{GetSpeedTestQuery, ListRecommendedQuery, PlaybackRate, PlaybackRequest, PlaybackWork, ScreenTime, StreamingMode};

use super::Api;
use crate::video::viewing::Streaming;
use crate::video::{Offered, Over, Request, sidecar};

/// How much is asked for to time the connection, in kilobytes.
const TIMED_KB: i32 = 1024;

impl Api {
    /// Puts what the viewer chose into the question.
    pub(super) fn wanting(&self, body: &mut PlaybackRequest, want: Request) {
        body.quality = want.quality.code().map(str::to_owned);
        body.flatten3d = want.flatten.then_some(true);
        body.audio_track = want.audio;
        body.subtitle_track = want.subtitles;
        body.streaming = match want.streaming {
            Streaming::Server => None,
            Streaming::Standard => Some(StreamingMode::Standard),
            Streaming::Robust => Some(StreamingMode::Robust),
        };
        body.measured_kbps = want.measure.then(|| self.measured_kbps()).flatten();
    }

    /// How fast the server's data comes, by timing some of it.
    fn measured_kbps(&self) -> Option<i32> {
        let query = GetSpeedTestQuery { kb: Some(TIMED_KB) };
        let path = self.call(async |client| client.get_speed_test_path(&query)).ok()?;
        let started = Instant::now();
        let got = self.fetch(&path).map_err(|error| log::warn!("The connection wasn't timed: {error}")).ok()?.len();
        let took = started.elapsed().as_secs_f64().max(0.001);
        Some(((got as f64 * 8.0 / 1000.0 / took) as i32).max(1))
    }

    /// How the server is doing at converting what plays.
    pub fn playback_work(&self, playback: &str) -> Result<PlaybackWork, String> {
        self.call(async |client| client.get_playback_work(playback).await)
    }

    /// Tells the server how fast a title is watched, so that it stays ahead.
    pub fn playback_rate(&self, playback: &str, speed: f64) -> Result<(), String> {
        let body = PlaybackRate { rate_percent: (speed * 100.0).round().clamp(1.0, 10_000.0) as i32 };
        self.call(async |client| client.set_playback_rate(playback, &body).await).map(drop)
    }

    /// What this profile may still watch today.
    pub fn screen_time(&self) -> Result<ScreenTime, String> {
        let account = self.account().ok_or("Nobody is signed in.")?.to_owned();
        self.call(async |client| client.get_screen_time(&account).await)
    }

    /// The lines of subtitles that come beside a title.
    pub fn subtitle_lines(&self, url: &str) -> Result<sidecar::Lines, String> {
        let bytes = self.fetch(url)?;
        if bytes.len() > sidecar::LARGEST {
            return Err("These subtitles are too large to read.".into());
        }
        let lines = sidecar::Lines::read(&bytes);
        if lines.is_empty() { Err("These subtitles have no lines that can be read.".into()) } else { Ok(lines) }
    }

    /// What to watch after a title that has nothing after it.
    pub fn after(&self, item: &str) -> Result<Over, String> {
        let query = ListRecommendedQuery { limit: Some(12) };
        let found = self.call(async |client| client.list_recommended(&query).await)?;
        let next = found
            .items
            .into_iter()
            .filter(|one| one.id != item)
            .take(4)
            .map(|one| Offered {
                picture: one
                    .pictures
                    .as_ref()
                    .and_then(|pictures| pictures.backdrop.as_ref().or(pictures.poster.as_ref()))
                    .and_then(|id| self.picture_url(id)),
                line: one.year.map(|year| year.to_string()),
                item: one.id,
                title: one.title,
            })
            .collect();
        Ok(Over { because: found.because, next })
    }
}
