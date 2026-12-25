//! The screens of connecting: the steps while a server is being reached, why one can't be used yet, whether it is the
//! server that was used before, the boxes a code is typed in, approving another device, and the camera that reads a QR
//! code. They are drawn the same on every device; a remote reaches every button and a screen reader hears each one.

use std::sync::OnceLock;

use witty_scene::{
    Access, Action, Axis, EVERYTHING, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, Scroller, TextMeasure,
    TextStyle, Theme,
};
use witty_shell::Viewport;

use super::codes::{Boxes, boxes};
use super::face::Face;
use super::{
    CANCEL, CHANGE_SERVER, Entry, Field, Form, MOST_ROWS, RETRY, Secrecy, base, column, entry, entry_top, middle,
    numbered, signing_size, split,
};
use crate::connect::Stage;
use crate::connect::pad::{self, LENGTH};
use crate::servers::Reach;

pub const CONTINUE: &str = "reach/continue";
pub const TRUST: &str = "trust/yes";
pub const FORGET: &str = "trust/forget";
pub const ENTER_CODE: &str = "reach/enter-code";
pub const SCAN: &str = "reach/scan";
pub const CHECK: &str = "reach/check";
pub const LOGS: &str = "reach/logs";
/// Opens the server's own page in the browser.
pub const BROWSER: &str = "reach/browser";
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
/// The password, and a code of the authenticator app, that the server wants again before it lets a device in.
pub const APPROVE_PASSWORD: &str = "approve-password";
pub const APPROVE_TWO: &str = "approve-two";
pub const APPROVE_CONFIRM: &str = "approve/confirm";
/// Who the other device is signed in as, by its place among those to choose from.
pub const APPROVE_WHO: &str = "approve/who/";
/// Goes to the same place over HTTPS, when plain HTTP would leave the home network.
pub const SECURE: &str = "reach/secure";
/// Puts what happened on the clipboard, for whoever helps.
pub const COPY: &str = "reach/copy";
/// Says what to do about a password nobody remembers.
pub const FORGOTTEN: &str = "forgotten";
/// What can be done with one server of the list, and the question before all of them go.
pub const ONE_CONNECT: &str = "one-server/connect";
pub const ONE_REMOVE: &str = "one-server/remove";
pub const ONE_EDIT: &str = "one-server/edit";
/// The form that changes a server of the list.
pub const EDIT_NAME: &str = "edit-server/name";
pub const EDIT_ADDRESS: &str = "edit-server/address";
pub const EDIT_SAVE: &str = "edit-server/save";
/// Reads a link or a code from the clipboard.
pub const PASTE: &str = "reach/paste";
pub const REMOVE_ALL_YES: &str = "remove-all/yes";

fn pad_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, PAD, pad::KEYS.len())
}

/// A soft light in the theme's colour from the top of the screens before anyone is in. It goes under everything.
pub(super) fn glow(scene: &mut Scene, theme: &Theme) {
    let mut lit = theme.accent;
    lit.0[3] = 34;
    let mut out = theme.accent;
    out.0[3] = 0;
    let rect = Rect::new(0.0, 0.0, scene.size.0, scene.size.1 * 0.5);
    scene.push("glow", rect, None, Paint::Box { fill: Fill::Vertical(lit, out), radius: 0.0, border: None });
}

/// The server's mark above its name, in the middle of the column.
fn mark(form: &mut Form<'_>, theme: &Theme, face: &Face) {
    let size = form.size;
    glow(&mut form.scene, theme);
    // No server is known yet, as when a code is typed before one was picked: no empty badge over the screen.
    if face.name.is_empty() {
        return;
    }
    let side = size * 3.6;
    let rect = Rect::new(form.x + (form.width - side) / 2.0, form.y, side, side);
    face.badge(&mut form.scene, theme, "mark", rect, None);
    form.y += side + size * 0.5;
    let line = Rect::new(form.x, form.y, form.width, size * 1.6);
    form.scene.push("mark/name", line, None, Paint::None).access = Some(Access::new(Role::Text, &*face.name));
    face.draw_name(&mut form.scene, form.text, "mark/name", line, None, (size * 1.15, theme.text, true));
    form.y += line.h + size * 1.2;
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
    let size = signing_size(viewport);
    let (x, width) = column(viewport, size * wide);
    let corner = theme.button_radius(size * 2.8, viewport.tv);
    let mut form =
        Form { scene: Scene::new(name, viewport.size, theme), text, x, width, y: 0.0, order: 0, size, corner };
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

pub(super) fn problem(form: &mut Form<'_>, theme: &Theme, words: Option<&str>) {
    if let Some(words) = words {
        let size = form.size;
        form.line("problem", words, TextStyle::new(size * 0.95, theme.danger).centered().lines(5), Role::Alert);
        form.y += size * 0.8;
    }
}

/// Widens a screen's column to two side by side, for what is over both of them. Says where they are, where there is
/// room for two; [`column_at`] then puts what follows in one of them.
pub(super) fn open(form: &mut Form<'_>, viewport: &Viewport) -> Option<(f32, f32, f32)> {
    let two = split(viewport, form.size);
    if let Some((left, second, each)) = two {
        (form.x, form.width) = (left, second + each - left);
    }
    two
}

pub(super) fn column_at(form: &mut Form<'_>, x: f32, width: f32, y: f32) {
    (form.x, form.width, form.y) = (x, width, y);
}

pub(super) fn buttons(form: &mut Form<'_>, theme: &Theme, list: &[(&'static str, &str, bool, bool)]) {
    for &(key, words, main, works) in list {
        let colours = if main { (theme.accent, theme.on_accent) } else { (theme.card, theme.text) };
        form.button(key, words, colours, works);
    }
}

/// What the status screen shows.
pub struct Status<'a> {
    pub brand: &'a Face,
    pub steps: Steps<'a>,
    pub what: What<'a>,
    /// The words of the button that copies what happened, where there is a clipboard.
    pub copy: Option<&'a str>,
}

/// The steps of connecting, and how far it got.
pub struct Steps<'a> {
    /// What was read before anything was asked: a code, or an invite.
    pub first: Option<&'a str>,
    pub stage: Stage,
    /// What the last step is called.
    pub last: &'a str,
    pub server: &'a str,
    /// What is sent is encrypted on its way. At home, over plain http, it isn't, and that step is passed over.
    pub secure: bool,
    /// The step it got to went wrong.
    pub failed: bool,
    /// Which part of the turning ring is lit, or none for whoever asked for less motion.
    pub turn: Option<usize>,
}

