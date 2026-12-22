//! The screens of connecting: the steps while a server is being reached, why one can't be used yet, whether it is the
//! server that was used before, the boxes a code is typed in, approving another device, and the camera that reads a QR
//! code. They are drawn the same on every device; a remote reaches every button and a screen reader hears each one.

use std::sync::OnceLock;

use witty_scene::{Access, Action, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, TextMeasure, TextStyle, Theme};
use witty_shell::Viewport;

use super::{CANCEL, CHANGE_SERVER, Entry, Field, Form, RETRY, base, column, entry, numbered};
use crate::connect::Stage;
use crate::connect::pad::{self, LENGTH};

pub const CONTINUE: &str = "reach/continue";
pub const TRUST: &str = "trust/yes";
pub const FORGET: &str = "trust/forget";
pub const ENTER_CODE: &str = "reach/enter-code";
pub const SCAN: &str = "reach/scan";
pub const CHECK: &str = "reach/check";
pub const LOGS: &str = "reach/logs";
pub const BOXES: &str = "code-boxes";
pub const PAD: &str = "pad/";
pub const PAD_ERASE: &str = "pad/erase";
pub const PAD_CLEAR: &str = "pad/clear";
pub const APPROVE_CODE: &str = "approve-code";
pub const APPROVE_FIND: &str = "approve/find";
pub const APPROVE_YES: &str = "approve/yes";
/// Makes a code to type on another device.
pub const APPROVE_MAKE: &str = "approve/make";
/// The PIN the other device shows.
pub const APPROVE_PIN: &str = "approve-pin";
pub const APPROVE_NO: &str = "approve/no";

/// The server's mark, and how it is called: its logo when this device has kept one, or its first letter.
#[derive(Clone, Copy)]
pub struct Brand<'a> {
    pub name: &'a str,
    /// Where the kept logo is among the pictures (see `Client::showing`).
    pub logo: Option<&'a str>,
}

fn pad_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, PAD, pad::KEYS.len())
}

/// The server's mark above its name, in the middle of the column.
fn mark(form: &mut Form<'_>, theme: &Theme, brand: &Brand<'_>) {
    let size = form.size;
    let side = size * 3.6;
    let rect = Rect::new(form.x + (form.width - side) / 2.0, form.y, side, side);
    match brand.logo {
        Some(url) => {
            let paint = Paint::Image { url: url.to_owned(), fill: false, radius: side * 0.22, placeholder: theme.card };
            form.scene.push("mark", rect, None, paint).access =
                Some(Access::new(Role::Image, format!("{} logo", brand.name)));
        }
        None => {
            let paint = Paint::Box { fill: Fill::Solid(theme.accent), radius: side * 0.22, border: None };
            form.scene.push("mark", rect, None, paint).access = Some(Access::new(Role::Image, brand.name));
            let initial = brand.name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string());
            let letter = Rect::new(rect.x, rect.y + side * 0.2, side, side * 0.6);
            let style = TextStyle::new(side * 0.46, theme.on_accent).bold().centered();
            form.scene.push("mark/initial", letter, None, Paint::Text { text: initial.unwrap_or_default(), style });
        }
    }
    form.y += side + size * 0.5;
    let style = TextStyle::new(size * 1.05, theme.text_secondary).centered().lines(2);
    form.line("mark/name", brand.name, style, Role::Text);
    form.y += size * 1.2;
}

/// Where the screen starts, high up so an on-screen keyboard covers less of it.
fn start(viewport: &Viewport, size: f32, fraction: f32) -> f32 {
    (viewport.size.1 * fraction).max(viewport.insets.top + size)
}

pub(super) fn form<'a>(
    viewport: &Viewport,
    theme: &Theme,
    text: &'a mut dyn TextMeasure,
    name: &'static str,
    wide: f32,
) -> Form<'a> {
    let size = base(viewport);
    let (x, width) = column(viewport, size * wide);
    let mut form = Form { scene: Scene::new(name, viewport.size, theme), text, x, width, y: 0.0, order: 0, size };
    form.y = start(viewport, size, 0.08);
    form
}

