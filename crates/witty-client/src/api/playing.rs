//! What the player asks of the server while a title plays, beside the playing itself.

use std::time::Instant;

use witty_client_api::types::{
    GetSpeedTestQuery, GetTopShelfQuery, ListRecommendedQuery, PlaybackRate, PlaybackRequest, PlaybackWork,
    StreamingMode,
};

use super::Api;
use crate::system::links::SCHEME;
use crate::system::{Shelf, ShelfItem};
use crate::video::viewing::Streaming;
use crate::video::{Offered, Over, Request, sidecar};

/// How much is asked for to time the connection, in kilobytes.
const TIMED_KB: i32 = 1024;

impl Api {
    /// Puts what the viewer chose into the question.
    pub(super) fn wanting(&self, body: &mut PlaybackRequest, want: Request) {
        body.quality = want.quality.code().map(str::to_owned);
        body.force_transcode = want.transcode.then_some(true);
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

    /// Tells the server how fast a title is watched, so that it stays ahead. Answers whether the first piece from
    /// where the player is is still being made.
    pub fn playback_rate(&self, playback: &str, speed: f64) -> Result<bool, String> {
        let body = PlaybackRate { rate_percent: (speed * 100.0).round().clamp(1.0, 10_000.0) as i32 };
        self.call(async |client| client.set_playback_rate(playback, &body).await).map(|pace| pace.preparing)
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

/// What the server puts on a television's home screen.
#[derive(serde::Deserialize)]
struct TopShelf {
    #[serde(default)]
    sections: Vec<TopSection>,
}

#[derive(serde::Deserialize)]
struct TopSection {
    #[serde(default)]
    title: String,
    #[serde(default)]
    items: Vec<TopItem>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct TopItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    display_route: String,
    #[serde(default)]
    play_route: String,
    #[serde(default)]
    shape: String,
    #[serde(default)]
    subtitle: String,
    #[serde(default)]
    image: Option<TopImage>,
    #[serde(default)]
    progress: f64,
    /// Whole seconds, when the server knows them.
    #[serde(default)]
    runtime_sec: f64,
}

#[derive(serde::Deserialize)]
struct TopImage {
    #[serde(default)]
    url: String,
}

/// Where a title was left and how long it is, in milliseconds. A title whose length isn't known has only its part
/// watched, which is shown of a made-up whole.
fn place(progress: f64, runtime_sec: f64) -> (i64, i64) {
    let whole = if runtime_sec > 0.0 {
        runtime_sec * 1000.0
    } else if progress > 0.0 {
        1_000_000.0
    } else {
        0.0
    };
    ((progress.clamp(0.0, 1.0) * whole) as i64, whole as i64)
}

impl Api {
    /// A few words about a title, for the system's card about what plays.
    pub fn overview(&self, item: &str) -> Result<String, String> {
        let item = self.call(async |client| client.get_item(item).await)?;
        Ok(item.overview.unwrap_or_default().trim().to_owned())
    }

    /// The rows for a television's home screen. The pictures are fetched here and kept in the app's folder, as the home
    /// screen has no sign-in to ask with.
    pub fn shelf(&self, folder: &std::path::Path) -> Result<Vec<Shelf>, String> {
        let query = GetTopShelfQuery { device_class: Some("hd".to_owned()) };
        let path = self.call(async |client| client.get_top_shelf_path(&query))?;
        let shelf: TopShelf = serde_json::from_slice(&self.fetch(&path)?).map_err(|error| error.to_string())?;
        let pictures = folder.join("shelf");
        // The last ones go: they may be of titles this person no longer has.
        let _ = std::fs::remove_dir_all(&pictures);
        std::fs::create_dir_all(&pictures).map_err(|error| error.to_string())?;
        let mut count = 0;
        let mut item = |item: TopItem| {
            count += 1;
            let name = format!("{count}.img");
            let kept = item
                .image
                .and_then(|image| self.fetch(&image.url).ok())
                .is_some_and(|bytes| std::fs::write(pictures.join(&name), bytes).is_ok());
            let link = |route: &str| {
                if route.is_empty() {
                    return String::new();
                }
                let route = url::form_urlencoded::byte_serialize(route.as_bytes()).collect::<String>();
                format!("{SCHEME}://route/{}", route.replace('+', "%20"))
            };
            let (display, play) = (link(&item.display_route), link(&item.play_route));
            let first = if item.progress > 0.0 && !play.is_empty() { play.clone() } else { display.clone() };
            let (position_ms, duration_ms) = place(item.progress, item.runtime_sec);
            ShelfItem {
                id: item.id,
                title: item.title,
                line: item.subtitle,
                picture: if kept { name } else { String::new() },
                link: first,
                shape: item.shape,
                display,
                play,
                position_ms,
                duration_ms,
            }
        };
        Ok(shelf
            .sections
            .into_iter()
            .map(|section| {
                let started = section.items.iter().any(|item| item.progress > 0.0);
                Shelf {
                    kind: if started { "continue" } else { "new" }.to_owned(),
                    title: section.title,
                    items: section.items.into_iter().map(&mut item).collect(),
                }
            })
            .collect())
    }
}
