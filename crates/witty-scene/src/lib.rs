//! A screen as plain data: positioned boxes, text and pictures, with focus, actions and accessibility.
//!
//! Everything the app shows becomes a [`Scene`], whether it came from a server-driven page or is one of the app's own
//! screens. One painter draws it, so every platform looks the same, and the accessibility tree comes from the same
//! data, so what is drawn and what is spoken can't drift apart.
//!
//! The shape of [`Scene`] is the boundary agreed with the SDUI SDK. When its `witty-sdui` crate lands, that crate
//! produces the scene for server-driven pages and [`sdui`] here goes.

mod focus;
pub mod sdui;

pub use focus::{Direction, FocusMemory};

use std::hash::{DefaultHasher, Hash, Hasher};

/// A rectangle in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn translated(&self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    /// The part both cover. Empty (no width or height) when they don't overlap.
    pub fn intersect(&self, other: &Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let w = (self.right().min(other.right()) - x).max(0.0);
        let h = (self.bottom().min(other.bottom()) - y).max(0.0);
        Self::new(x, y, w, h)
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }
}

/// A colour: red, green, blue and opacity, not premultiplied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    pub const TRANSPARENT: Self = Self([0; 4]);

    /// Reads `#rgb`, `#rrggbb` and `#rrggbbaa`.
    pub fn parse(hex: &str) -> Option<Self> {
        let digits = hex.strip_prefix('#')?;
        if !digits.is_ascii() {
            return None;
        }
        let byte = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
        match digits.len() {
            3 => {
                let nibble = |at: usize| Some(u8::from_str_radix(digits.get(at..=at)?, 16).ok()? * 17);
                Some(Self([nibble(0)?, nibble(1)?, nibble(2)?, 255]))
            }
            6 => Some(Self([byte(0)?, byte(2)?, byte(4)?, 255])),
            8 => Some(Self([byte(0)?, byte(2)?, byte(4)?, byte(6)?])),
            _ => None,
        }
    }

    pub fn with_opacity(self, opacity: f32) -> Self {
        let [r, g, b, a] = self.0;
        Self([r, g, b, (f32::from(a) * opacity.clamp(0.0, 1.0)).round() as u8])
    }
}

/// The colours every screen is drawn with. Names follow the server's theme tokens.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub background: Rgba,
    pub card: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    pub text_secondary: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub danger: Rgba,
    pub focus: Rgba,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            background: Rgba([0x0b, 0x2a, 0x4a, 255]),
            card: Rgba([0x19, 0x4a, 0x74, 255]),
            border: Rgba([0x2e, 0x5b, 0x82, 255]),
            text: Rgba([0xea, 0xf6, 0xff, 255]),
            text_secondary: Rgba([0xb0, 0xd3, 0xe8, 255]),
            accent: Rgba([0x38, 0xc6, 0xf4, 255]),
            on_accent: Rgba([0x00, 0x24, 0x3a, 255]),
            danger: Rgba([0xff, 0xb5, 0xbc, 255]),
            focus: Rgba([0x7f, 0xdc, 0xff, 255]),
        }
    }
}

/// Identifies a node across redraws. The same key always gives the same ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u64);

impl NodeId {
    /// The window itself, in the accessibility tree.
    pub const ROOT: Self = Self(1);

    pub fn of(key: &str) -> Self {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        // 0 and 1 are taken: no node, and the root.
        Self(hasher.finish().max(2))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    /// Left for left-to-right text, right for right-to-left.
    #[default]
    Start,
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub bold: bool,
    pub color: Rgba,
    pub align: Align,
    /// Text past this many lines is cut, with an ellipsis.
    pub max_lines: usize,
}

impl TextStyle {
    pub const fn new(size: f32, color: Rgba) -> Self {
        Self { size, bold: false, color, align: Align::Start, max_lines: 1 }
    }

    pub const fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub const fn centered(mut self) -> Self {
        self.align = Align::Center;
        self
    }