pub(super) fn heading(form: &mut Form<'_>, theme: &Theme, words: &str) {
    let size = form.size;
    form.line("title", words, TextStyle::new(size * 1.6, theme.text).bold().centered().lines(3), Role::Heading);
    form.y += size * 0.9;
}

pub(super) fn paragraph(form: &mut Form<'_>, theme: &Theme, key: &str, words: &str) {
    let size = form.size;
    form.line(key, words, TextStyle::new(size, theme.text_secondary).centered().lines(8), Role::Text);
    form.y += size * 0.9;
}

fn problem(form: &mut Form<'_>, theme: &Theme, words: Option<&str>) {
    if let Some(words) = words {
        let size = form.size;
        form.line("problem", words, TextStyle::new(size * 0.95, theme.danger).centered().lines(5), Role::Alert);
        form.y += size * 0.8;
    }
}

pub(super) fn buttons(form: &mut Form<'_>, theme: &Theme, list: &[(&'static str, &str, bool, bool)]) {
    for &(key, words, main, works) in list {
        let colours = if main { (theme.accent, theme.on_accent) } else { (theme.card, theme.text) };
        form.button(key, words, colours, works);
    }
}

/// What the status screen shows.
pub struct Status<'a> {
    pub brand: Brand<'a>,
    pub server: &'a str,
    pub what: What<'a>,
}

pub enum What<'a> {
    /// The steps of connecting, and which is being done. `last` is what the last step is called.
    Steps {
        stage: Stage,
        last: &'a str,
    },
    Trouble(Trouble<'a>),
}

pub struct Trouble<'a> {
    pub title: &'a str,
    pub body: &'a str,
    /// A QR code to show: the server's address, for a phone to open and finish the server's setup with.
    pub code: Option<&'a str>,
    /// The words of the button that asks again, when asking again may help.
    pub again: Option<&'a str>,
    /// The screen asks again by itself, so says so.
    pub by_itself: bool,
    /// Something is being asked now.
    pub busy: bool,
    /// This device can show the folder the app's log is in.
    pub can_show_logs: bool,
}

