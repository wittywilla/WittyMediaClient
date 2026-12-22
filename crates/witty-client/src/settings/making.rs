//! What goes with the look and the server's badge beside choosing one: following the device's light or dark, making a
//! theme, importing and deleting one, and the logo that is the server's own.

use witty_client_api::types::ThemeMade;
use witty_screens::themes::{MADE_NAME, Made, Scheme, Seeds};

use super::*;

/// The least an accent has to stand out from the page to be seen as a button.
const SEEN: f32 = 3.0;

/// The theme that is being made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Making {
    pub light: bool,
    pub round: bool,
}

impl Default for Making {
    fn default() -> Self {
        Self { light: false, round: true }
    }
}

/// A button of these pages.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// This device follows its own light or dark, or not.
    Follow(bool),
    Make,
    Light(bool),
    Round(bool),
    Accent(&'static str),
    Tint(&'static str),
    Keep,
    ImportTheme,
    DeleteTheme(String),
    ChooseLogo,
    RemoveLogo,
}

/// A file someone is asked to choose, and what it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Theme(PersonalFor),
    Logo,
}

impl Wanted {
    /// The kinds of file it can be.
    pub fn accept(self) -> Vec<String> {
        let kinds: &[&str] = match self {
            Self::Theme(_) => &[".zip"],
            Self::Logo => &["image/png", "image/jpeg", "image/webp", "image/svg+xml"],
        };
        kinds.iter().map(|kind| (*kind).to_owned()).collect()
    }

    /// The most it can hold.
    pub fn most(self) -> u64 {
        match self {
            Self::Theme(_) => 16 * 1024 * 1024,
            Self::Logo => 2 * 1024 * 1024,
        }
    }

    /// What is asked of the server with what was chosen, or why it can't be used.
    pub fn op(self, data: Vec<u8>) -> Result<Op, &'static str> {
        let kind = kind_of(&data);
        match self {
            Self::Theme(_) if kind != Some("application/zip") => Err("That isn't a theme file. It has to be a ZIP."),
            Self::Theme(whose) => Ok(Op::AddTheme(whose, data.into())),
            Self::Logo => match kind.filter(|kind| kind.starts_with("image/")) {
                Some(kind) => Ok(Op::SetLogo(kind, data.into())),
                None => Err("A logo has to be a PNG, JPEG, WebP or SVG picture."),
            },
        }
    }
}

/// What a file is, by how it begins and not by what it is called.
fn kind_of(data: &[u8]) -> Option<&'static str> {
    let text = || std::str::from_utf8(&data[..data.len().min(1024)]).is_ok_and(|text| text.contains("<svg"));
    match data {
        [b'P', b'K', 3, 4, ..] => Some("application/zip"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ if text() => Some("image/svg+xml"),
        _ => None,
    }
}