    pub const fn lines(mut self, max: usize) -> Self {
        self.max_lines = max;
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextSize {
    pub width: f32,
    pub height: f32,
}

/// Measures text for layout. The painter implements it with the fonts it draws with, so nothing is ever measured with
/// one font and drawn with another.
pub trait TextMeasure {
    fn measure(&mut self, text: &str, style: &TextStyle, max_width: f32) -> TextSize;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Solid(Rgba),
    /// From the first colour at the top to the second at the bottom.
    Vertical(Rgba, Rgba),
    /// From the first colour at the start edge to the second at the end edge.
    Horizontal(Rgba, Rgba),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    /// Draws nothing. Used for groups and for nodes whose content is other nodes.
    None,
    Box {
        fill: Fill,
        radius: f32,
        border: Option<(f32, Rgba)>,
    },
    Text {
        text: String,
        style: TextStyle,
    },
    /// A picture from the server, cropped to fill its box. `placeholder` shows until it arrives, or if it never does.
    Image {
        url: String,
        radius: f32,
        placeholder: Rgba,
    },
    /// Where the video shows. The platform's player draws it under the scene, so this is cut out of everything below.
    Video,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Focus {
    /// Its place in reading order.
    pub order: u32,
    /// The row or grid it belongs to. A node with no group is a group of one.
    pub group: Option<String>,
}

/// What a screen reader calls a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Group,
    Heading,
    Text,
    Button,
    Link,
    Image,
    TextField,
    Slider,
    Alert,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Access {
    pub role: Role,
    pub label: String,
    /// What a field holds, or how far a slider is, in words.
    pub value: Option<String>,
}

impl Access {
    pub fn new(role: Role, label: impl Into<String>) -> Self {
        Self { role, label: label.into(), value: None }
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }
}

/// What happens when a node is activated. The app carries these out; the scene only names them.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Navigate(String),
    Play {
        item: String,
        resume: bool,
    },
    Back,
    /// One of the app's own, by name.
    App(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: NodeId,
    /// In the coordinates of `scroller`'s content, or the window's when there is none.
    pub rect: Rect,
    pub scroller: Option<usize>,
    pub paint: Paint,
    pub focus: Option<Focus>,
    pub action: Option<Action>,
    pub access: Option<Access>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// A part of the screen that scrolls. `viewport` is in its parent's content coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Scroller {
    pub id: NodeId,
    pub parent: Option<usize>,
    pub viewport: Rect,
    pub axis: Axis,
    pub content: f32,
    pub offset: f32,
    /// How much room to keep around a focused node when scrolling to it.
    pub margin: f32,
}

impl Scroller {
    fn max_offset(&self) -> f32 {
        let size = match self.axis {
            Axis::Horizontal => self.viewport.w,
            Axis::Vertical => self.viewport.h,
        };
        (self.content - size).max(0.0)
    }
}

/// One whole screen. `nodes` are in the order they're painted and read.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub title: String,
    pub size: (f32, f32),
    pub background: Rgba,
    pub focus_color: Rgba,
    pub nodes: Vec<Node>,
    pub scrollers: Vec<Scroller>,
    /// Where focus starts.
    pub default_focus: Option<NodeId>,
}

impl Scene {
    pub fn new(title: impl Into<String>, size: (f32, f32), theme: &Theme) -> Self {
        Self {
            title: title.into(),
            size,
            background: theme.background,
            focus_color: theme.focus,
            nodes: Vec::new(),
            scrollers: Vec::new(),
            default_focus: None,
        }
    }

    /// Adds a node and gives it back, to set the rest of it.
    pub fn push(&mut self, key: &str, rect: Rect, scroller: Option<usize>, paint: Paint) -> &mut Node {
        self.nodes.push(Node { id: NodeId::of(key), rect, scroller, paint, focus: None, action: None, access: None });
        self.nodes.last_mut().expect("just pushed")
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// Where a scroller's content starts on the screen, and the part of the screen it may draw in.
    pub fn frame(&self, scroller: Option<usize>) -> ((f32, f32), Rect) {
        let Some(scroller) = scroller.and_then(|index| self.scrollers.get(index)) else {
            return ((0.0, 0.0), Rect::new(0.0, 0.0, self.size.0, self.size.1));
        };
        let ((x, y), clip) = self.frame(scroller.parent);
        let viewport = scroller.viewport.translated(x, y);
        let origin = match scroller.axis {
            Axis::Horizontal => (viewport.x - scroller.offset, viewport.y),
            Axis::Vertical => (viewport.x, viewport.y - scroller.offset),
        };
        (origin, viewport.intersect(&clip))
    }

    /// Where a node is on the screen, and the part of the screen it may draw in.
    pub fn on_screen(&self, node: &Node) -> (Rect, Rect) {
        let ((x, y), clip) = self.frame(node.scroller);
        (node.rect.translated(x, y), clip)
    }

    /// The topmost node at a point that does something.
    pub fn hit(&self, x: f32, y: f32) -> Option<&Node> {
        self.nodes.iter().rev().find(|node| {
            let (rect, clip) = self.on_screen(node);
            node.action.is_some() && rect.intersect(&clip).contains(x, y)
        })
    }

    /// Scrolls everything at a point by a distance in points. Returns whether anything moved.
    pub fn scroll_at(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> bool {
        let mut moved = false;
        for (axis, delta) in [(Axis::Horizontal, dx), (Axis::Vertical, dy)] {
            let under = (0..self.scrollers.len())
                .rev()
                .find(|&index| self.scrollers[index].axis == axis && self.frame(Some(index)).1.contains(x, y));
            if let Some(index) = under {
                let scroller = &mut self.scrollers[index];
                let offset = (scroller.offset + delta).clamp(0.0, scroller.max_offset());
                moved |= offset != scroller.offset;
                scroller.offset = offset;
            }
        }
        moved
    }

    /// Scrolls as little as needed to show a node, with the scroller's margin around it.
    pub fn reveal(&mut self, id: NodeId) {
        let Some(node) = self.node(id) else { return };
        let (mut rect, mut next) = (node.rect, node.scroller);
        while let Some(scroller) = next.and_then(|index| self.scrollers.get_mut(index)) {
            let (start, end, size) = match scroller.axis {
                Axis::Horizontal => (rect.x, rect.right(), scroller.viewport.w),
                Axis::Vertical => (rect.y, rect.bottom(), scroller.viewport.h),
            };
            let (low, high) = (end + scroller.margin - size, start - scroller.margin);
            // When it doesn't fit with its margins, its start matters more than its end.
            let offset = if high < low { high } else { scroller.offset.clamp(low, high) };
            scroller.offset = offset.clamp(0.0, scroller.max_offset());
            let (dx, dy) = match scroller.axis {
                Axis::Horizontal => (-scroller.offset, 0.0),
                Axis::Vertical => (0.0, -scroller.offset),
            };
            rect = rect.translated(scroller.viewport.x + dx, scroller.viewport.y + dy);
            next = scroller.parent;
        }
    }

    /// Takes scroll positions from the scene this one replaces, so a refresh doesn't jump.
    pub fn keep_scroll(&mut self, previous: &Self) {
        for scroller in &mut self.scrollers {
            if let Some(before) = previous.scrollers.iter().find(|before| before.id == scroller.id) {
                scroller.offset = before.offset.clamp(0.0, scroller.max_offset());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scrolling() -> Scene {
        let mut scene = Scene::new("Test", (100.0, 100.0), &Theme::default());
        scene.scrollers.push(Scroller {
            id: NodeId::of("page"),
            parent: None,
            viewport: Rect::new(0.0, 0.0, 100.0, 100.0),
            axis: Axis::Vertical,
            content: 400.0,
            offset: 0.0,
            margin: 10.0,
        });
        scene.scrollers.push(Scroller {
            id: NodeId::of("row"),
            parent: Some(0),
            viewport: Rect::new(0.0, 200.0, 100.0, 50.0),
            axis: Axis::Horizontal,
            content: 300.0,
            offset: 0.0,
            margin: 10.0,
        });
        scene.push("far", Rect::new(220.0, 0.0, 50.0, 50.0), Some(1), Paint::None).action = Some(Action::Back);
        scene
    }

    #[test]
    fn colours_parse_and_bad_ones_do_not_panic() {
        assert_eq!(Rgba::parse("#fff"), Some(Rgba([255; 4])));
        assert_eq!(Rgba::parse("#00000080"), Some(Rgba([0, 0, 0, 128])));
        for bad in ["", "fff", "#ff", "#gggggg", "#é00000"] {
            assert_eq!(Rgba::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn revealing_a_node_scrolls_every_level_it_is_in() {
        let mut scene = scrolling();
        let id = NodeId::of("far");
        assert!(scene.hit(50.0, 50.0).is_none());
        scene.reveal(id);
        assert_eq!((scene.scrollers[0].offset, scene.scrollers[1].offset), (160.0, 180.0));
        let (rect, clip) = scene.on_screen(scene.node(id).unwrap());
        assert_eq!(rect, Rect::new(40.0, 40.0, 50.0, 50.0));
        assert_eq!(rect.intersect(&clip), rect);
        assert_eq!(scene.hit(50.0, 50.0).map(|node| node.id), Some(id));
    }

    #[test]
    fn scrolling_stops_at_the_ends() {
        let mut scene = scrolling();
        assert!(scene.scroll_at(50.0, 50.0, 0.0, 9999.0));
        assert_eq!(scene.scrollers[0].offset, 300.0);
        assert!(!scene.scroll_at(50.0, 50.0, 0.0, 1.0));
    }
}