/// The steps while a server is reached, or why it can't be used yet.
pub fn status(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Status<'_>) -> Scene {
    let mut form = form(viewport, theme, text, "Reaching", 28.0);
    let size = form.size;
    mark(&mut form, theme, &view.brand);
    match &view.what {
        What::Steps { stage, last } => {
            heading(&mut form, theme, &format!("Connecting to {}", view.brand.name));
            let host = view.server.split_once("://").map_or(view.server, |(_, rest)| rest);
            let reaching = format!("Reaching {host}");
            let steps = [
                (Stage::Reaching, reaching.as_str()),
                (Stage::Identity, "Checking it's the server you know"),
                (Stage::Entering, last),
            ];
            for (at, (step, words)) in steps.into_iter().enumerate() {
                let state = match step.cmp(stage) {
                    std::cmp::Ordering::Less => "done",
                    std::cmp::Ordering::Equal => "now",
                    std::cmp::Ordering::Greater => "waiting",
                };
                let row = Rect::new(form.x, form.y, form.width, size * 2.0);
                let key = format!("step/{at}");
                let dot = Rect::new(row.x + size * 0.2, row.y + size * 0.55, size * 0.9, size * 0.9);
                let fill = match state {
                    "done" => theme.accent,
                    "now" => theme.text,
                    _ => theme.border,
                };
                let paint = Paint::Box { fill: Fill::Solid(fill), radius: size, border: None };
                form.scene.push(&format!("{key}/dot"), dot, None, paint);
                let ink = if state == "waiting" { theme.text_secondary } else { theme.text };
                let label = Rect::new(row.x + size * 1.8, row.y + size * 0.3, row.w - size * 1.8, size * 1.4);
                let style = TextStyle::new(size, ink);
                let node = form.scene.push(&key, label, None, Paint::Text { text: words.to_owned(), style });
                node.access = Some(Access::new(Role::Status, format!("{words}, {state}")));
                form.y += size * 2.0;
            }
            form.y += size;
            form.button(CANCEL, "Cancel", (theme.card, theme.text), true);
            form.scene.default_focus = Some(NodeId::of(CANCEL));
        }
        What::Trouble(trouble) => {
            heading(&mut form, theme, trouble.title);
            paragraph(&mut form, theme, "body", trouble.body);
            if let Some(code) = trouble.code {
                let side = (size * 11.0).min(form.width);
                let rect = Rect::new(form.x + (form.width - side) / 2.0, form.y, side, side);
                let node = form.scene.push("setup-code", rect, None, Paint::Code { text: code.to_owned() });
                node.access = Some(Access::new(Role::Image, "A QR code with this server's address"));
                form.y += side + size;
            }
            if trouble.by_itself {
                let style = TextStyle::new(size * 0.9, theme.text_secondary).centered().lines(2);
                form.line("again", "This screen asks again by itself.", style, Role::Status);
                form.y += size * 0.9;
            }
            let mut list: Vec<(&'static str, &str, bool, bool)> = Vec::new();
            if let Some(again) = trouble.again {
                list.push((RETRY, if trouble.busy { "Asking…" } else { again }, true, !trouble.busy));
            }
            list.push((CHANGE_SERVER, "Change server", trouble.again.is_none(), true));
            list.push((CHECK, "Run a connection check", false, true));
            if trouble.can_show_logs {
                list.push((LOGS, "Open logs folder", false, true));
            }
            buttons(&mut form, theme, &list);
            form.scene.default_focus = Some(NodeId::of(if trouble.again.is_some() { RETRY } else { CHANGE_SERVER }));
        }
    }
    form.scene
}

/// What the screen that asks whether a server is the one to trust shows.
pub struct Trust<'a> {
    pub brand: Brand<'a>,
    pub server: &'a str,
    pub fingerprint: &'a str,
    /// The fingerprint it had before, when this is another one.
    pub was: Option<&'a str>,
    pub busy: bool,
}

/// The server's fingerprint, to compare by eye: the first time, or when it isn't the one remembered.
pub fn trust(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Trust<'_>) -> Scene {
    let mut form = form(viewport, theme, text, "Trust", 28.0);
    let size = form.size;
    mark(&mut form, theme, &view.brand);
    let changed = view.was.is_some();
    let title = if changed { "This isn't the server you used before" } else { "Is this your server?" };
    heading(&mut form, theme, title);
    let host = view.server.split_once("://").map_or(view.server, |(_, rest)| rest);
    let intro = if changed {
        format!(
            "Something at {host} answers with another identity than the server remembered there. It may be your server after a reinstall, or a look-alike. Nothing was sent to it."
        )
    } else {
        format!(
            "This is the first time this device connects to {host}. Compare the fingerprint with the one your server shows (under Sign in a TV, or in its settings). Nothing was sent to it yet."
        )
    };
    paragraph(&mut form, theme, "intro", &intro);
    let style = TextStyle::new(size * 1.7, theme.text).bold().centered();
    let spoken: String =
        view.fingerprint.chars().map(|c| if c == '-' { ", ".to_owned() } else { format!("{c} ") }).collect();
    form.line("fingerprint", view.fingerprint, style, Role::Text);
    if let Some(node) = form.scene.nodes.last_mut() {
        node.access = Some(Access::new(Role::Text, format!("Fingerprint: {spoken}")));
    }
    form.y += size * 0.9;
    if let Some(was) = view.was {
        let style = TextStyle::new(size * 0.9, theme.text_secondary).centered().lines(2);
        form.line("was", &format!("It was {was}"), style, Role::Text);
        form.y += size * 0.9;
    }
    let (yes, back) =
        if changed { ("This is my server, trust it", "Don't connect") } else { ("Trust this server", "Don't connect") };
    let mut list =
        vec![(TRUST, if view.busy { "Working…" } else { yes }, !changed, !view.busy), (CANCEL, back, changed, true)];
    if changed {
        list.push((FORGET, "Remove this server from this device", false, !view.busy));
    }
    buttons(&mut form, theme, &list);
    form.scene.default_focus = Some(NodeId::of(CANCEL));
    form.scene
}

