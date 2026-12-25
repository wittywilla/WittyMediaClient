//! The code this device shows, for somebody signed in on another one to let it in: the code, a QR code of it, the PIN that
//! changes and when it does, how long it all still works, and what to do when it doesn't any more.

use std::time::{Duration, Instant};

use witty_scene::{Access, NodeId, Paint, Rect, Role, Scene, TextMeasure, TextStyle, Theme};
use witty_shell::Viewport;

use super::reaching::{ENTER_CODE, buttons, glow};
use super::{CANCEL, Form, signing_size, column, middle, spelled, split};

/// Asks the same server for another code.
pub const AGAIN: &str = "pair/again";
/// Goes to the name and the password.
pub const PASSWORD: &str = "pair/password";

/// How long the code still works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// Rounded up.
    Minutes(u32),
    UnderAMinute,
    Over,
}

/// The time between `now` and the moment the code `expires`.
pub fn left(expires: Instant, now: Instant) -> Left {
    let time = expires.saturating_duration_since(now);
    if time.is_zero() {
        Left::Over
    } else if time <= Duration::from_secs(60) {
        Left::UnderAMinute
    } else {
        Left::Minutes(u32::try_from(time.as_millis().div_ceil(60_000)).unwrap_or(u32::MAX))
    }
}

pub struct Pair<'a> {
    pub code: &'a str,
    /// The PIN to show beside it, and the seconds until the next one.
    pub pin: Option<(&'a str, u64)>,
    /// What the QR code says.
    pub link: &'a str,
    /// Where the server is, and the fingerprint it was trusted with.
    pub server: &'a str,
    pub fingerprint: Option<&'a str>,
    pub left: Left,
    /// The server doesn't answer just now, in words.
    pub lost: Option<&'a str>,
    /// The code is over: the title and what to do.
    pub ended: Option<(&'a str, &'a str)>,
}

pub fn pair(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Pair<'_>) -> Scene {
    let size = signing_size(viewport);
    let two = split(viewport, size);
    let (x, width) = match two {
        Some((left, second, each)) => (left, second + each - left),
        None => column(viewport, size * 30.0),
    };
    let corner = theme.button_radius(size * 2.8, viewport.tv);
    let mut form =
        Form { scene: Scene::new("Pair", viewport.size, theme), text, x, width, y: 0.0, order: 0, size, corner };
    glow(&mut form.scene, theme);
    form.y = (viewport.size.1 * if two.is_some() { 0.1 } else { 0.05 }).max(viewport.insets.top + size);
    let title = view.ended.map_or("Sign in with your phone", |(title, _)| title);
    let role = if view.ended.is_some() { Role::Alert } else { Role::Heading };
    let colour = if view.left == Left::Over { theme.danger } else { theme.text };
    form.line("title", title, TextStyle::new(size * 1.7, colour).bold().centered().lines(3), role);
    form.y += size * 1.2;
    let how = if crate::host::in_headset() {
        "On your phone, open this server, then Settings, Your account. Under Approve a device, type this code. In the app: Settings, Connect a device."
    } else {
        "Scan this with your phone. Or on your server: Settings, Your account, Approve a device (app: Settings, Connect a device), then type this code."
    };
    let words = view.ended.map_or(how, |(_, words)| words);
    let top = form.y;
    // Beside each other: the code on the left, what to do with it and the other ways on the right.
    let mut low = top;
    if let Some((left, _, each)) = two.filter(|_| view.ended.is_none()) {
        (form.x, form.width) = (left, each);
        code(&mut form, theme, view);
        low = form.y;
        form.y = top;
    }
    if let Some((left, second, each)) = two {
        (form.x, form.width) = if view.ended.is_none() { (second, each) } else { (left + (second - left) / 2.0, each) };
    }
    form.line("how", words, TextStyle::new(size, theme.text_secondary).centered().lines(6), Role::Text);
    form.y += size * 1.5;
    if view.ended.is_none() {
        if two.is_none() {
            code(&mut form, theme, view);
        }
        status(&mut form, theme, view);
    }
    let main = view.ended.is_some();
    let list = [
        (AGAIN, "Get a new code", main, true),
        (ENTER_CODE, "Enter a code instead", false, true),
        (PASSWORD, "Use a password instead", false, true),
        (CANCEL, "Cancel", false, true),
    ];
    buttons(&mut form, theme, &list);
    form.y = form.y.max(low);
    // By touch or pointer nothing low on the page is focused: it would be scrolled into view, the title out of it.
    form.scene.default_focus = Some(NodeId::of(if main || !viewport.tv { AGAIN } else { CANCEL }));
    middle(&mut form.scene, viewport, 1);
    form.scene
}

