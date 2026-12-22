//! The code this device shows, for somebody signed in on another one to let it in: the code, a QR code of it, the PIN that
//! changes and when it does, how long it all still works, and what to do when it doesn't any more.

use witty_scene::{Access, NodeId, Paint, Rect, Role, Scene, TextMeasure, TextStyle, Theme};
use witty_shell::Viewport;

use super::reaching::{ENTER_CODE, buttons, glow};
use super::{CANCEL, Form, base, column, spelled};

/// Asks the same server for another code.
pub const AGAIN: &str = "pair/again";
/// Goes to the name and the password.
pub const PASSWORD: &str = "pair/password";

pub struct Pair<'a> {
    pub code: &'a str,
    /// The PIN to show beside it, and the seconds until the next one.
    pub pin: Option<(&'a str, u64)>,
    /// What the QR code says.
    pub link: &'a str,
    /// Where the server is, and the fingerprint it was trusted with.
    pub server: &'a str,
    pub fingerprint: Option<&'a str>,
    /// How many minutes the code still works.
    pub minutes: u64,
    /// The server doesn't answer just now, in words.
    pub lost: Option<&'a str>,
    /// The code is over: the title and what to do.
    pub ended: Option<(&'a str, &'a str)>,
}

pub fn pair(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Pair<'_>) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 40.0);
    let corner = theme.button_radius(size * 2.8, viewport.tv);
    let mut form =
        Form { scene: Scene::new("Pair", viewport.size, theme), text, x, width, y: 0.0, order: 0, size, corner };
    glow(&mut form.scene, theme);
    // The QR code stands at the end of the row the code is in, or above the code where there is no room beside it.
    let beside = width >= size * 30.0;
    form.y = (viewport.size.1 * if beside { 0.12 } else { 0.05 }).max(viewport.insets.top + size);
    let title = view.ended.map_or("Sign in with your phone", |(title, _)| title);
    let role = if view.ended.is_some() { Role::Alert } else { Role::Heading };
    form.line("title", title, TextStyle::new(size * 1.7, theme.text).bold().lines(3), role);
    form.y += size;
    let how = "Scan the QR code with a phone that's signed in, or type the code on a phone or computer: open Settings, then Sign in another device.";
    let words = view.ended.map_or(how, |(_, words)| words);
    form.line("how", words, TextStyle::new(size, theme.text_secondary).lines(6), Role::Text);
    form.y += size * 1.5;
    if view.ended.is_none() {
        code(&mut form, theme, view, beside);
    }
    let main = view.ended.is_some();
    let list = [
        (AGAIN, "Get a new code", main, true),
        (ENTER_CODE, "Enter a code instead", false, true),
        (PASSWORD, "Use a password instead", false, true),
        (CANCEL, "Cancel", false, true),
    ];
    buttons(&mut form, theme, &list);
    form.scene.default_focus = Some(NodeId::of(if main { AGAIN } else { CANCEL }));
    form.scene
}

/// The code with everything that belongs to it.
fn code(form: &mut Form<'_>, theme: &Theme, view: &Pair<'_>, beside: bool) {
    let (size, x, width) = (form.size, form.x, form.width);
    let side = if beside { size * 12.0 } else { (size * 10.0).min(width) };
    let left = if beside { x + width - side } else { x + (width - side) / 2.0 };
    let square = Rect::new(left, form.y, side, side);
    let node = form.scene.push("pair-code", square, None, Paint::Code { text: view.link.to_owned() });
    node.access = Some(Access::new(Role::Image, "A QR code that opens the page to approve this device"));
    if beside {
        form.width = width - side - size * 2.0;
    } else {
        form.y += side + size;
    }
    let spoken = |form: &mut Form<'_>, words: String| {
        if let Some(node) = form.scene.nodes.last_mut() {
            node.access = Some(Access::new(Role::Text, words));
        }
    };
    let quiet = TextStyle::new(size * 0.9, theme.text_secondary).lines(2);
    form.line("code", view.code, TextStyle::new(size * 3.2, theme.text).bold(), Role::Text);
    spoken(form, spelled(view.code));
    let left = if view.minutes == 1 {
        "The code works for less than a minute more.".to_owned()
    } else {
        format!("The code works for {} more minutes.", view.minutes)
    };
    form.line("code-note", &left, quiet, Role::Text);
    if let Some((pin, seconds)) = view.pin {
        form.y += size;
        form.line("pin", &format!("PIN {pin}"), TextStyle::new(size * 1.9, theme.text).bold(), Role::Text);
        if let Some(node) = form.scene.nodes.last_mut() {
            // Said again each time it changes.
            node.access = Some(Access::new(Role::Status, format!("PIN {}", spelled(pin))));
        }
        form.line("pin-note", &format!("A new PIN in {seconds} s. It changes every 30 seconds."), quiet, Role::Text);
        let seconds = if seconds == 1 { "1 second".to_owned() } else { format!("{seconds} seconds") };
        spoken(form, format!("A new PIN in {seconds}. It changes every 30 seconds."));
    }
    if beside {
        form.width = width;
        form.y = form.y.max(square.bottom());
    }
    form.y += size * 1.2;
    match view.lost {
        Some(words) => {
            let style = TextStyle::new(size * 0.95, theme.danger).lines(3);
            form.line("wait", words, style, Role::Alert);
        }
        None => form.line("wait", "This screen goes on by itself.", quiet, Role::Text),
    }
    let server = match view.fingerprint {
        Some(print) => format!("{}, fingerprint {print}", view.server),
        None => view.server.to_owned(),
    };
    form.line("server", &server, quiet, Role::Text);
    form.y += size * 1.5;
}