/// What the screen where a code is typed shows.
pub struct Enter<'a> {
    pub brand: Brand<'a>,
    pub boxes: &'a [Option<char>],
    pub spoken: &'a str,
    pub problem: Option<&'a str>,
    pub busy: bool,
    /// Where the code is tried: the address typed, or "the servers on your network".
    pub whereto: &'a str,
}

/// Boxes for the code and a pad of its letters and digits under them, for a remote with no keyboard.
pub fn enter(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Enter<'_>) -> Scene {
    let mut form = form(viewport, theme, text, "Enter", 26.0);
    let size = form.size;
    form.y = start(viewport, size, 0.04);
    mark(&mut form, theme, &view.brand);
    heading(&mut form, theme, "Enter the code");
    let intro = format!(
        "On a device that's signed in, open Settings, Sign in another device, and make a code. It is tried at {}.",
        view.whereto
    );
    paragraph(&mut form, theme, "intro", &intro);
    // The boxes are one field, so that a keyboard, a paste and a screen reader's typing all reach them.
    let across = (form.width / LENGTH as f32).min(size * 3.2);
    let gap = across * 0.14;
    let box_w = across - gap;
    let row_w = across * LENGTH as f32 - gap;
    let left = form.x + (form.width - row_w) / 2.0;
    let field = Rect::new(left - gap, form.y - gap, row_w + gap * 2.0, box_w * 1.3 + gap * 2.0);
    let node = form.scene.push(
        BOXES,
        field,
        None,
        Paint::Box { fill: Fill::Solid(Rgba([0; 4])), radius: gap * 2.0, border: None },
    );
    node.focus = Some(Focus { order: 1, group: None });
    node.action = Some(Action::App(BOXES));
    node.access = Some(Access::new(Role::TextField, "Code").value(view.spoken));
    for (at, digit) in view.boxes.iter().enumerate() {
        let rect = Rect::new(left + at as f32 * across, form.y, box_w, box_w * 1.3);
        let border = if digit.is_some() { theme.accent } else { theme.border };
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.6, border: Some((2.0, border)) };
        form.scene.push(&format!("box/{at}"), rect, None, paint);
        if let Some(digit) = digit {
            let letter = Rect::new(rect.x, rect.y + box_w * 0.25, rect.w, box_w * 0.8);
            let style = TextStyle::new((size * 1.9).min(box_w * 0.7), theme.text).bold().centered();
            form.scene.push(&format!("box/{at}/digit"), letter, None, Paint::Text { text: digit.to_string(), style });
        }
    }
    form.order = 1;
    form.y += box_w * 1.3 + size * 1.0;
    problem(&mut form, theme, view.problem);
    // The pad: as many keys across as leave each one wide enough to touch, then Erase and Clear.
    let across = if form.width / 8.0 < size * 2.6 { 6 } else { 8 };
    let key = (form.width / across as f32).min(size * 4.0);
    let (key_h, gap) = (size * 2.6, size * 0.3);
    let pad_left = form.x + (form.width - key * across as f32) / 2.0;
    let half = key * across as f32 / 2.0;
    let rows = pad::KEYS.len().div_ceil(across);
    let top = form.y;
    let mut keys: Vec<(&'static str, String, Rect)> = pad::KEYS
        .chars()
        .enumerate()
        .map(|(at, letter)| {
            let (column, row) = ((at % across) as f32, (at / across) as f32);
            let rect = Rect::new(pad_left + column * key + gap / 2.0, top + row * (key_h + gap), key - gap, key_h);
            (pad_names()[at], letter.to_string(), rect)
        })
        .collect();
    let last = top + rows as f32 * (key_h + gap);
    for (at, (name, words)) in [(PAD_ERASE, "Erase"), (PAD_CLEAR, "Clear")].into_iter().enumerate() {
        let rect = Rect::new(pad_left + at as f32 * half + gap / 2.0, last, half - gap, key_h);
        keys.push((name, words.to_owned(), rect));
    }
    for (name, label, rect) in keys {
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.7, border: None };
        form.order += 1;
        let node = form.scene.push(name, rect, None, paint);
        node.focus = Some(Focus { order: form.order, group: None });
        node.action = (!view.busy).then_some(Action::App(name));
        node.access = Some(Access::new(Role::Button, label.as_str()));
        let words = Rect::new(rect.x, rect.y + (key_h - size * 1.4) / 2.0, rect.w, size * 1.4);
        let style =
            TextStyle::new(if label.len() == 1 { size * 1.2 } else { size * 0.9 }, theme.text).bold().centered();
        form.scene.push(&format!("{name}/label"), words, None, Paint::Text { text: label, style });
    }
    form.y = last + key_h + size;
    buttons(&mut form, theme, &[(SCAN, "Scan a QR code instead", false, !view.busy), (CANCEL, "Cancel", false, true)]);
    form.scene.default_focus = Some(NodeId::of(pad_names()[0]));
    form.scene
}

