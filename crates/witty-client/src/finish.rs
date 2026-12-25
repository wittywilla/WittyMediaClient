//! What a theme has beyond its colours: the picture behind everything, panels of glass and buttons that shine, as far as
//! the look asks for them. It is laid over a finished scene, so pages, the menu and the app's own screens all get the
//! same. Whoever asked for more contrast gets none of it, and with less motion the picture is only its first layer.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use witty_paint::{Pictures, Pixmap};
use witty_scene::{Fill, Node, NodeId, Paint, Rect, Rgba, Scene, When};
use witty_screens::scene::Colour;

/// The longest side the picture behind everything is made at. It is soft, so it is drawn larger.
const SIDE: f32 = 640.0;
/// A box less high than this is a line or a mark, not a button.
const BUTTON: f32 = 24.0;

type Rgb4 = [f32; 4];

/// A colour as a theme writes it, on a scale of 0 to 1.
fn colour(text: &str) -> Option<Rgb4> {
    Colour::parse(text).map(|colour| colour.parts().map(|part| f32::from(part) / 255.0))
}

fn rgba(text: &str) -> Option<Rgba> {
    Colour::parse(text).map(|colour| Rgba(colour.parts()))
}

#[derive(Clone, Debug, PartialEq)]
struct Stops(Vec<(f32, Rgb4)>);

impl Stops {
    fn read(value: &Value) -> Option<Self> {
        let stops = value
            .as_array()?
            .iter()
            .filter_map(|stop| Some((stop.get("at")?.as_f64()? as f32 / 100.0, colour(stop.get("color")?.as_str()?)?)));
        let mut stops: Vec<_> = stops.collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        Some(Self(stops)).filter(|stops| !stops.0.is_empty())
    }

    fn at(&self, place: f32) -> Rgb4 {
        let after = self.0.partition_point(|(at, _)| *at <= place);
        let last = self.0.len() - 1;
        let ((from, a), (to, b)) = (self.0[after.saturating_sub(1)], self.0[after.min(last)]);
        let part = if to > from { ((place - from) / (to - from)).clamp(0.0, 1.0) } else { 0.0 };
        std::array::from_fn(|at| a[at] + (b[at] - a[at]) * part)
    }
}

/// One layer. Places are parts of the window, 0 to 1.
#[derive(Clone, Debug)]
enum Layer {
    /// Along a line at this angle: 180 is from the top down.
    Gradient {
        angle: f32,
        stops: Stops,
    },
    Light {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        colour: Rgb4,
        fade: f32,
    },
    Shape {
        hill: bool,
        x: f32,
        y: f32,
        size: f32,
        stops: Stops,
    },
    Image {
        file: String,
        whole: bool,
        picture: Option<Arc<image::RgbaImage>>,
    },
}

impl Layer {
    fn read(value: &Value) -> Option<Self> {
        let part = |name: &str| value.get(name).and_then(Value::as_f64).map(|part| part as f32 / 100.0);
        let own = || value.get("color").and_then(Value::as_str).and_then(colour);
        Some(match value.get("type")?.as_str()? {
            "gradient" => Self::Gradient {
                angle: value.get("angle").and_then(Value::as_f64).unwrap_or(180.0) as f32,
                stops: Stops::read(value.get("stops")?)?,
            },
            "radial" => Self::Light {
                x: part("x")?,
                y: part("y")?,
                w: part("w")?.max(0.001),
                h: part("h")?.max(0.001),
                colour: own()?,
                fade: part("fade").unwrap_or(1.0).max(0.001),
            },
            "shape" => Self::Shape {
                hill: value.get("kind").and_then(Value::as_str) == Some("hill"),
                x: part("x")?,
                y: part("y")?,
                size: part("size")?.max(0.001),
                stops: value.get("stops").and_then(Stops::read).or_else(|| Some(Stops(vec![(0.0, own()?)])))?,
            },
            "image" => Self::Image {
                file: value.get("file")?.as_str()?.to_owned(),
                whole: value.get("fit").and_then(Value::as_str) == Some("contain"),
                picture: None,
            },
            _ => return None,
        })
    }