/// Where a step stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stands {
    Done,
    Now,
    Failed,
    /// It isn't needed here.
    Skipped,
    Waiting,
}

impl Stands {
    fn words(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Now => "now",
            Self::Failed => "failed",
            Self::Skipped => "not needed",
            Self::Waiting => "waiting",
        }
    }
}

impl Steps<'_> {
    fn host(&self) -> &str {
        self.server.split_once("://").map_or(self.server, |(_, rest)| rest)
    }

    fn list(&self) -> Vec<(String, Stands)> {
        let stands = |step: Stage| match step.cmp(&self.stage) {
            std::cmp::Ordering::Less => Stands::Done,
            std::cmp::Ordering::Equal if self.failed => Stands::Failed,
            std::cmp::Ordering::Equal => Stands::Now,
            std::cmp::Ordering::Greater => Stands::Waiting,
        };
        let reaching = stands(Stage::Reaching);
        // It is encrypted from the first word, so it is there once the server answered.
        let secure = match reaching {
            _ if !self.secure => Stands::Skipped,
            Stands::Done => Stands::Done,
            _ => Stands::Waiting,
        };
        let secured =
            if self.secure { "Encrypted connection" } else { "Encryption, which a home network does without" };
        let mut list: Vec<(String, Stands)> =
            self.first.map(|first| (first.to_owned(), Stands::Done)).into_iter().collect();
        list.extend([
            (format!("Reaching {}", self.host()), reaching),
            (secured.to_owned(), secure),
            ("Checking it's the server you know".to_owned(), stands(Stage::Identity)),
            (self.last.to_owned(), stands(Stage::Entering)),
        ]);
        list
    }

    /// One line on what is being done.
    fn doing(&self) -> String {
        match self.stage {
            Stage::Reaching => format!("Asking {} what it is", self.host()),
            Stage::Identity => "The server is proving that it holds its key".to_owned(),
            Stage::Entering => "The server is checking who you are".to_owned(),
        }
    }
}

/// How long the turning ring stands still between two steps.
pub const TURN: std::time::Duration = std::time::Duration::from_millis(125);
const DOTS: usize = 8;

/// Which dot of the ring is lit, this long after it began.
pub fn turn(since: std::time::Instant) -> usize {
    usize::try_from(since.elapsed().as_millis() / TURN.as_millis()).unwrap_or(0) % DOTS
}

/// A ring of dots with a lit one going round, which says that something is being waited for.
pub(super) fn ring(scene: &mut Scene, key: &str, rect: Rect, scroller: Option<usize>, ink: Rgba, lit: usize) {
    let dot = rect.w * 0.2;
    let (cx, cy, arm) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0, (rect.w - dot) / 2.0);
    for at in 0..DOTS {
        let angle = at as f32 / DOTS as f32 * std::f32::consts::TAU;
        // The lit one, and each before it fainter.
        let behind = (lit + DOTS - at) % DOTS;
        let Rgba([r, g, b, a]) = ink;
        let faint = (f32::from(a) * (1.0 - behind as f32 / DOTS as f32 * 0.85)) as u8;
        let place = Rect::new(cx + angle.sin() * arm - dot / 2.0, cy - angle.cos() * arm - dot / 2.0, dot, dot);
        let paint = Paint::Box { fill: Fill::Solid(Rgba([r, g, b, faint])), radius: dot / 2.0, border: None };
        scene.push(&format!("{key}/{at}"), place, scroller, paint);
    }
}

pub enum What<'a> {
    /// It is going on.
    Steps {
        /// How the server is being reached from away, when it is.
        from_away: Option<&'a str>,
        /// How long it has taken, as a clock shows it and as it is said.
        elapsed: (&'a str, &'a str),
        /// It takes longer than it usually does.
        slow: bool,
    },
    Trouble(Trouble<'a>),
}

pub struct Trouble<'a> {
    pub title: &'a str,
    pub body: &'a str,
    /// A QR code to show: the server's address, for a phone to open and finish the server's setup with.
    pub code: Option<&'a str>,
    /// It is finished in a browser, and this device has one to open.
    pub browser: bool,
    /// The words of the button that asks again, when asking again may help.
    pub again: Option<&'a str>,
    /// The same address over HTTPS can be tried instead.
    pub secure: bool,
    /// The screen asks again by itself, so says so.
    pub by_itself: bool,
    /// Something is being asked now.
    pub busy: bool,
    /// Nothing went wrong on the way there, so the steps and their failure aren't shown.
    pub no_steps: bool,
    /// This device can show the folder the app's log is in.
    pub can_show_logs: bool,
}

/// What is said when connecting takes longer than it usually does.
pub const SLOW: &str =
    "This is taking longer than usual. The server may be waking up. From away, the first time can take up to a minute.";

/// Draws the steps, each with a mark and a word for how it stands: never the colour alone.
fn steps(form: &mut Form<'_>, theme: &Theme, view: &Steps<'_>) {
    step_rows(form, theme, view.list(), view.turn);
}

