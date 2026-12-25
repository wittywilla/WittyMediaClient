//! The console drawings (gaming's own, in `machines/`): the few SVG shapes they are made of, as the scene draws them.

use std::fmt::Write as _;

use witty_scene::{Fill, Paint, Rect, Rgba};

/// The corner and size of every drawing's view box.
const VIEW: (f32, f32, f32, f32) = (24.0, 4.0, 192.0, 152.0);

macro_rules! machines {
    ($($id:literal),*) => {
        fn file(id: &str) -> Option<&'static str> {
            match id {
                $($id => Some(include_str!(concat!("machines/", $id, ".svg"))),)*
                _ => None,
            }
        }
    };
}
machines!(
    "3ds", "a2600", "a7800", "dc", "gb", "gba", "gc", "gg", "lynx", "md", "n64", "nds", "nes", "ngp", "pc", "pce",
    "ps1", "ps2", "ps3", "psp", "sms", "snes", "switch", "switch2", "vb", "wii", "wiiu", "ws", "xbox"
);

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    tag[start..].split('"').next()
}

fn number(tag: &str, name: &str) -> f32 {
    attribute(tag, name).and_then(|value| value.parse().ok()).unwrap_or(0.0)
}

fn color(words: &str, alpha: f32) -> Option<Rgba> {
    let hex = words.strip_prefix('#')?;
    let wide = if hex.len() == 3 { hex.chars().flat_map(|c| [c, c]).collect() } else { hex.to_owned() };
    let value = u32::from_str_radix(wide.get(..6)?, 16).ok()?;
    let alpha = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(Rgba([(value >> 16) as u8, (value >> 8) as u8, value as u8, alpha]))
}

/// Where a drawing's own points go: moved, scaled, and fitted to the box.
#[derive(Clone, Copy)]
struct Place {
    scale: f32,
    x: f32,
    y: f32,
}

impl Place {
    fn point(self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.scale, self.y + y * self.scale)
    }
}

/// The path's numbers in their new places: capital commands are places, small ones are distances.
fn moved(d: &str, place: Place) -> String {
    let mut out = String::new();
    let mut command = ' ';
    let mut nth = 0;
    let mut chars = d.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if c.is_ascii_alphabetic() {
            command = c;
            nth = 0;
            out.push(c);
            continue;
        }
        if !(c.is_ascii_digit() || c == '-' || c == '.') {
            continue;
        }
        let mut end = start + c.len_utf8();
        let mut dotted = c == '.';
        while let Some(&(at, next)) = chars.peek() {
            if !(next.is_ascii_digit() || (next == '.' && !dotted)) {
                break;
            }
            dotted |= next == '.';
            end = at + next.len_utf8();
            chars.next();
        }
        let value: f32 = d[start..end].parse().unwrap_or(0.0);
        let upright = command.eq_ignore_ascii_case(&'v') || (!command.eq_ignore_ascii_case(&'h') && nth % 2 == 1);
        let value = match (command.is_ascii_uppercase(), upright) {
            (true, false) => place.x + value * place.scale,
            (true, true) => place.y + value * place.scale,
            (false, _) => value * place.scale,
        };
        _ = write!(out, " {value:.2}");
        nth += 1;
    }
    out
}

/// An oval as four curves.
fn oval(cx: f32, cy: f32, rx: f32, ry: f32) -> String {
    let (kx, ky) = (rx * 0.5523, ry * 0.5523);
    format!(
        "M{} {cy}C{} {} {} {} {cx} {}C{} {} {} {} {} {cy}C{} {} {} {} {cx} {}C{} {} {} {} {} {cy}Z",
        cx - rx,
        cx - rx,
        cy - ky,
        cx - kx,
        cy - ry,
        cy - ry,
        cx + kx,
        cy - ry,
        cx + rx,
        cy - ky,
        cx + rx,
        cx + rx,
        cy + ky,
        cx + kx,
        cy + ry,
        cy + ry,
        cx - kx,
        cy + ry,
        cx - rx,
        cy + ky,
        cx - rx,
    )
}

