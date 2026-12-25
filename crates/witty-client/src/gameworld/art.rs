//! The world's own drawings, as the module's pages have them: the cartridge, card or disc case a game stands in, and a
//! machine for each kind of console. Plain shapes, with no maker's mark.

use witty_scene::{Fill, Paint, Rect, Rgba, TextStyle};

use super::{Drawing, Game, SURFACE, TEXT, hue};

const SHELL_DARK: Rgba = Rgba([0x14, 0x16, 0x2b, 255]);

fn mix(one: Rgba, other: Rgba, much: f32) -> Rgba {
    let [a, b] = [one.0, other.0];
    let each = |at: usize| (f32::from(a[at]) * much + f32::from(b[at]) * (1.0 - much)).round() as u8;
    Rgba([each(0), each(1), each(2), 255])
}

/// A rectangle with its corners rounded, as a path from the corner of its box.
fn round(x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    format!(
        "M{} {y}H{}Q{} {y} {} {}V{}Q{} {} {} {}H{}Q{x} {} {x} {}V{}Q{x} {y} {} {y}Z",
        x + r,
        x + w - r,
        x + w,
        x + w,
        y + r,
        y + h - r,
        x + w,
        y + h,
        x + w - r,
        y + h,
        x + r,
        y + h,
        y + h - r,
        y + r,
        x + r,
    )
}