/// Steps one under the other, each with its mark.
fn step_rows(form: &mut Form<'_>, theme: &Theme, list: Vec<(String, Stands)>, turn: Option<usize>) {
    let size = form.size;
    // The list stands in the middle of its column, its marks in one line.
    let style = TextStyle::new(size, theme.text);
    let widest = list.iter().map(|(words, _)| form.text.measure(words, &style, 10_000.0).width).fold(0.0, f32::max);
    let inset = ((form.width - size * 2.0 - widest) / 2.0).max(0.0);
    for (at, (words, stands)) in list.into_iter().enumerate() {
        let row = Rect::new(form.x + inset, form.y, form.width - inset, size * 2.0);
        let key = format!("step/{at}");
        let mark = Rect::new(row.x + size * 0.2, row.y + size * 0.45, size * 1.1, size * 1.1);
        let (fill, sign) = match stands {
            Stands::Done => (theme.accent, "✓"),
            Stands::Failed => (theme.danger, ""),
            Stands::Skipped => (theme.border, "–"),
            Stands::Now | Stands::Waiting => (theme.border, ""),
        };
        match turn {
            Some(lit) if stands == Stands::Now => {
                ring(&mut form.scene, &format!("{key}/ring"), mark, None, theme.text, lit);
            }
            _ => {
                let fill = if stands == Stands::Now { theme.text } else { fill };
                let paint = Paint::Box { fill: Fill::Solid(fill), radius: size, border: None };
                form.scene.push(&format!("{key}/dot"), mark, None, paint);
            }
        }
        if stands == Stands::Failed {
            // A shape, and not a letter the font may not have.
            let cross = Rect::new(mark.x + mark.w * 0.2, mark.y + mark.h * 0.2, mark.w * 0.6, mark.h * 0.6);
            let paint = Paint::Icon { name: "close".into(), color: theme.on_accent };
            form.scene.push(&format!("{key}/sign"), cross, None, paint);
        } else if !sign.is_empty() {
            let ink = if stands == Stands::Skipped { theme.text } else { theme.on_accent };
            let style = TextStyle::new(size * 0.75, ink).bold().centered();
            let inside = Rect::new(mark.x, mark.y + size * 0.05, mark.w, mark.h);
            form.scene.push(&format!("{key}/sign"), inside, None, Paint::Text { text: sign.to_owned(), style });
        }
        let ink = match stands {
            Stands::Waiting | Stands::Skipped => theme.text_secondary,
            Stands::Failed => theme.danger,
            Stands::Done | Stands::Now => theme.text,
        };
        let label = Rect::new(row.x + size * 2.0, row.y + size * 0.3, row.w - size * 2.0, size * 1.4);
        let spoken = format!("{words}, {}", stands.words());
        let paint = Paint::Text { text: words, style: TextStyle::new(size, ink) };
        form.scene.push(&key, label, None, paint).access = Some(Access::new(Role::Status, spoken));
        form.y += size * 2.0;
    }
    form.y += size * 0.6;
}

/// The steps while a server is reached, or why it can't be used yet.
pub fn status(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Status<'_>) -> Scene {
    let mut form = form(viewport, theme, text, "Reaching", 28.0);
    let size = form.size;
    mark(&mut form, theme, view.brand);
    match &view.what {
        What::Steps { from_away, elapsed, slow } => {
            heading(&mut form, theme, &format!("Connecting to {}", view.brand.name));
            let doing = from_away.map_or_else(|| view.steps.doing(), str::to_owned);
            let row = Rect::new(form.x, form.y, form.width, size * 1.4);
            let style = TextStyle::new(size, theme.text_secondary).centered();
            form.scene.push("doing", row, None, Paint::Text { text: doing, style }).access =
                Some(Access::new(Role::Status, doing.clone()));
            form.y += size * 2.0;
            steps(&mut form, theme, &view.steps);
            // The time and the note under it have their room from the start, so that nothing moves when they change.
            let (shown, spoken) = elapsed;
            let row = Rect::new(form.x, form.y, form.width, size * 1.4);
            let style = TextStyle::new(size * 0.9, theme.text_secondary).centered();
            let node = form.scene.push("elapsed", row, None, Paint::Text { text: format!("{shown} so far"), style });
            node.access = Some(Access::new(Role::Text, format!("{spoken} so far")));
            form.y += size * 1.8;
            if *slow {
                let row = Rect::new(form.x, form.y, form.width, size * 2.8);
                let paint = Paint::Text { text: SLOW.into(), style: style.lines(2) };
                form.scene.push("slow", row, None, paint).access = Some(Access::new(Role::Status, SLOW));
            }
            form.y += size * 3.6;
            form.button(CANCEL, "Cancel", (theme.card, theme.text), true);
            if let Some(words) = view.copy {
                form.button(COPY, words, (theme.card, theme.text), true);
            }
            form.scene.default_focus = Some(NodeId::of(CANCEL));
        }
        What::Trouble(trouble) => {
            let two = open(&mut form, viewport);
            heading(&mut form, theme, trouble.title);
            let top = form.y;
            if let Some((left, _, each)) = two {
                column_at(&mut form, left, each, top);
            }
            paragraph(&mut form, theme, "body", trouble.body);
            if !trouble.no_steps {
                steps(&mut form, theme, &view.steps);
            }
            let low = form.y;
            if let Some((_, second, each)) = two {
                column_at(&mut form, second, each, top);
            }
            if let Some(code) = trouble.code {
                let side = (size * 11.0).min(form.width);
                let rect = Rect::new(form.x + (form.width - side) / 2.0, form.y, side, side);
                let node = form.scene.push("setup-code", rect, None, Paint::Code { text: code.to_owned() });
                node.access = Some(Access::new(Role::Image, "A QR code with this server's address"));
                form.y += side + size * 0.5;
                let style = TextStyle::new(size, theme.text).bold().centered().lines(2);
                form.line("setup-address", code, style, Role::Text);
                form.y += size;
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
            if trouble.browser {
                list.push((BROWSER, "Finish in a browser", list.is_empty(), true));
            }
            if trouble.secure {
                list.push((SECURE, "Use https instead", true, true));
            }
            let main = trouble.again.is_none() && !trouble.secure;
            list.push((CHANGE_SERVER, "Change server", main, true));
            list.push((CHECK, "Run a connection check", false, true));
            if trouble.can_show_logs && !crate::host::in_headset() {
                list.push((LOGS, "Open logs folder", false, true));
            }
            if let Some(words) = view.copy {
                list.push((COPY, words, false, true));
            }
            buttons(&mut form, theme, &list);
            form.y = form.y.max(low);
            form.scene.default_focus = list.first().map(|(key, ..)| NodeId::of(key));
            // The light was drawn first, with the server's mark.
            middle(&mut form.scene, viewport, 1);
        }
    }
    form.scene
}

/// The shape that goes with how a server is connected, on a grid of 24: a house, one straight arrow, three dots in a
/// row, a lock, a cloud, a line across.
const fn reach_icon(reach: Reach) -> &'static str {
    match reach {
        Reach::AtHome => "outline:M12 3L2 12h3v9h5v-6h4v6h5v-9h3z",
        Reach::Direct => "outline:M3 11h12.5l-4-4L13 5.5L19.5 12L13 18.5L11.5 17l4-4H3z",
        Reach::Relayed => {
            "outline:M4 9.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5zM12 9.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5zM20 9.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5z"
        }
        Reach::Private => "outline:M7 10V7a5 5 0 0 1 10 0v3h2v11H5V10zM9 10h6V7a3 3 0 0 0-6 0z",
        Reach::Web => "outline:M7 19a5 5 0 0 1-.6-9.96A6 6 0 0 1 18 10.1A4.5 4.5 0 0 1 17.5 19z",
        Reach::Offline | Reach::Unknown => "outline:M4 5.5L5.5 4L20 18.5L18.5 20z",
    }
}

