//! The sound and subtitle tracks of a film as people choose among them. The server says what's in the film, in words
//! worth showing; the engine says what it can switch to. Where the server says nothing, the engine's own list is used.

use witty_client_api::types::Track as Served;
use witty_player::Track as Found;

use crate::languages;

/// The words for a track for the hard of hearing, and for one with people talking over the film.
pub const SDH: &str = "SDH";
pub const COMMENTARY: &str = "Commentary";

/// One thing in a list of tracks.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: String,
    pub language: Option<String>,
    /// What the engine knows it by. `None` when it can't switch to this one, yet.
    pub id: Option<i64>,
    /// The server's number for it, which every device knows it by. `None` when only the engine knows of it.
    pub served: Option<i32>,
    pub chosen: bool,
    pub forced: bool,
    /// Where its lines are, for subtitles that come beside the film and the client draws itself.
    pub beside: Option<String>,
    /// Only the server can switch to it, by making the stream again.
    pub asks: bool,
}

impl Choice {
    /// Whether choosing it does anything on this device.
    pub const fn works(&self) -> bool {
        self.id.is_some() || self.beside.is_some() || self.asks
    }

    /// Whether these are subtitles made of pictures, which can't be drawn larger or smaller as words can.
    pub fn pictures(&self) -> bool {
        self.label.split(" · ").any(|part| part == "Pictures")
    }
}

/// What kind of subtitles a codec is, as far as someone choosing among them cares. Nothing for sound.
fn kind_words(codec: &str) -> Option<&'static str> {
    Some(match codec.to_ascii_lowercase().as_str() {
        "subrip" | "srt" | "webvtt" | "vtt" | "mov_text" | "text" | "ttml" | "eia_608" | "cea608" => "Text",
        "ass" | "ssa" => "Styled text",
        "hdmv_pgs_subtitle" | "pgs" | "dvd_subtitle" | "vobsub" | "dvb_subtitle" | "xsub" => "Pictures",
        _ => return None,
    })
}

fn channels(count: i32) -> String {
    match count {
        1 => "Mono".into(),
        2 => "Stereo".into(),
        6 => "5.1".into(),
        8 => "7.1".into(),
        other => format!("{other} channels"),
    }
}

/// "English · 5.1 · Commentary": the language by name, how many speakers, what the file calls it, and whether it's
/// only for foreign speech.
fn label(number: usize, language: Option<&str>, title: Option<&str>, speakers: Option<i32>, forced: bool) -> String {
    // Some files carry an empty tag, or one that says nobody knows.
    let language = language.map(str::trim).filter(|tag| !tag.is_empty() && !tag.eq_ignore_ascii_case("und"));
    let named = language.map(|tag| languages::name(tag).map_or_else(|| tag.to_uppercase(), str::to_owned));
    let mut parts = vec![named.clone().unwrap_or_else(|| format!("Track {number}"))];
    parts.extend(speakers.filter(|count| *count > 0).map(channels));
    // The file's own name for it is only worth showing when it says more than the language does.
    let title = title.map(str::trim).filter(|title| {
        !title.is_empty()
            && named.as_deref().is_none_or(|named| !title.eq_ignore_ascii_case(named))
            && language.is_none_or(|tag| !title.eq_ignore_ascii_case(tag))
    });
    // "English (SDH)" beside "English" says only SDH.
    let title = title.map(|title| {
        let more = named.as_deref().and_then(|named| title.strip_prefix(named)?.strip_prefix(" (")?.strip_suffix(')'));
        more.unwrap_or(title)
    });
    parts.extend(title.map(str::to_owned));
    if forced {
        parts.push("Forced".into());
    }
    parts.join(" · ")
}

/// The list to show. A server track is switched to the engine's track at its place when both have as many, and else to
/// the first of its language that's left. When the engine has tracks and one of the server's matches none, it isn't
/// offered, as it would do nothing.
pub fn choices(served: &[Served], found: &[Found]) -> Vec<Choice> {
    if served.is_empty() {
        return found
            .iter()
            .enumerate()
            .map(|(at, track)| Choice {
                label: label(at + 1, track.language.as_deref(), track.title.as_deref(), None, false),
                language: track.language.clone(),
                id: Some(track.id),
                served: None,
                chosen: track.selected,
                forced: false,
                beside: None,
                asks: false,
            })
            .collect();
    }
    // Those beside the film are the client's own to draw: the engine knows nothing of them.
    let inside = served.iter().filter(|track| track.url.is_none()).count();
    let mut place = 0;
    let mut used = vec![false; found.len()];
    let mut list = Vec::new();
    for (at, track) in served.iter().enumerate() {
        let beside = track.url.as_ref().map(|url| url.expose().to_owned());
        let engine = if beside.is_some() {
            None
        } else if inside == found.len() {
            place += 1;
            Some(place - 1)
        } else {
            found.iter().enumerate().position(|(other, one)| {
                !used[other]
                    && one
                        .language
                        .as_deref()
                        .zip(track.language.as_deref())
                        .is_some_and(|(a, b)| languages::same(a, b))
            })
        };
        if let Some(engine) = engine {
            used[engine] = true;
        } else if !found.is_empty() && beside.is_none() {
            continue;
        }
        let mut label = label(at + 1, track.language.as_deref(), track.title.as_deref(), track.channels, track.forced);
        for (marked, word) in [(track.sdh, SDH), (track.commentary, COMMENTARY)] {
            if marked && !label.split(" · ").any(|part| part.eq_ignore_ascii_case(word)) {
                label = format!("{label} · {word}");
            }
        }
        if let Some(kind) = kind_words(&track.codec) {
            label = format!("{label} · {kind}");
        }
        list.push(Choice {
            label,
            language: track.language.clone(),
            id: engine.map(|engine| found[engine].id),
            served: Some(track.index),
            chosen: engine.is_some_and(|engine| found[engine].selected),
            forced: track.forced,
            beside,
            asks: false,
        });
    }
    list
}

