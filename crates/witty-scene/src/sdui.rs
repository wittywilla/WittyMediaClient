//! Draws server-driven pages: enough of SDUI for Home (`Page`, `Hero`, `Shelf`, `Card`, `Notice`, `Banner`, `Text`).
//!
//! This is a stand-in until the SDUI SDK's `witty-sdui` crate does all of SDUI with the same [`Scene`]. It follows the
//! documented rules: sizes come from the page's `layout`, an unknown component is a column of its children, and an
//! unknown action does nothing.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

use crate::{
    Access, Action, Axis, Fill, Focus, Node, NodeId, Paint, Rect, Role, Scene, Scroller, TextMeasure, TextStyle, Theme,
};

const VERSION: u32 = 1;

#[derive(Debug, Deserialize)]
pub struct Document {
    version: u32,
    page: PageInfo,
    layout: Layout,
    root: Element,
}

#[derive(Debug, Deserialize)]
struct PageInfo {
    #[serde(default)]
    title: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Layout {
    #[serde(default)]
    form_factor: String,
    spacing: HashMap<String, f32>,
    text: HashMap<String, f32>,
    #[serde(default)]
    safe_area: Insets,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

#[derive(Debug, Deserialize)]
struct Element {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    props: Value,
    #[serde(default)]
    children: Vec<Element>,
    #[serde(default)]
    action: Value,
    focus: Option<ElementFocus>,
    #[serde(default)]
    state: String,
}

#[derive(Debug, Deserialize)]
struct ElementFocus {
    order: u32,
    group: Option<String>,
    #[serde(default)]
    default: bool,
}

impl Element {
    fn text(&self, prop: &str) -> &str {
        self.props[prop].as_str().unwrap_or_default()
    }

    /// A number or text, as text.
    fn value(&self, prop: &str) -> String {
        match &self.props[prop] {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            _ => String::new(),
        }
    }
}

impl Document {
    /// Reads a page. Says what's wrong in words that can be shown.
    pub fn parse(json: &str) -> Result<Self, String> {
        let document: Self = serde_json::from_str(json).map_err(|error| format!("The page can't be read: {error}"))?;
        if document.version != VERSION {
            return Err("This page is for a different version of the app.".into());
        }
        Ok(document)
    }
}

fn read_action(action: &Value) -> Option<Action> {
    match action["type"].as_str()? {
        "navigate" => Some(Action::Navigate(action["to"].as_str()?.to_owned())),
        "play" => Some(Action::Play {
            item: action["item"].as_str()?.to_owned(),
            resume: action["params"]["resume"].as_bool().unwrap_or(true),
        }),
        "back" => Some(Action::Back),
        _ => None,
    }
}

/// Lays a page out for a window. `insets` is the part of the window the system covers (a notch, a status bar).
pub fn layout(
    document: &Document,
    size: (f32, f32),
    insets: Insets,
    theme: &Theme,
    measure: &mut dyn TextMeasure,
) -> Scene {
    let mut scene = Scene::new(&document.page.title, size, theme);
    let safe = document.layout.safe_area;
    let margin = document.layout.space("m");
    let side = |from_page: f32, from_system: f32| if from_page > 0.0 { from_page } else { margin + from_system };
    scene.scrollers.push(Scroller {
        id: NodeId::of("page"),
        parent: None,
        viewport: Rect::new(0.0, 0.0, size.0, size.1),
        axis: Axis::Vertical,
        content: 0.0,
        offset: 0.0,
        margin: document.layout.space("xl").max(safe.top),
    });
    let mut page = Page {
        layout: &document.layout,
        left: side(safe.left, insets.left),
        right: side(safe.right, insets.right),
        y: 0.0,
        width: size.0,
        height: size.1,
        theme,
        measure,
        scene: &mut scene,
    };
    // A picture at the top runs under the status bar; anything else starts below it.
    if document.root.children.first().is_none_or(|first| first.kind != "Hero") {
        page.y = insets.top + safe.top.max(margin);
    }
    page.column(&document.root.children);
    let content = page.y + insets.bottom + safe.bottom.max(margin);
    scene.scrollers[0].content = content;
    scene
}

impl Layout {
    fn space(&self, step: &str) -> f32 {
        self.spacing.get(step).copied().unwrap_or(16.0)
    }

    fn size(&self, role: &str) -> f32 {
        self.text.get(role).copied().unwrap_or(16.0)
    }
}

const PAGE: Option<usize> = Some(0);

struct Page<'a> {
    layout: &'a Layout,
    scene: &'a mut Scene,
    theme: &'a Theme,
    measure: &'a mut dyn TextMeasure,
    left: f32,
    right: f32,
    width: f32,
    height: f32,
    /// Where the next section starts.
    y: f32,
}

impl Page<'_> {
    fn column(&mut self, elements: &[Element]) {
        for element in elements {
            if matches!(element.state.as_str(), "empty" | "deferred") {
                continue;
            }
            let before = self.y;
            match element.kind.as_str() {
                "Hero" => self.hero(element),
                "Shelf" => self.shelf(element),
                "Notice" | "Banner" => self.notice(element),
                "Text" => {
                    let style = TextStyle::new(self.layout.size("body"), self.theme.text).lines(usize::MAX);
                    self.line(&element.id, element.text("text"), style, Role::Text);
                }
                _ => self.column(&element.children),
            }
            if self.y > before {
                self.y += self.layout.space("l");
            }
        }
    }