/// Which step approving another device is at.
pub enum Approving<'a> {
    /// The code to find is typed or scanned.
    Code { value: &'a str },
    /// A device that shows that code: to approve or refuse.
    /// `pin` is what was typed of the PIN it shows, when approving takes that.
    Found { device: &'a str, platform: &'a str, address: &'a str, pin: Option<&'a str> },
    /// A code was made, to type on the other device.
    Made { code: &'a str },
    /// It was done.
    Done { approved: bool, device: &'a str },
}

pub struct Approve<'a> {
    pub step: Approving<'a>,
    pub problem: Option<&'a str>,
    pub busy: bool,
}

/// Approving another device's sign-in from this one: the code it shows, who is asking, then yes or no.
pub fn approve(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Approve<'_>) -> Scene {
    match &view.step {
        Approving::Code { value } => {
            let fields = [Field { key: APPROVE_CODE, label: "The code it shows", value, secret: false }];
            let words = if view.busy { "Looking…" } else { "Find the device" };
            let buttons = [
                (APPROVE_FIND, words, true, !view.busy),
                (SCAN, "Scan its QR code", false, !view.busy),
                (APPROVE_MAKE, "Make a code to type on it", false, !view.busy),
                (CANCEL, "Cancel", false, true),
            ];
            let page = Entry {
                scene: "Approve",
                title: "Sign in another device",
                intro: Some("On the device, choose to show a code. Type it here, or scan the QR code it shows."),
                fields: &fields,
                problem: view.problem,
                buttons: &buttons,
            };
            entry(viewport, theme, text, &page)
        }
        Approving::Made { code } => {
            let mut form = form(viewport, theme, text, "Made", 28.0);
            let size = form.size;
            heading(&mut form, theme, "Type this on the other device");
            let how = "On its sign-in screen, choose to enter a code. It works once, for ten minutes, and signs it in as you.";
            paragraph(&mut form, theme, "how", how);
            let style = TextStyle::new(size * 2.4, theme.text).bold().centered();
            form.line("made-code", code, style, Role::Text);
            if let Some(node) = form.scene.nodes.last_mut() {
                node.access = Some(Access::new(Role::Text, super::spelled(code)));
            }
            form.y += size * 1.2;
            buttons(&mut form, theme, &[(CONTINUE, "Done", true, true)]);
            form.scene.default_focus = Some(NodeId::of(CONTINUE));
            form.scene
        }
        Approving::Found { device, platform, address, pin: Some(pin) } => {
            let fields = [Field { key: APPROVE_PIN, label: "The PIN it shows now", value: pin, secret: false }];
            let words = if view.busy { "Working…" } else { "Sign it in" };
            let title = format!("Sign in {device}?");
            let intro = format!(
                "{platform}, asking from {address}. Only approve a device you are looking at right now. Approving signs it in as you."
            );
            let page = Entry {
                scene: "Approve",
                title: &title,
                intro: Some(&intro),
                fields: &fields,
                problem: view.problem,
                buttons: &[(APPROVE_YES, words, true, !view.busy), (APPROVE_NO, "Refuse", false, !view.busy)],
            };
            entry(viewport, theme, text, &page)
        }
        Approving::Found { device, platform, address, pin: None } => {
            let mut form = form(viewport, theme, text, "Approve", 28.0);
            let size = form.size;
            heading(&mut form, theme, &format!("Sign in {device}?"));
            let said = format!("{platform}, asking from {address}.");
            paragraph(&mut form, theme, "who", &said);
            let warn = "Only approve a device you are looking at right now. Approving signs it in as you.";
            paragraph(&mut form, theme, "careful", warn);
            problem(&mut form, theme, view.problem);
            let words = if view.busy { "Working…" } else { "Sign it in" };
            buttons(
                &mut form,
                theme,
                &[(APPROVE_YES, words, true, !view.busy), (APPROVE_NO, "Refuse", false, !view.busy)],
            );
            let _ = size;
            form.scene.default_focus = Some(NodeId::of(APPROVE_NO));
            form.scene
        }
        Approving::Done { approved, device } => {
            let mut form = form(viewport, theme, text, "Approved", 28.0);
            let title = if *approved { format!("{device} is signed in") } else { format!("{device} was refused") };
            heading(&mut form, theme, &title);
            buttons(&mut form, theme, &[(CONTINUE, "Done", true, true)]);
            form.scene.default_focus = Some(NodeId::of(CONTINUE));
            form.scene
        }
    }
}

/// What the camera screen shows.
pub struct Scan<'a> {
    /// The picture the camera sees, as a kept picture's address.
    pub preview: Option<&'a str>,
    pub state: ScanState<'a>,
}