    /// The colour it has at a point of a picture this big, with how much of it covers what is below.
    fn at(&self, x: f32, y: f32, (width, height): (f32, f32)) -> Rgb4 {
        const NOTHING: Rgb4 = [0.0; 4];
        match self {
            Self::Gradient { angle, stops } => {
                let (sin, cos) = angle.to_radians().sin_cos();
                let long = (width * sin).abs() + (height * cos).abs();
                let along = (x - width / 2.0) * sin - (y - height / 2.0) * cos;
                stops.at(along / long.max(1.0) + 0.5)
            }
            Self::Light { x: cx, y: cy, w, h, colour, fade } => {
                let far = ((x / width - cx) / w).hypot((y / height - cy) / h);
                let [r, g, b, a] = *colour;
                [r, g, b, a * (1.0 - far / fade).clamp(0.0, 1.0)]
            }
            Self::Shape { hill, x: cx, y: cy, size, stops } => {
                // A circle is as wide as its size; a hill is that much to each side, and low.
                let (across, up) =
                    if *hill { (size * width, size * width * 0.35) } else { (size * width / 2.0, size * width / 2.0) };
                let (dx, dy) = ((x - cx * width) / across, (y - cy * height) / up);
                let far = dx.hypot(dy);
                if far > 1.0 {
                    return NOTHING;
                }
                let [r, g, b, a] = stops.at(if *hill { (dy + 1.0).clamp(0.0, 1.0) } else { (dy + 1.0) / 2.0 });
                // The edge is a pixel soft.
                [r, g, b, a * ((1.0 - far) * across.min(up)).clamp(0.0, 1.0)]
            }
            Self::Image { whole, picture, .. } => {
                let Some(picture) = picture else { return NOTHING };
                let (w, h) = (picture.width() as f32, picture.height() as f32);
                let fits = (width / w, height / h);
                let scale = if *whole { fits.0.min(fits.1) } else { fits.0.max(fits.1) };
                let (px, py) = ((x - width / 2.0) / scale + w / 2.0, (y - height / 2.0) / scale + h / 2.0);
                if px < 0.0 || py < 0.0 || px >= w || py >= h {
                    return NOTHING;
                }
                picture.get_pixel(px as u32, py as u32).0.map(|part| f32::from(part) / 255.0)
            }
        }
    }
}

/// How much of something the look asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Much {
    #[default]
    None,
    Subtle,
    Full,
}

impl Much {
    fn of(effects: &Value, name: &str) -> Self {
        match effects.get(name).and_then(Value::as_str) {
            Some("full") => Self::Full,
            Some("subtle") => Self::Subtle,
            _ => Self::None,
        }
    }
}

/// A theme's finish, read once when the theme comes.
#[derive(Clone, Debug, Default)]
pub struct Finish {
    layers: Vec<Layer>,
    /// Changes with the layers, so that a new theme's picture isn't taken for the old one's.
    mark: u64,
    /// The top, the bottom and the edge of a panel.
    glass: Option<[Rgba; 3]>,
    /// The top, the bottom and the edge of a button.
    gloss: Option<[Rgba; 3]>,
    glassy: Much,
    glossy: Much,
    bevelled: Much,
    /// A soft light of the accent at the top of the window.
    glowing: Much,
    /// The lines of an old screen over everything.
    textured: Much,
    /// The look of live TV the theme suggests (`tvTheme`), empty when it says none.
    pub tv_theme: String,
    /// How arrows choose, where the theme says (`nav.weights`).
    pub nav: witty_scene::spatial::Weights,
}

/// `nav.weights` of a theme's file: what it doesn't say stays as the app has it.
fn weights(json: &str) -> witty_scene::spatial::Weights {
    let mut weights = witty_scene::spatial::WEIGHTS;
    let theme: Value = serde_json::from_str(json).unwrap_or_default();
    let said = &theme["nav"]["weights"];
    let parts = [
        ("offLine", &mut weights.off_line),
        ("offCentre", &mut weights.off_centre),
        ("leavesLine", &mut weights.leaves_line),
    ];
    for (name, part) in parts {
        for (way, value) in ["up", "down", "left", "right"].into_iter().zip(part) {
            if let Some(said) = said[name][way].as_f64().filter(|said| said.is_finite() && *said >= 0.0) {
                *value = said as f32;
            }
        }
    }
    weights
}

