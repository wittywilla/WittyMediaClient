//! What this device is told about the app itself: where it opens, and the comfort settings that win over the system's.
//! They belong to this device, so they're kept in `device.json` beside a module's device-scope settings, under `app`,
//! and are never sent to the server.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use witty_shell::{Comfort, MOST_TEXT};

use crate::here::Here;

/// The name the app's own settings go by in [`Here`]. A module's can't be this: modules are named by the server.
const APP: &str = "app";

/// How large text may be asked to be, as a share of the usual size, with how each is told.
pub const TEXT_SIZES: [(&str, f32); 5] =
    [("Smaller", 0.85), ("Usual", 1.0), ("Large", 1.25), ("Larger", 1.5), ("Largest", 2.0)];

/// What a person chose for this device. `None` is "as the system sets it".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prefs {
    /// The route the app opens on after signing in. `None`: Home.
    pub opens_on: Option<String>,
    pub text: Option<f32>,
    pub motion: Option<bool>,
    pub contrast: Option<bool>,
    pub bold: Option<bool>,
    /// Solid panels and fewer effects.
    pub solid: Option<bool>,
    /// Captions on whenever there are any, and sound that describes the picture.
    pub captions: Option<bool>,
    pub described: Option<bool>,
    /// Whether a computer is laid out as a television.
    pub tv: Option<bool>,
    /// A menu that opens when it is reached stays open.
    pub menu_open: Option<bool>,
    /// Whether other devices may play on this one. `None`: they may.
    pub steered: Option<bool>,
    /// Whether the player's Play on… button stands with the controls instead of at the top. `None`: at the top.
    pub play_on_bar: Option<bool>,
    /// Games are played on the app's own screen, not in the module's view. `None`: the view, where there is one.
    pub own_games: Option<bool>,
    /// A controller's confirm and back the other way round.
    pub swapped: Option<bool>,
    /// The letters the app is set in. `None`: the theme's.
    pub letters: Option<Letters>,
    /// The language of the app's own words, as a tag. `None`: the system's.
    pub language: Option<String>,
    /// How a song's cover is shown while it plays. `None`: the usual look.
    pub art: Option<ArtLook>,
    /// The legal words of the pages before sign-in are folded into a button. `None`: spelled out.
    pub legal_folded: Option<bool>,
}

/// The looks there are for a song's cover.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtLook {
    #[default]
    Sleeve,
    Cover,
    Round,
    Record,
    Disc,
    Cassette,
    Player,
    Stack,
    Snapshot,
    Float,
    Drift,
}

impl ArtLook {
    pub const ALL: [Self; 11] = [
        Self::Sleeve,
        Self::Cover,
        Self::Round,
        Self::Record,
        Self::Disc,
        Self::Cassette,
        Self::Player,
        Self::Stack,
        Self::Snapshot,
        Self::Float,
        Self::Drift,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Sleeve => "Record in its sleeve",
            Self::Cover => "Plain cover",
            Self::Round => "Round",
            Self::Record => "Record",
            Self::Disc => "Disc",
            Self::Cassette => "Cassette",
            Self::Player => "Record player",
            Self::Stack => "Stack",
            Self::Snapshot => "Snapshot",
            Self::Float => "Float",
            Self::Drift => "Drift",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Sleeve => "sleeve",
            Self::Cover => "cover",
            Self::Round => "round",
            Self::Record => "record",
            Self::Disc => "disc",
            Self::Cassette => "cassette",
            Self::Player => "player",
            Self::Stack => "stack",
            Self::Snapshot => "snapshot",
            Self::Float => "float",
            Self::Drift => "drift",
        }
    }
}

/// The sets of typefaces there are to choose from, all of them in the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letters {
    System,
    Rounded,
    Humanist,
    Serif,
    Mono,
}

impl Letters {
    pub const ALL: [Self; 5] = [Self::System, Self::Rounded, Self::Humanist, Self::Serif, Self::Mono];

    pub fn name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Rounded => "Rounded",
            Self::Humanist => "Humanist",
            Self::Serif => "Serif",
            Self::Mono => "Mono",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Rounded => "rounded",
            Self::Humanist => "humanist",
            Self::Serif => "serif",
            Self::Mono => "mono",
        }
    }
}

impl Prefs {
    pub fn load(here: &Here) -> Self {
        let get = |key: &str| here.get(APP, key).filter(|value| !value.is_null());
        Self {
            opens_on: get("opensOn").and_then(Value::as_str).filter(|route| route.starts_with('/')).map(str::to_owned),
            text: get("textSize").and_then(Value::as_f64).map(|size| size as f32).filter(|size| size.is_finite()),
            motion: get("reduceMotion").and_then(Value::as_bool),
            contrast: get("highContrast").and_then(Value::as_bool),
            bold: get("boldText").and_then(Value::as_bool),
            solid: get("reduceTransparency").and_then(Value::as_bool),
            captions: get("captions").and_then(Value::as_bool),
            described: get("audioDescription").and_then(Value::as_bool),
            tv: get("tvMode").and_then(Value::as_bool),
            menu_open: get("menuOpen").and_then(Value::as_bool),
            steered: get("othersPlayHere").and_then(Value::as_bool),
            play_on_bar: get("playOnWithControls").and_then(Value::as_bool),
            own_games: get("ownGames").and_then(Value::as_bool),
            swapped: get("swapConfirm").and_then(Value::as_bool),
            letters: get("letters")
                .and_then(Value::as_str)
                .and_then(|key| Letters::ALL.into_iter().find(|set| set.key() == key)),
            language: get("language").and_then(Value::as_str).map(str::to_owned),
            art: get("albumArt")
                .and_then(Value::as_str)
                .and_then(|key| ArtLook::ALL.into_iter().find(|look| look.key() == key)),
            legal_folded: get("legalFolded").and_then(Value::as_bool),
        }
    }