/// The last node says this to a screen reader instead of what it shows.
fn spoken(form: &mut Form<'_>, words: String) {
    if let Some(node) = form.scene.nodes.last_mut() {
        node.access = Some(Access::new(Role::Text, words));
    }
}

/// The QR code, with the code, how long it works and the PIN under it.
fn code(form: &mut Form<'_>, theme: &Theme, view: &Pair<'_>) {
    let (size, x, width) = (form.size, form.x, form.width);
    // No phone can see into a headset, so there the code alone is shown.
    if !crate::host::in_headset() {
        let side = (size * 11.0).min(width);
        let square = Rect::new(x + (width - side) / 2.0, form.y, side, side);
        let node = form.scene.push("pair-code", square, None, Paint::Code { text: view.link.to_owned() });
        node.access = Some(Access::new(Role::Image, "A QR code that opens the page to approve this device"));
        form.y += side + size;
    }
    let quiet = TextStyle::new(size * 0.9, theme.text_secondary).centered().lines(2);
    let mut large = TextStyle::new(size * 3.2, theme.text).bold().centered();
    let wide = form.text.measure(view.code, &large, f32::MAX).width;
    if wide > form.width {
        large.size *= form.width / wide * 0.98;
    }
    form.line("code", view.code, large, Role::Text);
    spoken(form, spelled(view.code));
    let time = match view.left {
        Left::Minutes(1) => "This code works for 1 more minute".to_owned(),
        Left::Minutes(minutes) => format!("This code works for {minutes} more minutes"),
        Left::UnderAMinute => "This code works for less than a minute".to_owned(),
        Left::Over => "This code has run out".to_owned(),
    };
    form.line("code-note", &time, quiet, Role::Text);
    if let Some((pin, seconds)) = view.pin {
        form.y += size;
        form.line("pin", &format!("PIN {pin}"), TextStyle::new(size * 1.9, theme.text).bold().centered(), Role::Text);
        if let Some(node) = form.scene.nodes.last_mut() {
            // Said again each time it changes.
            node.access = Some(Access::new(Role::Status, format!("PIN {}", spelled(pin))));
        }
        form.line("pin-note", &format!("A new PIN in {seconds} s. It changes every 30 seconds."), quiet, Role::Text);
        let seconds = if seconds == 1 { "1 second".to_owned() } else { format!("{seconds} seconds") };
        spoken(form, format!("A new PIN in {seconds}. It changes every 30 seconds."));
    }
    form.y += size * 1.2;
}

/// Whether it goes on by itself, and which server this is.
fn status(form: &mut Form<'_>, theme: &Theme, view: &Pair<'_>) {
    let size = form.size;
    let quiet = TextStyle::new(size * 0.9, theme.text_secondary).centered().lines(2);
    match view.lost {
        Some(words) => {
            let style = TextStyle::new(size * 0.95, theme.danger).centered().lines(3);
            form.line("wait", words, style, Role::Alert);
        }
        None => form.line("wait", "This screen goes on by itself.", quiet, Role::Text),
    }
    form.line("server", view.server, quiet, Role::Text);
    if let Some(print) = view.fingerprint {
        // It has no spaces to break at, so it may break after any colon.
        let shown = format!("Fingerprint {}", print.replace(':', ":\u{200b}"));
        let style = TextStyle::new(size * 0.9, theme.text_secondary).centered().lines(4);
        form.line("server/print", &shown, style, Role::Text);
        spoken(form, format!("Fingerprint {print}"));
    }
    form.y += size * 1.5;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_left_is_in_minutes_rounded_up_until_the_last_one() {
        let now = Instant::now();
        let after = |millis| left(now + Duration::from_millis(millis), now);
        assert_eq!(after(600_000), Left::Minutes(10));
        assert_eq!(after(180_001), Left::Minutes(4));
        assert_eq!(after(60_001), Left::Minutes(2));
        assert_eq!(after(60_000), Left::UnderAMinute);
        assert_eq!(after(1), Left::UnderAMinute);
        assert_eq!(after(0), Left::Over);
        assert_eq!(left(now, now + Duration::from_secs(5)), Left::Over);
    }
}