/// What a finish is laid over: the colours of the theme that boxes are filled with.
pub struct Plain {
    pub panels: [Rgba; 2],
    pub button: Rgba,
    pub high_contrast: bool,
    pub reduce_motion: bool,
    /// Nothing see-through or shining: only the ground's first layer is drawn.
    pub solid: bool,
}

impl Finish {
    /// Out of a theme's `theme.json`. `file` gets a picture of its package.
    pub fn read(json: &str, file: impl Fn(&str) -> Option<Vec<u8>>) -> Self {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Theme {
            finish: Option<witty_screens::themes::Finish>,
            scene: Option<witty_screens::themes::Scene>,
            #[serde(rename = "tvTheme")]
            tv_theme: String,
        }
        let theme: Theme = serde_json::from_str(json).unwrap_or_default();
        let written = theme.scene.map(|scene| scene.layers).unwrap_or_default();
        let mut layers: Vec<Layer> = written.iter().filter_map(Layer::read).collect();
        for layer in &mut layers {
            if let Layer::Image { file: name, picture, .. } = layer {
                let read = file(name).and_then(|bytes| image::load_from_memory(&bytes).ok());
                let side = SIDE as u32;
                *picture = read
                    .map(|read| {
                        if read.width().max(read.height()) > side * 2 {
                            read.thumbnail(side * 2, side * 2)
                        } else {
                            read
                        }
                    })
                    .map(|read| Arc::new(read.into_rgba8()));
            }
        }
        let mark = {
            use std::hash::{Hash, Hasher};
            let mut hash = std::hash::DefaultHasher::new();
            written.iter().for_each(|layer| layer.to_string().hash(&mut hash));
            hash.finish()
        };
        let finish = theme.finish.unwrap_or_default();
        let glass =
            finish.glass.as_ref().and_then(|glass| Some([rgba(&glass.hi)?, rgba(&glass.lo)?, rgba(&glass.edge)?]));
        let gloss = match finish.gloss.as_slice() {
            [_, upper, lower, _, edge] => rgba(upper).zip(rgba(lower)).zip(rgba(edge)).map(|((a, b), c)| [a, b, c]),
            _ => None,
        };
        Self { tv_theme: theme.tv_theme, nav: weights(json), layers, mark, glass, gloss, ..Self::default() }
    }

    /// How far the look goes, by its name.
    pub fn suit(&mut self, look: &str) {
        let none = Value::Null;
        let effects = witty_screens::catalogue::experience(look).map_or(&none, |look| &look.effects);
        self.glassy = Much::of(effects, "glass");
        self.glossy = Much::of(effects, "gloss");
        self.bevelled = Much::of(effects, "bevel");
        self.glowing = Much::of(effects, "glow");
        self.textured = Much::of(effects, "texture");
    }

    /// The name the picture behind a window of this shape has among the pictures.
    fn name(&self, (width, height): (u32, u32), layers: usize, light: Option<Layer>) -> String {
        let light = match light {
            Some(Layer::Light { colour, .. }) => colour.map(|part| format!("{:02x}", (part * 255.0) as u8)).concat(),
            _ => String::new(),
        };
        format!("{BEHIND}{:x}/{layers}/{width}x{height}{light}", self.mark)
    }

    /// The look's glow: the website's `radial-gradient(70% 60% at 50% 0%, accent, transparent 70%)`.
    fn light(&self, Rgba([r, g, b, _]): Rgba) -> Option<Layer> {
        let strength = match self.glowing {
            Much::None => return None,
            Much::Subtle => 0.16,
            Much::Full => 0.25,
        };
        let part = |part: u8| f32::from(part) / 255.0;
        Some(Layer::Light { x: 0.5, y: 0.0, w: 0.7, h: 0.6, colour: [part(r), part(g), part(b), strength], fade: 0.7 })
    }