/// How a server is connected: a small shape and its words, from the left of `rect` or in its middle. Never the colour
/// alone. Nothing is drawn when it isn't known.
#[allow(clippy::too_many_arguments)]
pub(super) fn reach_mark(
    scene: &mut Scene,
    text: &mut dyn TextMeasure,
    theme: &Theme,
    key: &str,
    rect: Rect,
    scroller: Option<usize>,
    size: f32,
    reach: Reach,
    centred: bool,
) {
    let Some(words) = reach.words() else { return };
    let ink = if reach == Reach::Offline { theme.danger } else { theme.text_secondary };
    let style = TextStyle::new(size * 0.8, ink).bold();
    let (side, gap) = (size * 0.85, size * 0.35);
    let wide = text.measure(words, &style, 10_000.0).width.min(rect.w - side - gap) + 2.0;
    let x = if centred { rect.x + (rect.w - side - gap - wide) / 2.0 } else { rect.x };
    let icon = Rect::new(x, rect.y + (rect.h - side) / 2.0, side, side);
    scene.push(&format!("{key}/icon"), icon, scroller, Paint::Icon { name: reach_icon(reach).into(), color: ink });
    let place = Rect::new(x + side + gap, rect.y, wide, rect.h);
    let node = scene.push(key, place, scroller, Paint::Text { text: words.into(), style });
    node.access = Some(Access::new(Role::Text, words));
}

/// Stops waiting for a server that is looked for from away.
pub const AWAY_STOP: &str = "app/away/stop";
/// Looks for it from away once more.
pub const AWAY_AGAIN: &str = "app/away/again";

/// How far looking for a server from away got. Set in one place: `Client::way`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The server is being looked for.
    Finding,
    /// A connection is being made to it.
    Direct,
    Connected {
        relayed: bool,
    },
}

/// What the screen shows while a server is looked for from away.
pub struct FromAway<'a> {
    pub brand: &'a Face,
    pub way: Way,
    /// The plain reason it failed, when it did.
    pub failed: Option<&'a str>,
}

/// The steps of looking for a server from away, and why it failed with the ways on.
pub fn from_away(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &FromAway<'_>) -> Scene {
    let mut form = form(viewport, theme, text, "Reaching from away", 28.0);
    mark(&mut form, theme, view.brand);
    // It is short: two columns only where there isn't the height for one.
    let two = if viewport.size.1 < form.size * 34.0 { open(&mut form, viewport) } else { None };
    let connected = matches!(view.way, Way::Connected { .. });
    // The server's name stands right over it.
    let title = match view.failed {
        Some(_) => "No connection",
        None if connected => "Connected",
        None => "Connecting from away",
    };
    heading(&mut form, theme, title);
    let top = form.y;
    if let Some((left, _, each)) = two {
        column_at(&mut form, left, each, top);
    }
    let now = |at: bool, past: bool| match () {
        () if past => Stands::Done,
        () if at && view.failed.is_some() => Stands::Failed,
        () if at => Stands::Now,
        () => Stands::Waiting,
    };
    let relay = match view.way {
        Way::Connected { relayed: true } => Stands::Done,
        Way::Connected { relayed: false } => Stands::Skipped,
        Way::Finding | Way::Direct => Stands::Waiting,
    };
    let list = [
        ("Finding the server", now(view.way == Way::Finding, view.way != Way::Finding)),
        ("Trying a direct connection", now(view.way == Way::Direct, connected)),
        ("Using a relay", relay),
        ("Connected", now(false, connected)),
    ];
    let list = list.into_iter().map(|(words, stands)| (words.to_owned(), stands)).collect();
    step_rows(&mut form, theme, list, None);
    let low = form.y;
    if let Some((_, second, each)) = two {
        column_at(&mut form, second, each, top);
    }
    let words = view.failed.unwrap_or(match view.way {
        Way::Connected { relayed: true } => "A relay passes everything on. It can't read any of it.",
        Way::Connected { relayed: false } => "This device talks straight to the server.",
        Way::Finding | Way::Direct => "The server isn't on this network.",
    });
    paragraph(&mut form, theme, "body", words);
    form.y += form.size * 0.4;
    let mut list = Vec::new();
    if view.failed.is_some() {
        list.push((AWAY_AGAIN, "Try again", true, true));
        list.push((AWAY_STOP, "Go on without it", false, true));
    } else {
        list.push((AWAY_STOP, "Cancel", false, true));
    }
    buttons(&mut form, theme, &list);
    form.y = form.y.max(low);
    form.scene.default_focus = list.first().map(|(key, ..)| NodeId::of(key));
    middle(&mut form.scene, viewport, 1);
    form.scene
}

/// What the screen that asks whether a server is the one to trust shows.
pub struct Trust<'a> {
    pub brand: &'a Face,
    pub server: &'a str,
    pub fingerprint: &'a str,
    /// The fingerprint it had before, when this is another one. Empty when that isn't known.
    pub was: Option<&'a str>,
    /// This device has a sign-in for the server at this address, which hasn't been sent.
    pub resuming: bool,
    pub busy: bool,
}

