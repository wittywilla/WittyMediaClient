//! The sound and subtitle tracks of a film as people choose among them. The server says what's in the film, in words
//! worth showing; the engine says what it can switch to. Where the server says nothing, the engine's own list is used.

use witty_client_api::types::Track as Served;
use witty_player::Track as Found;

use crate::languages;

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
    let named = language.map(|tag| languages::name(tag).map_or_else(|| tag.to_uppercase(), str::to_owned));
    let mut parts = vec![named.clone().unwrap_or_else(|| format!("Track {number}"))];
    parts.extend(speakers.filter(|count| *count > 0).map(channels));
    // The file's own name for it is only worth showing when it says more than the language does.
    let title = title.map(str::trim).filter(|title| {
        !title.is_empty()
            && named.as_deref().is_none_or(|named| !title.eq_ignore_ascii_case(named))
            && language.is_none_or(|tag| !title.eq_ignore_ascii_case(tag))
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
            })
            .collect();
    }
    let mut used = vec![false; found.len()];
    let mut list = Vec::new();
    for (at, track) in served.iter().enumerate() {
        let engine = if served.len() == found.len() {
            Some(at)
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
        } else if !found.is_empty() {
            continue;
        }
        list.push(Choice {
            label: label(at + 1, track.language.as_deref(), track.title.as_deref(), track.channels, track.forced),
            language: track.language.clone(),
            id: engine.map(|engine| found[engine].id),
            served: Some(track.index),
            chosen: engine.is_some_and(|engine| found[engine].selected),
            forced: track.forced,
        });
    }
    list
}

/// The track of a language to start with: one that isn't only for foreign speech, if there is one.
pub fn speaking<'a>(list: &'a [Choice], language: &str) -> Option<&'a Choice> {
    let there = |choice: &&Choice| {
        choice.id.is_some() && choice.language.as_deref().is_some_and(|tag| languages::same(tag, language))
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
            url: None,
        }
    }

    fn found(id: i64, language: &str, selected: bool) -> Found {
        Found { id, language: Some(language.into()), title: None, selected }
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