    fn draw(&self, layers: usize, light: Option<Layer>, (width, height): (u32, u32)) -> Option<Arc<Pixmap>> {
        let size = (width as f32, height as f32);
        let mut out = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            for x in 0..width {
                let mut now = [0.0, 0.0, 0.0, 0.0f32];
                for layer in self.layers[..layers].iter().chain(&light) {
                    let [r, g, b, a] = layer.at(x as f32 + 0.5, y as f32 + 0.5, size);
                    let all = a + now[3] * (1.0 - a);
                    if all > 0.0 {
                        let mix = |over: f32, under: f32| (over * a + under * now[3] * (1.0 - a)) / all;
                        now = [mix(r, now[0]), mix(g, now[1]), mix(b, now[2]), all];
                    }
                }
                // Half a step of noise, or a slow gradient shows as bands.
                let noise =
                    f32::from((x as u16).wrapping_mul(37).wrapping_add((y as u16).wrapping_mul(101)) % 16) / 16.0;
                out.extend(now.map(|part| (part * 255.0 + noise).min(255.0) as u8));
            }
        }
        Pictures::from_rgba(width, height, &out)
    }

    /// Lays the finish over a scene. `ready` says whether a picture is there; one that isn't is given back, to be kept.
    pub fn dress(
        &self,
        scene: &mut Scene,
        plain: &Plain,
        ready: impl FnOnce(&str) -> bool,
    ) -> Option<(String, Arc<Pixmap>)> {
        // A film shows through its scene, and stays as it is.
        if plain.high_contrast || scene.background.0[3] < 255 {
            return None;
        }
        if !plain.solid {
            self.shine(scene, plain);
        }
        let layers = if plain.reduce_motion || plain.solid { 1 } else { self.layers.len() }.min(self.layers.len());
        let (width, height) = scene.size;
        let light = self.light(plain.button);
        if (layers == 0 && light.is_none()) || width < 1.0 || height < 1.0 {
            self.lines(scene, plain);
            return None;
        }
        // In steps, so that a window being made larger doesn't have it drawn again for every point.
        let side = |side: f32| ((side * SIDE / width.max(height) / 32.0).ceil() as u32).max(1) * 32;
        let size = (side(width), side(height));
        let name = self.name(size, layers, light.clone());
        let made = if ready(&name) { None } else { self.draw(layers, light, size) };
        let paint = Paint::Image { url: name.clone(), fill: true, radius: 0.0, placeholder: scene.background };
        scene.nodes.insert(
            0,
            Node {
                id: NodeId::of(BEHIND),
                rect: Rect::new(0.0, 0.0, width, height),
                scroller: None,
                paint,
                look: Default::default(),
                when: When::Always,
                focus: None,
                action: None,
                access: None,
            },
        );
        self.lines(scene, plain);
        made.map(|picture| (name, picture))
    }

    /// The faint lines of the retro look, over everything and in nobody's way. Not with reduced motion.
    fn lines(&self, scene: &mut Scene, plain: &Plain) {
        if self.textured != Much::Full || plain.reduce_motion {
            return;
        }
        let (width, height) = scene.size;
        let mut y = 0.0;
        while y < height {
            let paint = Paint::Box { fill: Fill::Solid(Rgba([0, 0, 0, 31])), radius: 0.0, border: None };
            let rect = Rect::new(0.0, y, width, 1.0);
            scene.nodes.push(Node {
                id: NodeId::of("finish/line"),
                rect,
                scroller: None,
                paint,
                look: Default::default(),
                when: When::Always,
                focus: None,
                action: None,
                access: None,
            });
            y += 3.0;
        }
    }

    /// Panels become glass and buttons shine, where a box has the theme's plain colour for them.
    fn shine(&self, scene: &mut Scene, plain: &Plain) {
        let glass = self.glass.filter(|_| self.glassy != Much::None);
        let gloss = self.gloss.filter(|_| self.glossy == Much::Full);
        let soft = self.glossy == Much::Subtle || self.bevelled != Much::None;
        if glass.is_none() && gloss.is_none() && !soft {
            return;
        }
        // Glass over something that isn't the ground would show two things at once: what lies over the page stays solid.
        let over = scene
            .nodes
            .iter()
            .position(|node| {
                matches!(&node.paint, Paint::Box { fill: Fill::Solid(shade), .. }
                if shade.0[..3] == [0, 0, 0] && (1..255).contains(&shade.0[3]) && node.rect.w >= scene.size.0)
            })
            .unwrap_or(scene.nodes.len());
        for (at, node) in scene.nodes.iter_mut().enumerate() {
            let high = node.rect.h;
            let Paint::Box { fill, radius, border } = &mut node.paint else { continue };
            let Fill::Solid(solid) = *fill else { continue };
            if *radius <= 0.0 || high < BUTTON {
                continue;
            }
            if solid == plain.button {
                match gloss {
                    Some([top, bottom, edge]) => {
                        *fill = Fill::Vertical(top, bottom);
                        border.get_or_insert((1.0, edge));
                    }
                    None if soft => *fill = Fill::Vertical(lighter(solid, 0.14), solid),
                    None => {}
                }
            } else if let Some([top, bottom, edge]) = glass.filter(|_| at < over && plain.panels.contains(&solid)) {
                *fill = Fill::Vertical(top, bottom);
                border.get_or_insert((1.0, edge));
            }
        }
    }
}