    fn content_width(&self) -> f32 {
        (self.width - self.left - self.right).max(0.0)
    }

    /// Text across the page, at the current place.
    fn line(&mut self, key: &str, text: &str, style: TextStyle, role: Role) {
        if text.is_empty() {
            return;
        }
        let width = self.content_width();
        let size = self.measure.measure(text, &style, width);
        let rect = Rect::new(self.left, self.y, width, size.height);
        let paint = Paint::Text { text: text.to_owned(), style };
        self.scene.push(key, rect, PAGE, paint).access = Some(Access::new(role, text));
        self.y += size.height;
    }

    fn hero(&mut self, element: &Element) {
        let Some(card) = element.children.first() else { return };
        let small = self.layout.space("s");
        let asked = element.props["size"]["height"].as_f64().unwrap_or(400.0) as f32;
        // Always leave the top of the next row showing, so it's plain there is more.
        let height = asked.min(self.height * 0.72).max(240.0);
        let top = self.y;
        let full = Rect::new(0.0, top, self.width, height);
        let background = self.theme.background;

        if let Some(url) = card.props["image"]["url"].as_str() {
            let paint = Paint::Image { url: url.to_owned(), radius: 0.0, placeholder: self.theme.card };
            self.scene.push(&format!("{}/picture", element.id), full, PAGE, paint);
        }
        let clear = background.with_opacity(0.0);
        let across = Rect::new(0.0, top, self.width * 0.7, height);
        for (name, rect, fill) in [
            ("across", across, Fill::Horizontal(background.with_opacity(0.8), clear)),
            ("down", Rect::new(0.0, top + height * 0.4, self.width, height * 0.6), Fill::Vertical(clear, background)),
        ] {
            let paint = Paint::Box { fill, radius: 0.0, border: None };
            self.scene.push(&format!("{}/scrim-{name}", element.id), rect, PAGE, paint);
        }

        // Built up from the bottom, so the buttons always fit.
        let label = TextStyle::new(self.layout.size("body"), self.theme.text).bold().centered();
        let button_height = label.size * 2.6;
        let buttons_top = top + height - button_height - small;
        let order = element.focus.as_ref().map_or(1, |focus| focus.order);
        let mut x = self.left;
        let mut drawn = 0;
        for button in card.props["actions"].as_array().into_iter().flatten() {
            let (Some(text), Some(action)) = (button["label"].as_str(), read_action(&button["action"])) else {
                continue;
            };
            let width = self.measure.measure(text, &label, self.width).width + label.size * 2.4;
            let key = format!("{}/{}", element.id, button["id"].as_str().unwrap_or(text));
            let primary = button["primary"].as_bool().unwrap_or(false);
            let (fill, ink) = match primary {
                true => (self.theme.accent, self.theme.on_accent),
                false => (self.theme.card, self.theme.text),
            };
            let rect = Rect::new(x, buttons_top, width, button_height);
            let paint = Paint::Box { fill: Fill::Solid(fill), radius: button_height / 2.0, border: None };
            let node = self.scene.push(&key, rect, PAGE, paint);
            node.focus = Some(Focus { order, group: Some(element.id.clone()) });
            node.action = Some(action);
            node.access = Some(Access::new(Role::Button, format!("{text}, {}", card.text("title"))));
            let id = node.id;
            if drawn == 0 && element.focus.as_ref().is_some_and(|focus| focus.default) {
                self.scene.default_focus = Some(id);
            }
            let text_rect =
                Rect::new(x, buttons_top + (button_height - label.size * 1.3) / 2.0, width, label.size * 1.3);
            let paint = Paint::Text { text: text.to_owned(), style: TextStyle { color: ink, ..label } };
            self.scene.push(&format!("{key}/label"), text_rect, PAGE, paint);
            x += width + small;
            drawn += 1;
        }

        let facts: Vec<&str> =
            card.props["facts"].as_array().into_iter().flatten().filter_map(|fact| fact["value"].as_str()).collect();
        let facts = facts.join("  ·  ");
        let width = self.content_width().min(900.0);
        let title = TextStyle::new(self.layout.size("display"), self.theme.text).bold().lines(2);
        let detail = TextStyle::new(self.layout.size("body"), self.theme.text_secondary);
        let mut bottom = buttons_top - self.layout.space("m");
        for (name, text, style, role) in
            [("facts", facts.as_str(), detail, Role::Text), ("title", card.text("title"), title, Role::Heading)]
        {
            if text.is_empty() {
                continue;
            }
            let size = self.measure.measure(text, &style, width);
            let rect = Rect::new(self.left, bottom - size.height, width, size.height);
            let paint = Paint::Text { text: text.to_owned(), style };
            self.scene.push(&format!("{}/{name}", element.id), rect, PAGE, paint).access =
                Some(Access::new(role, text));
            bottom -= size.height + small;
        }
        self.y = top + height;
    }

