//! "How this is playing": what the server decided and why, and what the engine says it is doing. Plain words, one line
//! each: the label, then the value.

use super::quality::Quality;
use super::{Method, Served};
use crate::engine::{Features, Snapshot, Stats};
use crate::screens::clock;

/// Everything the page says something of.
pub struct Facts<'a> {
    pub served: &'a Served,
    /// What the viewer chose, and what is being asked for now (the guard may have gone down).
    pub chosen: Quality,
    pub asking: Quality,
    pub snapshot: &'a Snapshot,
    pub features: Features,
    pub stats: Option<&'a Stats>,
    /// What the server says of its work on it.
    pub work: Option<&'a witty_client_api::types::PlaybackWork>,
}

pub fn lines(facts: &Facts<'_>) -> Vec<(String, String)> {
    let Facts { served, chosen, asking, snapshot, features, stats, work } = facts;
    let mut out: Vec<(String, String)> = Vec::new();
    let mut line = |label: &str, value: String| out.push((label.to_owned(), value));
    if served.local {
        line("From", "A copy kept on this device".into());
    } else {
        line("How", served.method.words().into());
        if served.method == Method::Direct && served.reasons.is_empty() {
            line("Why", "This device can play the file as it is".into());
        }
        for (at, (_, words)) in served.reasons.iter().enumerate() {
            line(if at == 0 { "Why" } else { "And" }, words.clone());
        }
        if let Some(route) = &served.route {
            line("Route", route.clone());
        }
        let quality = if chosen == asking {
            chosen.words().to_owned()
        } else {
            format!("{} (lowered from {} because the picture kept stopping)", asking.words(), chosen.words())
        };
        line("Quality", quality);
    }
    if let Some(source) = &served.source {
        for (label, value) in source_lines(source) {
            line(label, value);
        }
    }
    if let Some(aspect) = &served.aspect {
        line("Shape of the picture", aspect.clone());
    }
    if let Some(mode) = served.stereo3d {
        let words = match mode {
            witty_client_api::types::Stereo3d::Sbs => "3D, side by side",
            witty_client_api::types::Stereo3d::Tab => "3D, top and bottom",
            witty_client_api::types::Stereo3d::Mvc => "3D, multi-view",
            witty_client_api::types::Stereo3d::Unknown => "3D",
        };
        line("3D", words.into());
    }
    line(
        "Place",
        match snapshot.duration {
            Some(all) => format!("{} of {}", clock(snapshot.position), clock(all)),
            None => clock(snapshot.position),
        },
    );
    line("Speed", crate::screens::speed_words(snapshot.speed));
    if features.buffered {
        let ahead = snapshot
            .buffered
            .map_or_else(|| "Not known".to_owned(), |to| format!("{:.0} s", (to - snapshot.position).max(0.0)));
        line("Loaded ahead", ahead);
        line("Stops to wait for data", snapshot.stalls.to_string());
    }
    if let Some(work) = work {
        out.extend(super::pace::lines(work));
    }
    let mut line = |label: &str, value: String| out.push((label.to_owned(), value));
    if let Some(stats) = stats {
        if stats.width > 0 {
            let codec = if stats.video_codec.is_empty() { String::new() } else { format!(", {}", stats.video_codec) };
            line("Picture", format!("{} × {}{codec}", stats.width, stats.height));
        }
        if !stats.audio_codec.is_empty() {
            line("Sound", stats.audio_codec.clone());
        }
        let decoding = match (stats.hardware, stats.hardware_note.is_empty()) {
            (true, _) => "By the graphics hardware".to_owned(),
            (false, true) => "By the processor".to_owned(),
            (false, false) => format!("By the processor: {}", stats.hardware_note),
        };
        line("Decoded", decoding);
        line("Screen", crate::system::screen_words().into());
        line("Pictures shown", stats.shown.to_string());
        line("Pictures dropped", stats.dropped.to_string());
    }
    out
}

