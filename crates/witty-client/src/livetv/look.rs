//! Which look what the app draws of live TV itself has: the channel's banner, what is on now and next, and the small
//! guide over the picture. The guide is a page, drawn by the server's own look; these follow the same choice. It is
//! decided here and nowhere else.

use serde_json::{Map, Value};
use witty_scene::{Rgba, Theme};
use witty_screens::{Props, tv_look};
use witty_screens::guide::guide_tones;
use witty_screens::scene::{Colour, Theme as PageTheme};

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
    let name = tv_look(text("guideTheme").unwrap_or_default(), theme, "", experience);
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
