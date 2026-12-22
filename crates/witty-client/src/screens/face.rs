//! How a server looks outside its own pages: its logo or the letters of its mark, and its name in the colours its owner
//! gave it. The sign-in screens and the list of servers draw the same one.

use witty_scene::{Access, Fill, Paint, Rect, Rgba, Role, Scene, TextMeasure, TextStyle, Theme};
use witty_screens::{NameHue, ServerName};

use super::Form;

const WHITE: Rgba = Rgba([255; 4]);
/// How small a name may get before it is cut.
const SMALLEST: f32 = 0.75;

/// A part of the name: its words, their colour unless it is the screen's own, and whether they are bold.
type Run = (String, Option<Rgba>, bool);

pub struct Face {
    pub name: String,
    /// Where the kept logo is among the pictures (see `Client::showing`).
    pub logo: Option<String>,
    mark: String,
    runs: Vec<Run>,
}

impl Face {
    /// `look` is the name as the server sends it. A name given on this device has no colours, and keeps the mark.
    pub fn new(
        name: String,
        look: Option<&ServerName>,
        logo: Option<String>,
        theme: &witty_screens::scene::Theme,
    ) -> Self {
        let own = |hue: NameHue| match hue {
            NameHue::Text => None,
            hue => Some(Rgba(hue.colour(theme).parts())),
        };
        let runs = look
            .filter(|look| look.name.trim() == name)
            .map(|look| look.runs(theme).into_iter().map(|run| (run.text.to_owned(), own(run.colour), run.bold)).collect())
            .unwrap_or_else(|| vec![(name.clone(), None, true)]);
        let mark = look
            .map(|look| look.mark.trim())
            .filter(|mark| !mark.is_empty())
            .map_or_else(|| initials(&name), str::to_owned);
        Self { name, logo, mark, runs }
    }

    /// The logo, or the mark on the colour that the name gives.
    pub fn badge(&self, scene: &mut Scene, theme: &Theme, key: &str, at: Rect, scroller: Option<usize>) {
        let radius = at.w * 0.22;
        if let Some(url) = &self.logo {
            let paint = Paint::Image { url: url.clone(), fill: false, radius, placeholder: theme.border };
            scene.push(key, at, scroller, paint);
            return;
        }
        let colour = crate::people::avatar::colour_of_name(&self.name);
        scene.push(key, at, scroller, Paint::Box { fill: Fill::Solid(colour), radius, border: None });
        // Three letters are smaller than one, to fit.
        let size = at.w * if self.mark.chars().count() > 2 { 0.34 } else { 0.44 };
        let letters = Rect::new(at.x, at.y + (at.h - size * 1.3) / 2.0, at.w, size * 1.3);
        let paint = Paint::Text { text: self.mark.clone(), style: TextStyle::new(size, WHITE).bold().centered() };
        scene.push(&format!("{key}/initial"), letters, scroller, paint);
    }

    /// The name on one line of `at`, from its start or in its middle. A long one is drawn smaller, and only then cut.
    pub fn draw_name(
        &self,
        scene: &mut Scene,
        text: &mut dyn TextMeasure,
        key: &str,
        at: Rect,
        scroller: Option<usize>,
        (size, ink, middle): (f32, Rgba, bool),
    ) {
        let style = |size: f32, colour: Option<Rgba>, bold: bool| {
            let mut style = TextStyle::new(size, colour.unwrap_or(ink));
            style.weight = if bold { 800 } else { 600 };
            style
        };
        let widths = |text: &mut dyn TextMeasure, size: f32| -> Vec<f32> {
            self.runs.iter().map(|(words, colour, bold)| wide(text, words, &style(size, *colour, *bold))).collect()
        };
        let whole: f32 = widths(text, size).iter().sum();
        let size = size * (at.w / whole.max(1.0)).clamp(SMALLEST, 1.0);
        let widths = widths(text, size);
        let whole: f32 = widths.iter().sum();
        let mut x = at.x + if middle { ((at.w - whole) / 2.0).max(0.0) } else { 0.0 };
        for (number, ((words, colour, bold), w)) in self.runs.iter().zip(widths).enumerate() {
            let room = at.x + at.w - x;
            if room < size * 0.5 {
                break;
            }
            // A little over what was measured, or rounding cuts the last letter.
            let rect = Rect::new(x, at.y, w.min(room) + 2.0, at.h);
            let paint = Paint::Text { text: words.clone(), style: style(size, *colour, *bold) };
            scene.push(&format!("{key}/run/{number}"), rect, scroller, paint);
            x += w;
        }
    }
}

