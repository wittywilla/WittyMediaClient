//! The typefaces a theme brings: which it names, and its files, as WOFF or as they are.

use std::sync::Arc;

use serde::Deserialize;
use witty_paint::{Face, Typefaces};

/// The most faces a theme has.
const MOST: usize = 16;
/// The most a face takes once it is unpacked. The server's limit for a whole theme is lower than two of these.
const MOST_BYTES: usize = 16 << 20;

/// A face as `theme.json` tells of it.
#[derive(Debug, Deserialize)]
struct Told {
    family: String,
    file: String,
    weight: Option<u16>,
    #[serde(default)]
    italic: bool,
}

#[derive(Default, Deserialize)]
struct Kinds {
    #[serde(default)]
    display: Vec<String>,
    #[serde(default)]
    body: Vec<String>,
    #[serde(default)]
    mono: Vec<String>,
}

#[derive(Deserialize)]
struct Theme {
    #[serde(rename = "type", default)]
    kinds: Kinds,
    #[serde(default)]
    fonts: Vec<Told>,
}

/// A font file as a program reads it: WOFF and WOFF2 are unpacked.
fn unpacked(file: Vec<u8>) -> Result<Vec<u8>, String> {
    let font = match file.get(..4) {
        // How large it becomes is in its head, so one that says too much isn't unpacked at all.
        Some(b"wOF2" | b"wOFF") => {
            let says = file.get(16..20).and_then(|says| says.try_into().ok()).map_or(0, u32::from_be_bytes);
            if says as usize > MOST_BYTES {
                return Err("it is too large".into());
            }
            let done =
                if &file[..4] == b"wOF2" { wuff::decompress_woff2(&file) } else { wuff::decompress_woff1(&file) };
            done.map_err(|error| format!("{error:?}"))?
        }
        _ => file,
    };
    if font.len() > MOST_BYTES { Err("it is too large".into()) } else { Ok(font) }
}

/// The typefaces of a theme, with its files read by `file`. A file that can't be had leaves its family to the next one
/// the theme names, as in a browser.
pub fn of(theme: &str, file: impl Fn(&str) -> Result<Vec<u8>, String>) -> Typefaces {
    let Ok(Theme { kinds, fonts }) = serde_json::from_str(theme) else { return Typefaces::default() };
    let named = |family: &String| {
        [&kinds.display, &kinds.body, &kinds.mono].iter().any(|families| families.iter().any(|one| one == family))
    };
    let faces = fonts.into_iter().filter(|told| named(&told.family)).take(MOST).filter_map(|told| {
        match file(&told.file).and_then(unpacked) {
            Ok(data) => {
                let (family, weight, italic) = (told.family, told.weight, told.italic);
                Some(Face { family, weight, italic, data: Arc::new(data) })
            }
            Err(problem) => {
                log::warn!("The theme's typeface {} can't be used: {problem}", told.file);
                None
            }
        }
    });
    Typefaces { faces: faces.collect(), display: kinds.display, body: kinds.body, mono: kinds.mono }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_brings_the_faces_it_names_and_one_that_is_broken_is_left_out() {
        let theme = r#"{"type": {"display": ["Sky", "Inter"], "body": ["Sea", "sans-serif"]},
            "fonts": [{"family": "Sky", "file": "fonts/sky.woff2", "weight": 700}, {"family": "Sea", "file": "gone.ttf"},
                {"family": "Unused", "file": "fonts/sky.woff2"}]}"#;
        let made = of(theme, |name| match name {
            "fonts/sky.woff2" => Ok(witty_screens_assets::INTER_WOFF2.to_vec()),
            _ => Err("it isn't there".into()),
        });
        assert_eq!((made.display.len(), made.body.len()), (2, 2));
        assert_eq!(made.faces.len(), 1);
        assert_eq!((made.faces[0].family.as_str(), made.faces[0].weight), ("Sky", Some(700)));
        assert!(made.faces[0].data.len() > witty_screens_assets::INTER_WOFF2.len(), "it is unpacked");
        assert!(unpacked(b"wOF2 and nothing that is a font".to_vec()).is_err());
        assert!(unpacked(b"wOF2\0\0\0\0\0\0\0\0\0\0\0\0\xff\xff\xff\xff".to_vec()).is_err());
        assert_eq!(of("not a theme", |_| Err(String::new())).faces.len(), 0);
    }
}
