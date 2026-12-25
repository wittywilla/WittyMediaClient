//! Lyrics in time with the song: which line and which word is sung now.

use serde::Deserialize;

/// The furthest the lyrics can be moved against the song, and by how much each press moves them, in milliseconds.
pub const FURTHEST: i64 = 120_000;
pub const NUDGE: i64 = 250;
/// A gap this long before a line is counted down over its last three seconds.
const LONG_GAP: f64 = 5000.0;
const COUNT_FROM: f64 = 3000.0;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Word {
    pub at_ms: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Line {
    pub at_ms: f64,
    pub end_ms: Option<f64>,
    pub text: String,
    pub words: Vec<Word>,
}

/// What the server has for a song.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Lyrics {
    pub source: String,
    pub credit_name: Option<String>,
    pub credit_url: Option<String>,
    pub synced: bool,
    pub lines: Vec<Line>,
    pub plain: String,
    pub instrumental: bool,
    pub offset_ms: i64,
    pub online: bool,
    pub can_edit: bool,
    pub tried: bool,
    pub failed: Option<String>,
}

/// Words the server found elsewhere, to choose from.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Match {
    pub provider: String,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<i64>,
    pub synced: bool,
    pub instrumental: bool,
}

/// A word with the time it is sung in.
#[derive(Clone, Debug, PartialEq)]
pub struct Sung {
    pub text: String,
    pub from: f64,
    pub to: f64,
}

impl Sung {
    /// How much of it is sung, from 0 to 1.
    pub fn fill(&self, ms: f64) -> f32 {
        ((ms - self.from) / (self.to - self.from).max(1.0)).clamp(0.0, 1.0) as f32
    }
}

impl Lyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.plain.trim().is_empty()
    }

    /// The time in the lyrics for a time in the song, both in milliseconds. A positive offset is words that come later.
    pub fn at(&self, seconds: f64) -> f64 {
        seconds * 1000.0 - self.offset_ms as f64
    }

    /// The second of the song a line is sung at.
    pub fn second(&self, line: usize) -> Option<f64> {
        self.lines.get(line).map(|line| ((line.at_ms + self.offset_ms as f64) / 1000.0).max(0.0))
    }

    /// The line sung at a time of the lyrics. `None` before the first.
    pub fn line(&self, ms: f64) -> Option<usize> {
        self.lines.partition_point(|line| line.at_ms <= ms).checked_sub(1)
    }

    /// The words of a line with their times: the lyrics' own, or shared out by their length where they have none.
    pub fn words(&self, at: usize) -> Vec<Sung> {
        let Some(line) = self.lines.get(at) else { return Vec::new() };
        let next = self.lines.get(at + 1).map(|line| line.at_ms);
        let end = line.end_ms.or(next).unwrap_or(line.at_ms + 5000.0);
        if !line.words.is_empty() {
            return line
                .words
                .iter()
                .enumerate()
                .map(|(place, word)| Sung {
                    text: word.text.clone(),
                    from: word.at_ms,
                    to: line.words.get(place + 1).map_or(end.min(word.at_ms + 1500.0), |next| next.at_ms),
                })
                .collect();
        }
        let letters = line.text.chars().count().max(1) as f64;
        let singing = (end - line.at_ms).min((letters * 95.0).max(1200.0));
        let mut from = line.at_ms;
        line.text
            .split_inclusive(char::is_whitespace)
            .map(|word| {
                let to = from + word.chars().count() as f64 / letters * singing;
                let sung = Sung { text: word.to_owned(), from, to };
                from = to;
                sung
            })
            .collect()
    }

    /// 3, 2, 1 before a line that comes after a long gap.
    pub fn count_in(&self, ms: f64) -> Option<u32> {
        let now = self.line(ms);
        let next = self.lines.get(now.map_or(0, |at| at + 1))?;
        let since = now.and_then(|at| self.lines.get(at)).map_or(0.0, |line| line.end_ms.unwrap_or(line.at_ms));
        let left = next.at_ms - ms;
        (left > 0.0 && left <= COUNT_FROM && next.at_ms - since >= LONG_GAP).then(|| (left / 1000.0).ceil() as u32)
    }

    /// Seconds from a time in the song until another line is sung.
    pub fn next_in(&self, seconds: f64) -> Option<f64> {
        let ms = self.at(seconds);
        let next = self.lines.get(self.line(ms).map_or(0, |at| at + 1))?;
        Some((next.at_ms - ms) / 1000.0)
    }

    /// The line to go to from a time of the lyrics: the one before the line sung then, or the one after it. `None`
    /// where there is none that way.
    pub fn step(&self, ms: f64, on: bool) -> Option<usize> {
        let now = self.line(ms);
        let to = if on { now.map_or(0, |at| at + 1) } else { now?.saturating_sub(1) };
        (to < self.lines.len()).then_some(to)
    }

    /// The words alone, without their times: what is copied.
    pub fn words_only(&self) -> String {
        if self.lines.is_empty() {
            return self.plain.clone();
        }
        self.lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join("\n")
    }

    /// The words to change by hand: with their times when they have them, as the server reads them back.
    pub fn text(&self) -> String {
        if !self.synced {
            return if self.plain.is_empty() {
                self.lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join("\n")
            } else {
                self.plain.clone()
            };
        }
        self.lines.iter().map(|line| format!("{}{}", stamp(line.at_ms), line.text)).collect::<Vec<_>>().join("\n")
    }
}