pub enum ScanState<'a> {
    /// Waiting for the answer to the permission question, or for the camera to start.
    Starting,
    Looking,
    /// It can't be used: why, in words.
    Unavailable(&'a str),
}

/// A camera that looks for a QR code.
pub fn scan(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Scan<'_>) -> Scene {
    let mut form = form(viewport, theme, text, "Scan", 28.0);
    let size = form.size;
    heading(&mut form, theme, "Scan a QR code");
    let side = (form.width).min(size * 18.0);
    let frame = Rect::new(form.x + (form.width - side) / 2.0, form.y, side, side);
    match view.preview {
        Some(url) => {
            let paint = Paint::Image { url: url.to_owned(), fill: true, radius: size, placeholder: theme.card };
            form.scene.push("preview", frame, None, paint).access =
                Some(Access::new(Role::Image, "What the camera sees"));
        }
        None => {
            let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
            form.scene.push("preview", frame, None, paint);
        }
    }
    // The corners of where to hold the code.
    let guide = Rect::new(frame.x + side * 0.12, frame.y + side * 0.12, side * 0.76, side * 0.76);
    let paint = Paint::Box { fill: Fill::Solid(Rgba([0; 4])), radius: size * 0.6, border: Some((3.0, theme.accent)) };
    form.scene.push("guide", guide, None, paint);
    form.y += side + size;
    let words = match view.state {
        ScanState::Starting => "Starting the camera…".to_owned(),
        ScanState::Looking => "Point the camera at the QR code on the other device's screen.".to_owned(),
        ScanState::Unavailable(why) => why.to_owned(),
    };
    let role = if matches!(view.state, ScanState::Unavailable(_)) { Role::Alert } else { Role::Status };
    let ink = if role == Role::Alert { theme.danger } else { theme.text_secondary };
    form.line("state", &words, TextStyle::new(size, ink).centered().lines(6), role);
    form.y += size * 1.2;
    buttons(&mut form, theme, &[(ENTER_CODE, "Type the code instead", false, true), (CANCEL, "Cancel", false, true)]);
    form.scene.default_focus = Some(NodeId::of(ENTER_CODE));
    form.scene
}