/// How wide some words are, with the room a space takes when they begin or end with one.
fn wide(text: &mut dyn TextMeasure, words: &str, style: &TextStyle) -> f32 {
    if words.trim() == words {
        return text.measure(words, style, 10_000.0).width;
    }
    text.measure(&format!("|{words}|"), style, 10_000.0).width - text.measure("||", style, 10_000.0).width
}

/// The first letters of the first two words.
fn initials(name: &str) -> String {
    let first = |word: &str| word.chars().find(|letter| letter.is_alphanumeric());
    name.split_whitespace().filter_map(first).take(2).flat_map(char::to_uppercase).collect()
}

/// The server that is being signed in to, as a sign-in screen says it.
#[derive(Clone, Copy)]
pub struct At<'a> {
    pub face: &'a Face,
    /// The short form of its key, for people to compare by eye, once it was trusted.
    pub fingerprint: Option<&'a str>,
}

impl At<'_> {
    /// Its mark beside its name, with the fingerprint under them.
    pub(super) fn draw(&self, form: &mut Form<'_>, theme: &Theme) {
        let size = form.size;
        let side = size * 2.4;
        let badge = Rect::new(form.x, form.y, side, side);
        self.face.badge(&mut form.scene, theme, "server/mark", badge, None);
        let x = badge.right() + size * 0.8;
        let high = if self.fingerprint.is_some() { size * 1.5 } else { side };
        let name = Rect::new(x, form.y, form.x + form.width - x, high);
        form.scene.push("server", name, None, Paint::None).access = Some(Access::new(Role::Text, &*self.face.name));
        let line = Rect::new(name.x, name.y + (high - size * 1.5) / 2.0, name.w, size * 1.5);
        self.face.draw_name(&mut form.scene, form.text, "server/name", line, None, (size * 1.1, theme.text, false));
        if let Some(print) = self.fingerprint {
            let words = format!("Fingerprint {print}");
            let rect = Rect::new(name.x, name.bottom(), name.w, size * 1.1);
            let style = TextStyle::new(size * 0.8, theme.text_secondary);
            form.scene.push("server/print", rect, None, Paint::Text { text: words, style }).access =
                Some(Access::new(Role::Text, words.clone()));
        }
        form.y += side + size * 1.2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> ServerName {
        serde_json::from_value(serde_json::json!({"name": "Moon Den", "mark": "MD", "parts": [
            {"text": "Moon ", "color": {"kind": "static", "hex": "#ff0000"}, "bold": true},
            {"text": "Den"}]}))
        .unwrap()
    }

    #[test]
    fn the_name_keeps_the_colours_its_owner_gave_it() {
        let theme = witty_screens::scene::Theme::default();
        let face = Face::new("Moon Den".into(), Some(&look()), None, &theme);
        assert_eq!(face.runs[0], ("Moon ".to_owned(), Some(Rgba([255, 0, 0, 255])), true));
        assert_eq!(face.runs[1].1, None, "the rest is in the screen's own colour, which can always be read on it");
        // Another name given on this device is that name, with the server's mark.
        let called = Face::new("Upstairs".into(), Some(&look()), None, &theme);
        assert_eq!((called.runs.len(), called.runs[0].0.as_str(), called.mark.as_str()), (1, "Upstairs", "MD"));
    }

    #[test]
    fn a_name_without_a_mark_gives_one_or_two_letters() {
        assert_eq!(initials("riverside home theatre"), "RH");
        assert_eq!(initials("den"), "D");
        assert_eq!(initials("(the) 2nd"), "T2");
        assert_eq!(initials("–"), "");
    }
}