/// What the server can put in the stream it makes, when that holds only what it was asked for.
pub fn by_server(served: &[Served], chosen: Option<i32>) -> Vec<Choice> {
    choices(served, &[])
        .into_iter()
        .map(|choice| Choice { chosen: choice.served == chosen, asks: choice.beside.is_none(), ..choice })
        .collect()
}

/// The list with the languages someone uses first: the ones they chose lately, then this device's own, then the rest as
/// they come in the film.
pub fn ordered(mut list: Vec<Choice>, recent: &[String], device: Option<&str>) -> Vec<Choice> {
    let rank = |choice: &Choice| {
        let Some(tag) = choice.language.as_deref() else { return usize::MAX };
        recent
            .iter()
            .map(String::as_str)
            .chain(device)
            .position(|wanted| languages::same(tag, wanted))
            .unwrap_or(usize::MAX)
    };
    list.sort_by_key(rank);
    list
}

/// The places in a list of what has these words in it. All of them when there are no words.
pub fn found(list: &[Choice], words: &str) -> Vec<usize> {
    let words = words.trim().to_lowercase();
    (0..list.len()).filter(|at| words.is_empty() || list[*at].label.to_lowercase().contains(&words)).collect()
}

/// The track of a language to start with: one that isn't only for foreign speech, if there is one.
pub fn speaking<'a>(list: &'a [Choice], language: &str) -> Option<&'a Choice> {
    let there = |choice: &&Choice| {
        choice.works() && choice.language.as_deref().is_some_and(|tag| languages::same(tag, language))
    };
    list.iter().filter(there).find(|choice| !choice.forced).or_else(|| list.iter().find(there))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn served(language: &str, channels: i32, forced: bool) -> Served {
        Served {
            index: 0,
            codec: "made-up".into(),
            language: Some(language.into()),
            title: None,
            channels: Some(channels),
            default: false,
            forced,
            sdh: false,
            commentary: false,
            url: None,
        }
    }

    fn found(id: i64, language: &str, selected: bool) -> Found {
        Found { id, language: Some(language.into()), title: None, selected }
    }

    #[test]
    fn a_name_that_repeats_the_language_is_said_once() {
        assert_eq!(label(1, Some("eng"), Some("English (SDH)"), None, false), "English · SDH");
        assert_eq!(label(2, Some("und"), None, None, false), "Track 2");
    }

    #[test]
    fn names_say_the_language_and_the_speakers() {
        assert_eq!(label(1, Some("eng"), None, Some(6), false), "English · 5.1");
        assert_eq!(label(2, Some("fr"), Some("Commentary"), Some(2), false), "French · Stereo · Commentary");
        assert_eq!(label(3, Some("fr"), Some("french"), None, true), "French · Forced");
        assert_eq!(label(4, None, None, None, false), "Track 4");
        assert_eq!(label(5, Some("xx"), None, None, false), "XX");
    }

    #[test]
    fn the_servers_tracks_meet_the_engines_by_place_and_then_by_language() {
        let server = [served("en", 6, false), served("fr", 2, false)];
        let engine = [found(7, "eng", false), found(9, "fra", true)];
        let list = choices(&server, &engine);
        assert_eq!(list.iter().map(|choice| choice.id).collect::<Vec<_>>(), [Some(7), Some(9)]);
        assert_eq!(list[0].label, "English · 5.1");
        assert!(list[1].chosen);

        // The engine has only what the server chose to send: the other is no use, and isn't offered.
        let list = choices(&server, &[found(1, "fra", true)]);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].label, "French · Stereo");
        assert_eq!(list[0].id, Some(1));

        // The engine can't say yet: the server's list is shown, and does nothing.
        let list = choices(&server, &[]);
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|choice| choice.id.is_none()));
    }

    #[test]
    fn with_nothing_from_the_server_the_engines_list_is_used() {
        let list = choices(&[], &[found(1, "de", true), found(2, "es", false)]);
        assert_eq!(list.iter().map(|choice| choice.label.as_str()).collect::<Vec<_>>(), ["German", "Spanish"]);
        assert_eq!(speaking(&list, "spa").and_then(|choice| choice.id), Some(2));
        assert!(speaking(&list, "ja").is_none());
    }

    #[test]
    fn foreign_speech_only_tracks_come_last() {
        let server = [served("en", 2, true), served("en", 2, false)];
        let list = choices(&server, &[found(1, "en", false), found(2, "en", false)]);
        assert_eq!(speaking(&list, "en").and_then(|choice| choice.id), Some(2));
    }
}