/// The file as it lies in the library. What the server doesn't know is left out.
fn source_lines(source: &witty_client_api::types::PlaybackSource) -> Vec<(&'static str, String)> {
    let mut file = Vec::new();
    // The first of FFmpeg's names says it well enough.
    file.extend(source.container.as_deref().and_then(|names| names.split(',').next()).map(str::to_owned));
    file.extend(source.size_bytes.filter(|bytes| *bytes > 0).map(size));
    file.extend(source.bitrate_kbps.filter(|rate| *rate > 0).map(|rate| format!("{:.1} Mbit/s", rate as f64 / 1000.0)));
    let mut picture = Vec::new();
    if let (Some(width), Some(height)) = (source.width, source.height) {
        picture.push(format!("{width} × {height}"));
    }
    picture.extend(source.video_codec.clone());
    [
        ("File", file.join(", ")),
        ("File's picture", picture.join(", ")),
        ("File's sound", source.audio_codecs.join(", ")),
        ("File's subtitles", source.subtitle_codecs.join(", ")),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .collect()
}

fn size(bytes: i64) -> String {
    let million = bytes as f64 / 1_000_000.0;
    if million >= 1000.0 { format!("{:.1} GB", million / 1000.0) } else { format!("{million:.0} MB") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn served() -> Served {
        Served {
            method: Method::Transcode,
            reasons: vec![("video-codec".into(), "The picture is in a form this device can't show".into())],
            route: Some("hardware".into()),
            stereo3d: None,
            aspect: Some("2.39:1".into()),
            scenes: Vec::new(),
            next_at: None,
            local: false,
            audio: None,
            subtitles: None,
            source: None,
            ladder: Vec::new(),
        }
    }

    #[test]
    fn the_page_says_how_why_and_what_the_engine_is_doing() {
        let snapshot = Snapshot {
            position: 65.0,
            duration: Some(3600.0),
            speed: 1.5,
            stalls: 2,
            buffered: Some(95.0),
            ..Snapshot::default()
        };
        let served = served();
        let facts = Facts {
            served: &served,
            chosen: Quality::P720,
            asking: Quality::P480,
            snapshot: &snapshot,
            features: Features { buffered: true, ..Features::default() },
            stats: None,
            work: None,
        };
        let lines = lines(&facts);
        let text = |label: &str| lines.iter().find(|(name, _)| name == label).map(|(_, value)| value.as_str());
        assert_eq!(text("How"), Some("Converted by the server"));
        assert!(text("Why").is_some_and(|why| why.contains("can't show")));
        assert!(text("Quality").is_some_and(|quality| quality.contains("lowered from 720p")));
        assert_eq!(text("Place"), Some("1:05 of 1:00:00"));
        assert_eq!(text("Speed"), Some("1.5×"));
        assert_eq!(text("Loaded ahead"), Some("30 s"));
        assert_eq!(text("Stops to wait for data"), Some("2"));
        // An engine that can't say how much is loaded isn't asked.
        let plain = Facts { features: Features::default(), ..facts };
        assert!(!super::lines(&plain).iter().any(|(name, _)| name == "Loaded ahead"));
        // The engine's own numbers, when it has them.
        let stats = Stats {
            shown: 1200,
            dropped: 3,
            width: 1920,
            height: 1080,
            video_codec: "hevc".into(),
            audio_codec: "aac".into(),
            ..Stats::default()
        };
        let numbers = Facts { stats: Some(&stats), ..facts };
        let lines = super::lines(&numbers);
        let text = |label: &str| lines.iter().find(|(name, _)| name == label).map(|(_, value)| value.as_str());
        assert_eq!(text("Picture"), Some("1920 × 1080, hevc"));
        assert_eq!(text("Sound"), Some("aac"));
        assert_eq!(text("Decoded"), Some("By the processor"));
        assert_eq!(text("Pictures dropped"), Some("3"));
    }

    #[test]
    fn a_copy_kept_on_this_device_has_no_server_to_explain() {
        let mut served = served();
        served.local = true;
        let snapshot = Snapshot::default();
        let facts = Facts {
            served: &served,
            chosen: Quality::Auto,
            asking: Quality::Auto,
            snapshot: &snapshot,
            features: Features::default(),
            stats: None,
            work: None,
        };
        let lines = lines(&facts);
        assert_eq!(lines[0], ("From".to_owned(), "A copy kept on this device".to_owned()));
        assert!(!lines.iter().any(|(name, _)| name == "How" || name == "Quality"));
    }
}