/// What the name of the picture behind everything starts with. The app makes it; it is never asked of a server.
pub const BEHIND: &str = "local:behind/";

fn lighter(Rgba([r, g, b, a]): Rgba, by: f32) -> Rgba {
    let up = |part: u8| (f32::from(part) + (255.0 - f32::from(part)) * by) as u8;
    Rgba([up(r), up(g), up(b), a])
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEME: &str = r##"{
        "finish": {"glass": {"hi": "#ffffff80", "lo": "#ffffff20", "edge": "#ffffff", "shadow": "#000000"},
                   "gloss": ["#eeeeee", "#4444ff", "#2222aa", "#8888ff", "#111144"]},
        "scene": {"layers": [
            {"type": "gradient", "angle": 180, "stops": [{"at": 0, "color": "#000000"}, {"at": 100, "color": "#ffffff"}]},
            {"type": "shape", "kind": "circle", "x": 50, "y": 50, "size": 20, "color": "#ff0000"},
            {"type": "unknown"}]}
    }"##;

    const PANEL: Rgba = Rgba([10, 10, 10, 255]);
    const BLUE: Rgba = Rgba([0, 0, 255, 255]);

    fn plain(high_contrast: bool, reduce_motion: bool) -> Plain {
        Plain { panels: [PANEL, PANEL], button: BLUE, high_contrast, reduce_motion, solid: false }
    }

    fn scene() -> Scene {
        let mut scene = Scene::new("Test", (200.0, 100.0), &witty_scene::Theme::default());
        // A page, not a film: nothing shows through it.
        scene.background = PANEL;
        for (name, fill) in [("panel", PANEL), ("button", BLUE)] {
            let paint = Paint::Box { fill: Fill::Solid(fill), radius: 8.0, border: None };
            scene.push(name, Rect::new(0.0, 0.0, 80.0, 40.0), None, paint);
        }
        scene
    }

    #[test]
    fn a_glossy_look_gets_the_picture_the_glass_and_the_shine() {
        let mut finish = Finish::read(THEME, |_| None);
        assert_eq!(finish.layers.len(), 2);
        finish.suit("aero");
        let mut scene = scene();
        let (name, picture) = finish.dress(&mut scene, &plain(false, false), |_| false).unwrap();
        assert!(name.starts_with(BEHIND));
        assert_eq!((picture.width(), picture.height()), (640, 320));
        assert!(matches!(&scene.nodes[0].paint, Paint::Image { url, .. } if *url == name));
        for node in &scene.nodes[1..] {
            assert!(matches!(node.paint, Paint::Box { fill: Fill::Vertical(..), border: Some(_), .. }));
        }
        // Nothing is made twice.
        assert!(finish.dress(&mut self::scene(), &plain(false, false), |_| true).is_none());
    }

    #[test]
    fn whoever_asks_for_contrast_gets_plain_colours_and_with_less_motion_one_layer() {
        let mut finish = Finish::read(THEME, |_| None);
        finish.suit("aero");
        let mut plainly = scene();
        assert!(finish.dress(&mut plainly, &plain(true, false), |_| false).is_none());
        assert_eq!(plainly, scene());
        let calm = finish.dress(&mut scene(), &plain(false, true), |_| false).unwrap().0;
        let all = finish.dress(&mut scene(), &plain(false, false), |_| false).unwrap().0;
        assert_ne!(calm, all);
    }

    #[test]
    fn a_gradient_goes_the_way_its_angle_says() {
        let finish = Finish::read(THEME, |_| None);
        let at = |x: f32, y: f32| finish.layers[0].at(x, y, (100.0, 100.0))[0];
        assert!(at(50.0, 1.0) < 0.1 && at(50.0, 99.0) > 0.9);
        assert!((at(1.0, 50.0) - at(99.0, 50.0)).abs() < 0.01);
    }
}
