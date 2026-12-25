//! A film's equaliser, in the middle of the picture: the switch and the presets, and the preamp and ten bands with a
//! button each way. Two columns where there is room, one under the other where there isn't.

use witty_player::{EQ_BANDS, EQ_MAX_DB};

use super::*;
use crate::music::sound::{PRESETS, decibels, hertz};

/// Every button of the panel starts with this.
pub const PREFIX: &str = "eq/";
const BACK: &str = "eq/back";
const SWITCH: &str = "eq/switch";
const PRESET: [&str; 10] = [
    "eq/preset/0",
    "eq/preset/1",
    "eq/preset/2",
    "eq/preset/3",
    "eq/preset/4",
    "eq/preset/5",
    "eq/preset/6",
    "eq/preset/7",
    "eq/preset/8",
    "eq/preset/9",
];
/// The preamp first, then the ten bands.
const DOWN: [&str; 11] = [
    "eq/down/0",
    "eq/down/1",
    "eq/down/2",
    "eq/down/3",
    "eq/down/4",
    "eq/down/5",
    "eq/down/6",
    "eq/down/7",
    "eq/down/8",
    "eq/down/9",
    "eq/down/10",
];
const UP: [&str; 11] = [
    "eq/up/0", "eq/up/1", "eq/up/2", "eq/up/3", "eq/up/4", "eq/up/5", "eq/up/6", "eq/up/7", "eq/up/8", "eq/up/9",
    "eq/up/10",
];

/// What the panel shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub on: bool,
    /// Which preset is chosen; `None` once it was changed by hand.
    pub preset: Option<usize>,
    pub gains: [f32; 10],
    pub preamp: f32,
}

/// What a button does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Back,
    Switch,
    Preset(usize),
    /// A band, and by how many decibels.
    Band(usize, f32),
    Preamp(f32),
}

pub fn pressed(name: &str) -> Option<Press> {
    let found = |names: &[&str]| names.iter().position(|one| *one == name);
    let turn = |at: usize, by: f32| if at == 0 { Press::Preamp(by) } else { Press::Band(at - 1, by) };
    match name {
        BACK => Some(Press::Back),
        SWITCH => Some(Press::Switch),
        _ => found(&PRESET)
            .map(Press::Preset)
            .or_else(|| found(&DOWN).map(|at| turn(at, -1.0)))
            .or_else(|| found(&UP).map(|at| turn(at, 1.0))),
    }
}

/// One button in the scrolling part.
struct Button<'a> {
    name: &'static str,
    words: &'a str,
    rect: Rect,
    chosen: bool,
    access: Access,
}

fn button(scene: &mut Scene, theme: &Theme, size: f32, scroller: Option<usize>, order: &mut u32, one: Button<'_>) {
    let Button { name, words, rect, chosen, access } = one;
    let (fill, color) = if chosen { (theme.accent, theme.on_accent) } else { (theme.background, theme.text) };
    let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.6, border: Some((1.0, theme.border)) };
    let node = scene.push(name, rect, scroller, paint);
    node.focus = Some(Focus { order: *order, group: None });
    *order += 1;
    node.action = Some(Action::App(name));
    node.access = Some(access);
    let style = TextStyle::new(size, color).bold().centered();
    let inside = Rect::new(rect.x, rect.y + (rect.h - size * 1.3) / 2.0, rect.w, size * 1.3);
    scene.push(&format!("{name}/label"), inside, scroller, Paint::Text { text: words.into(), style });
}

