//! What the banner along the foot of the picture says. It is filled here and nowhere else, so that what the TV module
//! comes to send goes in one place.

use super::watch::Watch;
use super::{Channel, times, wall};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Banner {
    pub number: String,
    pub name: String,
    pub logo: Option<String>,
    /// Empty when nothing is known of what is on.
    pub title: String,
    pub rating: String,
    /// The episode, and what else is to be said of what is on.
    pub line: String,
    pub times: String,
    /// How far the programme is, from 0 to 1.
    pub part: Option<f32>,
    pub next: String,
    /// HD, the sound, captions, recording.
    pub badges: Vec<String>,
    pub clock: String,
}

impl Banner {
    /// From what is held of the channel: its row of the guide before the answer to tuning, both after.
    pub fn of(watch: &Watch, channel: Option<&Channel>, badges: Vec<String>) -> Self {
        let tuned = watch.tuned.as_deref();
        let (number, name) = channel
            .map(|one| (one.number.clone(), one.name.clone()))
            .or_else(|| tuned.map(|one| (one.number.clone(), one.name.clone())))
            .unwrap_or_default();
        let logo = channel.and_then(Channel::picture).map(str::to_owned).or_else(|| {
            let tuned = tuned?;
            [&tuned.logo, &tuned.made].into_iter().find(|url| !url.is_empty()).cloned()
        });
        let now = watch.programme(channel);
        let at = watch.at();
        let mut line = Vec::new();
        if let Some(now) = now {
            line.push(now.line());
        }
        if watch.when.past() {
            line.push("From the start".to_owned());
        }
        if let Some(tuned) = tuned {
            let other = tuned.playing.as_ref().filter(|playing| !watch.when.past() && playing.on_at(at));
            let same = |title: &str| now.is_some_and(|now| now.title == title);
            if let Some(other) = other.filter(|other| !other.title.is_empty() && !same(&other.title)) {
                line.push(format!("Playing now: {}", other.title));
            }
            // A notice is words, or has them.
            let words = tuned.notices.iter().filter_map(|one| {
                one.as_str().or_else(|| one.get("message")?.as_str()).or_else(|| one.get("text")?.as_str())
            });
            line.extend(words.map(str::to_owned));
        }
        line.retain(|part| !part.is_empty());
        Self {
            number,
            name,
            logo,
            title: now.map(|now| now.title.clone()).unwrap_or_default(),
            rating: now.map(|now| now.rating.clone()).unwrap_or_default(),
            line: line.join("  ·  "),
            times: now.map(times).unwrap_or_default(),
            part: now.map(|now| now.part(at)),
            next: watch
                .next(channel)
                .map(|next| format!("Next: {} · {}", next.title, times(next)))
                .unwrap_or_default(),
            badges,
            clock: wall(watch.server_now() as i64).unwrap_or_default(),
        }
    }
}
