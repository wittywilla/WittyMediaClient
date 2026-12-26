//! How a server looks outside its own pages: its logo, or the letters its owner chose instead, and its name in the colours its owner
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
    /// The letters chosen for the badge; empty when it is a picture.
    mark: String,
    runs: Vec<Run>,
}

impl Face {
    /// `look` is the name as the server sends it. A name given on this device has no colours, and keeps the badge.
    /// A server that hasn't said what it is like has the picture.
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
        let mark = look.map(|look| look.mark.trim().to_owned()).unwrap_or_default();
        Self { name, logo, mark, runs }
    }

    /// The chosen letters on the colour that the name gives, or else the logo: the server's, or WittyMediaServer's.
    pub fn badge(&self, scene: &mut Scene, theme: &Theme, key: &str, at: Rect, scroller: Option<usize>) {
        let radius = at.w * 0.22;
        if self.mark.is_empty() {
            let url = self.logo.clone().unwrap_or_else(|| crate::artwork::MARK.to_owned());
            let paint = Paint::Image { url, fill: false, radius, placeholder: theme.border };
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
        // Word by word, each in its part's colour: a name that is cut ends after a whole word, never inside one.
        let parts: Vec<(&str, Option<Rgba>, bool)> = self
            .runs
            .iter()
            .flat_map(|(words, colour, bold)| pieces(words).into_iter().map(move |piece| (piece, *colour, *bold)))
            .collect();
        let Some(&(first, first_colour, first_bold)) = parts.first() else { return };
        let widths = |text: &mut dyn TextMeasure, size: f32| -> Vec<f32> {
            parts.iter().map(|(words, colour, bold)| wide(text, words, &style(size, *colour, *bold))).collect()
        };
        let whole: f32 = widths(text, size).iter().sum();
        let size = size * (at.w / whole.max(1.0)).clamp(SMALLEST, 1.0);
        let widths = widths(text, size);
        let whole: f32 = widths.iter().sum();
        let dots = wide(text, DOTS, &style(size, None, false));
        // Half a pixel either way is rounding, not a name too long.
        let shown = if whole <= at.w + 0.5 {
            parts.len()
        } else {
            let words: Vec<&str> = parts.iter().map(|part| part.0).collect();
            whole_words(&words, &widths, at.w, dots)
        };
        if shown == 0 {
            // Not even a letter and the ellipsis fit: the painter cuts the first word, and ends it with its own.
            let paint = Paint::Text { text: first.to_owned(), style: style(size, first_colour, first_bold) };
            scene.push(&format!("{key}/run/0"), at, scroller, paint);
            return;
        }
        let cut = shown < parts.len();
        let drawn: f32 = widths[..shown].iter().sum::<f32>() + if cut { dots } else { 0.0 };
        let mut x = at.x + if middle { ((at.w - drawn) / 2.0).max(0.0) } else { 0.0 };
        for (number, ((words, colour, bold), w)) in parts.iter().zip(&widths).take(shown).enumerate() {
            // The space between two words is the room it was measured to take: there is nothing to draw in it.
            if !words.trim().is_empty() {
                // A little over what was measured, or rounding cuts the last letter.
                let rect = Rect::new(x, at.y, w + 2.0, at.h);
                let paint = Paint::Text { text: (*words).to_owned(), style: style(size, *colour, *bold) };
                scene.push(&format!("{key}/run/{number}"), rect, scroller, paint);
            }
            x += w;
        }
        if cut {
            // The ellipsis is in the colour of the word it follows.
            let colour = parts[shown - 1].1;
            let paint = Paint::Text { text: DOTS.to_owned(), style: style(size, colour, false) };
            scene.push(&format!("{key}/run/dots"), Rect::new(x, at.y, dots + 2.0, at.h), scroller, paint);
        }
    }
}

/// What ends a name that was cut.
const DOTS: &str = "…";

/// Some words in the order they are read: each word, and the spaces between two of them, on its own.
fn pieces(words: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut space = None;
    for (at, letter) in words.char_indices() {
        let is = letter.is_whitespace();
        if space.is_some_and(|was| was != is) {
            out.push(&words[start..at]);
            start = at;
        }
        space = Some(is);
    }
    if start < words.len() {
        out.push(&words[start..]);
    }
    out
}