pub fn draw(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, view: &View, scrolled: Option<f32>) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let everything = Rect::new(0.0, 0.0, width, height);
    let node = scene.push(
        "picture",
        everything,
        None,
        Paint::Box { fill: Fill::Solid(black(150)), radius: 0.0, border: None },
    );
    node.action = Some(Action::App(CLOSE));
    node.access = Some(Access::new(Role::Button, "Close the equalizer"));

    let (pad, gap) = (size, size * 0.4);
    let row_h = size * 2.8;
    let room_w = width - inset.left - inset.right - size;
    let room_h = height - inset.top - inset.bottom - size;
    let panel_w = (size * 44.0).min(room_w);
    let inner_w = panel_w - pad * 2.0;
    let wide = inner_w >= size * 34.0;
    let side_w = if wide { size * 14.0 } else { inner_w };
    let across = if !wide && inner_w >= size * 18.0 { 2 } else { 1 };
    // The switch, then the presets.
    let preset_lines = PRESETS.len().div_ceil(across);
    // The switch stands apart from what is chosen under it.
    let presets_y = row_h + size;
    let side_h = presets_y + (row_h + gap) * preset_lines as f32 - gap;
    let (bands_x, bands_y, bands_w) =
        if wide { (side_w + size * 2.0, 0.0, inner_w - side_w - size * 2.0) } else { (0.0, side_h + size, inner_w) };
    let bands_h = (row_h + gap) * DOWN.len() as f32 - gap;
    let content = side_h.max(bands_y + bands_h);

    let head_h = row_h + size;
    let panel_h = (content + head_h + pad * 2.0).min(room_h);
    let panel = Rect::new(
        inset.left + (width - inset.left - inset.right - panel_w) / 2.0,
        inset.top + (height - inset.top - inset.bottom - panel_h) / 2.0,
        panel_w,
        panel_h,
    );
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    let node = scene.push("sheet", panel, None, paint);
    node.action = Some(Action::App(SHEET));
    node.access = Some(Access::new(Role::Group, "Equalizer"));

    let head_w = size * 6.0;
    for (at, (key, words, spoken, x)) in [
        (BACK, "‹ More", "Back to More", panel.x + pad),
        (CLOSE, "Close", "Close the equalizer", panel.right() - pad - head_w),
    ]
    .into_iter()
    .enumerate()
    {
        let one = Pill {
            off: false,
            key,
            words,
            spoken,
            rect: Rect::new(x, panel.y + pad, head_w, row_h),
            action: Action::App(key),
            fill: raised(theme),
            color: theme.text,
            focus: Some(Focus { order: at as u32 + 1, group: None }),
        };
        pill(scene, size, one);
    }
    let style = TextStyle::new(size * 1.15, theme.text).bold().centered();
    let rect = Rect::new(
        panel.x + pad + head_w,
        panel.y + pad + (row_h - size * 1.5) / 2.0,
        inner_w - head_w * 2.0,
        size * 1.5,
    );
    scene.push("eq/heading", rect, None, Paint::Text { text: "Equalizer".into(), style }).access =
        Some(Access::new(Role::Heading, "Equalizer"));

    let list = Rect::new(panel.x + pad, panel.y + pad + head_h, inner_w, panel.h - pad * 2.0 - head_h);
    let offset = scrolled.unwrap_or(0.0).clamp(0.0, (content - list.h).max(0.0));
    scene.scrollers.push(Scroller {
        id: NodeId::of("sheet/list"),
        parent: None,
        viewport: list,
        axis: Axis::Vertical,
        content,
        offset,
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    let mut order = 10_u32;

    // A switch looks like one, and not like one more of the presets under it.
    let rect = Rect::new(0.0, 0.0, side_w, row_h);
    let paint =
        Paint::Box { fill: Fill::Solid(theme.background), radius: size * 0.6, border: Some((1.0, theme.border)) };
    let node = scene.push(SWITCH, rect, scroller, paint);
    node.focus = Some(Focus { order, group: None });
    order += 1;
    node.action = Some(Action::App(SWITCH));
    node.access = Some(Access::new(Role::Switch, "Use the equalizer").checked(view.on));
    let track = Rect::new(rect.right() - size * 3.4, (row_h - size * 1.4) / 2.0, size * 2.6, size * 1.4);
    let ground = if view.on { theme.accent } else { raised(theme) };
    let border = (!view.on).then_some((1.0, theme.text_secondary));
    let paint = Paint::Box { fill: Fill::Solid(ground), radius: track.h / 2.0, border };
    scene.push("eq/switch/track", track, scroller, paint);
    let knob = size;
    let knob_x = if view.on { track.right() - knob - size * 0.2 } else { track.x + size * 0.2 };
    let at = Rect::new(knob_x, (row_h - knob) / 2.0, knob, knob);
    let ink = if view.on { theme.on_accent } else { theme.text_secondary };
    scene.push("eq/switch/knob", at, scroller, Paint::Box { fill: Fill::Solid(ink), radius: knob / 2.0, border: None });
    let words = if view.on { "On" } else { "Off" };
    let at = Rect::new(size, (row_h - size * 1.3) / 2.0, side_w - size * 5.0, size * 1.3);
    let style = TextStyle::new(size, theme.text).bold();
    scene.push("eq/switch/label", at, scroller, Paint::Text { text: words.into(), style });
    let preset_w = (side_w - gap * (across - 1) as f32) / across as f32;
    let group = choices(scene, "eq/presets", list, None, "Presets");
    for (at, (name, (_, words, _))) in PRESET.into_iter().zip(PRESETS).enumerate() {
        let chosen = view.on && view.preset == Some(at);
        let rect = Rect::new(
            (at % across) as f32 * (preset_w + gap),
            presets_y + (row_h + gap) * (at / across) as f32,
            preset_w,
            row_h,
        );
        let access = Access::new(Role::Radio, words).checked(chosen).inside(group).at(at + 1, PRESETS.len());
        button(scene, theme, size, scroller, &mut order, Button { name, words, rect, chosen, access });
    }

    let label_w = size * 4.2;
    // While it is off the levels are kept, and drawn as what doesn't count now.
    let ink = if view.on { theme.text } else { theme.text_secondary };
    let level = if view.on { theme.accent } else { theme.text_secondary };
    let step_w = row_h;
    let values = std::iter::once(view.preamp).chain(view.gains);
    for (at, value) in values.enumerate() {
        let label = if at == 0 { "Overall".to_owned() } else { hertz(EQ_BANDS[at - 1]) };
        let words = decibels(value);
        let top = bands_y + (row_h + gap) * at as f32;
        let text_y = top + (row_h - size * 1.3) / 2.0;
        let style = TextStyle::new(size, ink).bold();
        scene.push(
            &format!("eq/band/{at}/label"),
            Rect::new(bands_x, text_y, label_w, size * 1.3),
            scroller,
            Paint::Text { text: label.clone(), style },
        );
        let down_x = bands_x + label_w;
        let up_x = bands_x + bands_w - label_w - step_w;
        let down = Button {
            name: DOWN[at],
            words: "−",
            rect: Rect::new(down_x, top, step_w, row_h),
            chosen: false,
            access: Access::new(Role::Button, format!("Lower {label}")).value(words.as_str()),
        };
        button(scene, theme, size, scroller, &mut order, down);
        // Where the level stands between the two buttons.
        let track = Rect::new(
            down_x + step_w + size * 0.5,
            top + row_h / 2.0 - size * 0.2,
            up_x - down_x - step_w - size,
            size * 0.4,
        );
        if track.w > 0.0 {
            let paint = Paint::Box { fill: Fill::Solid(theme.border), radius: track.h / 2.0, border: None };
            scene.push(&format!("eq/band/{at}/track"), track, scroller, paint);
            // Where nothing is raised or lowered.
            let middle = Rect::new(track.x + track.w / 2.0 - 1.0, track.y - size * 0.3, 2.0, track.h + size * 0.6);
            let paint = Paint::Box { fill: Fill::Solid(theme.text_secondary), radius: 0.0, border: None };
            scene.push(&format!("eq/band/{at}/middle"), middle, scroller, paint);
            let part = (value + EQ_MAX_DB) / (EQ_MAX_DB * 2.0);
            let knob = size * 1.1;
            let paint = Paint::Box { fill: Fill::Solid(level), radius: knob / 2.0, border: None };
            let rect = Rect::new(track.x + (track.w - knob) * part, top + (row_h - knob) / 2.0, knob, knob);
            scene.push(&format!("eq/band/{at}/knob"), rect, scroller, paint);
        }
        let up = Button {
            name: UP[at],
            words: "+",
            rect: Rect::new(up_x, top, step_w, row_h),
            chosen: false,
            access: Access::new(Role::Button, format!("Raise {label}")).value(words.as_str()),
        };
        button(scene, theme, size, scroller, &mut order, up);
        let mut style = TextStyle::new(size * 0.95, ink);
        style.align = Align::Right;
        scene.push(
            &format!("eq/band/{at}/value"),
            Rect::new(up_x + step_w, text_y, label_w, size * 1.3),
            scroller,
            Paint::Text { text: words, style },
        );
    }
    scene.default_focus = Some(NodeId::of(SWITCH));
}