    /// Keeps all of them.
    pub fn store(&self, here: &mut Here, folder: Option<&Path>) {
        let items = [
            ("opensOn", self.opens_on.clone().map_or(Value::Null, Value::from)),
            ("textSize", self.text.map_or(Value::Null, |size| Value::from(f64::from(size)))),
            ("reduceMotion", self.motion.map_or(Value::Null, Value::from)),
            ("highContrast", self.contrast.map_or(Value::Null, Value::from)),
            ("boldText", self.bold.map_or(Value::Null, Value::from)),
            ("reduceTransparency", self.solid.map_or(Value::Null, Value::from)),
            ("captions", self.captions.map_or(Value::Null, Value::from)),
            ("audioDescription", self.described.map_or(Value::Null, Value::from)),
            ("tvMode", self.tv.map_or(Value::Null, Value::from)),
            ("menuOpen", self.menu_open.map_or(Value::Null, Value::from)),
            ("othersPlayHere", self.steered.map_or(Value::Null, Value::from)),
            ("playOnWithControls", self.play_on_bar.map_or(Value::Null, Value::from)),
            ("ownGames", self.own_games.map_or(Value::Null, Value::from)),
            ("swapConfirm", self.swapped.map_or(Value::Null, Value::from)),
            ("letters", self.letters.map_or(Value::Null, |set| Value::from(set.key()))),
            ("language", self.language.clone().map_or(Value::Null, Value::from)),
            ("albumArt", self.art.map_or(Value::Null, |look| Value::from(look.key()))),
            ("legalFolded", self.legal_folded.map_or(Value::Null, Value::from)),
        ];
        for (key, value) in items {
            if here.get(APP, key).unwrap_or(&Value::Null) != &value {
                here.set(folder, APP, key, value);
            }
        }
    }

    /// What the system asks, with what this device says instead.
    pub fn comfort(&self, system: Comfort) -> Comfort {
        Comfort {
            // In a headset nothing goes under the size it was made legible at.
            text_scale: self
                .text
                .map_or(system.text_scale, |size| size.clamp(if crate::host::in_headset() { 1.0 } else { 0.5 }, MOST_TEXT)),
            // A finger needs room; a mouse doesn't. A television takes none of it (`space`).
            min_target: match () {
                () if system.min_target > 0.0 => system.min_target,
                () if cfg!(target_os = "android") && !crate::host::in_headset() => 48.0,
                // Eyes point less finely than a finger.
                () if cfg!(target_os = "visionos") => 60.0,
                () if cfg!(target_os = "ios") || crate::host::in_headset() => 44.0,
                () => 0.0,
            },
            reduce_motion: self.motion.unwrap_or(system.reduce_motion),
            high_contrast: self.contrast.unwrap_or(system.high_contrast),
            bold_text: self.bold.unwrap_or(system.bold_text),
            light: system.light,
            reduce_transparency: self.solid.unwrap_or(system.reduce_transparency),
            captions: self.captions.unwrap_or(system.captions),
            described: self.described.unwrap_or(system.described),
            caption_scale: system.caption_scale,
            caption_color: system.caption_color,
            caption_edge: system.caption_edge,
            // Choosing the usual contrast here puts the app's own colours back.
            forced: system.forced.filter(|_| self.contrast != Some(false)),
        }
    }

    /// Whether this device says anything of its own.
    #[cfg(test)]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_device_chose_is_kept_and_wins_over_the_system() {
        let folder = std::env::temp_dir().join(format!("witty-prefs-test-{}", std::process::id()));
        let mut here = Here::load(&folder);
        let mut prefs = Prefs::load(&here);
        assert!(prefs.is_default());
        prefs.opens_on = Some("/libraries".into());
        prefs.text = Some(1.5);
        prefs.motion = Some(true);
        prefs.store(&mut here, Some(&folder));
        let again = Prefs::load(&Here::load(&folder));
        assert_eq!(again, prefs);

        let system = Comfort { text_scale: 1.1, reduce_motion: false, high_contrast: true, ..Comfort::USUAL };
        let asked = again.comfort(system);
        assert_eq!((asked.text_scale, asked.reduce_motion), (1.5, true));
        // What it says nothing about is the system's.
        assert!(asked.high_contrast);
        assert!(!asked.bold_text);

        // Going back to the system's own is kept as going back.
        let mut back = again;
        (back.opens_on, back.text, back.motion) = (None, None, None);
        back.store(&mut here, Some(&folder));
        let last = Prefs::load(&Here::load(&folder));
        assert!(last.is_default());
        assert_eq!(last.comfort(system), system);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_album_art_look_is_kept_and_an_unknown_one_is_the_usual_one() {
        let mut here = Here::default();
        for look in ArtLook::ALL {
            Prefs { art: Some(look), ..Prefs::default() }.store(&mut here, None);
            assert_eq!(Prefs::load(&here).art, Some(look));
        }
        here.set(None, APP, "albumArt", Value::from("hologram"));
        assert_eq!(Prefs::load(&here).art.unwrap_or_default(), ArtLook::Sleeve);
    }

    #[test]
    fn text_is_never_asked_larger_than_the_app_allows() {
        let big = Prefs { text: Some(9.0), ..Prefs::default() };
        assert_eq!(big.comfort(Comfort::USUAL).text_scale, MOST_TEXT);
        let tiny = Prefs { text: Some(0.01), ..Prefs::default() };
        assert_eq!(tiny.comfort(Comfort::USUAL).text_scale, 0.5);
        // A route that isn't one is ignored.
        let mut here = Here::default();
        here.set(None, APP, "opensOn", Value::from("libraries"));
        assert_eq!(Prefs::load(&here).opens_on, None);
    }
}