/// How many of a name's pieces are drawn before the ellipsis, when the name is wider than its room. It ends after a
/// whole word, without the space that follows it. A first word that is too long by itself (the pieces of a gradient are
/// its letters) ends after the letters that fit; 0 when none does.
fn whole_words(pieces: &[&str], widths: &[f32], room: f32, dots: f32) -> usize {
    // Past the end is where a word ends too.
    let space = |at: usize| pieces.get(at).is_none_or(|piece| piece.trim().is_empty());
    let mut end = 0.0;
    let mut fit = 0;
    for w in widths {
        if end + w + dots > room + 0.5 {
            break;
        }
        end += w;
        fit += 1;
    }
    let mut shown = fit;
    while shown > 0 && !space(shown) && !space(shown - 1) {
        shown -= 1;
    }
    if shown == 0 {
        shown = fit;
    }
    while shown > 0 && space(shown - 1) {
        shown -= 1;
    }
    shown
}

/// How wide some words are, with the room a space takes when they begin or end with one.
fn wide(text: &mut dyn TextMeasure, words: &str, style: &TextStyle) -> f32 {
    if words.trim() == words {
        return text.measure(words, style, 10_000.0).width;
    }
    text.measure(&format!("|{words}|"), style, 10_000.0).width - text.measure("||", style, 10_000.0).width
}

/// The server that is being signed in to, as a sign-in screen says it.
#[derive(Clone, Copy)]
pub struct At<'a> {
    pub face: &'a Face,
    /// The short form of its key, for people to compare by eye, once it was trusted.
    pub fingerprint: Option<&'a str>,
    /// How it is connected.
    pub reach: crate::servers::Reach,
}