/// The server's fingerprint, to compare by eye: the first time, or when it isn't the one remembered.
pub fn trust(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Trust<'_>) -> Scene {
    let mut form = form(viewport, theme, text, "Trust", 28.0);
    let size = form.size;
    mark(&mut form, theme, view.brand);
    let changed = view.was.is_some();
    let title = if changed { "This isn't the server you used before" } else { "Is this your server?" };
    heading(&mut form, theme, title);
    let host = view.server.split_once("://").map_or(view.server, |(_, rest)| rest);
    let intro = if changed {
        format!(
            "Something at {host} answers with another identity than the server remembered there. It may be your server after a reinstall, or a look-alike. Nothing was sent to it."
        )
    } else if view.resuming {
        format!(
            "This device signed in to {host} before, but has no fingerprint of it to check. Compare this one with the one your server shows (under Sign in a TV, or in its settings). Nothing was sent to it yet."
        )
    } else {
        format!(
            "First time connecting to {host}. Check this matches your server's fingerprint (Sign in a TV, or its settings). Nothing is sent yet."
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
    if let Some(was) = view.was.filter(|was| !was.is_empty()) {
        let style = TextStyle::new(size * 0.9, theme.text_secondary).centered().lines(2);
        form.line("was", &format!("It was {was}"), style, Role::Text);
        form.y += size * 0.9;
    }
    let (yes, back) =
        if changed { ("This is my server, trust it", "Don't connect") } else { ("Trust this server", "Don't connect") };
    // The refusing button is the filled one and has focus: trusting is always the deliberate choice.
    let mut list =
        vec![(TRUST, if view.busy { "Working…" } else { yes }, false, !view.busy), (CANCEL, back, true, true)];
    if changed {
        list.push((FORGET, "Remove this server from this device", false, !view.busy));
    }
    buttons(&mut form, theme, &list);
    form.scene.default_focus = Some(NodeId::of(CANCEL));
    middle(&mut form.scene, viewport, 1);
    form.scene
}

/// What the screen where a code is typed shows.
pub struct Enter<'a> {
    pub brand: &'a Face,
    /// The fingerprint the server was trusted with.
    pub fingerprint: Option<&'a str>,
    pub boxes: &'a [Option<char>],
    pub spoken: &'a str,
    /// How far to the side a wrong code has shaken them, in parts of a box.
    pub aside: f32,
    /// Whether the caret is there just now.
    pub caret: bool,
    pub problem: Option<&'a str>,
    /// The servers are being asked about the code.
    pub busy: bool,
}

/// Boxes for the code and a pad of its letters and digits under them, for a remote with no keyboard.
pub fn enter(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Enter<'_>) -> Scene {
    let mut form = form(viewport, theme, text, "Enter", 26.0);
    let size = form.size;
    form.y = start(viewport, size, 0.04);
    mark(&mut form, theme, view.brand);
    if let Some(print) = view.fingerprint {
        form.y -= size * 0.8;
        let style = TextStyle::new(size * 0.8, theme.text_secondary).centered();
        form.line("print", &format!("Fingerprint {print}"), style, Role::Text);
        form.y += size * 0.8;
    }
    let two = open(&mut form, viewport);
    heading(&mut form, theme, "Enter the code");
    let top = form.y;
    if let Some((left, _, each)) = two {
        column_at(&mut form, left, each, top);
    }
    let intro = "On a device that's signed in, open Settings, Connect a device, and make a code. Every server this device knows or finds on the network is asked whether it made it.";
    paragraph(&mut form, theme, "intro", intro);
    let row = Boxes {
        key: BOXES,
        label: "Code",
        filled: view.boxes,
        spoken: view.spoken,
        group: LENGTH / 2,
        aside: view.aside,
        caret: view.caret && !view.busy,
    };
    boxes(&mut form, theme, &row);
    if view.busy {
        let style = TextStyle::new(size, theme.text_secondary).centered().lines(2);
        form.line("asking", "Asking your servers about this code…", style, Role::Status);
        form.y += size * 0.8;
    }
    problem(&mut form, theme, view.problem);
    // Side by side, the other ways stay under the boxes and the pad stands beside them.
    let mut low = 0.0;
    let mut first = top;
    if two.is_some() {
        first = form.y;
    }
    if let Some((_, second, each)) = two {
        column_at(&mut form, second, each, top);
    }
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
    if let Some((left, _, each)) = two {
        low = form.y;
        column_at(&mut form, left, each, first);
    }
    let mut list = Vec::new();
    if crate::connect::camera::worth_offering(viewport.tv) {
        list.push((SCAN, "Scan a QR code instead", false, !view.busy));
    }
    if witty_shell::system::can_copy() {
        list.push((PASTE, "Paste a code or link", false, !view.busy));
    }
    list.push((super::pairing::PASSWORD, "Use a password instead", false, true));
    list.push((CANCEL, "Cancel", false, true));
    buttons(&mut form, theme, &list);
    form.y = form.y.max(low);
    form.scene.default_focus = Some(NodeId::of(pad_names()[0]));
    middle(&mut form.scene, viewport, 1);
    form.scene
}

/// Which step approving another device is at.
pub enum Approving<'a> {
    /// The code to find is typed or scanned.
    Code { value: &'a str },
    /// Who a code to type on another device is for, when there is more than one to choose from.
    Whose,
    /// A device that shows that code: to approve or refuse.
    /// `pin` is what was typed of the PIN it shows, when approving takes that.
    Found { device: &'a str, platform: &'a str, address: &'a str, pin: Option<&'a str> },
    /// The server wants the password again first, and a code for an account that has them.
    Confirm { password: &'a str, secrecy: Secrecy, code: Option<&'a str> },
    /// A code was made, to type on the other device: how long it works, and which device used it or that none did in time.
    Made { code: &'a str, minutes: u64, used_by: Option<&'a str>, over: bool },
    /// It was done.
    Done { approved: bool, device: &'a str },
}

pub struct Approve<'a> {
    pub step: Approving<'a>,
    /// Who the device can be signed in as, in words, and which of them is chosen. One, or none, is no choice.
    pub whom: &'a [String],
    pub chosen: usize,
    pub problem: Option<&'a str>,
    pub busy: bool,
}

impl Approve<'_> {
    /// Who the device is signed in as, in the middle of a sentence.
    fn who(&self) -> &str {
        match self.whom.get(self.chosen) {
            Some(name) if self.chosen > 0 => name,
            _ => "you",
        }
    }
}

fn who_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, APPROVE_WHO, MOST_ROWS)
}