/// A colour part of the way to another.
fn mix(from: &str, to: &str, part: f32) -> String {
    let (Some(from), Some(to)) = (brand::rgb(from), brand::rgb(to)) else { return from.to_owned() };
    let [r, g, b] = [0, 1, 2].map(|at| (f32::from(from[at]) * (1.0 - part) + f32::from(to[at]) * part).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The colours a theme is made from: greys that lean to the tint, and the accent.
fn seeds(light: bool, accent: &str, tint: &str) -> Seeds {
    let [bg, bg2, bg3, bg4, fg, fg2, fg3, danger, ok, warn] = if light {
        [
            "#f7f8fa", "#ffffff", "#eceef2", "#dcdfe6", "#14161a", "#3f444d", "#5b616c", "#b3261e", "#1b6e3c",
            "#7a5200",
        ]
    } else {
        [
            "#0d0f12", "#15181d", "#1e2228", "#2b3038", "#f2f4f7", "#c3c8d0", "#9aa1ac", "#ff8a80", "#7bd88f",
            "#ffcc66",
        ]
    };
    let part = if light { 0.08 } else { 0.12 };
    Seeds {
        bg: mix(bg, tint, part),
        bg2: mix(bg2, tint, part * 0.8),
        bg3: mix(bg3, tint, part),
        bg4: mix(bg4, tint, part),
        fg: fg.into(),
        fg2: fg2.into(),
        fg3: fg3.into(),
        accent: accent.into(),
        danger: danger.into(),
        ok: ok.into(),
        warn: warn.into(),
    }
}

impl View {
    /// Under the themes there are to choose from.
    pub(super) fn theme_extras(&self, cx: &Context<'_>) -> Vec<Item> {
        let idle = self.busy == 0;
        let on = cx.prefs.follow_dark == Some(true);
        let mut items = vec![
            Item::Switch {
                label: "Light or dark as this device is set".into(),
                on,
                press: Press::Making(Do::Follow(!on)),
                works: true,
            },
            Item::Text(
                "When the theme doesn't go with the device, this device wears a light or dark one that does.".into(),
                Tone::Quiet,
            ),
            Item::Chips(vec![
                Chip::new("Make a theme", Press::Making(Do::Make)).works(idle),
                Chip::new("Import a theme…", Press::Making(Do::ImportTheme)).works(idle),
            ]),
        ];
        let own = self.appearance.iter().flat_map(|there| &there.themes);
        let own = own.filter(|theme| !theme.builtin && (theme.own || self.admin));
        let delete: Vec<Chip> = own
            .map(|theme| {
                let press = Press::Making(Do::DeleteTheme(theme.id.clone()));
                Chip::new(format!("Delete {}", theme.name), press).works(idle).danger()
            })
            .collect();
        if !delete.is_empty() {
            items.push(Item::Heading("Added themes".into()));
            items.push(Item::Chips(delete));
        }
        items
    }

    pub(super) fn making_page(&self) -> Vec<Item> {
        let now = self.making;
        let pick = |words: &str, chosen: bool, what: Do| Chip::new(words, Press::Making(what)).chosen(chosen);
        let swatches = |make: fn(&'static str) -> Do, chosen: &str| {
            let chips = SWATCHES.iter().map(|(name, hex)| {
                Chip::new(*name, Press::Making(make(hex)))
                    .swatch(hex)
                    .spoken(format!("{name}, {hex}"))
                    .chosen(chosen.eq_ignore_ascii_case(hex))
            });
            Item::Chips(chips.collect())
        };
        let (accent, tint) = (self.text_of(Field::ThemeAccent), self.text_of(Field::ThemeTint));
        let mut items = vec![
            self.line(Field::ThemeName, "What to call it"),
            Item::Chips(vec![
                pick("Dark", !now.light, Do::Light(false)),
                pick("Light", now.light, Do::Light(true)),
            ]),
            Item::Heading("Accent: buttons and what is chosen".into()),
            swatches(Do::Accent, &accent),
            self.line(Field::ThemeAccent, "Or a colour code, such as #3a7bd5"),
            Item::Heading("Tint: what the greys lean to".into()),
            swatches(Do::Tint, &tint),
            self.line(Field::ThemeTint, "Or a colour code. Empty: the accent"),
            Item::Heading("Corners".into()),
            Item::Chips(vec![
                pick("Soft", !now.round, Do::Round(false)),
                pick("Round", now.round, Do::Round(true)),
            ]),
        ];
        if let Some(problem) = self.hard_to_see() {
            items.push(Item::Text(problem, Tone::Bad));
        }
        let whose = if self.look_for == PersonalFor::Everyone { "Keep it for everyone" } else { "Keep it" };
        items.push(Item::Chips(vec![Chip::new(whose, Press::Making(Do::Keep)).main().works(self.busy == 0)]));
        items
    }

    /// The accent and tint that are typed. `None` while the accent isn't a colour.
    fn colours(&self) -> Option<(String, String)> {
        let accent = brand::normal_hex(&self.text_of(Field::ThemeAccent))?;
        let tint = self.text_of(Field::ThemeTint);
        let tint = if tint.is_empty() { accent.clone() } else { brand::normal_hex(&tint)? };
        Some((accent, tint))
    }

    /// A warning when the accent can hardly be told from the page.
    fn hard_to_see(&self) -> Option<String> {
        let (accent, tint) = self.colours()?;
        let page = seeds(self.making.light, &accent, &tint).bg;
        let ratio = brand::ratio(brand::rgb(&accent)?, brand::rgb(&page)?);
        (ratio < SEEN).then(|| format!("This accent is hard to see on the page ({ratio:.1} to 1; {SEEN} is the least)."))
    }

    pub(super) fn make(&mut self, what: Do, cx: &Context<'_>) -> Effect {
        match what {
            Do::Follow(on) => {
                return Effect::Prefs(Prefs { follow_dark: on.then_some(true), ..cx.prefs.clone() });
            }
            Do::Make => {
                self.making = Making::default();
                let effect = self.go(Page::MakeTheme);
                self.store(Field::ThemeAccent, SWATCHES[0].1.to_owned());
                return effect;
            }
            Do::Light(light) => self.making.light = light,
            Do::Round(round) => self.making.round = round,
            Do::Accent(hex) => self.store(Field::ThemeAccent, hex.to_owned()),
            Do::Tint(hex) => self.store(Field::ThemeTint, hex.to_owned()),
            Do::Keep => return self.keep_theme(),
            Do::ImportTheme => return Effect::Choose(Wanted::Theme(self.look_for)),
            Do::DeleteTheme(id) => return self.run(Op::DeleteTheme(id)),
            Do::ChooseLogo => return Effect::Choose(Wanted::Logo),
            Do::RemoveLogo => return self.run(Op::RemoveLogo),
        }
        Effect::None
    }

    fn keep_theme(&mut self) -> Effect {
        let name = self.text_of(Field::ThemeName).trim().to_owned();
        if name.is_empty() || name.chars().count() > MADE_NAME {
            return self.say("Type a name for the theme.", true);
        }
        let Some((accent, tint)) = self.colours() else {
            return self.say("A colour is a code like #3a7bd5.", true);
        };
        let made = Made {
            name,
            scheme: if self.making.light { Scheme::Light } else { Scheme::Dark },
            seeds: seeds(self.making.light, &accent, &tint),
            overrides: Default::default(),
            radius: if self.making.round { 18.0 } else { 10.0 },
        };
        let Ok(serde_json::Value::Object(theme)) = serde_json::to_value(&made) else {
            return self.say("This theme can't be sent.", true);
        };
        self.run(Op::MakeTheme(ThemeMade { r#for: self.look_for, theme }))
    }

    /// A file was chosen.
    pub fn chosen(&mut self, wanted: Wanted, data: Result<Vec<u8>, String>) -> Effect {
        match data.and_then(|data| wanted.op(data).map_err(str::to_owned)) {
            Ok(op) => self.run(op),
            Err(problem) => self.say(&problem, true),
        }
    }

    /// The server did one of these.
    pub(super) fn made(&mut self, op: &Op) -> Effect {
        let words = match op {
            Op::MakeTheme(_) => "The theme is kept. Choose it below.",
            Op::AddTheme(..) => "Theme added.",
            Op::DeleteTheme(_) => "The theme is deleted.",
            Op::SetLogo(..) => "Saved. Every screen shows the logo now.",
            _ => "The logo is taken away.",
        };
        if self.page == Page::MakeTheme {
            _ = self.back();
        }
        _ = self.say(words, false);
        if matches!(op, Op::SetLogo(..) | Op::RemoveLogo) { Effect::None } else { self.run(Op::Looks) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_what_it_begins_as_and_nothing_else() {
        assert!(matches!(Wanted::Logo.op(b"\x89PNG\r\n".to_vec()), Ok(Op::SetLogo("image/png", _))));
        assert!(Wanted::Logo.op(b"PK\x03\x04".to_vec()).is_err());
        assert!(Wanted::Theme(PersonalFor::Me).op(b"PK\x03\x04".to_vec()).is_ok());
        assert!(Wanted::Theme(PersonalFor::Me).op(b"MZ".to_vec()).is_err());
    }

    #[test]
    fn a_tint_leans_the_greys_and_leaves_the_text() {
        let made = seeds(false, "#ff0000", "#0000ff");
        let page = brand::rgb(&made.bg).unwrap();
        assert!(page[2] > page[0]);
        assert_eq!((made.accent.as_str(), made.fg.as_str()), ("#ff0000", "#f2f4f7"));
    }
}