impl At<'_> {
    /// Its mark over its name, in the middle, with the fingerprint under them.
    pub(super) fn draw(&self, form: &mut Form<'_>, theme: &Theme) {
        let size = form.size;
        let side = size * 2.8;
        let badge = Rect::new(form.x + (form.width - side) / 2.0, form.y, side, side);
        self.face.badge(&mut form.scene, theme, "server/mark", badge, None);
        let line = Rect::new(form.x, badge.bottom() + size * 0.25, form.width, size * 1.6);
        form.scene.push("server", line, None, Paint::None).access = Some(Access::new(Role::Text, &*self.face.name));
        self.face.draw_name(&mut form.scene, form.text, "server/name", line, None, (size * 1.1, theme.text, true));
        form.y = line.bottom();
        if let Some(print) = self.fingerprint {
            let words = format!("Fingerprint {print}");
            let rect = Rect::new(form.x, form.y, form.width, size * 1.1);
            let style = TextStyle::new(size * 0.8, theme.text_secondary).centered();
            form.scene.push("server/print", rect, None, Paint::Text { text: words.clone(), style }).access =
                Some(Access::new(Role::Text, words.clone()));
            form.y += rect.h;
        }
        if self.reach != crate::servers::Reach::Unknown {
            let place = Rect::new(form.x, form.y, form.width, size * 1.15);
            let (scene, text) = (&mut form.scene, &mut *form.text);
            super::reaching::reach_mark(scene, text, theme, "server/reach", place, None, size, self.reach, true);
            form.y += place.h;
        }
        form.y += size;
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
        assert_eq!(face.runs[1].1, None, "the rest is in the screen's own color, which can always be read on it");
        // Another name given on this device is that name, with the server's mark.
        let called = Face::new("Upstairs".into(), Some(&look()), None, &theme);
        assert_eq!((called.runs.len(), called.runs[0].0.as_str(), called.mark.as_str()), (1, "Upstairs", "MD"));
    }

    /// Every letter is ten wide, a space too.
    struct Even;

    impl TextMeasure for Even {
        fn measure(&mut self, text: &str, _: &TextStyle, _: f32) -> witty_scene::TextSize {
            witty_scene::TextSize { width: text.chars().count() as f32 * 10.0, height: 20.0, lines: 1 }
        }
    }

    fn drawn(face: &Face, room: f32) -> Vec<(String, f32, Rgba)> {
        let ink = Rgba([1, 2, 3, 255]);
        let mut scene = Scene::new("name", (400.0, 100.0), &Theme::default());
        face.draw_name(&mut scene, &mut Even, "name", Rect::new(0.0, 0.0, room, 30.0), None, (20.0, ink, false));
        let said = |node: &witty_scene::Node| match &node.paint {
            Paint::Text { text, style } => Some((text.clone(), node.rect.x, style.color)),
            _ => None,
        };
        scene.nodes.iter().filter_map(said).collect()
    }

    #[test]
    fn a_name_keeps_its_space_and_its_colours_whole_or_cut() {
        let theme = witty_screens::scene::Theme::default();
        let face = Face::new("Moon Den".into(), Some(&look()), None, &theme);
        let (red, ink) = (Rgba([255, 0, 0, 255]), Rgba([1, 2, 3, 255]));
        // Whole: the second word begins a space after the first, each in its colour.
        assert_eq!(drawn(&face, 200.0), [("Moon".to_owned(), 0.0, red), ("Den".to_owned(), 50.0, ink)]);
        // Too long even when smaller (eight letters of ten in 50): it ends after a whole word, in that word's colour,
        // and the space before the ellipsis is gone. At three quarters of its size a letter is still ten here.
        assert_eq!(drawn(&face, 50.0), [("Moon".to_owned(), 0.0, red), ("…".to_owned(), 40.0, red)]);
    }

    #[test]
    fn a_name_too_long_ends_after_a_whole_word() {
        assert_eq!(pieces("Lantern House"), ["Lantern", " ", "House"]);
        assert_eq!(pieces("Moon "), ["Moon", " "]);
        assert!(pieces("").is_empty());
        let name = ["Lantern", " ", "House"];
        let widths = [70.0, 10.0, 50.0];
        assert_eq!(whole_words(&name, &widths, 139.0, 10.0), 1, "the first word, then the ellipsis");
        assert_eq!(whole_words(&name, &widths, 140.0, 10.0), 3);
        assert_eq!(whole_words(&name, &widths, 60.0, 10.0), 0, "the painter cuts a first word that is too long");
        // A gradient's pieces are its letters: it still ends after a word, or after the letters that fit of the first.
        let letters = ["A", "b", " ", "C", "d"];
        let tens = [10.0; 5];
        assert_eq!(whole_words(&letters, &tens, 45.0, 10.0), 2);
        assert_eq!(whole_words(&letters, &tens, 25.0, 10.0), 1);
        assert_eq!(whole_words(&letters, &tens, 5.0, 10.0), 0);
    }

    #[test]
    fn a_server_without_chosen_letters_has_a_logo() {
        let theme = witty_screens::scene::Theme::default();
        let badge = |face: &Face| {
            let mut scene = Scene::new("badge", (100.0, 100.0), &Theme::default());
            face.badge(&mut scene, &Theme::default(), "mark", Rect::new(0.0, 0.0, 40.0, 40.0), None);
            scene.nodes.iter().find_map(|node| match &node.paint {
                Paint::Image { url, .. } => Some(url.clone()),
                Paint::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
        };
        let built_in = Some(crate::artwork::MARK.to_owned());
        // Not heard from yet, renamed, and one whose badge is a picture.
        assert_eq!(badge(&Face::new("Den".into(), None, None, &theme)), built_in);
        let picture = ServerName::plain("Den");
        assert_eq!(badge(&Face::new("Upstairs".into(), Some(&picture), None, &theme)), built_in);
        let own = Face::new("Den".into(), Some(&picture), Some("local:logo:den".into()), &theme);
        assert_eq!(badge(&own).as_deref(), Some("local:logo:den"));
        // Letters that were chosen stay, though a logo was kept from before.
        let lettered = Face::new("Moon Den".into(), Some(&look()), Some("local:logo:den".into()), &theme);
        assert_eq!(badge(&lettered).as_deref(), Some("MD"));
    }
}
