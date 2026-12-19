//! "How this is playing": what the server decided and why, and what the engine says it is doing. Plain words, one line
//! each: the label, then the value.

use super::quality::Quality;
use super::{Method, Served};
use crate::engine::{Features, Snapshot};
use crate::screens::clock;

/// Everything the page says something of.
pub struct Facts<'a> {
    pub served: &'a Served,
    /// What the viewer chose, and what is being asked for now (the guard may have gone down).
    pub chosen: Quality,
    pub asking: Quality,
    pub snapshot: &'a Snapshot,
    pub features: Features,
}

pub fn lines(facts: &Facts<'_>) -> Vec<(String, String)> {
    let Facts { served, chosen, asking, snapshot, features } = facts;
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
    out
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
        };
        let lines = lines(&facts);
        assert_eq!(lines[0], ("From".to_owned(), "A copy kept on this device".to_owned()));
        assert!(!lines.iter().any(|(name, _)| name == "How" || name == "Quality"));
    }
}