/// Who the other device is signed in as: one of several, when there are several.
fn whom(form: &mut Form<'_>, theme: &Theme, view: &Approve<'_>) {
    if view.whom.len() < 2 {
        return;
    }
    let size = form.size;
    let label = "Sign it in as";
    let row_h = size * 2.8;
    let high = size * 1.6 + view.whom.len().min(MOST_ROWS) as f32 * (row_h + size * 0.4);
    let group = Rect::new(form.x, form.y, form.width, high);
    form.scene.push("whom", group, None, Paint::None).access = Some(Access::new(Role::RadioGroup, label));
    let style = TextStyle::new(size * 0.85, theme.text_secondary);
    let line = Rect::new(form.x, form.y, form.width, size * 1.2);
    form.scene.push("whom/label", line, None, Paint::Text { text: label.into(), style });
    form.y += size * 1.6;
    for (at, name) in view.whom.iter().enumerate().take(MOST_ROWS) {
        let (key, chosen) = (who_names()[at], at == view.chosen);
        let rect = Rect::new(form.x, form.y, form.width, row_h);
        let focus = form.focus();
        let border = if chosen { (2.0, theme.accent) } else { (1.0, theme.border) };
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: 10.0, border: Some(border) };
        let node = form.scene.push(key, rect, None, paint);
        node.focus = focus;
        node.action = (!view.busy).then_some(Action::App(key));
        let access = Access::new(Role::Radio, name.as_str()).checked(chosen).at(at + 1, view.whom.len());
        node.access = Some(access.inside(NodeId::of("whom")).disabled(view.busy));
        // A ring, with a dot in it when it is the one: never the colour alone.
        let side = size * 1.1;
        let ring = Rect::new(rect.x + size * 0.8, rect.y + (row_h - side) / 2.0, side, side);
        let ink = if chosen { theme.accent } else { theme.text_secondary };
        let paint = Paint::Box { fill: Fill::Solid(Rgba([0; 4])), radius: side / 2.0, border: Some((2.0, ink)) };
        form.scene.push(&format!("{key}/ring"), ring, None, paint);
        if chosen {
            let dot = Rect::new(ring.x + side * 0.27, ring.y + side * 0.27, side * 0.46, side * 0.46);
            let paint = Paint::Box { fill: Fill::Solid(ink), radius: dot.w / 2.0, border: None };
            form.scene.push(&format!("{key}/dot"), dot, None, paint);
        }
        let words = Rect::new(ring.right() + size * 0.8, rect.y + size * 0.75, rect.w - side - size * 2.4, size * 1.3);
        let paint = Paint::Text { text: name.clone(), style: TextStyle::new(size, theme.text) };
        form.scene.push(&format!("{key}/name"), words, None, paint);
        form.y += row_h + size * 0.4;
    }
    form.y += size * 0.8;
}

/// What can be done with one server of the list, opened from its card.
pub fn one_server(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    (name, host): (&str, &str),
    (several, old): (bool, &[(u64, usize)]),
) -> Scene {
    let mut form = form(viewport, theme, text, "One server", 28.0);
    heading(&mut form, theme, name);
    if host != name {
        paragraph(&mut form, theme, "host", host);
    }
    let older: Vec<String> =
        old.iter().map(|(days, count)| format!("Remove {count} not reached for {days} days")).collect();
    let mut list = vec![
        (ONE_CONNECT, "Connect", true, true),
        (ONE_EDIT, "Rename", false, true),
        (ONE_REMOVE, "Remove", false, true),
    ];
    if several {
        list.push((super::REMOVE_ALL, "Remove all servers", false, true));
    }
    list.extend(
        older.iter().enumerate().map(|(at, words)| (super::remove_old_names()[at], words.as_str(), false, true)),
    );
    list.push((CANCEL, "Cancel", false, true));
    for (key, words, main, works) in list {
        // What takes servers away says so by its colour as well.
        let takes = key != ONE_CONNECT && key != ONE_EDIT && key != CANCEL;
        let (fill, ink) = if main { (theme.accent, theme.on_accent) } else { (theme.card, theme.text) };
        form.button(key, words, (fill, if takes { theme.danger } else { ink }), works);
    }
    form.scene.default_focus = Some(NodeId::of(ONE_CONNECT));
    form.scene
}

/// What the form that changes a server shows.
pub struct Edit<'a> {
    pub name: &'a str,
    pub address: &'a str,
    pub problem: Option<&'a str>,
    pub busy: bool,
}

/// Another name or address for a server of the list.
pub fn edit(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Edit<'_>) -> Scene {
    let fields = [
        Field { key: EDIT_NAME, label: "Name on this device", value: view.name, secrecy: Secrecy::Open },
        Field { key: EDIT_ADDRESS, label: "Server address", value: view.address, secrecy: Secrecy::Open },
    ];
    let words = if view.busy { "Checking the address…" } else { "Save" };
    let page = Entry {
        scene: "Change a server",
        title: "Change this server",
        intro: Some("Your sign-in goes along to another address only when the same server answers there."),
        fields: &fields,
        problem: view.problem,
        buttons: &[(EDIT_SAVE, words, true, !view.busy), (CANCEL, "Cancel", false, true)],
    };
    entry(viewport, theme, text, &page)
}

/// Asks before servers go off the list: all of them, or those not reached for so many days. Focus starts on the answer
/// that keeps them.
pub fn remove_all(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    names: &[String],
    days: Option<u64>,
) -> Scene {
    let mut form = form(viewport, theme, text, "Remove all servers", 28.0);
    let title = match names.len() {
        1 if days.is_some() => format!("Remove the server not reached for {} days?", days.unwrap_or_default()),
        count if days.is_some() => {
            format!("Remove the {count} servers not reached for {} days?", days.unwrap_or_default())
        }
        1 => format!("Remove {}?", names[0]),
        count => format!("Remove all {count} servers?"),
    };
    heading(&mut form, theme, &title);
    let size = form.size;
    form.line("names", &names.join("\n"), TextStyle::new(size, theme.text).centered().lines(10), Role::Text);
    form.y += size * 0.9;
    let words = "This device is signed out of them, and what it downloaded from them is deleted. Nothing on the servers themselves is touched. You can undo it just afterwards.";
    paragraph(&mut form, theme, "what", words);
    buttons(&mut form, theme, &[(CANCEL, if names.len() == 1 { "Keep it" } else { "Keep them" }, true, true)]);
    let words = if names.len() == 1 { "Remove" } else { "Remove all" };
    form.button(REMOVE_ALL_YES, words, (theme.danger, super::WHITE), true);
    form.scene.default_focus = Some(NodeId::of(CANCEL));
    form.scene
}

