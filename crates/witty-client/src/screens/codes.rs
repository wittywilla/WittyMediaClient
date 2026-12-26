//! The boxes a code is typed in, one for each letter or digit, and the page that asks for the six digits of an
//! authenticator app with a pad of digits under it. The boxes are one field, so that a keyboard, a paste and a screen
//! reader's typing all reach them. Also how the sign-in page lies: in one column, or in two where the window is wide.

use std::sync::OnceLock;

use witty_scene::{Access, Action, Fill, NodeId, Paint, Rect, Rgba, Role, Scene, TextMeasure, TextStyle, Theme};
use witty_shell::Viewport;

use super::reaching::{buttons, column_at, form, heading, open, paragraph, problem};
use super::{CANCEL, CODE, Form, VERIFY, base, middle, numbered};

/// The digits of an authenticator app's code.
pub const DIGITS: usize = 6;
pub const DIGIT: &str = "digit/";
pub const DIGIT_ERASE: &str = "digit/erase";
/// Changes between the six digits and a recovery code, which is longer.
pub const OTHER_WAY: &str = "code/other-way";

fn digit_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, DIGIT, 10)
}

/// A row of boxes for a code.
pub(super) struct Boxes<'a> {
    pub key: &'static str,
    pub label: &'a str,
    pub filled: &'a [Option<char>],
    /// What a screen reader hears of them.
    pub spoken: &'a str,
    /// How many stand together, with a dash after them.
    pub group: usize,
    /// How far to the side they are just now, in parts of a box: a wrong code shakes them.
    pub aside: f32,
    /// Whether the caret stands in the first box with nothing in it. It blinks, so sometimes it isn't there.
    pub caret: bool,
}

/// Draws the boxes across the column, and takes the first place in the order of focus.
pub(super) fn boxes(form: &mut Form<'_>, theme: &Theme, view: &Boxes<'_>) {
    let size = form.size;
    let count = view.filled.len().max(1);
    let dashes = (count - 1) / view.group.max(1);
    // A dash takes half the room of a box.
    let across = (form.width / (count as f32 + dashes as f32 * 0.5)).min(size * 3.2);
    let gap = across * 0.14;
    let box_w = across - gap;
    let row_w = across * (count as f32 + dashes as f32 * 0.5) - gap;
    let left = form.x + (form.width - row_w) / 2.0 + view.aside * box_w;
    let field = Rect::new(left - gap, form.y - gap, row_w + gap * 2.0, box_w * 1.3 + gap * 2.0);
    let paint = Paint::Box { fill: Fill::Solid(Rgba([0; 4])), radius: gap * 2.0, border: None };
    let focus = form.focus();
    let node = form.scene.push(view.key, field, None, paint);
    node.focus = focus;
    node.action = Some(Action::App(view.key));
    let keyboard = if view.key == CODE { witty_scene::Keyboard::Number } else { witty_scene::Keyboard::Plain };
    node.access =
        Some(Access::new(Role::TextField, view.label).value(view.spoken).typing(keyboard, witty_scene::Enter::default()));
    for (at, letter) in view.filled.iter().enumerate() {
        let before = at / view.group.max(1);
        let x = left + (at as f32 + before as f32 * 0.5) * across;
        if before > 0 && at % view.group == 0 {
            let dash = Rect::new(x - across * 0.4, form.y + box_w * 0.62, across * 0.2, size * 0.16);
            let paint = Paint::Box { fill: Fill::Solid(theme.text_secondary), radius: size * 0.08, border: None };
            form.scene.push(&format!("box/{at}/dash"), dash, None, paint);
        }
        let rect = Rect::new(x, form.y, box_w, box_w * 1.3);
        let border = if letter.is_some() { theme.accent } else { theme.border };
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.6, border: Some((2.0, border)) };
        form.scene.push(&format!("box/{at}"), rect, None, paint);
        if let Some(letter) = letter {
            let inside = Rect::new(rect.x, rect.y + box_w * 0.25, rect.w, box_w * 0.8);
            let style = TextStyle::new((size * 1.9).min(box_w * 0.7), theme.text).bold().centered();
            form.scene.push(&format!("box/{at}/digit"), inside, None, Paint::Text { text: letter.to_string(), style });
        } else if view.caret && view.filled.iter().position(Option::is_none) == Some(at) {
            let caret = Rect::new(rect.x + (rect.w - size * 0.12) / 2.0, rect.y + box_w * 0.35, size * 0.12, box_w * 0.6);
            let paint = Paint::Box { fill: Fill::Solid(theme.accent), radius: size * 0.06, border: None };
            form.scene.push("box/caret", caret, None, paint);
        }
    }
    form.y += box_w * 1.3 + size;
}

/// What the page that asks for an authenticator app's code shows.
pub struct TwoFactor<'a> {
    pub value: &'a str,
    pub problem: Option<&'a str>,
    pub busy: bool,
    pub aside: f32,
}

