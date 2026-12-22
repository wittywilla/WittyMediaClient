//! Which look what the app draws of live TV itself has: the channel's banner, what is on now and next, and the small
//! guide over the picture. The guide is a page, drawn by the server's own look; these follow the same choice. It is
//! decided here and nowhere else.

use serde_json::{Map, Value};
use witty_scene::{Rgba, Theme};
use witty_screens::Props;
use witty_screens::guide::guide_tones;
use witty_screens::scene::{Colour, Theme as PageTheme};

/// The looks of live TV, as the catalogue's `tvThemes` names them.
const TV_LOOKS: [&str; 8] =
    ["modern", "classic", "satellite", "teletext", "listings", "bigpicture", "outline", "compact"];
/// The look a person makes of their own colours. Only they choose it.
const CUSTOM: &str = "custom";

/// The look live TV has: what somebody chose (the first that is a look), else the chosen theme's, else that of the
/// app's look, else modern.
///
/// To be replaced by the SDK's `witty_screens::tv_look`, which has this name and these arguments, once the pinned
/// `witty-screens` has it.
pub fn tv_look(chosen: &[&str], theme: &str, experience: &str) -> &'static str {
    let known = |name: &str| TV_LOOKS.into_iter().find(|look| *look == name);
    let own = |name: &&str| known(name).or_else(|| (*name == CUSTOM).then_some(CUSTOM));
    chosen.iter().find_map(own).or_else(|| known(theme)).or_else(|| known(experience)).unwrap_or(TV_LOOKS[0])
}

/// Each colour's setting, its name in the colours kept for each look, and its name in a look.
const COLOURS: [(&str, &str, &str); 6] = [
    ("guideColourBg", "bg", "background"),
    ("guideColourCell", "cell", "programmes"),
    ("guideColourLive", "live", "onNow"),
    ("guideColourHi", "hi", "highlight"),
    ("guideColourAccent", "accent", "accent"),
    ("guideColourText", "text", "text"),
];

fn rgba(colour: Colour) -> Rgba {
    Rgba(colour.parts())
}

/// The app's theme with the colours of live TV's look. `own`: the person's settings of the TV module, empty until they
/// are read. `theme` and `experience`: the looks the chosen theme and the app's look suggest.
pub fn dressed(base: &Theme, page: &PageTheme, own: &Map<String, Value>, theme: &str, experience: &str) -> Theme {
    let text = |key: &str| own.get(key).and_then(Value::as_str).filter(|words| !words.is_empty());
    let name = tv_look(&[text("guideTheme").unwrap_or_default()], theme, experience);
    let kept = own.get("guideColours").and_then(|colours| colours.get(name));
    let colours: Map<String, Value> = COLOURS
        .iter()
        .filter_map(|(key, short, is)| {
            let chosen = text(key).or_else(|| kept?.get(short)?.as_str())?;
            Some(((*is).to_owned(), chosen.into()))
        })
        .collect();
    let look: Props =
        [("name".to_owned(), Value::from(name)), ("colors".to_owned(), Value::Object(colours))].into_iter().collect();
    let tones = guide_tones(&look, page);
    Theme {
        background: rgba(tones.cell),
        card: rgba(tones.panel),
        border: rgba(tones.line),
        text: rgba(tones.text),
        text_secondary: rgba(tones.soft),
        accent: rgba(tones.accent),
        on_accent: rgba(tones.accent_text),
        danger: base.danger,
        focus: rgba(tones.highlight),
        button: base.button,
    }
}