impl Drawing<'_> {
    fn shape(&mut self, key: &str, rect: Rect, list: Option<usize>, path: String, fill: Fill) {
        self.scene.push(key, rect, list, Paint::Shape { path, fill, line: None });
    }

    fn bar(&mut self, key: &str, rect: Rect, list: Option<usize>, color: Rgba, radius: f32) {
        self.scene.push(key, rect, list, Paint::Box { fill: Fill::Solid(color), radius, border: None });
    }

    /// The shell a game stands in, around its picture.
    pub(super) fn cartridge(&mut self, key: &str, rect: Rect, list: Option<usize>, game: &Game) {
        let color = hue(&game.console);
        let media = self.media.iter().find(|(id, _)| *id == game.console).map_or("cart", |(_, media)| media.as_str());
        let shell = mix(color, SHELL_DARK, 0.78);
        let across = Fill::Horizontal(mix(shell, TEXT, 0.82), mix(shell, SHELL_DARK, 0.85));
        let (w, h) = (rect.w, rect.h);
        let whole = Rect::new(0.0, 0.0, w, h);
        let label = match media {
            "disc" => {
                let side = w * 0.82;
                let disc = Rect::new(rect.x + w - side, rect.y + (h - side) / 2.0, side, side);
                self.bar(&format!("{key}/disc"), disc, list, Rgba([0xd8, 0xdd, 0xec, 255]), side / 2.0);
                let hole = Rect::new(disc.x + side * 0.42, disc.y + side * 0.42, side * 0.16, side * 0.16);
                self.bar(&format!("{key}/hole"), hole, list, SURFACE, side * 0.08);
                let case = Rect::new(rect.x, rect.y, w * 0.92, h);
                self.bar(&format!("{key}/body"), case, list, mix(color, SHELL_DARK, 0.3), w * 0.03);
                self.bar(&format!("{key}/spine"), Rect::new(rect.x, rect.y, w * 0.095, h), list, color, 2.0);
                Rect::new(rect.x + w * 0.095, rect.y, w * 0.825, h)
            }
            "pocket" => {
                let r = w * 0.07;
                let path = format!(
                    "M{r} 0H{}V{}H{w}V{}Q{w} {h} {} {h}H{r}Q0 {h} 0 {}V{r}Q0 0 {r} 0Z",
                    w * 0.86,
                    h * 0.06,
                    h - r,
                    w - r,
                    h - r
                );
                self.shape(&format!("{key}/body"), rect, list, path, across);
                Rect::new(rect.x + w * 0.08, rect.y + h * 0.1, w * 0.84, h * 0.84)
            }
            _ => {
                let r = w * 0.09;
                let path = format!(
                    "M{r} 0H{}Q{w} 0 {w} {r}V{}H{}V{h}H{}V{}H0V{r}Q0 0 {r} 0Z",
                    w - r,
                    h * 0.93,
                    w * 0.9,
                    w * 0.1,
                    h * 0.93
                );
                self.shape(&format!("{key}/body"), rect, list, path, across);
                for ridge in 0..3 {
                    let path = round(0.0, 0.0, whole.w * 0.6, h * 0.008, 2.0);
                    let at = Rect::new(rect.x + w * 0.2, rect.y + h * (0.022 + ridge as f32 * 0.018), w * 0.6, h * 0.008);
                    self.shape(&format!("{key}/ridge{ridge}"), at, list, path, Fill::Solid(Rgba([0, 0, 0, 70])));
                }
                Rect::new(rect.x + w * 0.07, rect.y + h * 0.09, w * 0.86, h * 0.82)
            }
        };
        let url = game.picture.as_deref().and_then(|id| (self.picture)(id, (label.w * self.scale).ceil() as i32));
        let back = Fill::Vertical(color, mix(color, SHELL_DARK, 0.3));
        self.scene.push(&format!("{key}/label"), label, list, Paint::Box { fill: back, radius: w * 0.05, border: None });
        if let Some(url) = url {
            let paint = Paint::Image { url, fill: true, radius: w * 0.05, placeholder: Rgba::TRANSPARENT };
            self.scene.push(&format!("{key}/picture"), label, list, paint);
        } else {
            // Without art, its first letters: the whole name stands once, under or beside it.
            let letters: String = game
                .title
                .split_whitespace()
                .take(2)
                .filter_map(|word| word.chars().next())
                .flat_map(char::to_uppercase)
                .collect();
            let big = TextStyle::new(w * 0.3, TEXT).bold().centered();
            let at = Rect::new(label.x, label.y + label.h * 0.28, label.w, w * 0.4);
            self.scene.push(&format!("{key}/letters"), at, list, Paint::Text { text: letters, style: big });
            let at = Rect::new(label.x, label.bottom() - 52.0, label.w, 44.0);
            let style = TextStyle::new(34.0, TEXT).bold().centered();
            let text = game.console.to_uppercase();
            self.scene.push(&format!("{key}/short"), at, list, Paint::Text { text, style });
        }
    }

    /// A console's machine, drawn to stand in a box.
    pub(super) fn machine(&mut self, key: &str, into: Rect, list: Option<usize>, console: &str, media: &str) {
        let color = hue(console);
        let (light, dark, black) = (mix(color, TEXT, 0.55), mix(color, SHELL_DARK, 0.55), mix(color, SHELL_DARK, 0.2));
        // Drawn on a board of 200 by 130, then fitted.
        let k = (into.w / 200.0).min(into.h / 130.0);
        let (left, top) = (into.x + (into.w - 200.0 * k) / 2.0, into.y + (into.h - 130.0 * k) / 2.0);
        let mut at = 0;
        let mut part = |draw: &mut Self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Rgba| {
            let rect = Rect::new(left + x * k, top + y * k, w * k, h * k);
            at += 1;
            draw.bar(&format!("{key}/part{at}"), rect, list, fill, r * k);
        };
        match media {
            "pocket" => {
                part(self, 52.0, 2.0, 96.0, 126.0, 14.0, color);
                part(self, 62.0, 12.0, 76.0, 54.0, 6.0, black);
                part(self, 70.0, 19.0, 60.0, 40.0, 3.0, light);
                part(self, 66.0, 88.0, 30.0, 10.0, 3.0, black);
                part(self, 76.0, 78.0, 10.0, 30.0, 3.0, black);
                part(self, 108.0, 92.0, 14.0, 14.0, 7.0, dark);
                part(self, 126.0, 82.0, 14.0, 14.0, 7.0, dark);
            }
            "disc" => {
                part(self, 30.0, 34.0, 140.0, 40.0, 16.0, light);
                part(self, 62.0, 40.0, 76.0, 26.0, 13.0, color);
                part(self, 92.0, 48.0, 16.0, 10.0, 5.0, dark);
                part(self, 24.0, 66.0, 152.0, 46.0, 10.0, color);
                part(self, 24.0, 94.0, 152.0, 18.0, 9.0, dark);
                part(self, 40.0, 74.0, 34.0, 9.0, 4.0, black);
                part(self, 80.0, 74.0, 34.0, 9.0, 4.0, black);
                part(self, 156.0, 76.0, 7.0, 7.0, 3.5, TEXT);
            }
            _ => {
                part(self, 62.0, 4.0, 76.0, 48.0, 6.0, black);
                part(self, 72.0, 12.0, 56.0, 26.0, 3.0, light);
                part(self, 36.0, 40.0, 128.0, 36.0, 10.0, light);
                part(self, 70.0, 44.0, 60.0, 8.0, 4.0, black);
                part(self, 24.0, 68.0, 152.0, 46.0, 12.0, color);
                part(self, 24.0, 94.0, 152.0, 20.0, 10.0, dark);
                part(self, 40.0, 80.0, 9.0, 9.0, 4.5, TEXT);
                part(self, 62.0, 98.0, 24.0, 9.0, 4.5, black);
                part(self, 94.0, 98.0, 24.0, 9.0, 4.5, black);
                part(self, 130.0, 100.0, 62.0, 26.0, 12.0, light);
                part(self, 140.0, 110.0, 14.0, 5.0, 2.0, black);
                part(self, 144.5, 105.5, 5.0, 14.0, 2.0, black);
                part(self, 170.0, 109.0, 8.0, 8.0, 4.0, black);
                part(self, 180.0, 104.0, 8.0, 8.0, 4.0, black);
            }
        }
    }
}