/// What to do about a password nobody remembers. The server has no way to set a new one without someone who may.
pub fn forgotten(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure) -> Scene {
    let mut form = form(viewport, theme, text, "Forgotten password", 30.0);
    glow(&mut form.scene, theme);
    let size = form.size;
    let two = open(&mut form, viewport);
    let (x, width) = (form.x, form.width);
    heading(&mut form, theme, "Forgotten your password?");
    let top = form.y;
    let section = |form: &mut Form<'_>, key: &str, words: &str| {
        let style = TextStyle::new(form.size * 1.1, theme.text).bold().centered().lines(2);
        form.line(key, words, style, Role::Heading);
        form.y += form.size * 0.6;
    };
    if let Some((left, _, each)) = two {
        column_at(&mut form, left, each, top);
    }
    section(&mut form, "asking", "Ask for a new one");
    paragraph(
        &mut form,
        theme,
        "ask",
        "Ask whoever runs the server. An administrator can give you a new password: they open the server in a browser, then Settings, then Profiles, and choose your profile.",
    );
    paragraph(&mut form, theme, "kids", "For a kids' or guest profile, the adult who looks after it can do the same.");
    let low = form.y;
    if let Some((_, second, each)) = two {
        column_at(&mut form, second, each, top);
    }
    section(&mut form, "running", "If you run the server");
    paragraph(
        &mut form,
        theme,
        "only",
        "If you are the only administrator, go to the computer the server runs on and run:",
    );
    let command = "wittymediaserver reset-password <your name>";
    form.line("command", command, TextStyle::new(size, theme.text).bold().centered().lines(3), Role::Text);
    form.y += size * 0.9;
    let y = form.y.max(low) + size * 0.6;
    let each = width.min(size * 30.0);
    column_at(&mut form, x + (width - each) / 2.0, each, y);
    paragraph(
        &mut form,
        theme,
        "code",
        "Still signed in on another device? There you can sign this one in with a code, with no password.",
    );
    buttons(&mut form, theme, &[(CANCEL, "Back", true, true)]);
    form.scene.default_focus = Some(NodeId::of(CANCEL));
    middle(&mut form.scene, viewport, 1);
    form.scene
}

/// Makes a screen that is taller than the window scroll, and keeps it where it was scrolled to while it is the same one.
pub fn fits(viewport: &Viewport, before: Option<&Scene>, mut scene: Scene) -> Scene {
    let (width, height) = viewport.size;
    let foot = scene.nodes.iter().map(|node| node.rect.bottom()).fold(0.0, f32::max);
    let room = height - viewport.insets.bottom;
    if !scene.scrollers.is_empty() || foot <= room {
        return scene;
    }
    let margin = base(viewport);
    let before = before.filter(|before| before.id == scene.id);
    let was = before.and_then(|before| before.scrollers.first()).map_or(0.0, |scroller| scroller.offset);
    let content = foot + margin;
    scene.scrollers.push(Scroller {
        id: NodeId::of("fits"),
        parent: None,
        viewport: Rect::new(0.0, 0.0, width, room),
        axis: Axis::Vertical,
        content,
        offset: was.clamp(0.0, content - room),
        margin,
        reversed: false,
        covers: EVERYTHING,
    });
    for node in &mut scene.nodes {
        node.scroller = Some(0);
    }
    // A new screen opens where its focus is.
    if let (None, Some(focus)) = (before, scene.default_focus) {
        scene.reveal(focus);
    }
    scene
}