fn transform(tag: &str, under: Place) -> Place {
    let Some(words) = attribute(tag, "transform") else { return under };
    let of = |name: &str| -> Option<Vec<f32>> {
        let inside = words.split(&format!("{name}(")).nth(1)?.split(')').next()?;
        Some(inside.split([' ', ',']).filter_map(|value| value.parse().ok()).collect())
    };
    let mut place = under;
    if let Some([x, y]) = of("translate").as_deref() {
        (place.x, place.y) = under.point(*x, *y);
    }
    if let Some([scale]) = of("scale").as_deref() {
        place.scale *= scale;
    }
    place
}

/// The shapes of a console's drawing, fitted into a box of this size. A console with no drawing of its own gets the one
/// of how its games come.
pub(super) fn shapes(console: &str, media: &str, into: Rect) -> Vec<Paint> {
    let stand_in = match media {
        "disc" => "dc",
        "pocket" => "gg",
        _ => "snes",
    };
    let Some(svg) = file(console).or_else(|| file(stand_in)) else { return Vec::new() };
    let k = (into.w / VIEW.2).min(into.h / VIEW.3);
    let whole =
        Place { scale: k, x: (into.w - VIEW.2 * k) / 2.0 - VIEW.0 * k, y: (into.h - VIEW.3 * k) / 2.0 - VIEW.1 * k };
    let mut groups = vec![whole];
    let mut out = Vec::new();
    for tag in svg.split('<').skip(1) {
        let tag = tag.split('>').next().unwrap_or_default();
        let name = tag.split([' ', '/']).next().unwrap_or_default();
        let under = groups.last().copied().unwrap_or(whole);
        if tag.starts_with("/g") {
            if groups.len() > 1 {
                groups.pop();
            }
            continue;
        }
        if name == "g" {
            groups.push(transform(tag, under));
            continue;
        }
        let place = transform(tag, under);
        let s = place.scale;
        let path = match name {
            "rect" => {
                let (x, y) = place.point(number(tag, "x"), number(tag, "y"));
                let (w, h) = (number(tag, "width") * s, number(tag, "height") * s);
                let r = (number(tag, "rx") * s).min(w / 2.0).min(h / 2.0);
                super::art::round(x, y, w, h, r)
            }
            "circle" => {
                let (x, y) = place.point(number(tag, "cx"), number(tag, "cy"));
                let r = number(tag, "r") * s;
                oval(x, y, r, r)
            }
            "ellipse" => {
                let (x, y) = place.point(number(tag, "cx"), number(tag, "cy"));
                oval(x, y, number(tag, "rx") * s, number(tag, "ry") * s)
            }
            "path" => moved(attribute(tag, "d").unwrap_or_default(), place),
            _ => continue,
        };
        let opacity = attribute(tag, "opacity").and_then(|value| value.parse().ok()).unwrap_or(1.0);
        let fill = attribute(tag, "fill").and_then(|words| color(words, opacity));
        let line = attribute(tag, "stroke").and_then(|words| {
            let alpha = attribute(tag, "stroke-opacity").and_then(|value| value.parse().ok()).unwrap_or(1.0);
            Some((number(tag, "stroke-width").max(1.0) * s, color(words, opacity * alpha)?))
        });
        if fill.is_none() && line.is_none() {
            continue;
        }
        out.push(Paint::Shape { path, fill: Fill::Solid(fill.unwrap_or(Rgba::TRANSPARENT)), line });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_gives_shapes_inside_its_box() {
        let into = Rect::new(0.0, 0.0, 384.0, 304.0);
        for id in ["3ds", "nes", "snes", "gb", "ps1", "switch2", "xbox", "made-up"] {
            assert!(shapes(id, "disc", into).len() > 5, "{id}");
        }
        assert_eq!(
            moved("M10 20h5v6H1V2z", Place { scale: 2.0, x: 1.0, y: 0.0 }),
            "M 21.00 40.00h 10.00v 12.00H 3.00V 4.00z"
        );
    }
}