/// The second step for an account that signs in with a code from an authenticator app: six boxes, and digits to press for
/// a remote. The code is sent with its last digit.
pub fn two_factor(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &TwoFactor<'_>) -> Scene {
    let mut form = form(viewport, theme, text, "Code", 26.0);
    let size = form.size;
    let two = open(&mut form, viewport);
    heading(&mut form, theme, "Two-step sign-in");
    let top = form.y;
    if let Some((left, _, each)) = two {
        column_at(&mut form, left, each, top);
    }
    paragraph(&mut form, theme, "intro", "Enter the six digits from your authenticator app.");
    // Room for the focus ring of the boxes under it.
    form.y += size * 0.5;
    let mut letters = view.value.chars();
    let filled: Vec<Option<char>> = (0..DIGITS).map(|_| letters.next()).collect();
    let typed = view.value.chars().count();
    let spoken = if typed == 0 {
        format!("empty, {DIGITS} digits to type")
    } else {
        format!("{}, {typed} of {DIGITS}", view.value.chars().map(String::from).collect::<Vec<_>>().join(" "))
    };
    let row = Boxes { key: CODE, label: "Code", filled: &filled, spoken: &spoken, group: 3, aside: view.aside, caret: !view.busy };
    let keys_top = form.y;
    boxes(&mut form, theme, &row);
    if view.busy {
        let style = TextStyle::new(size, theme.text_secondary).centered();
        form.line("checking", "Checking…", style, Role::Status);
        form.y += size * 0.8;
    }
    problem(&mut form, theme, view.problem);
    // Side by side, the other ways stay under the boxes and the digits stand beside them.
    let first = form.y;
    if let Some((_, second, each)) = two {
        column_at(&mut form, second, each, keys_top);
    }
    let (key_h, gap) = (size * 2.8, size * 0.4);
    let key = (form.width / 3.0).min(size * 6.0);
    let left = form.x + (form.width - key * 3.0) / 2.0;
    let digits = (1..10).chain([0]).map(|digit| (digit_names()[digit], digit.to_string()));
    for (at, (name, label)) in digits.chain([(DIGIT_ERASE, "Erase".to_owned())]).enumerate() {
        // 0 stands in the middle under 8, and Erase beside it.
        let place = if at < 9 { at } else { at + 1 };
        let (column, row) = ((place % 3) as f32, (place / 3) as f32);
        let rect = Rect::new(left + column * key + gap / 2.0, form.y + row * (key_h + gap), key - gap, key_h);
        let focus = form.focus();
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.7, border: None };
        let node = form.scene.push(name, rect, None, paint);
        node.focus = focus;
        node.action = (!view.busy).then_some(Action::App(name));
        node.access = Some(Access::new(Role::Button, label.as_str()));
        let points = if label.len() == 1 { size * 1.2 } else { size * 0.9 };
        let inside = Rect::new(rect.x, rect.y + (key_h - points * 1.25) / 2.0, rect.w, points * 1.25);
        let style = TextStyle::new(points, theme.text).bold().centered();
        form.scene.push(&format!("{name}/label"), inside, None, Paint::Text { text: label, style });
    }
    form.y += 4.0 * (key_h + gap) + size * 0.6;
    let low = form.y;
    if let Some((left, _, each)) = two {
        column_at(&mut form, left, each, first);
    }
    let list = [(OTHER_WAY, "Use a recovery code", false, !view.busy), (CANCEL, "Cancel", false, !view.busy)];
    buttons(&mut form, theme, &list);
    form.y = form.y.max(low);
    // A remote types on the digits here; the boxes would open a keyboard over them.
    form.scene.default_focus = Some(NodeId::of(if viewport.tv { digit_names()[1] } else { CODE }));
    // The page's scene has nothing behind it.
    middle(&mut form.scene, viewport, 0);
    form.scene
}

/// The same step with one of the longer codes that were written down when it was turned on.
pub fn recovery(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &TwoFactor<'_>) -> Scene {
    let fields = [super::Field { key: CODE, label: "Recovery code", value: view.value, secrecy: super::Secrecy::Open }];
    let words = if view.busy { "Checking…" } else { "Sign in" };
    let page = super::Entry {
        scene: "Recovery code",
        title: "Two-step sign-in",
        intro: Some("Enter one of the recovery codes you kept. Each works once."),
        fields: &fields,
        problem: view.problem,
        buttons: &[
            (VERIFY, words, true, !view.busy),
            (OTHER_WAY, "Use the authenticator app", false, !view.busy),
            (CANCEL, "Cancel", false, !view.busy),
        ],
    };
    super::entry(viewport, theme, text, &page)
}

/// Whether a window is wide enough for two columns of a sign-in page side by side.
pub fn is_wide(viewport: &Viewport) -> bool {
    let free = viewport.size.0 - viewport.insets.left - viewport.insets.right;
    free >= base(viewport) * 60.0 && viewport.size.0 > viewport.size.1
}

/// The brand's picture across the window, under a veil of the theme's background so that the words still read. The veil
/// is thicker on the left, where the words are.
pub fn backdrop(scene: &mut Scene, viewport: &Viewport, theme: &Theme, url: &str) {
    let all = Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
    let paint = Paint::Image { url: url.to_owned(), fill: true, radius: 0.0, placeholder: theme.background };
    scene.push("backdrop", all, None, paint);
    let Rgba([r, g, b, _]) = theme.background;
    // The picture is a dark scene: under a light theme it is all but covered, or the page would read as grey.
    let light = u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b) >= 1280;
    let (left, right) = if light { (244, 224) } else { (214, 150) };
    let veil = Fill::Horizontal(Rgba([r, g, b, left]), Rgba([r, g, b, right]));
    scene.push("backdrop/veil", all, None, Paint::Box { fill: veil, radius: 0.0, border: None });
}

/// A soft light behind a sign-in page, in the theme's own accent: circles that each add a little.
pub fn glow(scene: &mut Scene, viewport: &Viewport, theme: &Theme) {
    let (width, height) = viewport.size;
    let widest = width.max(height) * 0.62;
    let Rgba([r, g, b, _]) = theme.accent;
    const RINGS: usize = 12;
    for ring in 0..RINGS {
        let across = widest * (1.0 - ring as f32 / RINGS as f32);
        let rect = Rect::new((width - across) / 2.0, -across * 0.55, across, across);
        let paint = Paint::Box { fill: Fill::Solid(Rgba([r, g, b, 4])), radius: across / 2.0, border: None };
        scene.push(&format!("glow/{ring}"), rect, None, paint);
    }
}