    fn shelf(&mut self, element: &Element) {
        if element.children.is_empty() {
            return;
        }
        let heading = TextStyle::new(self.layout.size("heading"), self.theme.text).bold();
        self.line(&format!("{}/title", element.id), element.text("title"), heading, Role::Heading);
        self.y += self.layout.space("s");

        if element.props["card"]["shape"] == "chip" {
            return self.chips(element);
        }
        let prop = |name: &str, or: f32| element.props["card"][name].as_f64().map_or(or, |size| size as f32);
        let (width, height) = (prop("width", 180.0), prop("height", 270.0));
        let radius = if element.props["card"]["shape"] == "circle" { width / 2.0 } else { self.layout.space("s") };
        let title = TextStyle::new(self.layout.size("body"), self.theme.text);
        let caption = TextStyle::new(self.layout.size("caption"), self.theme.text_secondary);
        let text_gap = self.layout.space("xs") + 4.0;
        let row_height = height + text_gap + title.size * 1.4 + caption.size * 1.4;
        // The ring around a focused card is drawn outside it, and needs room in the row.
        let ring = self.layout.space("s").min(12.0);
        let gap = self.layout.space("m");
        let count = element.children.len() as f32;

        let row = Some(self.scene.scrollers.len());
        self.scene.scrollers.push(Scroller {
            id: NodeId::of(&element.id),
            parent: PAGE,
            viewport: Rect::new(0.0, self.y - ring, self.width, row_height + ring * 2.0),
            axis: Axis::Horizontal,
            content: self.left + self.right + count * width + (count - 1.0) * gap,
            offset: 0.0,
            margin: self.left,
        });
        for (index, card) in element.children.iter().enumerate() {
            let x = self.left + index as f32 * (width + gap);
            self.card(card, Rect::new(x, ring, width, height), radius, row, (title, caption, text_gap));
        }
        self.y += row_height;
    }

    /// A row of names with no pictures, each as wide as its words.
    fn chips(&mut self, element: &Element) {
        let style = TextStyle::new(self.layout.size("body"), self.theme.text).bold().centered();
        let height = style.size * 2.6;
        let ring = self.layout.space("s").min(12.0);
        let row = Some(self.scene.scrollers.len());
        self.scene.scrollers.push(Scroller {
            id: NodeId::of(&element.id),
            parent: PAGE,
            viewport: Rect::new(0.0, self.y - ring, self.width, height + ring * 2.0),
            axis: Axis::Horizontal,
            content: 0.0,
            offset: 0.0,
            margin: self.left,
        });
        let mut x = self.left;
        for chip in &element.children {
            let title = chip.text("title");
            let width = self.measure.measure(title, &style, self.width).width + style.size * 2.0;
            let rect = Rect::new(x, ring, width, height);
            let fill = Fill::Solid(self.theme.card);
            let paint = Paint::Box { fill, radius: height / 2.0, border: Some((1.0, self.theme.border)) };
            self.activatable(chip, rect, row, paint).access = Some(Access::new(Role::Button, title));
            let words = Rect::new(x, ring + (height - style.size * 1.3) / 2.0, width, style.size * 1.3);
            let paint = Paint::Text { text: title.to_owned(), style };
            self.scene.push(&format!("{}/title", chip.id), words, row, paint);
            x += width + self.layout.space("s");
        }
        self.scene.scrollers.last_mut().expect("just pushed").content = x - self.layout.space("s") + self.right;
        self.y += height;
    }