/// `[mm:ss.cc]`, as a file of lyrics has it.
pub fn stamp(ms: f64) -> String {
    let hundredths = (ms.max(0.0) / 10.0).round() as u64;
    format!("[{:02}:{:02}.{:02}]", hundredths / 6000, hundredths / 100 % 60, hundredths % 100)
}

/// How far the lyrics are moved, in words.
pub fn offset_words(ms: i64) -> String {
    match ms {
        0 => "Words on time".to_owned(),
        ms => format!(
            "Words {} s {}",
            super::number(ms.unsigned_abs() as f64 / 1000.0),
            if ms > 0 { "later" } else { "earlier" }
        ),
    }
}

/// Tapping along: each press says when the next line is sung.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tapping {
    pub lines: Vec<String>,
    pub times: Vec<f64>,
}

impl Tapping {
    pub fn new(text: &str) -> Self {
        let bare = |line: &str| {
            let mut line = line.trim();
            while let Some((_, rest)) = line.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
                line = rest.trim();
            }
            line.to_owned()
        };
        Self { lines: text.lines().map(bare).filter(|line| !line.is_empty()).collect(), times: Vec::new() }
    }

    pub fn is_done(&self) -> bool {
        self.times.len() >= self.lines.len()
    }

    /// The line after the last one tapped begins at this second.
    pub fn tap(&mut self, seconds: f64) {
        if !self.is_done() {
            let after = self.times.last().copied().unwrap_or(0.0);
            self.times.push((seconds * 1000.0).max(after));
        }
    }

    pub fn text(&self) -> String {
        self.times
            .iter()
            .zip(&self.lines)
            .map(|(ms, line)| format!("{}{line}", stamp(*ms)))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn lines_are_stepped_through_and_copied_without_their_times() {
        let lyrics: Lyrics = serde_json::from_value(json!({
            "synced": true,
            "lines": [{"atMs": 1000, "text": "One"}, {"atMs": 2000, "text": "Two"}],
        }))
        .unwrap();
        assert_eq!((lyrics.step(0.0, false), lyrics.step(0.0, true)), (None, Some(0)));
        assert_eq!((lyrics.step(2500.0, false), lyrics.step(2500.0, true)), (Some(0), None));
        assert_eq!(lyrics.words_only(), "One\nTwo");
    }
}