/// Approving another device's sign-in from this one: the code it shows, who is asking, then yes or no.
pub fn approve(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Approve<'_>) -> Scene {
    match &view.step {
        Approving::Code { value } => {
            let fields = [Field { key: APPROVE_CODE, label: "The code it shows", value, secrecy: Secrecy::Open }];
            let words = if view.busy { "Looking…" } else { "Find the device" };
            let mut buttons = vec![
                (APPROVE_FIND, words, true, !view.busy),
                (APPROVE_MAKE, "Make a code to type on it", false, !view.busy),
                (CANCEL, "Cancel", false, true),
            ];
            let camera = crate::connect::camera::worth_offering(viewport.tv);
            if camera {
                buttons.insert(1, (SCAN, "Scan its QR code", false, !view.busy));
            }
            let page = Entry {
                scene: "Approve",
                title: "Connect a device",
                intro: Some(if camera {
                    "On the device, choose to show a code. Type it here, or scan the QR code it shows."
                } else {
                    "On the device, choose to show a code, and type it here."
                }),
                fields: &fields,
                problem: view.problem,
                buttons: &buttons,
            };
            entry(viewport, theme, text, &page)
        }
        Approving::Confirm { password, secrecy, code } => {
            let mut fields =
                vec![Field { key: APPROVE_PASSWORD, label: "Your password", value: password, secrecy: *secrecy }];
            if let Some(code) = code {
                let label = "Code from your authenticator app, or a recovery code";
                fields.push(Field { key: APPROVE_TWO, label, value: code, secrecy: Secrecy::Open });
            }
            let words = if view.busy { "Checking…" } else { "Continue" };
            let buttons = [(APPROVE_CONFIRM, words, true, !view.busy), (CANCEL, "Back", false, true)];
            let page = Entry {
                scene: "Confirm",
                title: "Is it still you?",
                intro: Some(
                    "The device can do everything you can, for as long as it stays signed in. So the server wants your password again before it lets one in.",
                ),
                fields: &fields,
                problem: view.problem,
                buttons: &buttons,
            };
            entry(viewport, theme, text, &page)
        }
        Approving::Made { used_by: Some(device), .. } => {
            let mut form = form(viewport, theme, text, "Used", 28.0);
            heading(&mut form, theme, &format!("A code signed {device} in"));
            paragraph(
                &mut form,
                theme,
                "how",
                "If that isn't the device you meant, choose Sign out everywhere in Settings.",
            );
            buttons(&mut form, theme, &[(CONTINUE, "Done", true, true)]);
            form.scene.default_focus = Some(NodeId::of(CONTINUE));
            form.scene
        }
        Approving::Made { over: true, .. } => {
            let mut form = form(viewport, theme, text, "Ran out", 28.0);
            heading(&mut form, theme, "The code ran out");
            paragraph(&mut form, theme, "how", "No device used it in ten minutes. Nobody can use it any more.");
            buttons(&mut form, theme, &[(CONTINUE, "Done", true, true)]);
            form.scene.default_focus = Some(NodeId::of(CONTINUE));
            form.scene
        }
        Approving::Made { code, minutes, .. } => {
            let mut form = form(viewport, theme, text, "Made", 28.0);
            let size = form.size;
            heading(&mut form, theme, "Type this on the other device");
            let left = if *minutes == 1 { "less than a minute".to_owned() } else { format!("{minutes} more minutes") };
            let how = format!(
                "On its sign-in screen, choose to enter a code. It works once, for {left}, and signs it in as {}. It ends when you leave this screen.",
                view.who()
            );
            paragraph(&mut form, theme, "how", &how);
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
        Approving::Whose => {
            let page = Entry {
                scene: "Who is the code for?",
                title: "Who is the code for?",
                intro: Some("The other device is signed in as the profile you choose."),
                fields: &[],
                problem: view.problem,
                buttons: &[],
            };
            let mut form = entry_top(viewport, theme, text, &page, None);
            whom(&mut form, theme, view);
            let words = if view.busy { "Working…" } else { "Make the code" };
            let list = [(APPROVE_MAKE, words, true, !view.busy), (CANCEL, "Cancel", false, true)];
            buttons(&mut form, theme, &list);
            form.scene.default_focus = Some(NodeId::of(who_names()[view.chosen.min(MOST_ROWS - 1)]));
            form.scene
        }
        Approving::Found { device, platform, address, pin } => {
            let fields: Vec<Field<'_>> = pin
                .iter()
                .map(|value| Field { key: APPROVE_PIN, label: "The PIN it shows now", value, secrecy: Secrecy::Open })
                .collect();
            let title = format!("Sign in {device}?");
            let mut intro =
                format!("{platform}, asking from {address}. Only approve a device you are looking at right now.");
            // Where there is a choice, it says who.
            if view.whom.len() < 2 {
                intro.push_str(" Approving signs it in as you.");
            }
            let page = Entry {
                scene: "Approve",
                title: &title,
                intro: Some(&intro),
                fields: &fields,
                problem: view.problem,
                buttons: &[],
            };
            let mut form = entry_top(viewport, theme, text, &page, None);
            whom(&mut form, theme, view);
            let words = if view.busy { "Working…" } else { "Sign it in" };
            let list = [(APPROVE_YES, words, true, !view.busy), (APPROVE_NO, "Refuse", false, !view.busy)];
            buttons(&mut form, theme, &list);
            // With nothing to type, nothing is approved by a press too many.
            form.scene.default_focus = Some(NodeId::of(if pin.is_some() { APPROVE_PIN } else { APPROVE_NO }));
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
    /// A code was read, and isn't one to follow.
    pub other: Option<&'a str>,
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
    problem(&mut form, theme, view.other);
    let mut list = vec![(ENTER_CODE, "Type the code instead", false, true)];
    if witty_shell::system::can_copy() {
        list.push((PASTE, "Paste a link", false, true));
    }
    list.push((CANCEL, "Cancel", false, true));
    buttons(&mut form, theme, &list);
    form.scene.default_focus = Some(NodeId::of(ENTER_CODE));
    form.scene
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(stage: Stage, server: &str, failed: bool) -> Vec<Stands> {
        let steps = Steps {
            first: Some("Code read"),
            stage,
            last: "Checking the code",
            server,
            secure: server.starts_with("https"),
            failed,
            turn: None,
        };
        steps.list().into_iter().map(|(_, stands)| stands).collect()
    }

    #[test]
    fn each_step_is_done_going_on_failed_passed_over_or_still_to_come() {
        use Stands::{Done, Failed, Now, Skipped, Waiting};
        assert_eq!(at(Stage::Reaching, "https://a", false), [Done, Now, Waiting, Waiting, Waiting]);
        assert_eq!(at(Stage::Identity, "https://a", false), [Done, Done, Done, Now, Waiting]);
        // Plain http is never called encrypted.
        assert_eq!(at(Stage::Entering, "http://10.0.0.2:1", false), [Done, Done, Skipped, Done, Now]);
        assert_eq!(at(Stage::Reaching, "https://a", true), [Done, Failed, Waiting, Waiting, Waiting]);
        assert_eq!(at(Stage::Identity, "http://10.0.0.2:1", true), [Done, Done, Skipped, Failed, Waiting]);
    }

    struct Even;

    impl TextMeasure for Even {
        fn measure(&mut self, text: &str, style: &TextStyle, max_width: f32) -> witty_scene::TextSize {
            let wide = text.chars().count() as f32 * style.size * 0.55;
            let lines = (wide / max_width.max(1.0)).ceil().clamp(1.0, style.max_lines as f32);
            witty_scene::TextSize { width: wide.min(max_width), height: lines * style.size * 1.25, lines: lines as u32 }
        }
    }

    #[test]
    fn a_device_without_a_network_says_so_and_can_try_again() {
        let trouble = crate::connect::reach::Trouble::Offline;
        let (title, body) = trouble.words("http://10.0.0.2:1");
        let face = Face::new("Den".into(), None, None, &witty_screens::scene::Theme::default());
        let view = Status {
            brand: &face,
            steps: Steps {
                first: None,
                stage: Stage::Reaching,
                last: "Signing in",
                server: "http://10.0.0.2:1",
                secure: false,
                failed: true,
                turn: None,
            },
            what: What::Trouble(self::Trouble {
                no_steps: false,
                title,
                body: &body,
                code: None,
                browser: false,
                again: Some("Try again"),
                secure: false,
                by_itself: true,
                busy: false,
                can_show_logs: false,
            }),
            copy: None,
        };
        for (size, tv) in [((390.0, 844.0), false), ((1440.0, 900.0), false), ((1920.0, 1080.0), true)] {
            let comfort = witty_shell::Comfort::USUAL;
            let viewport = Viewport { size, scale: 1.0, insets: witty_scene::Insets::default(), tv, comfort };
            let scene = status(&viewport, &Theme::default(), &mut Even, &view);
            let said =
                |words: &str| scene.nodes.iter().filter_map(|n| n.access.as_ref()).any(|a| a.label.contains(words));
            assert!(said("offline") && said("failed"));
            let again = scene.node(NodeId::of(RETRY)).expect("a way to try again");
            assert!(again.focus.is_some() && again.action.is_some());
        }
    }
}