    /// Adds an element's own node, with its focus and what activating it does.
    fn activatable(&mut self, element: &Element, rect: Rect, scroller: Option<usize>, paint: Paint) -> &mut Node {
        if element.focus.as_ref().is_some_and(|focus| focus.default) {
            self.scene.default_focus = Some(NodeId::of(&element.id));
        }
        let node = self.scene.push(&element.id, rect, scroller, paint);
        node.action = read_action(&element.action);
        node.focus = element.focus.as_ref().map(|focus| Focus { order: focus.order, group: focus.group.clone() });
        node
    }

    fn card(
        &mut self,
        card: &Element,
        picture: Rect,
        radius: f32,
        row: Option<usize>,
        (title_style, caption_style, text_gap): (TextStyle, TextStyle, f32),
    ) {
        let title = card.text("title");
        let count = card.value("count");
        let subtitle = [card.text("subtitle"), card.text("remaining"), count.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");

        let placeholder = self.theme.card;
        let paint = match card.props["image"]["url"].as_str() {
            Some(url) => Paint::Image { url: url.to_owned(), radius, placeholder },
            None => Paint::Box { fill: Fill::Solid(placeholder), radius, border: Some((1.0, self.theme.border)) },
        };
        let mut access = Access::new(Role::Button, title);
        if !subtitle.is_empty() {
            access = access.value(subtitle.as_str());
        }
        self.activatable(card, picture, row, paint).access = Some(access);

        if let Some(progress) = card.props["progress"].as_f64().filter(|progress| *progress > 0.0) {
            let inset = radius.max(6.0);
            let track = Rect::new(picture.x + inset, picture.bottom() - 10.0, picture.w - inset * 2.0, 4.0);
            let done = Rect { w: track.w * progress.min(1.0) as f32, ..track };
            let bar = |color| Paint::Box { fill: Fill::Solid(color), radius: 2.0, border: None };
            self.scene.push(&format!("{}/track", card.id), track, row, bar(self.theme.border));
            self.scene.push(&format!("{}/done", card.id), done, row, bar(self.theme.accent));
        }
        let mut y = picture.bottom() + text_gap;
        for (name, text, style) in [("title", title, title_style), ("caption", &subtitle, caption_style)] {
            let rect = Rect::new(picture.x, y, picture.w, style.size * 1.4);
            let paint = Paint::Text { text: text.to_owned(), style };
            self.scene.push(&format!("{}/{name}", card.id), rect, row, paint);
            y += rect.h;
        }
    }

    fn notice(&mut self, element: &Element) {
        let pad = self.layout.space("m");
        let width = self.content_width();
        let title = TextStyle::new(self.layout.size("title"), self.theme.text).bold().lines(2);
        let body = TextStyle::new(self.layout.size("body"), self.theme.text_secondary).lines(4);
        let mut lines = Vec::new();
        let mut y = self.y + pad;
        for (name, style) in [("title", title), ("text", body)] {
            let text = element.text(name);
            if !text.is_empty() {
                let height = self.measure.measure(text, &style, width - pad * 2.0).height;
                lines.push((name, text, style, Rect::new(self.left + pad, y, width - pad * 2.0, height)));
                y += height + self.layout.space("xs");
            }
        }
        if lines.is_empty() {
            return;
        }
        let rect = Rect::new(self.left, self.y, width, y - self.y + pad);
        let fill = Fill::Solid(self.theme.card);
        let paint = Paint::Box { fill, radius: self.layout.space("s"), border: Some((1.0, self.theme.border)) };
        let node = self.activatable(element, rect, PAGE, paint);
        let role = if node.action.is_some() { Role::Button } else { Role::Text };
        node.access = Some(Access::new(role, element.text("title")).value(element.text("text")));
        for (name, text, style, rect) in lines {
            let paint = Paint::Text { text: text.to_owned(), style };
            self.scene.push(&format!("{}/{name}", element.id), rect, PAGE, paint);
        }
        self.y = rect.bottom();
    }
}

impl Document {
    /// Whether the page was made for a television, where focus always shows.
    pub fn is_tv(&self) -> bool {
        self.layout.form_factor == "tv"
    }
}
