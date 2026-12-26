//! The app's own screens, as scenes. Server-driven pages aren't here: the server sends those.

use std::sync::OnceLock;

use witty_client_api::types::PersonalFor;
use witty_scene::{
    Access, Action, Align, Axis, EVERYTHING, Enter, Fill, Focus, Keyboard, NodeId, Paint, Pulse, Range, Rect, Rgba, Role, Scene, Scroller,
    TextMeasure, TextSize, TextStyle, Theme,
};
use witty_shell::{Comfort, Viewport};

use crate::people::avatar::Avatar;
use crate::customise::{Customise, Density, Line, Size};
use crate::words::said;

pub mod language;
pub mod livetv;
pub mod playing;
mod video;
mod player_bar;
mod player_headset;
pub mod cast;
pub(crate) use video::marks;
pub use playing::{
    VOLUME, VOLUME_STEPS, FIND, FRAME_BACK, FRAME_ON, FULL, HUSH, OFFERED, OPEN_AUDIO, OPEN_INFO, OPEN_KEYS, OPEN_QUALITY, OPEN_SCENES, OPEN_SPEED, OPEN_SUBTITLES,
    AIRPLAY, PAD_CARD, PAD_CORNERS, PAD_NUMBERS, PREPARING, ROTATE, SMALL, Stopped, TRY_AGAIN, WATCH_AGAIN, KEEP_WATCHING, SAID, STOP_HERE, is_seek, pad_command, seek_part,
};
pub use video::{Aim, MINI, Mini, PARTY_OPEN, PLAY_ON, REMOTE_CLOSE, REMOTE_OPEN, SKIP, SKIP_UNDO, View, mini, remote_key};
pub mod codes;
pub mod equalizer;
pub mod player_menus;
pub mod face;
pub mod games;
pub mod music;
pub mod notices;
pub mod sleeve;
pub mod pairing;
pub mod reaching;
pub mod search;
pub mod skip_mark;
mod start;
pub mod television;
pub mod trouble;
pub mod sure;
pub mod todo_line;
pub mod player_sheet;
pub mod visualizer;

pub const CONNECT: &str = "connect";
pub const PLAY_PAUSE: &str = "play-pause";
pub const REWIND: &str = "rewind";
pub const FORWARD: &str = "forward";
/// Opens the sheet of audio, subtitles and speed, and closes it.
pub const SETTINGS: &str = "settings";
pub const CLOSE: &str = "settings/close";
/// The sheet itself: pressing it does nothing, so that only what's outside it closes it.
pub const SHEET: &str = "settings/sheet";
/// The seek bar's parts, and the sheet's rows, are named by a prefix and a number.
pub const SEEK: &str = "seek/";
pub const CHOOSE: &str = "choose/";
/// Where on the bar a press lands, as a count of hundredths.
pub const SEEK_PARTS: usize = 100;
/// The most rows a sheet's list has.
pub const MOST_ROWS: usize = 64;
/// Signs in with a code, with nothing to type but the address.
pub const PAIR: &str = "pair";
pub const CANCEL: &str = "cancel";
/// Signs in with the code that was typed.
pub const VERIFY: &str = "verify";
pub const CODE: &str = "code";
/// Asks for a page again.
pub const RETRY: &str = "retry";
/// The yes of a question a command asks before it is sent. Its no is Back.
pub const COMMAND_YES: &str = "command/yes";
/// A profile in "Who's watching?": the name and its number, as with a sheet's rows.
pub const PROFILE: &str = "profile/";
/// How "Who's watching?" shows the profiles. The person's own choice, kept on the device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WhoView {
    /// Small pictures, as many on the screen as there is room for.
    #[default]
    Grid,
    /// Large pictures, a few to a row.
    Large,
    /// One under the other, each with its whole name.
    List,
}

impl WhoView {
    pub const ALL: [Self; 3] = [Self::Grid, Self::Large, Self::List];

    /// The name of the button that chooses it.
    pub const fn button(self) -> &'static str {
        match self {
            Self::Grid => "who-view/grid",
            Self::Large => "who-view/large",
            Self::List => "who-view/list",
        }
    }

    pub const fn word(self) -> &'static str {
        match self {
            Self::Grid => "Grid",
            Self::Large => "Large",
            Self::List => "List",
        }
    }

    /// The view a button chooses, or a kept word names.
    pub fn of(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|view| view.button() == name || view.word() == name)
    }
}

/// Signs in as someone who isn't listed, by name and password.
pub const OTHER: &str = "other";
/// Signs this device out, from the list of profiles.
pub const SIGN_OUT: &str = "sign-out";
/// Shows what is typed in the password or PIN field, and hides it again.
pub const SHOW_SECRET: &str = "show-secret";
/// Opens the list of servers to choose from.
pub const CHANGE_SERVER: &str = "change-server";
/// In that list: a server used before, one found on the network, the button to remove one, and the rest.
pub const SAVED: &str = "server/";
pub const FOUND: &str = "found/";
pub const MORE_OF: &str = "server-more/";
pub const REMOVE_OLD: &str = "remove-old/";
/// Takes every server off the list, with a way back for a few seconds.
pub const REMOVE_ALL: &str = "remove-all";
/// The way back over the list, after servers were taken off it.
pub const UNDO_REMOVE: &str = "undo-remove";
pub const SAVED_FIRST: &str = "saved-first";
/// The most servers the list has room for: those used before, and those found.
pub const MOST_SERVERS: usize = 40;
/// Goes on with the password or PIN that was typed.
pub const ENTER: &str = "enter";
const FIELDS: &str = "connect-fields";
/// `legalConnect` in shared/data/strings.en.json, the same on every client.
const LEGAL: &str = "This app connects to a server its owner runs. What's on that server is theirs, not the WittyMediaServer project's: the project, its contributors and affiliates don't provide, host, endorse or check it.";
/// The buttons of the queue: back an entry, on an entry, and the pill that opens the Up next tab.
pub const PREVIOUS: &str = "previous";
pub const NEXT: &str = "next";
pub const UP_NEXT: &str = "up-next";
/// The card that counts down to what plays next: go now, or stay.
pub const NEXT_NOW: &str = "next-up/now";
pub const NEXT_CANCEL: &str = "next-up/cancel";
/// The Up next tab: Shuffle and Repeat, and each entry's buttons, named by a prefix and the entry's place.
pub const SHUFFLE: &str = "queue/shuffle";
pub const REPEAT: &str = "queue/repeat";
pub const QUEUE_PLAY: &str = "queue/play/";
pub const QUEUE_UP: &str = "queue/up/";
pub const QUEUE_DOWN: &str = "queue/down/";
pub const QUEUE_REMOVE: &str = "queue/remove/";
/// The most entries the Up next tab draws.
pub const MOST_ENTRIES: usize = 400;
/// The bar over a page: what plays, or what another device plays.
pub const BAR_PREVIOUS: &str = "bar/previous";
pub const BAR_PLAY_PAUSE: &str = "bar/play-pause";
pub const BAR_NEXT: &str = "bar/next";
pub const BAR_OPEN: &str = "bar/open";
pub const BAR_STOP: &str = "bar/stop";
/// Folds the music bar to a round button, and opens it again.
pub const PAGE_BACK: &str = "page/back";
pub const BAR_SHUFFLE: &str = "bar/shuffle";
pub const BAR_REPEAT: &str = "bar/repeat";
pub const BAR_LIKE: &str = "bar/like";
pub const BAR_QUEUE: &str = "bar/queue";
pub const BAR_MORE: &str = "bar/more";
pub const BAR_LYRICS: &str = "bar/lyrics";
pub const BAR_COLLAPSE: &str = "bar/collapse";
pub const BAR_EXPAND: &str = "bar/expand";
pub const BAR_CONTINUE: &str = "bar/continue";
pub const BAR_DISMISS: &str = "bar/dismiss";
pub const BAR_QUIETER: &str = "bar/quieter";
pub const BAR_LOUDER: &str = "bar/louder";

/// One line of the sign-in form.
pub struct Field<'a> {
    pub key: &'static str,
    pub label: &'static str,
    pub value: &'a str,
    pub secrecy: Secrecy,
}

/// Whether what a field holds is on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Secrecy {
    Open,
    /// Drawn as dots, and a screen reader says only how many. A button beside it shows it.
    Hidden,
    /// A secret that the person chose to see, with the button to hide it again.
    Shown,
}

struct Form<'a> {
    scene: Scene,
    text: &'a mut dyn TextMeasure,
    x: f32,
    width: f32,
    y: f32,
    order: u32,
    size: f32,
    /// How round its buttons are, as the theme and the distance to the screen have them.
    corner: f32,
}

impl Form<'_> {
    fn line(&mut self, key: &str, words: &str, style: TextStyle, role: Role) {
        let height = self.text.measure(words, &style, self.width).height;
        let rect = Rect::new(self.x, self.y, self.width, height);
        let paint = Paint::Text { text: words.to_owned(), style };
        self.scene.push(key, rect, None, paint).access = Some(Access::new(role, words));
        self.y += height;
    }

    fn button(&mut self, key: &'static str, words: &str, colours: (Rgba, Rgba), works: bool) {
        let focus = self.focus();
        self.button_in(key, words, colours, works, (self.x, self.width), focus);
        self.y += self.size * 3.6;
    }

    fn button_in(
        &mut self,
        key: &'static str,
        words: &str,
        (fill, ink): (Rgba, Rgba),
        works: bool,
        (x, width): (f32, f32),
        focus: Option<Focus>,
    ) {
        let size = self.size;
        let rect = Rect::new(x, self.y, width, size * 2.8);
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: self.corner.min(rect.h / 2.0), border: None };
        let node = self.scene.push(key, rect, None, paint);
        node.focus = focus;
        node.action = works.then_some(Action::App(key));
        node.access = Some(Access::new(Role::Button, words));
        let style = TextStyle::new(size, ink).bold().centered();
        let inside = Rect::new(x, rect.y + size * 0.75, width, size * 1.3);
        self.scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: words.into(), style });
    }

    fn focus(&mut self) -> Option<Focus> {
        self.order += 1;
        Some(Focus { order: self.order, group: None })
    }
}

/// The size of the text of a television's pages, 1080 points high.
const TV_TEXT: f32 = 29.0;

/// The body text of the app's own screens: 16 points on a phone or a tablet, and growing with a computer's window up
/// to 24. It goes by the narrower of the window's two sides for their length, so a tall phone or a tablet held upright
/// has no bigger text than the same one turned, and an ultrawide one none bigger than its height holds.
pub(crate) fn base(viewport: &Viewport) -> f32 {
    // Across a room it is the body text every television page has, and nothing to press is under 66 points high.
    if viewport.tv {
        return TV_TEXT * viewport.comfort.text_scale;
    }
    let (wide, high) = viewport.size;
    // 18 in a window of 1440 by 900, 21.6 at 1920 by 1080.
    let least = if gazed(viewport) { 17.0 } else { 16.0 };
    (wide / 80.0).min(high / 50.0).clamp(least, 24.0) * viewport.comfort.text_scale
}

/// The size of the text of the signing-in screens: [`base`]. A television is the same height in points whatever its
/// pixels, and a window's size already follows its own.
pub(crate) fn signing_size(viewport: &Viewport) -> f32 {
    base(viewport)
}

/// The window as a page is laid out in it. A television may cut off its edges, so 5% stays free on each side, unless the
/// system asks for more.
pub(crate) fn safe(viewport: &Viewport) -> Viewport {
    let mut safe = *viewport;
    if safe.tv {
        let (side, end) = (safe.size.0 * 0.05, safe.size.1 * 0.05);
        let insets = &mut safe.insets;
        (insets.left, insets.right) = (insets.left.max(side), insets.right.max(side));
        (insets.top, insets.bottom) = (insets.top.max(end), insets.bottom.max(end));
    }
    safe
}

/// The text of what lies over a picture. Across a room it is no smaller than 28 on a screen 1080 high.
pub(crate) fn watched(viewport: &Viewport) -> f32 {
    base(viewport) * if viewport.tv { 1.16 } else { 1.0 }
}

/// [`safe`] for what keeps a margin of its own (`by`) from the sides: on a television that margin is part of the 5%, so
/// that it ends where the bar does.
fn beside(viewport: &Viewport, by: f32) -> Viewport {
    let mut at = safe(viewport);
    if at.tv {
        at.insets.left = (at.insets.left - by).max(0.0);
        at.insets.right = (at.insets.right - by).max(0.0);
    }
    at
}

/// What a server's page keeps free. A television's sides are 5% here, as on the app's own screens: the page's own margin
/// is a little less. Above and below, the page and its line of keys keep their own.
pub(crate) fn page_insets(viewport: &Viewport) -> witty_scene::Insets {
    let (safe, mut insets) = (safe(viewport).insets, viewport.insets);
    (insets.left, insets.right) = (safe.left, safe.right);
    insets
}

/// The part of a very wide window that what is read and pressed keeps to, in its middle: as wide as a 16:9 picture of the
/// window's height. Only the picture itself and its shades go on to the edges.
pub(crate) fn stage(viewport: &Viewport) -> Viewport {
    let mut stage = *viewport;
    let free = stage.size.0 - stage.insets.left - stage.insets.right;
    let spare = (free - (stage.size.1 * 16.0 / 9.0).max(1600.0)).max(0.0) / 2.0;
    stage.insets.left += spare;
    stage.insets.right += spare;
    stage
}

/// What a button that isn't the main one is filled with on a card: a step from the card toward its words, so that it is
/// seen as a button in every theme.
pub(crate) fn raised(theme: &Theme) -> Rgba {
    let (Rgba(card), Rgba(text)) = (theme.card, theme.text);
    let mix = |at: usize| (f32::from(card[at]) * 0.87 + f32::from(text[at]) * 0.13).round() as u8;
    Rgba([mix(0), mix(1), mix(2), 255])
}

/// Darkens the whole picture under a card that asks something.
pub(crate) fn dimmed(scene: &mut Scene, viewport: &Viewport, key: &str) {
    let everything = Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
    scene.push(key, everything, None, Paint::Box { fill: Fill::Solid(black(140)), radius: 0.0, border: None });
}

/// About how wide words are, for places where nothing can be measured.
pub(crate) fn about_wide(words: &str, points: f32) -> f32 {
    words.chars().count() as f32 * points * 0.56
}

/// Left edge and width of a column in the middle of what the system leaves free.
pub(crate) fn column(viewport: &Viewport, widest: f32) -> (f32, f32) {
    let free = viewport.size.0 - viewport.insets.left - viewport.insets.right;
    let width = (free - 48.0).min(widest);
    (viewport.insets.left + (free - width) / 2.0, width)
}

/// Where two columns of an app screen go: their left edges and how wide each is. None where the window is too narrow
/// for two, as on the start page.
pub(crate) fn split(viewport: &Viewport, size: f32) -> Option<(f32, f32, f32)> {
    let free = viewport.size.0 - viewport.insets.left - viewport.insets.right;
    let gutter = size * 2.0;
    let each = (free - size * 2.5 - gutter) / 2.0;
    if each < size * 22.0 {
        return None;
    }
    let each = each.min(size * if viewport.tv { 30.0 } else { 27.0 });
    let left = viewport.insets.left + (free - each * 2.0 - gutter) / 2.0;
    Some((left, left + each + gutter, each))
}

/// Moves what a screen holds down to the middle of the window, where there is room over. `under` nodes at the start,
/// the light behind it, stay where they are. For screens with nothing to type in, which an on-screen keyboard would
/// cover.
fn middle(scene: &mut Scene, viewport: &Viewport, under: usize) {
    let nodes = &mut scene.nodes[under..];
    let top = nodes.iter().map(|node| node.rect.y).fold(f32::MAX, f32::min);
    let foot = nodes.iter().map(|node| node.rect.bottom()).fold(0.0, f32::max);
    let room = viewport.size.1 - viewport.insets.bottom - viewport.insets.top;
    let down = viewport.insets.top + (room - (foot - top)) / 2.0 - top;
    if down > 0.0 {
        for node in nodes {
            node.rect.y += down;
        }
    }
}

/// Where a signing-in screen is taller than the window, it scrolls. What is painted across the whole width from the very
/// top (the glow behind it) stays where it is. A screen with something that scrolls already is left alone.
pub fn scrolls(scene: &mut Scene, viewport: &Viewport, scrolled: Option<f32>) {
    if !scene.scrollers.is_empty() {
        return;
    }
    let (width, height) = viewport.size;
    let page = Rect::new(0.0, viewport.insets.top, width, height - viewport.insets.top - viewport.insets.bottom);
    let stays = |rect: &Rect| rect.y <= 0.0 && rect.w >= width;
    // Room for the ring round the last one, and air under it.
    let foot =
        scene.nodes.iter().filter(|node| !stays(&node.rect)).map(|node| node.rect.bottom()).fold(0.0, f32::max) + 16.0;
    let content = foot - page.y;
    if foot <= page.bottom() + 1.0 {
        return;
    }
    scene.scrollers.push(Scroller {
        id: NodeId::of("page"),
        parent: None,
        viewport: page,
        axis: Axis::Vertical,
        content,
        offset: scrolled.unwrap_or(0.0).clamp(0.0, content - page.h),
        margin: 16.0,
        reversed: false,
        covers: EVERYTHING,
    });
    for node in scene.nodes.iter_mut().filter(|node| !stays(&node.rect)) {
        node.rect.y -= page.y;
        node.scroller = Some(0);
    }
}

/// A column of labelled fields, a problem if there is one, and buttons under them. Each button is its name, its words,
/// whether it is the main one, and whether pressing it does anything.
struct Entry<'a> {
    scene: &'static str,
    title: &'a str,
    intro: Option<&'a str>,
    fields: &'a [Field<'a>],
    problem: Option<&'a str>,
    buttons: &'a [(&'static str, &'a str, bool, bool)],
}

fn entry(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, page: &Entry<'_>) -> Scene {
    let mut form = entry_top(viewport, theme, text, page, None);
    entry_buttons(&mut form, theme, page.buttons);
    form.scene.default_focus = page.fields.first().map(|field| NodeId::of(field.key));
    form.scene
}

/// The buttons under such a page's fields.
fn entry_buttons(form: &mut Form<'_>, theme: &Theme, list: &[(&'static str, &str, bool, bool)]) {
    for &(key, words, main, works) in list {
        let colours = if main { (theme.accent, theme.on_accent) } else { (theme.card, theme.text) };
        form.button(key, words, colours, works);
    }
}

/// Which on-screen keyboard a field asks for. An address is read back from `value`, so it is never a secret one.
fn keyboard_of(field: &Field<'_>) -> Keyboard {
    match field.secrecy {
        _ if field.key.ends_with("address") => Keyboard::Url,
        Secrecy::Open if field.key.ends_with("two") => Keyboard::Number,
        Secrecy::Open => Keyboard::Plain,
        _ if field.key.ends_with("pin") => Keyboard::Pin,
        _ => Keyboard::Password,
    }
}

/// Labelled fields, one under the other in the form's column.
fn field_rows(form: &mut Form<'_>, theme: &Theme, fields: &[Field<'_>]) {
    let size = form.size;
    for field in fields {
        let label = TextStyle::new(size * 0.85, theme.text_secondary);
        let label_height = size * 1.2;
        let rect = Rect::new(form.x, form.y, form.width, label_height);
        form.scene.push(
            &format!("{}/label", field.key),
            rect,
            None,
            Paint::Text { text: said(field.label).into(), style: label },
        );
        // Larger letters are read from further away, where the ring round the field stands further out.
        form.y += label_height + (size - 16.0).max(4.0);

        let hidden = field.secrecy == Secrecy::Hidden;
        let shown = if hidden { "•".repeat(field.value.chars().count()) } else { field.value.to_owned() };
        let toggle = if field.secrecy == Secrecy::Open { 0.0 } else { size * 4.6 };
        let gap = if toggle > 0.0 { size * 0.6 } else { 0.0 };
        let rect = Rect::new(form.x, form.y, form.width - toggle - gap, size * 2.6);
        let mut focus = form.focus();
        if let Some(focus) = focus.as_mut().filter(|_| toggle > 0.0) {
            focus.group = Some(field.key.to_owned());
        }
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: 10.0, border: Some((1.0, theme.text_secondary)) };
        let node = form.scene.push(field.key, rect, None, paint);
        node.focus = focus;
        node.action = Some(Action::App(field.key));
        // A secret field never says what it holds, only how much.
        let spoken = if hidden { format!("{} characters", shown.chars().count()) } else { shown.clone() };
        node.access = Some(Access::new(Role::TextField, said(field.label)).value(spoken).typing(keyboard_of(field), Enter::default()));
        let inside = Rect::new(form.x + size * 0.8, form.y + size * 0.65, rect.w - size * 1.6, size * 1.3);
        let paint = Paint::Text { text: shown, style: TextStyle::new(size, theme.text) };
        form.scene.push(&format!("{}/{FIELDS}", field.key), inside, None, paint);
        if toggle > 0.0 {
            let words = if hidden { "Show" } else { "Hide" };
            // "Show password", "Hide parents' PIN".
            let mut what = said(field.label).to_owned();
            if let Some(first) = what.get_mut(..1) {
                first.make_ascii_lowercase();
            }
            let button = Pill {
                off: false,
                key: SHOW_SECRET,
                words,
                spoken: &format!("{words} {what}"),
                rect: Rect::new(rect.right() + gap, rect.y, toggle, rect.h),
                action: Action::App(SHOW_SECRET),
                fill: theme.card,
                color: theme.text,
                focus: form.focus().map(|focus| Focus { group: Some(field.key.to_owned()), ..focus }),
            };
            pill(&mut form.scene, size, button);
        }
        form.y += rect.h + size;
    }

}

/// The title, the fields and the problem of such a page. What goes under them is for the caller.
fn entry_top<'a>(
    viewport: &Viewport,
    theme: &Theme,
    text: &'a mut dyn TextMeasure,
    page: &Entry<'_>,
    server: Option<face::At<'_>>,
) -> Form<'a> {
    let size = signing_size(viewport);
    let (x, width) = column(viewport, size * 26.0);
    let corner = theme.button_radius(size * 2.8, viewport.tv);
    let mut form =
        Form { scene: Scene::new(page.scene, viewport.size, theme), text, x, width, y: 0.0, order: 0, size, corner };
    reaching::glow(&mut form.scene, theme);
    let height = size * (10.6 + page.fields.len() as f32 * 5.0 + if page.intro.is_some() { 4.0 } else { 0.0 });
    // High up, so an on-screen keyboard covers less of it.
    form.y = ((viewport.size.1 - height) * 0.15).max(viewport.insets.top + size);

    if let Some(server) = server {
        server.draw(&mut form, theme);
    }
    form.line("title", page.title, TextStyle::new(size * 1.7, theme.text).bold().centered().lines(3), Role::Heading);
    form.y += size * 1.2;
    if let Some(intro) = page.intro {
        form.line("intro", intro, TextStyle::new(size, theme.text_secondary).centered().lines(4), Role::Text);
        form.y += size * 1.2;
    }
    field_rows(&mut form, theme, page.fields);

    if let Some(problem) = page.problem {
        form.line("problem", problem, TextStyle::new(size * 0.95, theme.danger).centered().lines(4), Role::Alert);
        form.y += size * 0.8;
    }
    form
}

pub use start::{ADD, ADD_GO, GET_SERVER, KEYS, SERVER_PAGE, servers, sign_in as connect};
pub use start::{LEGAL_HIDE, LEGAL_SHOW, fold_legal};
pub(crate) use start::back as back_at_top;

/// Whether the way back of a page stands at its top left, as on every page but a television's, where the remote goes
/// back and the pill at the foot says so, and a headset's, where a ray finds the foot.
pub(crate) fn back_on_top(viewport: &Viewport) -> bool {
    !viewport.tv && !crate::host::in_headset()
}

/// One of the profiles to pick from.
pub struct Who<'a> {
    pub name: &'a str,
    /// The shape somebody chose, or the first letter.
    pub avatar: Avatar,
    /// The name to sign in with, where another one is shown.
    pub signs_in_as: Option<&'a str>,
    /// Whether it's a Kids or a Guest profile, in a word.
    pub kind: Option<&'static str>,
    /// Whether it takes a password, and not only a tap.
    pub password: bool,
    /// The profile this device is signed in as now.
    pub current: bool,
    /// Where focus starts: the profile this device last signed in as.
    pub last: bool,
}

/// What "Who's watching?" shows besides the profiles.
#[derive(Clone, Copy)]
pub struct WhoPage<'a> {
    pub problem: Option<&'a str>,
    pub busy: bool,
    pub server: Option<face::At<'a>>,
    /// Signed in already, and moving to another profile: no other account, no other server.
    pub switching: bool,
    /// Signing out is offered, which a profile kept on its device doesn't.
    pub sign_out: bool,
    pub view: WhoView,
}

/// "Who's watching?": the profiles as tiles in rows, the same on every device, and ways to sign in as someone else.
pub fn who(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    profiles: &[Who<'_>],
    page: &WhoPage<'_>,
) -> Scene {
    let WhoPage { problem, busy, server, switching, sign_out, view } = *page;
    let size = signing_size(viewport);
    let (x, width) = column(viewport, size * 26.0);
    let corner = theme.button_radius(size * 2.8, viewport.tv);
    let mut form =
        Form { scene: Scene::new("Who", viewport.size, theme), text, x, width, y: 0.0, order: 0, size, corner };
    reaching::glow(&mut form.scene, theme);
    form.y = (viewport.insets.top + size).max(viewport.size.1 * 0.05);
    if let Some(server) = server {
        server.draw(&mut form, theme);
    }
    let style = TextStyle::new(size * 1.7, theme.text).bold().centered().lines(2);
    form.line("title", said("Who's watching?"), style, Role::Heading);
    form.y += size * 0.8;
    if let Some(problem) = problem {
        let style = TextStyle::new(size * 0.95, theme.danger).centered().lines(4);
        form.line("problem", problem, style, Role::Alert);
        form.y += size * 0.6;
    }
    // The choice between the views.
    {
        let (tall, gap) = (size * 2.3, size * 0.4);
        let all = WhoView::ALL.len() as f32;
        // With large text the three still stand within the page.
        let wide = (size * 6.0).min((form.width - gap * (all - 1.0)) / all);
        let mut at = form.x + (form.width - wide * all - gap * (all - 1.0)) / 2.0;
        for one in WhoView::ALL {
            let focus = form.focus().unwrap_or(Focus { order: 0, group: None });
            let button = Chip {
                key: one.button(),
                words: said(one.word()),
                spoken: format!("Show as {}", said(one.word())),
                rect: Rect::new(at, form.y, wide, tall),
                works: !busy,
                chosen: Some(one == view),
                group: None,
                focus,
                scroller: None,
                plain: (theme.card, theme.text),
            };
            chip(&mut form.scene, theme, size, button);
            at += wide + gap;
        }
        form.y += tall + size * 0.8;
    }
    // The tiles: even columns, as many in a row as fit, centred, each a picture with its name (two lines at most) and a
    // mark under it. Smaller when there are so many that they wouldn't fit the window.
    let widest = if viewport.tv { 1680.0 * viewport.size.0 / 1920.0 } else { size * 44.0 };
    let (grid_x, grid_width) = column(viewport, widest);
    // The ways out stand in one row where they fit side by side.
    let ways_count = if switching { 1.0 + f32::from(u8::from(sign_out)) } else { 3.0 };
    let side_by_side = (grid_width - size * 0.6 * (ways_count - 1.0)) / ways_count >= size * 12.0;
    let buttons = if side_by_side { 1.0 } else { ways_count };
    let room = (viewport.size.1 - form.y - viewport.insets.bottom - size * (2.0 + buttons * 3.6)).max(size * 8.0);
    let phone = !viewport.tv && viewport.size.0 < 600.0;
    let mut across = if phone { grid_width / 3.0 } else { (grid_width * 0.17).clamp(size * 5.5, size * 8.75) };
    // Under the picture: the name in two lines, a mark, and the name to sign in with where one has another.
    let under = size * if profiles.iter().any(|profile| profile.signs_in_as.is_some()) { 5.7 } else { 4.6 };
    if view == WhoView::Large {
        across = if phone { grid_width / 2.0 } else { (size * 9.5).min(grid_width / 2.0) };
    }
    // No narrower than a name needs, or it is broken or cut. A list too long for that scrolls.
    let least = if phone || view == WhoView::Large { across } else { size * 7.0 };
    let (mut avatar, mut columns, mut rows);
    loop {
        avatar = (across - size).max(56.0);
        columns = ((grid_width / across + 0.01).floor() as usize).max(1);
        rows = profiles.len().div_ceil(columns);
        if rows as f32 * (avatar + under) <= room || avatar <= 56.0 || across - 8.0 < least {
            break;
        }
        across -= 8.0;
    }
    // Smaller pictures only where that brings every row onto the screen; a list that scrolls anyway keeps them.
    let high = room / rows.max(1) as f32 - under;
    avatar = if high >= 56.0 && view == WhoView::Grid { avatar.min(high) } else { (across - size).max(56.0) };
    // Large ones leave two rows on the screen, so that it shows there are more, and whole.
    if view == WhoView::Large && !phone && rows > 1 {
        let two_rows = (viewport.size.1 - form.y - viewport.insets.bottom) / 2.0 - under;
        avatar = avatar.min(two_rows.max(size * 6.0));
    }
    let cell = Rect::new(0.0, 0.0, across, avatar + under);
    let listed = view == WhoView::List;
    for (at, profile) in profiles.iter().enumerate().take(MOST_ROWS).filter(|_| listed) {
        let key = format!("{PROFILE}{at}");
        let (high, gap) = (size * 3.6, size * 0.4);
        let row = Rect::new(form.x, form.y + at as f32 * (high + gap), form.width, high);
        let focus = form.focus();
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: 14.0, border: None };
        let node = form.scene.push(&key, row, None, paint);
        node.focus = focus;
        node.action = (!busy).then(|| Action::App(profile_names()[at]));
        node.access = Some(Access::new(Role::Button, who_said(profile)));
        let avatar = high - size * 0.8;
        let disc = Rect::new(row.x + size * 0.6, row.y + size * 0.4, avatar, avatar);
        let ring = profile.current.then_some((3.0, theme.accent));
        profile.avatar.draw(&mut form.scene, &format!("{key}/picture"), disc, None, ring);
        let mut marks: Vec<String> = Vec::new();
        marks.extend(profile.current.then(|| "Watching now".to_owned()));
        marks.extend(profile.kind.map(|kind| format!("{kind} profile")));
        marks.extend(profile.signs_in_as.map(|name| format!("@{name}")));
        let (left, wide) = (disc.right() + size * 0.8, row.right() - disc.right() - size * 3.4);
        let style = TextStyle::new(size, theme.text).bold().lines(1);
        let top = if marks.is_empty() { (high - size * 1.3) / 2.0 } else { size * 0.5 };
        let name = Rect::new(left, row.y + top, wide, size * 1.3);
        form.scene.push(&format!("{key}/name"), name, None, Paint::Text { text: profile.name.to_owned(), style });
        if !marks.is_empty() {
            let style = TextStyle::new(size * 0.8, theme.text_secondary).lines(1);
            let line = Rect::new(left, name.bottom() + size * 0.2, wide, size * 1.1);
            form.scene.push(&format!("{key}/mark"), line, None, Paint::Text { text: marks.join(" · "), style });
        }
        if profile.password && !profile.current {
            let lock = Rect::new(row.right() - size * 2.4, row.y + (high - size * 1.2) / 2.0, size * 1.6, size * 1.2);
            padlock(&mut form.scene, &format!("{key}/lock"), lock, theme.text_secondary, size);
        }
    }
    for (at, profile) in profiles.iter().enumerate().take(MOST_ROWS).filter(|_| !listed) {
        let key = format!("{PROFILE}{at}");
        let (row, column) = (at / columns, at % columns);
        // Every row in the middle, the last and shorter one too.
        let in_row = columns.min(profiles.len() - row * columns);
        let left = grid_x + (grid_width - in_row as f32 * cell.w) / 2.0;
        let tile = Rect::new(left + column as f32 * cell.w, form.y + row as f32 * cell.h, cell.w, cell.h);
        let focus = form.focus();
        let paint = Paint::Box { fill: Fill::Solid(Rgba([0; 4])), radius: 14.0, border: None };
        let node = form.scene.push(&key, tile, None, paint);
        node.focus = focus;
        node.action = (!busy).then(|| Action::App(profile_names()[at]));
        node.access = Some(Access::new(Role::Button, who_said(profile)));
        let disc = Rect::new(tile.x + (tile.w - avatar) / 2.0, tile.y + size * 0.3, avatar, avatar);
        // The one who is signed in now has a ring round the picture.
        let ring = profile.current.then_some((3.0, theme.accent));
        profile.avatar.draw(&mut form.scene, &format!("{key}/picture"), disc, None, ring);
        let style = TextStyle::new(size, theme.text).bold().centered().lines(2);
        let wide = tile.w - size * 0.3;
        let tall = form.text.measure(profile.name, &style, wide).height.clamp(size * 1.3, size * 2.6);
        let name = Rect::new(tile.x + size * 0.15, disc.bottom() + size * 0.3, wide, tall);
        form.scene.push(&format!("{key}/name"), name, None, Paint::Text { text: profile.name.to_owned(), style });
        let under = Rect::new(tile.x, name.bottom() + size * 0.15, tile.w, size * 1.2);
        if profile.current {
            let style = TextStyle::new(size * 0.8, theme.text_secondary).centered();
            form.scene.push(&format!("{key}/mark"), under, None, Paint::Text { text: "Watching now".into(), style });
        } else if profile.password {
            padlock(&mut form.scene, &format!("{key}/lock"), under, theme.text_secondary, size);
        }
        // What kind of profile it is, on the edge of the picture; and the name to sign in with, when it's another one.
        if let Some(kind) = profile.kind {
            let style = TextStyle::new(size * 0.7, theme.on_accent).bold().centered();
            let across = (form.text.measure(kind, &style, avatar).width + size * 1.1).max(size * 3.2);
            let badge = Rect::new(disc.x + (avatar - across) / 2.0, disc.bottom() - size * 1.15, across, size * 1.4);
            let paint = Paint::Box { fill: Fill::Solid(theme.accent), radius: badge.h / 2.0, border: None };
            form.scene.push(&format!("{key}/kind"), badge, None, paint);
            let words = Rect::new(badge.x, badge.y + size * 0.22, badge.w, badge.h - size * 0.22);
            form.scene.push(&format!("{key}/kind/words"), words, None, Paint::Text { text: kind.into(), style });
        }
        if let Some(name) = profile.signs_in_as {
            let style = TextStyle::new(size * 0.75, theme.text_secondary).lines(1).centered();
            let line = Rect::new(tile.x, under.bottom(), tile.w, size);
            form.scene.push(&format!("{key}/handle"), line, None, Paint::Text { text: format!("@{name}"), style });
        }
    }
    let listed_high = profiles.len().min(MOST_ROWS) as f32 * size * 4.0;
    // Clear of the last tile, whose ring stands outside it.
    let apart = if viewport.tv { 1.2 } else { 0.6 };
    form.y += if listed { listed_high } else { rows as f32 * cell.h } + size * apart;
    // Someone signed in moves between the profiles listed, and leaves by Cancel.
    let other = [
        (OTHER, "Use another account", false, !busy),
        (PAIR, "Use a code instead", false, !busy),
        (CHANGE_SERVER, "Change server", false, !busy),
    ];
    let others: &[(&'static str, &str, bool, bool)] = if switching { &[] } else { &other };
    let mut ways: Vec<(&'static str, &str)> = others.iter().map(|(key, words, ..)| (*key, *words)).collect();
    if switching && sign_out {
        ways.push((SIGN_OUT, "Sign out"));
    }
    if switching {
        ways.push((CANCEL, "Cancel"));
    }
    // Side by side where there is room for all of them, and one under the other where there isn't.
    let (gap, count) = (size * 0.6, ways.len() as f32);
    let each = ((grid_width - gap * (count - 1.0)) / count).min(size * 15.0);
    let row = each >= size * 12.0;
    let left = grid_x + (grid_width - each * count - gap * (count - 1.0)) / 2.0;
    for (at, (key, words)) in ways.into_iter().enumerate() {
        let words = said(words);
        if row {
            let focus = form.focus();
            let place = (left + at as f32 * (each + gap), each);
            form.button_in(key, words, (theme.card, theme.text), !busy, place, focus);
        } else {
            form.button(key, words, (theme.card, theme.text), !busy);
        }
    }
    let first = profiles.iter().position(|profile| profile.last).unwrap_or(0);
    form.scene.default_focus = (!profiles.is_empty()).then(|| NodeId::of(&format!("{PROFILE}{first}")));
    middle(&mut form.scene, viewport, 1);
    form.scene
}

/// What a screen reader is told of a profile.
fn who_said(profile: &Who<'_>) -> String {
    let label = match (profile.current, profile.password) {
        (true, _) => format!("{}, watching now", profile.name),
        (false, true) => format!("{}, asks for a password", profile.name),
        (false, false) => format!("{}, no password", profile.name),
    };
    let label = if profile.last && !profile.current { format!("{label}, last used") } else { label };
    match (profile.kind, profile.signs_in_as) {
        (None, None) => label,
        (kind, handle) => {
            let more = kind.into_iter().map(|kind| format!("{kind} profile"));
            let more = more.chain(handle.map(|handle| format!("signs in as {handle}")));
            format!("{label}, {}", more.collect::<Vec<_>>().join(", "))
        }
    }
}

/// A padlock, drawn in shapes so it looks the same everywhere: a shackle over a body, in the middle of `at`.
fn padlock(scene: &mut Scene, key: &str, at: Rect, colour: Rgba, size: f32) {
    let (w, h) = (size * 0.9, size * 0.55);
    let body = Rect::new(at.x + (at.w - w) / 2.0, at.y + size * 0.5, w, h);
    let shackle = Rect::new(body.x + w * 0.2, at.y + size * 0.05, w * 0.6, size * 0.7);
    let none = Rgba([0; 4]);
    scene.push(
        &format!("{key}/shackle"),
        shackle,
        None,
        Paint::Box { fill: Fill::Solid(none), radius: w * 0.3, border: Some((2.0, colour)) },
    );
    scene.push(&format!("{key}/body"), body, None, Paint::Box { fill: Fill::Solid(colour), radius: 3.0, border: None });
}

fn profile_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, PROFILE, MOST_ROWS)
}

/// What the password or PIN screen shows.
#[derive(Clone, Copy)]
pub struct Secret<'a> {
    pub name: &'a str,
    /// The parents' PIN to leave a profile, and not the password of the one that is entered.
    pub pin: bool,
    pub value: &'a str,
    pub secrecy: Secrecy,
    pub problem: Option<&'a str>,
    pub busy: bool,
    pub server: Option<face::At<'a>>,
}

/// The password a profile asks for, or the parents' PIN to leave one that wants it.
pub fn secret(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, ask: &Secret<'_>) -> Scene {
    let Secret { name, pin, value, secrecy, problem, busy, server } = *ask;
    let fields = [Field { key: "password", label: if pin { "Parents' PIN" } else { "Password" }, value, secrecy }];
    let words = if busy { "Checking…" } else { "Continue" };
    let mut buttons = vec![(ENTER, words, true, !busy), (CANCEL, "Cancel", false, !busy)];
    if !pin {
        buttons.push((reaching::FORGOTTEN, "Forgotten password?", false, true));
    }
    let buttons: Vec<_> = buttons.into_iter().map(|(key, words, main, works)| (key, said(words), main, works)).collect();
    let title = if pin { said("Parents' PIN").to_owned() } else { name.to_owned() };
    let intro = said(if pin { "Leaving this profile takes a parent's PIN" } else { "Type the password to sign in" });
    let scene = if pin { "Parents' PIN" } else { "Password" };
    let page = Entry { scene, title: &title, intro: Some(intro), fields: &fields, problem, buttons: &buttons };
    let mut form = entry_top(viewport, theme, text, &page, server);
    entry_buttons(&mut form, theme, page.buttons);
    form.scene.default_focus = Some(NodeId::of("password"));
    form.scene
}

/// One letter at a time, or a screen reader tries to say it as a word.
fn spelled(code: &str) -> String {
    code.chars().filter(|char| *char != '-').map(String::from).collect::<Vec<_>>().join(" ")
}

/// Grey shapes where a page is coming: a heading over a row of cards, as many rows as begin in the window. They
/// pulse as the server's placeholders do, and stand still where less motion is asked for. A screen reader hears
/// that it is loading.
pub fn skeleton(viewport: &Viewport, theme: &Theme) -> Scene {
    let size = base(viewport);
    let mut scene = Scene::new("WittyMediaClient", viewport.size, theme);
    let witty_screens::Loading { ms, from, to, after_ms } = witty_screens::loading(viewport.comfort.reduce_motion);
    scene.pulse = Some(Pulse { ms, from, to, after_ms });
    // Under high contrast a card is the colour of the page behind it: its edge's colour shows then.
    let fill = if theme.card == theme.background { theme.border } else { theme.card };
    // On a television as far in as the server's pages, so that nothing jumps when they come.
    let side = if viewport.tv { 0.0 } else { size * 2.0 };
    let sides = page_insets(viewport);
    let (left, top) = (sides.left + side, viewport.insets.top + size * 2.0);
    let right = viewport.size.0 - sides.right - side;
    let foot = viewport.size.1 - viewport.insets.bottom;
    let (card, gap) = (size * 9.0, size);
    let columns = (((right - left + gap) / (card + gap)).ceil() as usize).max(1);
    let mut y = top;
    for row in 0..3 {
        if y >= foot {
            break;
        }
        let heading = (Rect::new(left, y, size * 9.0, size * 1.25), "heading".to_owned());
        let under = y + size * 2.25;
        let cards = (0..columns).flat_map(|column| {
            let x = left + column as f32 * (card + gap);
            let wide = card.min(right - x).max(0.0);
            [
                (Rect::new(x, under, wide, card * 1.5), format!("{column}/picture")),
                (Rect::new(x, under + card * 1.5 + size * 0.5, wide, size * 0.7), format!("{column}/title")),
                (Rect::new(x, under + card * 1.5 + size * 1.6, wide / 2.0, size * 0.6), format!("{column}/line")),
            ]
        });
        for (rect, part) in std::iter::once(heading).chain(cards) {
            let paint = Paint::Box { fill: Fill::Solid(fill), radius: (size * 0.5).min(rect.h / 2.0), border: None };
            let node = scene.push(&format!("skeleton/{row}/{part}"), rect, None, paint);
            node.look.pulses = true;
        }
        y = under + card * 1.5 + size * 4.5;
    }
    if let Some(first) = scene.nodes.first_mut() {
        first.access = Some(Access::new(Role::Alert, "Loading…"));
    }
    scene
}

/// A few words in the middle of the screen, with a way back when there's somewhere to go, and a way to try again.
pub fn message(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    words: &str,
    back: bool,
    retry: bool,
) -> Scene {
    let size = base(viewport);
    let mut scene = Scene::new("WittyMediaClient", viewport.size, theme);
    if retry || back {
        reaching::glow(&mut scene, theme);
    }
    let (x, width) = column(viewport, size * 32.0);
    let style = TextStyle::new(size, theme.text).lines(6).centered();
    let height = text.measure(words, &style, width).height;
    let y = viewport.size.1 / 2.0 - height;
    let paint = Paint::Text { text: words.into(), style };
    scene.push("message", Rect::new(x, y, width, height), None, paint).access = Some(Access::new(Role::Alert, words));
    let buttons: Vec<(&str, &str, Action)> =
        [(retry, RETRY, "Retry", Action::App(RETRY)), (back, "back", "Back", Action::Back)]
            .into_iter()
            .filter_map(|(there, key, label, action)| there.then_some((key, label, action)))
            .collect();
    let (button, gap) = (size * 8.0, size);
    let all = buttons.len() as f32 * button + buttons.len().saturating_sub(1) as f32 * gap;
    for (at, (key, label, action)) in buttons.into_iter().enumerate() {
        let rect =
            Rect::new(x + width / 2.0 - all / 2.0 + at as f32 * (button + gap), y + height + size, button, size * 2.6);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: theme.button_radius(rect.h, viewport.tv), border: None };
        let node = scene.push(key, rect, None, paint);
        node.focus = Some(Focus { order: at as u32 + 1, group: None });
        node.action = Some(action);
        node.access = Some(Access::new(Role::Button, label));
        let style = TextStyle::new(size, theme.text).bold().centered();
        let inside = Rect::new(rect.x, rect.y + size * 0.65, rect.w, size * 1.3);
        scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: label.into(), style });
        if at == 0 {
            scene.default_focus = Some(NodeId::of(key));
        }
    }
    scene
}

/// What the button that says yes to a question is called, and whether it takes something away: a question that starts with
/// what it does has that on its button.
fn answer(words: &str) -> (&'static str, bool) {
    const DOES: [(&str, &str); 8] = [
        ("Remove ", "Remove"),
        ("Delete ", "Delete"),
        ("Forget ", "Forget"),
        ("Clear ", "Clear"),
        ("Empty ", "Empty"),
        ("Reset ", "Reset"),
        ("Stop ", "Stop"),
        ("Sign out", "Sign out"),
    ];
    DOES.iter().find(|does| words.starts_with(does.0)).map_or(("Yes", false), |does| (does.1, true))
}

/// A question, for what a button asks before it does something: Yes and No, or what it does and Cancel.
pub fn question(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, words: &str) -> Scene {
    let size = base(viewport);
    let mut scene = Scene::new("WittyMediaClient", viewport.size, theme);
    let (x, width) = column(viewport, size * 26.0);
    let (yes, takes) = answer(words);
    let style = TextStyle::new(size * 1.15, theme.text).bold().lines(6).centered();
    let height = text.measure(words, &style, width).height;
    let y = viewport.size.1 / 2.0 - height;
    reaching::glow(&mut scene, theme);
    let card = Rect::new(x - size, y - size * 1.5, width + size * 2.0, height + size * 7.1);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    scene.push("message/card", card, None, paint);
    let paint = Paint::Text { text: words.into(), style };
    scene.push("message", Rect::new(x, y, width, height), None, paint).access = Some(Access::new(Role::Alert, words));
    // Side by side across the card, as in every other question.
    let gap = size * 0.8;
    let button = (width - gap) / 2.0;
    let all = button * 2.0 + gap;
    let no = if takes { "Cancel" } else { "No" };
    for (at, (key, label, action)) in
        [(COMMAND_YES, yes, Action::App(COMMAND_YES)), ("back", no, Action::Back)].into_iter().enumerate()
    {
        let rect =
            Rect::new(x + width / 2.0 - all / 2.0 + at as f32 * (button + gap), y + height + size * 1.5, button, size * 2.6);
        let fill = if at == 0 && !takes { theme.accent } else { theme.background };
        let node =
            scene.push(key, rect, None, Paint::Box { fill: Fill::Solid(fill), radius: theme.button_radius(rect.h, viewport.tv), border: Some((1.0, theme.border)) });
        node.focus = Some(Focus { order: at as u32 + 1, group: None });
        node.action = Some(action);
        node.access = Some(Access::new(Role::Button, label));
        let color = match (at, takes) {
            (0, true) => theme.danger,
            (0, false) => theme.on_accent,
            _ => theme.text,
        };
        let style = TextStyle::new(size, color).bold().centered();
        let inside = Rect::new(rect.x, rect.y + size * 0.65, rect.w, size * 1.3);
        scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: label.into(), style });
        // No is where focus starts: nothing is done unless it was meant.
        if at == 1 {
            scene.default_focus = Some(NodeId::of(key));
        }
    }
    scene
}

/// A few words over the page for a moment, for what a command said: it isn't focused, and a screen reader hears it.
/// Closes the notice at the foot of the screen.
pub const CLOSE_TOAST: &str = "toast/close";

pub fn toast(scene: &mut Scene, viewport: &Viewport, theme: &Theme, words: &str, bad: bool) {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 34.0);
    let height = size * 4.0;
    let rect = Rect::new(x, viewport.size.1 - height - size * 2.0, width, height);
    toast_at(scene, theme, size, rect, words, bad);
}

/// A [`toast`] while something plays. A television's is small and at the top, clear of the subtitles.
pub fn toast_over_picture(scene: &mut Scene, viewport: &Viewport, theme: &Theme, words: &str, bad: bool) {
    if !viewport.tv {
        return toast(scene, viewport, theme, words, bad);
    }
    let size = base(viewport);
    let (x, width) = column(viewport, size * 22.0);
    let rect = Rect::new(x, viewport.insets.top + size * 2.0, width, size * 4.0);
    toast_at(scene, theme, size, rect, words, bad);
}

fn toast_at(scene: &mut Scene, theme: &Theme, size: f32, rect: Rect, words: &str, bad: bool) {
    let line = if bad { theme.danger } else { theme.accent };
    let card = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((2.0, line)) };
    let role = if bad { Role::Alert } else { Role::Status };
    scene.push("toast", rect, None, card).access = Some(Access::new(role, words));
    let style = TextStyle::new(size * 0.95, theme.text).lines(2).centered();
    let inside = Rect::new(rect.x + size, rect.y + size * 0.8, rect.w - size * 4.4, rect.h - size * 1.6);
    let side = size * 2.6;
    let corner = Rect::new(rect.right() - side - size * 0.5, rect.y + (rect.h - side) / 2.0, side, side);
    let clear = Paint::Box { fill: Fill::Solid(Rgba::TRANSPARENT), radius: side / 2.0, border: None };
    let node = scene.push(CLOSE_TOAST, corner, None, clear);
    node.focus = Some(Focus { order: u32::MAX, group: None });
    node.action = Some(Action::App(CLOSE_TOAST));
    node.access = Some(Access::new(Role::Button, "Close this notice"));
    let cross = Rect::new(corner.x + side * 0.3, corner.y + side * 0.3, side * 0.4, side * 0.4);
    scene.push("toast/cross", cross, None, Paint::Icon { name: "close".into(), color: theme.text_secondary });
    scene.push("toast/words", inside, None, Paint::Text { text: words.into(), style });
}

const INVITES: &str = "Type its address, or paste an invite link.";
/// Shows a code that signs this device in with a server that isn't on this network.
pub const AWAY_CODE: &str = "connect/away-code";
/// Opens an invitation that came as a file.
pub const OPEN_FILE: &str = "connect/open-file";

/// An invitation at the top of whatever is on the screen, with its two buttons, `keys`: Join and Decline.
pub fn invitation(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    words: &str,
    keys: (&'static str, &'static str),
) {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 34.0);
    let rect = Rect::new(x, viewport.insets.top + size, width, size * 7.2);
    let card = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((2.0, theme.accent)) };
    scene.push("party/invitation", rect, None, card).access = Some(Access::new(Role::Alert, words));
    let style = TextStyle::new(size, theme.text).lines(2).centered();
    let inside = Rect::new(rect.x + size, rect.y + size * 0.6, rect.w - size * 2.0, size * 2.8);
    scene.push("party/invitation/words", inside, None, Paint::Text { text: words.into(), style });
    let wide = size * 8.0;
    let left = rect.x + (rect.w - wide * 2.0 - size) / 2.0;
    let buttons = [
        (keys.0, "Join", "Join the watch party", theme.accent, theme.on_accent),
        (keys.1, "Decline", "Decline the invitation", theme.background, theme.text),
    ];
    for (at, (key, label, spoken, fill, color)) in buttons.into_iter().enumerate() {
        let button = Pill {
            off: false,
            key,
            words: label,
            spoken,
            rect: Rect::new(left + at as f32 * (wide + size), rect.y + size * 3.8, wide, size * 2.8),
            action: Action::App(key),
            fill,
            color,
            focus: Some(Focus { order: at as u32, group: Some("party/invitation".to_owned()) }),
        };
        pill(scene, size, button);
    }
}

/// Names for actions that come in numbers. An action's name has to live for as long as the program does, so each is
/// made once.
pub(crate) fn numbered(
    table: &'static OnceLock<Vec<&'static str>>,
    prefix: &str,
    count: usize,
) -> &'static [&'static str] {
    table.get_or_init(|| (0..count).map(|at| &*Box::leak(format!("{prefix}{at}").into_boxed_str())).collect())
}

fn seek_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, SEEK, SEEK_PARTS)
}

fn choose_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, CHOOSE, MOST_ROWS)
}

/// The number in an action's name, when it starts with the prefix.
pub fn numbered_by(name: &str, prefix: &str) -> Option<usize> {
    name.strip_prefix(prefix)?.parse().ok()
}

/// The pages of the sheet. Up next is there only while the title is the queue's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Queue,
    Audio,
    Subtitles,
    Speed,
    /// Quality, the picture, scenes, skipping, filters, "How this is playing", the keys: pages of their own.
    More,
}

impl Tab {
    pub const ALL: [Self; 5] = [Self::Queue, Self::Audio, Self::Subtitles, Self::Speed, Self::More];

    pub fn label(self) -> &'static str {
        match self {
            Self::Queue => "Up next",
            Self::Audio => "Audio",
            Self::Subtitles => "Subtitles",
            Self::Speed => "Speed",
            Self::More => "More",
        }
    }

    /// What pressing its tab does.
    pub fn key(self) -> &'static str {
        match self {
            Self::Queue => "tab/queue",
            Self::Audio => "tab/audio",
            Self::Subtitles => "tab/subtitles",
            Self::Speed => "tab/speed",
            Self::More => "tab/more",
        }
    }
}

/// What a line of the sheet is, which says how it is drawn and what a screen reader calls it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// One of several, of which one is chosen.
    #[default]
    Radio,
    /// On or off, which is `chosen`.
    Switch,
    /// Goes to another page, or does something.
    Link,
    /// Words only.
    Text,
    /// A field to type in, which `detail` is what was typed.
    Field,
}

/// One line of a list in the sheet.
#[derive(Default)]
pub struct Row {
    pub label: String,
    pub chosen: bool,
    /// Whether choosing it does anything.
    pub works: bool,
    pub look: Look,
    /// What it is set to, at the other end of the line.
    pub detail: Option<String>,
    /// The address of a picture at its head.
    pub picture: Option<String>,
}

/// Where an entry of the queue stands: played already, the one that plays, or still to come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Played,
    Now,
    Coming,
}

/// One entry of the queue, as the Up next tab draws it.
pub struct Place {
    pub title: String,
    pub subtitle: Option<String>,
    /// The title and what it is from, as one line, for a screen reader.
    pub line: String,
    pub standing: Standing,
}

/// The Up next tab: Shuffle and Repeat, then every entry in order, those played above the one that plays.
pub struct Coming<'a> {
    pub shuffle: bool,
    pub repeat: &'static str,
    pub entries: &'a [Place],
    /// The one that plays is the last, so nothing plays after it.
    pub last: bool,
    /// How many more entries there are than are drawn.
    pub more: usize,
    /// Why the last change didn't happen, when it didn't.
    pub note: Option<&'a str>,
}

pub struct Sheet<'a> {
    pub tab: Tab,
    pub tabs: &'a [Tab],
    pub rows: &'a [Row],
    /// The choices stand as tiles, two across where there is room: tracks, and scenes with their pictures.
    pub grid: bool,
    pub coming: Option<Coming<'a>>,
    /// How far the list is scrolled. `None` for the first time, which shows what's chosen.
    pub scrolled: Option<f32>,
    /// The equaliser, which stands in the middle instead of the list.
    pub equalizer: Option<equalizer::View>,
}

/// What plays next, counting down.
pub struct NextCard<'a> {
    /// Why it is offered, when it is only a suggestion and nothing plays by itself.
    pub because: Option<&'a str>,
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
    /// Seconds until it starts by itself. `None` once the person has stopped it from doing so.
    pub seconds: Option<u32>,
}

pub struct Playing<'a> {
    /// A television stands in the headset's room to cast to.
    pub tv: bool,
    pub status: &'a str,
    pub paused: bool,
    pub position: f64,
    pub duration: Option<f64>,
    pub controls: bool,
    /// How far the buttons go, in seconds.
    pub back: f64,
    pub forward: f64,
    pub sheet: Option<Sheet<'a>>,
    /// The phone's Options sheet is open, and how far its list is scrolled.
    pub options: Option<Option<f32>>,
    /// The sound and the subtitles chosen now, for the Options sheet. `None`: not known.
    pub heard: Option<String>,
    pub read: Option<String>,
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
    /// Sound alone: the title is drawn in the middle, where a film has its picture.
    pub music: bool,
    /// Where Previous and Next can go, while the title is the queue's current entry. `None`: it isn't, so there are no
    /// such buttons and no Up next.
    pub steps: Option<crate::queue::Steps>,
    pub next: Option<NextCard<'a>>,
    /// What the video controls put over the picture: skipping, what the filters did, the remote, marks on the bar.
    pub view: View<'a>,
    /// The subtitles' words now, and how the viewer likes them to look.
    pub captions: Captions<'a>,
    /// What a double tap has just skipped, while that is shown.
    pub skip: Option<skip_mark::Mark>,
}

/// Subtitles, drawn by the client over the picture the same way on every platform.
#[derive(Clone, Copy, Debug, Default)]
pub struct Captions<'a> {
    pub words: &'a [String],
    pub look: crate::engine::SubtitleLook,
}

/// The subtitles' words at the bottom of the picture, above the controls when they show.
/// `over`: how far from the foot of the window what they stand over begins, if anything is there.
fn captions(scene: &mut Scene, viewport: &Viewport, size: f32, captions: &Captions<'_>, over: Option<f32>) {
    use crate::engine::{SubtitleColor, SubtitleSize, SubtitleStyle};
    if captions.words.is_empty() {
        return;
    }
    let (width, height) = viewport.size;
    let text = captions.words.join("\n");
    let scale = match captions.look.size {
        SubtitleSize::Small => 1.1,
        SubtitleSize::Normal => 1.4,
        SubtitleSize::Large => 1.8,
        SubtitleSize::Huge => 2.3,
    };
    let color = match captions.look.color {
        SubtitleColor::White => WHITE,
        SubtitleColor::Yellow => Rgba([255, 230, 80, 255]),
        SubtitleColor::Cyan => Rgba([110, 230, 255, 255]),
        SubtitleColor::Green => Rgba([120, 235, 120, 255]),
    };
    // The system's caption style stands where nothing else was chosen here.
    let comfort = &viewport.comfort;
    let color = match comfort.caption_color {
        Some([r, g, b]) if captions.look.color == SubtitleColor::default() => Rgba([r, g, b, 255]),
        _ => color,
    };
    let edged = match comfort.caption_edge {
        Some(edge) if captions.look.style == SubtitleStyle::default() => match edge {
            0 => SubtitleStyle::Plain,
            1 => SubtitleStyle::Outline,
            2 => SubtitleStyle::Shadow,
            _ => SubtitleStyle::Box,
        },
        _ => captions.look.style,
    };
    // A phone held sideways has little height, so the words may not take too much of it.
    let points = (size * scale * comfort.caption_scale).min(height * 0.075 * comfort.caption_scale);
    let wide = (width - viewport.insets.left - viewport.insets.right - size * 4.0).max(size * 4.0);
    // A long line wraps, and each row of it needs room, or it would be cut off.
    let rows = text.lines().map(|line| (about_wide(line, points) / wide).ceil().max(1.0) as usize).sum::<usize>();
    let lines = rows.clamp(1, 6);
    let high = points * 1.35 * lines as f32;
    let x = (width - wide) / 2.0;
    let rest = safe(viewport).insets.bottom + size * if viewport.tv { 1.0 } else { 3.0 };
    let bottom = height - over.unwrap_or(rest);
    let rect = Rect::new(x, (bottom - high).max(viewport.insets.top), wide, high);
    let style = TextStyle::new(points, color).bold().centered().lines(lines);
    let dark = TextStyle { color: black(230), ..style };
    match edged {
        SubtitleStyle::Plain => {}
        SubtitleStyle::Box => {
            let paint = Paint::Box { fill: Fill::Solid(black(170)), radius: size * 0.4, border: None };
            let pad = size * 0.6;
            scene.push(
                "captions/box",
                Rect::new(x - pad, rect.y - pad, wide + pad * 2.0, high + pad * 2.0),
                None,
                paint,
            );
        }
        SubtitleStyle::Shadow => {
            let off = (points / 14.0).max(1.0);
            let paint = Paint::Text { text: text.clone(), style: dark };
            scene.push("captions/shadow", Rect::new(x + off, rect.y + off, wide, high), None, paint);
        }
        SubtitleStyle::Outline => {
            let off = (points / 18.0).max(1.0);
            for (at, (dx, dy)) in [(-off, 0.0), (off, 0.0), (0.0, -off), (0.0, off)].into_iter().enumerate() {
                let paint = Paint::Text { text: text.clone(), style: dark };
                scene.push(&format!("captions/outline{at}"), Rect::new(x + dx, rect.y + dy, wide, high), None, paint);
            }
        }
    }
    let node = scene.push("captions", rect, None, Paint::Text { text: text.clone(), style });
    node.access = Some(Access::new(Role::Text, &text));
}

pub fn clock(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// A speed in words: normal, or its number.
pub fn speed_words(speed: f64) -> String {
    if (speed - 1.0).abs() < 0.01 { "Normal".into() } else { format!("{speed}×") }
}

pub(crate) const fn black(opacity: u8) -> Rgba {
    Rgba([0, 0, 0, opacity])
}

pub(crate) const WHITE: Rgba = Rgba([255; 4]);

/// A pill with words in it, which is how every button over the picture looks.
pub(crate) struct Pill<'a> {
    /// Drawn dimmed, and does nothing.
    pub off: bool,
    pub key: &'a str,
    pub words: &'a str,
    pub spoken: &'a str,
    pub rect: Rect,
    pub action: Action,
    pub fill: Rgba,
    pub color: Rgba,
    pub focus: Option<Focus>,
}

pub(crate) fn pill(scene: &mut Scene, size: f32, pill: Pill<'_>) {
    let Pill { off, key, words, spoken, rect, action, fill, color, focus } = pill;
    let (fill, color) = if off { (fill.with_opacity(0.45), color.with_opacity(0.45)) } else { (fill, color) };
    let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: None };
    let node = scene.push(key, rect, None, paint);
    node.focus = focus;
    node.action = (!off).then_some(action);
    node.access = Some(Access::new(Role::Button, spoken).disabled(off));
    let style = TextStyle::new(size, color).bold().centered();
    let inside = Rect::new(rect.x, rect.y + (rect.h - size * 1.3) / 2.0, rect.w, size * 1.3);
    scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: words.into(), style });
}

/// A wide window's own drawing of the quality page and of the track lists. `false` leaves it to the settings sheet.
fn menu(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    size: f32,
    playing: &Playing<'_>,
    sheet: &Sheet<'_>,
) -> bool {
    match sheet.tab {
        // The quality page is known by its sizes.
        Tab::More => {
            let list = player_menus::quality_choices(sheet.rows, playing.view.source_kbps, &playing.view.ladder);
            let Some(chip) = player_bar::quality_chip(viewport, playing) else { return false };
            if list.iter().filter(|choice| !choice.more).count() < 2 {
                return false;
            }
            player_menus::quality_menu(scene, viewport, theme, size, chip, &list);
        }
        Tab::Audio | Tab::Subtitles => {
            // A long list has a field to search it, which only the sheet draws.
            let list = player_menus::tiles(sheet.rows);
            if list.is_empty() || list.len() < sheet.rows.len() {
                return false;
            }
            let title = if sheet.tab == Tab::Audio { "Sound" } else { "Subtitles" };
            player_menus::tile_picker(scene, viewport, theme, size, title, &list, sheet.scrolled);
        }
        Tab::Queue | Tab::Speed => return false,
    }
    true
}

/// The controls over a playing video. The video itself is under the whole window.
pub fn player(viewport: &Viewport, theme: &Theme, playing: &Playing<'_>) -> Scene {
    let (width, height) = viewport.size;
    let size = base(viewport);
    let far = watched(viewport);
    let (edge, inner) = (&beside(viewport, far * 2.0), &beside(viewport, size * 2.0));
    let mut scene = Scene::new("Player", viewport.size, theme);
    scene.background = Rgba::TRANSPARENT;
    scene.push("video", Rect::new(0.0, 0.0, width, height), None, Paint::Video);
    // Music has no picture, so its title stands where the picture would be.
    if playing.music {
        music_title(&mut scene, viewport, size, playing);
    }

    // Covers the picture, so a tap anywhere shows or hides the controls, or puts the sheet away.
    let everything = Rect::new(0.0, 0.0, width, height);
    if let Some(sheet) = &playing.sheet {
        if let Some(view) = &sheet.equalizer {
            equalizer::draw(&mut scene, viewport, theme, size, view, sheet.scrolled);
            return scene;
        }
        if !playing.music && player_bar::fits(viewport) && menu(&mut scene, viewport, theme, far, playing, sheet) {
            return scene;
        }
        let dim = Paint::Box { fill: Fill::Solid(black(150)), radius: 0.0, border: None };
        let node = scene.push("picture", everything, None, dim);
        node.action = Some(Action::App(CLOSE));
        node.access = Some(Access::new(Role::Button, "Close settings"));
        settings(&mut scene, viewport, theme, far, sheet);
        return scene;
    }
    // A headset has one row of round buttons, and everything else in the Options sheet.
    let headset = crate::host::in_headset() && !viewport.tv;
    // A film on a phone or a small tablet has the simple bar and its Options sheet.
    let simple = !headset && !playing.music && !viewport.tv && !player_bar::fits(viewport);
    // The "…" of every film's bar opens the same sheet.
    if !playing.music
        && let Some(scrolled) = playing.options
    {
        // Without a phone's "All playback settings" to hold them, the frame steps are lines of their own.
        let frames = viewport.tv || player_bar::fits(viewport);
        let rows = player_sheet::rows(playing, frames);
        player_sheet::options_sheet(&mut scene, viewport, theme, far, &rows, scrolled);
        return scene;
    }
    let node = scene.push("picture", everything, None, Paint::None);
    node.action = Some(Action::App("controls"));
    if !playing.music {
        // Over the controls: on a low window that is just over the time line, under the buttons in the middle.
        let low = viewport.tv || height < size * 34.0;
        let bar = safe(viewport).insets.bottom + size * if low { 8.5 } else { 13.0 };
        captions(&mut scene, viewport, size, &playing.captions, playing.controls.then_some(bar));
        if let Some(mark) = &playing.skip {
            skip_mark::draw(&mut scene, viewport, theme, size, mark);
        }
    }
    // What the player is doing, for those who can't see it: heard when it changes.
    let state = if playing.paused { "Paused" } else if playing.status.is_empty() { "Playing" } else { playing.status };
    scene.push("player/state", Rect::default(), None, Paint::None).access = Some(Access::new(Role::Status, state));
    if playing.view.asking {
        playing::still_watching(&mut scene, viewport, theme, far, playing.title);
        return scene;
    }
    if let Some(ended) = &playing.view.over {
        playing::over(&mut scene, inner, theme, size, playing.title, ended);
        return scene;
    }
    if let Some(stopped) = &playing.view.stopped {
        playing::stopped(&mut scene, viewport, theme, far, stopped);
        return scene;
    }
    let waited = playing.view.waiting.or(playing.view.preparing.then_some(std::time::Duration::ZERO));
    if let Some(waited) = waited {
        playing::waiting(&mut scene, viewport, size, waited, playing.view.preparing);
    }
    if let Some(card) = &playing.next {
        next_card(&mut scene, edge, theme, far, card);
    }
    video::over(&mut scene, edge, theme, far, &playing.view, playing.controls);
    let pad = |scene: &mut Scene| {
        if let Some(pad) = &playing.view.pad {
            playing::remote(scene, inner, theme, size, pad, playing.paused);
        }
    };
    if !playing.controls {
        pad(&mut scene);
        return scene;
    }
    if headset {
        player_headset::draw(&mut scene, viewport, theme, size, playing);
        pad(&mut scene);
        return scene;
    }
    // A video on a wide window has its own layout; music and narrow windows have what follows.
    if !playing.music && player_bar::fits(viewport) {
        player_bar::draw(&mut scene, viewport, theme, size, playing);
        pad(&mut scene);
        return scene;
    }
    if simple {
        player_sheet::simple_bar(&mut scene, viewport, theme, size, playing);
        pad(&mut scene);
        return scene;
    }

    let left = size * 2.0 + viewport.insets.left;
    let right = width - size * 2.0 - viewport.insets.right;
    let shade = Rect::new(0.0, height - size * 15.0, width, size * 15.0);
    let paint = Paint::Box { fill: Fill::Vertical(black(0), black(210)), radius: 0.0, border: None };
    scene.push("shade", shade, None, paint);
    let top_shade = Rect::new(0.0, 0.0, width, size * 9.0);
    let paint = Paint::Box { fill: Fill::Vertical(black(170), black(0)), radius: 0.0, border: None };
    scene.push("shade/top", top_shade, None, paint);

    let focus = |order: u32, group: Option<&str>| Some(Focus { order, group: group.map(str::to_owned) });
    let glass = black(150);

    // Back to the page on the left, the title between, and Up next and the sheet on the right.
    let top = size * 2.0 + viewport.insets.top;
    let tall = size * 2.8;
    let gap = size * 0.8;
    let back = Pill {
        off: false,
        key: "player/back",
        words: "Back",
        spoken: "Back",
        rect: Rect::new(left, top, size * 5.0, tall),
        action: Action::Back,
        fill: glass,
        color: WHITE,
        focus: focus(1, Some("player/top")),
    };
    pill(&mut scene, size, back);
    let settings_w = size * 7.0;
    let mut edge = right - settings_w;
    let settings = Pill {
        off: false,
        key: SETTINGS,
        words: "Settings",
        spoken: "Settings: audio, subtitles and speed",
        rect: Rect::new(edge, top, settings_w, tall),
        action: Action::App(SETTINGS),
        fill: glass,
        color: WHITE,
        focus: focus(3, Some("player/top")),
    };
    pill(&mut scene, size, settings);
    if playing.steps.is_some() && !playing.view.no_queue {
        let wide = size * 6.5;
        edge -= gap + wide;
        let up = Pill {
            off: false,
            key: UP_NEXT,
            words: "Up next",
            spoken: "Up next",
            rect: Rect::new(edge, top, wide, tall),
            action: Action::App(UP_NEXT),
            fill: glass,
            color: WHITE,
            focus: focus(2, Some("player/top")),
        };
        pill(&mut scene, size, up);
    }
    if !playing.music {
        let wide = size * 5.0;
        edge -= gap + wide;
        let mini = Pill {
            off: false,
            key: MINI,
            words: "Mini",
            spoken: "Mini: keep playing in the corner",
            rect: Rect::new(edge, top, wide, tall),
            action: Action::App(MINI),
            fill: glass,
            color: WHITE,
            focus: focus(9, Some("player/top")),
        };
        pill(&mut scene, size, mini);
    }
    // These two are in the settings' list as well, so a narrow window goes without them here.
    let free = left + size * 5.0 + gap;
    if let Some(members) = playing.view.party {
        let words = if members == 0 { "Party".to_owned() } else { format!("Party · {members}") };
        let wide = size * if members == 0 { 5.5 } else { 7.5 };
        if edge - gap - wide > free {
            edge -= gap + wide;
            let people = if members == 1 { "1 person is".to_owned() } else { format!("{members} people are") };
            let spoken = if members == 0 { "Watch party".to_owned() } else { format!("Watch party, {people} in it") };
            let party = Pill {
                off: false,
                key: video::PARTY_OPEN,
                words: &words,
                spoken: &spoken,
                rect: Rect::new(edge, top, wide, tall),
                action: Action::App(video::PARTY_OPEN),
                fill: if members == 0 { glass } else { theme.accent },
                color: if members == 0 { WHITE } else { theme.on_accent },
                focus: focus(10, Some("player/top")),
            };
            pill(&mut scene, size, party);
        }
    }
    if playing.view.elsewhere && !playing.view.elsewhere_low {
        let wide = size * 6.0;
        if edge - gap - wide > free {
            edge -= gap + wide;
            let other = Pill {
                off: false,
                key: video::PLAY_ON,
                words: "Play on…",
                spoken: "Play on another device",
                rect: Rect::new(edge, top, wide, tall),
                action: Action::App(video::PLAY_ON),
                fill: glass,
                color: WHITE,
                focus: focus(11, Some("player/top")),
            };
            pill(&mut scene, size, other);
        }
    }
    if playing.view.can_remote {
        let wide = size * 6.5;
        edge -= gap + wide;
        let remote = Pill {
            off: false,
            key: REMOTE_OPEN,
            words: "Remote",
            spoken: "Remote on the screen",
            rect: Rect::new(edge, top, wide, tall),
            action: Action::App(REMOTE_OPEN),
            fill: glass,
            color: WHITE,
            focus: focus(10, Some("player/top")),
        };
        pill(&mut scene, size, remote);
    }
    // On a narrow window there is no room beside the buttons, so the title goes under them.
    let narrow = edge - gap - (left + size * 5.0 + gap) < size * 8.0;
    let named = if narrow {
        Rect::new(left, top + tall + size * 0.6, right - left, size * 2.6)
    } else {
        Rect::new(left + size * 5.0 + gap, top, edge - gap - (left + size * 5.0 + gap), tall)
    };
    top_title(&mut scene, size, named, playing);

    // The buttons along the foot: Previous, Play and Next while the title is the queue's, and the steps back and on.
    // A window too narrow for all of them puts the steps under the others.
    let unit_for = |parts: f32, gaps: f32| ((right - left) - gap * gaps) / parts;
    let queued = playing.steps.is_some();
    let two_rows = queued && unit_for(26.0, 4.0) < size * 0.8;
    let unit = if queued && !two_rows { size.min(unit_for(26.0, 4.0)) } else { size.min(unit_for(16.0, 2.0)) };
    let (play_w, step_w) = (unit * 6.0, unit * 5.0);
    let bottom = height - size * 2.0 - viewport.insets.bottom;
    let skip_y = bottom - tall;
    let main_y = if two_rows { skip_y - tall - gap } else { skip_y };
    let play = if playing.paused { "Play" } else { "Pause" };
    let (back_words, back_spoken) = (format!("−{} s", playing.back), format!("Back {} seconds", playing.back));
    let (on_words, on_spoken) = (format!("+{} s", playing.forward), format!("Forward {} seconds", playing.forward));
    let steps = playing.steps.unwrap_or_default();
    // Each is drawn in the order they are reached: Previous, Play, Next, then the steps.
    let mut at = left;
    let mut buttons = Vec::new();
    if queued {
        buttons.push(Pill {
            off: false,
            key: PREVIOUS,
            words: "Previous",
            spoken: "Previous",
            rect: cell(&mut at, step_w * 1.4, main_y, (tall, gap)),
            action: Action::App(PREVIOUS),
            fill: glass,
            color: WHITE,
            focus: focus(4, Some("player/row")),
        });
    }
    let play_rect = cell(&mut at, play_w, main_y, (tall, gap));
    buttons.push(Pill {
        off: false,
        key: PLAY_PAUSE,
        words: play,
        spoken: play,
        rect: play_rect,
        action: Action::App(PLAY_PAUSE),
        fill: theme.accent,
        color: theme.on_accent,
        focus: focus(5, Some("player/row")),
    });
    if queued {
        buttons.push(Pill {
            off: !steps.next,
            key: NEXT,
            words: "Next",
            spoken: "Next",
            rect: cell(&mut at, step_w, main_y, (tall, gap)),
            action: Action::App(NEXT),
            fill: glass,
            color: WHITE,
            focus: focus(6, Some("player/row")),
        });
    }
    if two_rows {
        at = left;
    }
    let skip_row = if two_rows { skip_y } else { main_y };
    buttons.push(Pill {
        off: false,
        key: REWIND,
        words: &back_words,
        spoken: &back_spoken,
        rect: cell(&mut at, step_w, skip_row, (tall, gap)),
        action: Action::App(REWIND),
        fill: glass,
        color: WHITE,
        focus: focus(7, Some(if two_rows { "player/skip" } else { "player/row" })),
    });
    buttons.push(Pill {
        off: false,
        key: FORWARD,
        words: &on_words,
        spoken: &on_spoken,
        rect: cell(&mut at, step_w, skip_row, (tall, gap)),
        action: Action::App(FORWARD),
        fill: glass,
        color: WHITE,
        focus: focus(8, Some(if two_rows { "player/skip" } else { "player/row" })),
    });
    // Sound and the whole screen at the right, where the row leaves room. The settings have both, too.
    let mut edge = right;
    let hush = if playing.view.hushed { ("Sound on", "Turn the sound on") } else { ("Mute", "Turn the sound off") };
    let full = if playing.view.full { ("Window", "Leave the full screen") } else { ("Full screen", "Full screen") };
    let view = &playing.view;
    let film = !playing.music;
    let mut ends = vec![(playing::FULL, full, 7.5, 12, view.can_full), (playing::HUSH, hush, 6.5, 11, true)];
    // A button of its own for each list, as far as the row has room; the settings have them all.
    ends.extend([
        (playing::ROTATE, ("Rotate", "Turn the picture on its side, or back"), 6.0, 13, film && view.turns),
        (playing::OPEN_SUBTITLES, ("Subtitles", "Choose subtitles"), 7.0, 14, film),
        (playing::OPEN_AUDIO, ("Sound", "Choose the sound track"), 5.5, 15, film),
        (playing::OPEN_SPEED, ("Speed", "Choose the speed"), 5.5, 16, film),
        (playing::OPEN_QUALITY, ("Quality", "Choose the quality"), 6.0, 17, film && view.served),
        (playing::OPEN_SCENES, ("Scenes", "Choose a scene"), 6.0, 18, film && view.scenes),
        (playing::OPEN_INFO, ("Info", "How this is playing"), 4.5, 19, film),
        (playing::OPEN_KEYS, ("?", "Keys of the player"), 3.0, 20, film && crate::keys_page::offered()),
        (playing::SAID, ("What did they say?", "What did they say?"), 11.0, 21, view.said),
    ]);
    for (key, (words, spoken), wide, order, there) in ends {
        let wide = size * wide;
        if there && edge - wide > at {
            edge -= wide;
            buttons.push(Pill {
                off: false,
                key,
                words,
                spoken,
                rect: Rect::new(edge, skip_row, wide, tall),
                action: Action::App(key),
                fill: glass,
                color: WHITE,
                focus: focus(order, Some(if two_rows { "player/skip" } else { "player/row" })),
            });
            edge -= gap;
        }
    }
    let wide = size * 7.5;
    if playing.view.elsewhere && playing.view.elsewhere_low && edge - wide > at {
        edge -= wide;
        buttons.push(Pill {
            off: false,
            key: video::PLAY_ON,
            words: "Play on…",
            spoken: "Play on another device",
            rect: Rect::new(edge, skip_row, wide, tall),
            action: Action::App(video::PLAY_ON),
            fill: glass,
            color: WHITE,
            focus: focus(10, Some(if two_rows { "player/skip" } else { "player/row" })),
        });
    }
    for button in buttons {
        pill(&mut scene, unit.min(size), button);
    }
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));

    // The seek bar, with the time gone on its left and what's left on its right.
    let line = main_y - size * 3.6;
    let half = (right - left) / 2.0;
    let elapsed = match playing.duration {
        Some(_) => clock(playing.position),
        None => format!("{}   {}", clock(playing.position), playing.status).trim_end().to_owned(),
    };
    let paint = Paint::Text { text: elapsed.clone(), style: TextStyle::new(size, WHITE) };
    scene.push("time", Rect::new(left, line, half, size * 1.3), None, paint).access =
        Some(Access::new(Role::Text, elapsed));
    let track = Rect::new(left, main_y - size * 1.6, right - left, 6.0);
    if playing.view.no_bar {
        pad(&mut scene);
        return scene;
    }
    // The scene it is in, between the times.
    if let Some(name) = playing.view.scene.filter(|_| playing.duration.is_some()) {
        let style = TextStyle::new(size * 0.85, WHITE.with_opacity(0.8)).centered();
        let rect = Rect::new(left + size * 6.0, line, (right - left - size * 12.0).max(0.0), size * 1.3);
        scene.push("scene-name", rect, None, Paint::Text { text: name.to_owned(), style });
    }
    if let Some(duration) = playing.duration.filter(|duration| *duration > 0.0) {
        let left_over = format!("−{}", clock(duration - playing.position));
        let mut style = TextStyle::new(size, WHITE);
        style.align = Align::Right;
        let paint = Paint::Text { text: left_over.clone(), style };
        scene.push("remaining", Rect::new(left + half, line, half, size * 1.3), None, paint).access =
            Some(Access::new(Role::Text, format!("{left_over} left")));
        let mut said = format!("{} of {}", clock(playing.position), clock(duration));
        if let Some(scene_name) = playing.view.scene {
            said = format!("{said}, {scene_name}");
        }
        let range = Range::new(0.0, duration, playing.position.clamp(0.0, duration));
        // What is loaded already, under what has been played.
        if let Some(to) = playing.view.buffered {
            let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.35)), radius: 3.0, border: None };
            scene.push("loaded", Rect { w: track.w * to.clamp(0.0, 1.0), ..track }, None, paint);
        }
        seek_bar(&mut scene, theme, track, (playing.position / duration).clamp(0.0, 1.0) as f32, (said, range), size);
        video::marks(&mut scene, theme, track, &playing.view);
    } else {
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.35)), radius: 3.0, border: None };
        scene.push("track", track, None, paint);
    }
    pad(&mut scene);
    scene
}

/// The next place along a row of buttons.
fn cell(at: &mut f32, wide: f32, y: f32, (tall, gap): (f32, f32)) -> Rect {
    let rect = Rect::new(*at, y, wide, tall);
    *at += wide + gap;
    rect
}

/// The title and what it is from, in the top bar.
fn top_title(scene: &mut Scene, size: f32, area: Rect, playing: &Playing<'_>) {
    let spoken = match playing.subtitle {
        Some(subtitle) => format!("{}, {subtitle}", playing.title),
        None => playing.title.to_owned(),
    };
    let title = TextStyle::new(size * 1.05, WHITE).bold().centered();
    let sub = TextStyle::new(size * 0.8, WHITE.with_opacity(0.75)).centered();
    let (title_h, sub_h) = (size * 1.4, size * 1.1);
    let top = area.y + (area.h - title_h - if playing.subtitle.is_some() { sub_h } else { 0.0 }).max(0.0) / 2.0;
    let node = scene.push(
        "title",
        Rect::new(area.x, top, area.w, title_h),
        None,
        Paint::Text { text: playing.title.to_owned(), style: title },
    );
    node.access = Some(Access::new(Role::Heading, spoken));
    if let Some(subtitle) = playing.subtitle {
        let rect = Rect::new(area.x, top + title_h, area.w, sub_h);
        scene.push("title/sub", rect, None, Paint::Text { text: subtitle.to_owned(), style: sub });
    }
}

/// Music's title in the middle of the window, with what it is from under it. It is not read out twice: the top bar
/// has it.
fn music_title(scene: &mut Scene, viewport: &Viewport, size: f32, playing: &Playing<'_>) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let x = inset.left + size * 2.0;
    let wide = width - inset.left - inset.right - size * 4.0;
    let y = height * 0.36;
    let title = TextStyle::new(size * 2.0, WHITE).bold().centered().lines(2);
    scene.push(
        "music/title",
        Rect::new(x, y, wide, size * 5.2),
        None,
        Paint::Text { text: playing.title.to_owned(), style: title },
    );
    if let Some(subtitle) = playing.subtitle {
        let style = TextStyle::new(size * 1.2, WHITE.with_opacity(0.75)).centered();
        let paint = Paint::Text { text: subtitle.to_owned(), style };
        scene.push("music/sub", Rect::new(x, y + size * 5.4, wide, size * 1.8), None, paint);
    }
}

/// What plays next, with the seconds until it does, and the choice to go now or to stay.
fn next_card(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, card: &NextCard<'_>) {
    let (width, _) = viewport.size;
    let inset = viewport.insets;
    let wide = (size * 22.0).min(width - inset.left - inset.right - size * 4.0);
    let high = size * 9.6;
    let rect = Rect::new(width - inset.right - size * 2.0 - wide, inset.top + size * if viewport.tv { 7.6 } else { 8.0 }, wide, high);
    let paint = Paint::Box { fill: Fill::Solid(black(200)), radius: size, border: Some((1.0, theme.border)) };
    // Told in steps of five, so that a screen reader isn't told every second.
    let said = card.seconds.map(|seconds| seconds.div_ceil(5) * 5);
    let label = card.because.unwrap_or("Up next");
    let spoken = match (card.subtitle, said) {
        (Some(sub), Some(secs)) => format!("{label}: {}, {sub}. Next episode in {secs} seconds", card.title),
        (None, Some(secs)) => format!("{label}: {}. Next episode in {secs} seconds", card.title),
        (Some(sub), None) => format!("{label}: {}, {sub}", card.title),
        (None, None) => format!("{label}: {}", card.title),
    };
    let node = scene.push("next-up", rect, None, paint);
    node.access = Some(Access::new(Role::Status, spoken));
    let (x, w) = (rect.x + size, rect.w - size * 2.0);
    let small = TextStyle::new(size * 0.8, WHITE.with_opacity(0.75));
    scene.push(
        "next-up/label",
        Rect::new(x, rect.y + size * 0.7, w, size * 1.1),
        None,
        Paint::Text { text: label.to_owned(), style: small },
    );
    let title = TextStyle::new(size, WHITE).bold();
    scene.push(
        "next-up/title",
        Rect::new(x, rect.y + size * 1.9, w, size * 1.3),
        None,
        Paint::Text { text: card.title.to_owned(), style: title },
    );
    let line = match (card.subtitle, card.seconds) {
        (_, Some(secs)) => format!("Plays in {secs} s"),
        (Some(sub), None) => sub.to_owned(),
        (None, None) => String::new(),
    };
    if !line.is_empty() {
        let style = TextStyle::new(size * 0.85, WHITE.with_opacity(0.85));
        scene.push(
            "next-up/line",
            Rect::new(x, rect.y + size * 3.3, w, size * 1.2),
            None,
            Paint::Text { text: line, style },
        );
    }
    let each = (w - size * 0.6) / 2.0;
    let y = rect.bottom() - size * 3.6;
    let group = Some("player/next-up".to_owned());
    let play = if card.because.is_some() { "Play" } else { "Play now" };
    let (leave, stay) = if card.because.is_some() { ("Dismiss", "Dismiss") } else { ("Cancel", "Cancel, and stay here") };
    let now = Pill {
        off: false,
        key: NEXT_NOW,
        words: play,
        spoken: play,
        rect: Rect::new(x, y, each, size * 2.8),
        action: Action::App(NEXT_NOW),
        fill: theme.accent,
        color: theme.on_accent,
        focus: Some(Focus { order: 9, group: group.clone() }),
    };
    pill(scene, size * 0.9, now);
    let cancel = Pill {
        off: false,
        key: NEXT_CANCEL,
        words: leave,
        spoken: stay,
        rect: Rect::new(x + each + size * 0.6, y, each, size * 2.8),
        action: Action::App(NEXT_CANCEL),
        fill: black(150),
        color: WHITE,
        focus: Some(Focus { order: 10, group }),
    };
    pill(scene, size * 0.9, cancel);
}

/// The bar, a knob on it, and a hundred parts to press, because a press says only what it hit.
pub(crate) fn seek_bar(scene: &mut Scene, theme: &Theme, track: Rect, done: f32, said: (String, Range), size: f32) {
    let (said, range) = said;
    let line = |color| Paint::Box { fill: Fill::Solid(color), radius: 3.0, border: None };
    scene.push("track", track, None, line(WHITE.with_opacity(0.35)));
    let played = Rect { w: track.w * done, ..track };
    if played.w > 6.0 {
        scene.push("done", played, None, line(theme.accent));
    }
    let knob = size * 1.1;
    let at = Rect::new(track.x + track.w * done - knob / 2.0, track.y + track.h / 2.0 - knob / 2.0, knob, knob);
    scene.push("knob", at, None, Paint::Box { fill: Fill::Solid(WHITE), radius: knob / 2.0, border: None });

    // Tall enough to hit with a finger, and the one thing here that left and right step along, so that it's a stop of
    // its own and not part of a row.
    let hit = Rect::new(track.x - knob / 2.0, track.y + track.h / 2.0 - size * 1.2, track.w + knob, size * 2.4);
    let node = scene.push("seek", hit, None, Paint::None);
    node.focus = Some(Focus { order: 3, group: None });
    node.action = Some(Action::App("controls"));
    node.access = Some(Access::new(Role::Slider, "Seek").value(said).range(range));
    let part = track.w / SEEK_PARTS as f32;
    for (at, name) in seek_names().iter().enumerate() {
        let rect = Rect::new(track.x + part * at as f32, hit.y, part, hit.h);
        // For a pointer only: a screen reader has the bar as one slider.
        let node = scene.push(name, rect, None, Paint::None);
        node.action = Some(Action::App(name));
        node.access = Some(Access::hidden());
    }
}

/// Up next, audio, subtitles and speed, in a panel down the right, with the film still going behind it.
fn settings(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, sheet: &Sheet<'_>) {
    list_sheet(scene, viewport, theme, size, sheet, None);
}

/// A panel of one list, with a heading and a button that puts it away. Its lines are the choices of [`choose_name`].
pub(crate) fn list_panel(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    heading: &str,
    rows: &[Row],
    scrolled: Option<f32>,
    close: &'static str,
) {
    let sheet = Sheet { tab: Tab::More, tabs: &[], rows, coming: None, scrolled, grid: false, equalizer: None };
    list_sheet(scene, viewport, theme, watched(viewport), &sheet, Some((heading, close)));
}

/// The name of the line in this place of a list.
pub(crate) fn choose_name(at: usize) -> Option<&'static str> {
    choose_names().get(at).copied()
}

/// `named`: the heading and the button that closes it, for a list with no tabs.
fn list_sheet(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    size: f32,
    sheet: &Sheet<'_>,
    named: Option<(&str, &'static str)>,
) {
    let name = named.map_or("Playback settings", |(name, _)| name);
    let viewport = &stage(&safe(viewport));
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let margin = size;
    let panel_w = (size * if viewport.tv { 27.0 } else { 24.0 }).min(width - inset.left - inset.right - margin * 2.0);
    let (pad, tab_h) = (size, size * 2.8);
    let rows = &sheet.rows[..sheet.rows.len().min(MOST_ROWS)];
    let laid = lay(rows, size, panel_w - pad * 2.0, sheet.grid);
    // As tall as what is in it. The queue draws its own lines, and has the whole height.
    let most_h = height - inset.top - inset.bottom - margin * 2.0;
    let queue = sheet.tab == Tab::Queue && sheet.coming.is_some();
    let around = tab_h + size + pad * 2.0;
    let panel_h = (laid.high + around).min(most_h);
    let panel_h = if queue { most_h } else { panel_h - sliver(&laid, panel_h - around) };
    // Near the thumb on a phone; where there are tabs it hangs from the top, so that they stay where they are.
    let low = sheet.tabs.is_empty() && width < 600.0;
    let top = if low { height - inset.bottom - margin - panel_h } else { inset.top + margin };
    let panel = Rect::new(width - inset.right - margin - panel_w, top, panel_w, panel_h);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    let node = scene.push("sheet", panel, None, paint);
    node.action = Some(Action::App(SHEET));
    node.access = Some(Access::new(Role::Group, name));

    let inner = Rect::new(panel.x + pad, panel.y + pad, panel.w - pad * 2.0, panel.h - pad * 2.0);
    // Tabs share the width, in a row that left and right move along.
    if let Some((heading, close)) = named {
        let wide = size * 6.0;
        let style = TextStyle::new(size * 1.15, theme.text).bold();
        let rect = Rect::new(inner.x, inner.y + (tab_h - size * 1.5) / 2.0, inner.w - wide - size, size * 1.5);
        scene.push("sheet/heading", rect, None, Paint::Text { text: heading.into(), style }).access =
            Some(Access::new(Role::Heading, heading));
        let button = Pill {
            off: false,
            key: close,
            words: "Close",
            spoken: "Close",
            rect: Rect::new(inner.right() - wide, inner.y, wide, tab_h),
            action: Action::App(close),
            fill: raised(theme),
            color: theme.text,
            focus: Some(Focus { order: 1, group: Some("sheet/tabs".into()) }),
        };
        pill(scene, size, button);
    }
    let count = sheet.tabs.len().max(1);
    let each = (inner.w - size * 0.5 * (count - 1) as f32) / count as f32;
    let strip = scene.push("sheet/tabs", Rect::new(inner.x, inner.y, inner.w, tab_h), None, Paint::None);
    strip.access = named.is_none().then(|| Access::new(Role::TabList, name));
    let strip = strip.id;
    let tab_text = if count > 3 { size * 0.75 } else { size * 0.95 };
    for (at, tab) in sheet.tabs.iter().enumerate() {
        let rect = Rect::new(inner.x + at as f32 * (each + size * 0.5), inner.y, each, tab_h);
        let on = *tab == sheet.tab;
        let (fill, color) = if on { (theme.accent, theme.on_accent) } else { (theme.background, theme.text) };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: tab_h / 2.0, border: Some((1.0, theme.border)) };
        let node = scene.push(tab.key(), rect, None, paint);
        node.focus = Some(Focus { order: at as u32 + 1, group: Some("sheet/tabs".into()) });
        node.action = Some(Action::App(tab.key()));
        node.access = Some(Access::new(Role::Tab, tab.label()).selected(on).inside(strip).at(at + 1, count));
        let style = TextStyle::new(tab_text, color).bold().centered();
        let inside = Rect::new(rect.x, rect.y + (tab_h - tab_text * 1.3) / 2.0, rect.w, tab_text * 1.3);
        scene.push(&format!("{}/label", tab.key()), inside, None, Paint::Text { text: tab.label().into(), style });
    }

    // The list scrolls when it's longer than the panel.
    let list = Rect::new(inner.x, inner.y + tab_h + size, inner.w, inner.bottom() - inner.y - tab_h - size);
    if let (Tab::Queue, Some(coming)) = (sheet.tab, &sheet.coming) {
        coming_list(scene, theme, size, list, coming, sheet.scrolled);
        return;
    }
    let (row_h, between) = (size * 2.8, size * 0.4);
    let pitch = row_h + between;
    let Laid { head, places, across, high: at_y } = laid;
    let content = at_y.max(list.h.min(pitch));
    let most = (content - list.h).max(0.0);
    // What is chosen, or else the first line there is to press.
    let chosen = rows
        .iter()
        .position(|row| row.chosen && row.look != Look::Text)
        .or_else(|| rows.iter().position(|row| row.works && !row.label.starts_with('‹')))
        .or_else(|| rows.iter().position(|row| row.works))
        .unwrap_or(0);
    let chosen_top = places.get(chosen).map_or(0.0, |place| place.1);
    // It starts at its top, unless what is chosen would be out of sight there.
    let start = if chosen_top + pitch <= list.h { 0.0 } else { chosen_top - pitch };
    let offset = sheet.scrolled.unwrap_or(start).clamp(0.0, most);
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
    if rows.is_empty() {
        let words = "Nothing here to choose from.";
        let style = TextStyle::new(size, theme.text_secondary).lines(2);
        let rect = Rect::new(0.0, 0.0, list.w, size * 3.0);
        scene.push("sheet/none", rect, scroller, Paint::Text { text: words.into(), style }).access =
            Some(Access::new(Role::Text, words));
    }
    let names = choose_names();
    if let Some(top) = head {
        let words = player_menus::SIZE_WORDS;
        let style = TextStyle::new(size * 0.9, theme.text_secondary).bold();
        let rect = Rect::new(size * 0.5, top, list.w - size, size * 1.3);
        scene.push("sheet/sizes", rect, scroller, Paint::Text { text: words.into(), style }).access =
            Some(Access::new(Role::Heading, words));
    }
    let group = choices(scene, "sheet/choices", list, None, named.map_or(sheet.tab.label(), |(name, _)| name));
    let mut order = 10_u32;
    for (at, row) in rows.iter().enumerate() {
        let (left, top, wide, high) = places[at];
        let rect = Rect::new(left, top, wide, high);
        if row.look == Look::Text {
            // Words only: nothing to press, and read out where they stand.
            let spoken = match &row.detail {
                Some(detail) => format!("{}: {detail}", row.label),
                None => row.label.clone(),
            };
            let node = scene.push(names[at], rect, scroller, Paint::None);
            node.access = Some(Access::new(Role::Text, spoken));
            let style = TextStyle::new(size * 0.9, theme.text_secondary).lines(2);
            let (label_w, detail_w) = shares(row, rect.w - size, size);
            // One line stands in the middle of its row, two fill it.
            let tall = |words: &str, wide: f32| if about_wide(words, size * 0.9) > wide { 2.4 } else { 1.2 } * size;
            let high = tall(&row.label, label_w);
            let inside = Rect::new(rect.x + size * 0.5, rect.y + (rect.h - high) / 2.0, label_w, high);
            scene.push(
                &format!("{}/label", names[at]),
                inside,
                scroller,
                Paint::Text { text: row.label.clone(), style },
            );
            if let Some(detail) = &row.detail {
                let mut style = TextStyle::new(size * 0.9, theme.text).lines(2);
                style.align = Align::Right;
                let high = tall(detail, detail_w);
                let left = rect.right() - size * 0.5 - detail_w;
                let inside = Rect::new(left, rect.y + (rect.h - high) / 2.0, detail_w, high);
                scene.push(
                    &format!("{}/detail", names[at]),
                    inside,
                    scroller,
                    Paint::Text { text: detail.clone(), style },
                );
            }
            continue;
        }
        if row.look == Look::Field {
            let written = row.detail.as_deref().unwrap_or_default();
            let shown = if written.is_empty() { row.label.as_str() } else { written };
            let focus = Focus { order, group: None };
            order += 1;
            let field =
                Typed { key: playing::FIND, label: &row.label, shown, spoken: written.to_owned(), rect, focus, scroller };
            typed(scene, theme, size, field);
            continue;
        }
        let (fill, color) = match (row.chosen && row.look != Look::Link, row.works) {
            (true, _) => (theme.accent, theme.on_accent),
            (false, true) => (theme.background, theme.text),
            (false, false) => (theme.background, theme.text_secondary),
        };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.6, border: Some((1.0, theme.border)) };
        let node = scene.push(names[at], rect, scroller, paint);
        node.focus = Some(Focus { order, group: None });
        order += 1;
        node.action = row.works.then_some(Action::App(names[at]));
        let access = match row.look {
            Look::Radio => Access::new(Role::Radio, row.label.as_str()).checked(row.chosen).inside(group),
            Look::Switch => Access::new(Role::Switch, row.label.as_str()).checked(row.chosen),
            Look::Link | Look::Text | Look::Field => match &row.detail {
                Some(detail) => Access::new(Role::Button, row.label.as_str()).value(detail.as_str()),
                None => Access::new(Role::Button, row.label.as_str()),
            },
        };
        node.access = Some(access.disabled(!row.works).at(at + 1, rows.len()));
        let style = TextStyle::new(size, color).bold();
        let tile = across > 1 && row.look == Look::Radio;
        if tile && let Some(url) = &row.picture {
            // The picture, with what it is and when under it.
            let paint = Paint::Image { url: url.clone(), fill: true, radius: size * 0.4, placeholder: theme.border };
            let edge = size * 0.3;
            let inside = Rect::new(rect.x + edge, rect.y + edge, rect.w - edge * 2.0, rect.h - size * 2.2 - edge);
            scene.push(&format!("{}/picture", names[at]), inside, scroller, paint);
            let line = Rect::new(rect.x + size * 0.5, rect.bottom() - size * 1.7, rect.w - size, size * 1.3);
            let label = Rect::new(line.x, line.y, line.w * 0.6, line.h);
            scene.push(&format!("{}/label", names[at]), label, scroller, Paint::Text { text: row.label.clone(), style });
            if let Some(detail) = &row.detail {
                let mut style = TextStyle::new(size * 0.8, color);
                style.align = Align::Right;
                let inside = Rect::new(line.x + line.w * 0.6, line.y, line.w * 0.4, line.h);
                scene.push(&format!("{}/detail", names[at]), inside, scroller, Paint::Text { text: detail.clone(), style });
            }
            continue;
        }
        if let Some(word) = size_word(row) {
            // Its name is over the row, so it says only how large.
            let inside = Rect::new(rect.x, rect.y + (row_h - size * 1.3) / 2.0, rect.w, size * 1.3);
            let style = TextStyle::new(size * 0.9, color).bold().centered();
            scene.push(&format!("{}/label", names[at]), inside, scroller, Paint::Text { text: word.into(), style });
            continue;
        }
        let before = if let Some(url) = &row.picture {
            let paint = Paint::Image { url: url.clone(), fill: true, radius: size * 0.4, placeholder: theme.border };
            let wide = (row_h - size * 0.4) * 16.0 / 9.0;
            let at_head = Rect::new(rect.x + size * 0.2, rect.y + size * 0.2, wide, row_h - size * 0.4);
            scene.push(&format!("{}/picture", names[at]), at_head, scroller, paint);
            wide
        } else {
            0.0
        };
        let edge = if tile { size * 0.6 } else { size };
        let (label_w, detail_w) = shares(row, rect.w - edge * 2.0, size);
        let label_w = if before > 0.0 { rect.w * 0.8 - size - before } else { label_w };
        let inside = Rect::new(rect.x + edge + before, rect.y + (row_h - size * 1.3) / 2.0, label_w, size * 1.3);
        scene.push(&format!("{}/label", names[at]), inside, scroller, Paint::Text { text: row.label.clone(), style });
        if let Some(detail) = &row.detail {
            let mut style = TextStyle::new(size * 0.9, color);
            style.align = Align::Right;
            let wide = detail_w;
            let inside = Rect::new(rect.right() - edge - wide, rect.y + (row_h - size * 1.2) / 2.0, wide, size * 1.2);
            scene.push(&format!("{}/detail", names[at]), inside, scroller, Paint::Text { text: detail.clone(), style });
        }
    }
    let first = rows.get(chosen).filter(|row| row.look != Look::Text).map_or(Tab::Audio.key(), |_| names[chosen]);
    scene.default_focus = Some(NodeId::of(first));
}

/// Where the lines of a list stand (left edge, top, width and height), how many are beside each other, and how tall
/// they are together.
struct Laid {
    /// Where the name over the subtitle sizes stands, when there are sizes.
    head: Option<f32>,
    places: Vec<(f32, f32, f32, f32)>,
    across: usize,
    high: f32,
}

/// How much shorter a list this tall is better drawn, so that the line cut off at its foot shows enough of itself to
/// say that there is more.
fn sliver(laid: &Laid, room: f32) -> f32 {
    if laid.high <= room {
        return 0.0;
    }
    // The lowest line that starts in the room. Lines don't always stand in the order of their rows.
    let lowest = |under: f32| {
        let places = laid.places.iter().enumerate().filter(|(_, place)| place.1 < under);
        places.max_by(|a, b| a.1.1.total_cmp(&b.1.1)).map(|(at, _)| at)
    };
    let Some(last) = lowest(room) else { return 0.0 };
    let shows = |at: usize| (room - laid.places[at].1) / laid.places[at].3.max(1.0);
    if shows(last) >= 0.4 {
        return 0.0;
    }
    // The line before it is the one to cut, then.
    let top = laid.places[last].1;
    let before = lowest(top).map(|at| laid.places[at]);
    before.map_or(0.0, |place| (room - place.1 - place.3 * 0.6).max(0.0))
}

/// What is said instead of the sizes for subtitles that are pictures.
pub const PICTURE_SIZE: &str = "These subtitles are pictures, so their size can't be changed.";

/// "Large" out of a row that sets the subtitle size.
fn size_word(row: &Row) -> Option<&str> {
    row.label.strip_suffix(player_menus::SIZE_WORDS)?.strip_suffix(" text · ")
}

fn lay(rows: &[Row], size: f32, room: f32, grid: bool) -> Laid {
    let (row_h, between) = (size * 2.8, size * 0.4);
    // A line of words alone may be long: it takes two lines of room.
    let tall_text = |row: &Row| {
        row.look == Look::Text && row.detail.is_none() && about_wide(&row.label, size * 0.9) > room - size
    };
    let tile_w = (room - between) / 2.0;
    // Two beside each other only where every one can be read whole. The guess at a width is a little long.
    let whole = |row: &Row| {
        let words = about_wide(&row.label, size) * 0.9;
        let detail = row.detail.as_deref().map_or(0.0, |detail| about_wide(detail, size * 0.9) * 0.9 + size * 0.6);
        row.look != Look::Radio || row.picture.is_some() || size_word(row).is_some() || words + detail <= tile_w - size * 1.2
    };
    let across = if grid && room >= size * 18.0 && rows.iter().all(whole) { 2 } else { 1 };
    // Tiles share a line; anything else has its own.
    let mut places: Vec<(f32, f32, f32, f32)> = Vec::with_capacity(rows.len());
    let (mut at_y, mut column, mut line_h) = (0.0_f32, 0_usize, 0.0_f32);
    // Subtitle sizes, or why there are none, stand over the tracks, so that they are seen without scrolling past
    // every language: under their name, side by side.
    let sizes = rows.iter().filter(|row| size_word(row).is_some()).count();
    let beside = if room >= size * 16.0 { 4 } else { 2 };
    let head = (sizes > 0).then_some(0.0);
    let chip = (room - between * (beside - 1) as f32) / beside as f32;
    let sizes_top = if sizes > 0 { size * 1.8 } else { 0.0 };
    let band = if sizes > 0 { sizes_top + sizes.div_ceil(beside) as f32 * (row_h + between) } else { 0.0 };
    at_y += band;
    let note_top = at_y;
    let notes: f32 = rows.iter().filter(|row| row.label == PICTURE_SIZE).map(|_| size * 3.6 + between).sum();
    at_y += notes;
    let mut nth = 0;
    for row in rows {
        if size_word(row).is_some() {
            let (line, place) = (nth / beside, nth % beside);
            let left = place as f32 * (chip + between);
            places.push((left, sizes_top + line as f32 * (row_h + between), chip, row_h));
            nth += 1;
            continue;
        }
        if row.label == PICTURE_SIZE {
            places.push((0.0, note_top, room, size * 3.6));
            continue;
        }
        let tile = across > 1 && row.look == Look::Radio;
        if !tile && column > 0 {
            at_y += line_h + between;
            (column, line_h) = (0, 0.0);
        }
        let high = match () {
            () if tall_text(row) => size * 3.6,
            () if tile && row.picture.is_some() => tile_w * 9.0 / 16.0 + size * 2.4,
            () => row_h,
        };
        let (left, wide) = if tile { (column as f32 * (tile_w + between), tile_w) } else { (0.0, room) };
        places.push((left, at_y, wide, high));
        line_h = line_h.max(high);
        column += 1;
        if !tile || column == across {
            at_y += line_h + between;
            (column, line_h) = (0, 0.0);
        }
    }
    if column > 0 {
        at_y += line_h + between;
    }
    // Nothing in it is said in words, which take a line and a half.
    Laid { head, places, across, high: if rows.is_empty() { size * 3.0 } else { (at_y - between).max(row_h) } }
}

/// How a line's room is shared between its words and what stands at its end, which takes only what it needs. Where both
/// are long the words keep a little more than half.
fn shares(row: &Row, room: f32, size: f32) -> (f32, f32) {
    let Some(detail) = &row.detail else { return (room, 0.0) };
    let gap = size * 0.6;
    let spare = room - gap - about_wide(&row.label, size) - size * 0.4;
    let wide = (about_wide(detail, size * 0.9) + size * 0.4).min(spare.max(room * 0.45));
    (room - gap - wide, wide)
}

/// The names of the buttons of the queue's entries, each made once, as many as the queue has been long.
fn entry_name(kind: usize, at: usize) -> &'static str {
    use std::sync::Mutex;
    static NAMES: [Mutex<Vec<&'static str>>; 4] = [const { Mutex::new(Vec::new()) }; 4];
    const PREFIXES: [&str; 4] = [QUEUE_PLAY, QUEUE_UP, QUEUE_DOWN, QUEUE_REMOVE];
    let mut names = NAMES[kind].lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    while names.len() <= at {
        let name = format!("{}{}", PREFIXES[kind], names.len());
        names.push(Box::leak(name.into_boxed_str()));
    }
    names[at]
}

/// What a button of an entry is, and which entry: `None` for any other name.
pub fn entry_button(name: &str) -> Option<(EntryButton, usize)> {
    [
        (QUEUE_PLAY, EntryButton::Play),
        (QUEUE_UP, EntryButton::Up),
        (QUEUE_DOWN, EntryButton::Down),
        (QUEUE_REMOVE, EntryButton::Remove),
    ]
    .into_iter()
    .find_map(|(prefix, button)| Some((button, numbered_by(name, prefix)?)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryButton {
    Play,
    Up,
    Down,
    Remove,
}

/// The Up next tab's body: Shuffle and Repeat, then each entry with the buttons that move it.
fn coming_list(scene: &mut Scene, theme: &Theme, size: f32, list: Rect, coming: &Coming<'_>, scrolled: Option<f32>) {
    let (row_h, between) = (size * 3.4, size * 0.4);
    let pitch = row_h + between;
    let small = size * 2.8;
    let shown = &coming.entries[..coming.entries.len().min(MOST_ENTRIES)];
    let mut y = 0.0_f32;
    // Shuffle and Repeat at the head, then a line when nothing is left, then the entries.
    let note_h = if coming.note.is_some() { size * 3.4 } else { 0.0 };
    let head = 2.0 * (size * 2.8 + between) + note_h + if coming.last { size * 2.0 } else { 0.0 } + size * 0.4;
    let content = head + shown.len() as f32 * pitch + if coming.more > 0 { size * 2.0 } else { 0.0 };
    let most = (content - list.h).max(0.0);
    let now = shown.iter().position(|entry| entry.standing == Standing::Now).unwrap_or(0);
    let offset = scrolled.unwrap_or((head + now as f32 * pitch - pitch).max(0.0)).clamp(0.0, most);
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

    let mode_h = size * 2.8;
    let mut order = 10_u32;
    let mut mode = |scene: &mut Scene, key: &str, words: &str, on: bool, switch: bool, y: &mut f32| {
        let rect = Rect::new(0.0, *y, list.w, mode_h);
        let (fill, color) = if on { (theme.accent, theme.on_accent) } else { (theme.background, theme.text) };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.6, border: Some((1.0, theme.border)) };
        let node = scene.push(key, rect, scroller, paint);
        node.focus = Some(Focus { order, group: None });
        node.action = Some(Action::App(match key {
            SHUFFLE => SHUFFLE,
            _ => REPEAT,
        }));
        let role = if switch { Role::Switch } else { Role::Button };
        let mut access = Access::new(role, words);
        if switch {
            access = access.checked(on);
        }
        node.access = Some(access);
        order += 1;
        let style = TextStyle::new(size, color).bold();
        let inside = Rect::new(rect.x + size, rect.y + (mode_h - size * 1.3) / 2.0, rect.w - size * 2.0, size * 1.3);
        scene.push(&format!("{key}/label"), inside, scroller, Paint::Text { text: words.to_owned(), style });
        *y += mode_h + between;
    };
    mode(scene, SHUFFLE, "Shuffle", coming.shuffle, true, &mut y);
    let repeat = format!("Repeat: {}", coming.repeat);
    mode(scene, REPEAT, &repeat, coming.repeat != "off", false, &mut y);
    if let Some(note) = coming.note {
        let style = TextStyle::new(size * 0.9, theme.danger).lines(2);
        let rect = Rect::new(size * 0.2, y + size * 0.2, list.w - size * 0.4, size * 2.6);
        scene.push("queue/note", rect, scroller, Paint::Text { text: note.to_owned(), style }).access =
            Some(Access::new(Role::Alert, note));
        y += note_h;
    }
    if coming.last {
        let words = "Nothing plays after this.";
        let style = TextStyle::new(size * 0.95, theme.text_secondary);
        let rect = Rect::new(size * 0.2, y + size * 0.2, list.w, size * 1.4);
        scene.push("queue/none", rect, scroller, Paint::Text { text: words.into(), style }).access =
            Some(Access::new(Role::Text, words));
    }
    y = head;

    let group = scene.push("queue/list", list, None, Paint::None);
    group.access = Some(Access::new(Role::List, "Up next"));
    let group = group.id;
    let count = coming.entries.len();
    let mut focus_now = None;
    for (at, entry) in shown.iter().enumerate() {
        let (play, up, down, remove) = (entry_name(0, at), entry_name(1, at), entry_name(2, at), entry_name(3, at));
        let now = entry.standing == Standing::Now;
        let buttons = if now { 0.0 } else { (small + size * 0.3) * 3.0 };
        let main = Rect::new(0.0, y, list.w - buttons, row_h);
        let (fill, ink, dim) = match entry.standing {
            Standing::Now => (theme.accent, theme.on_accent, theme.on_accent),
            Standing::Played => (theme.background, theme.text_secondary, theme.text_secondary),
            Standing::Coming => (theme.background, theme.text, theme.text_secondary),
        };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.6, border: Some((1.0, theme.border)) };
        let node = scene.push(play, main, scroller, paint);
        node.focus = Some(Focus { order: order + at as u32 * 4, group: None });
        node.action = (!now).then_some(Action::App(play));
        let spoken = if now { format!("Now playing: {}", entry.line) } else { format!("Play {}", entry.line) };
        let mut access = Access::new(Role::Button, spoken).inside(group).at(at + 1, count);
        access.selected = now;
        node.access = Some(access);
        if now {
            focus_now = Some(NodeId::of(play));
        }
        let wide = main.w - size * 2.0;
        let title = TextStyle::new(size, ink).bold();
        scene.push(
            &format!("{play}/title"),
            Rect::new(main.x + size, y + size * 0.4, wide, size * 1.3),
            scroller,
            Paint::Text { text: entry.title.clone(), style: title },
        );
        let sub = match (&entry.subtitle, now) {
            (Some(subtitle), true) => Some(format!("{subtitle} · Now playing")),
            (Some(subtitle), false) => Some(subtitle.clone()),
            (None, true) => Some("Now playing".to_owned()),
            (None, false) => None,
        };
        if let Some(sub) = sub {
            let style = TextStyle::new(size * 0.85, dim);
            scene.push(
                &format!("{play}/sub"),
                Rect::new(main.x + size, y + size * 1.9, wide, size * 1.2),
                scroller,
                Paint::Text { text: sub, style },
            );
        }
        if !now {
            let mut x = main.right() + size * 0.3;
            let small_button = |scene: &mut Scene,
                                key: &'static str,
                                glyph: &str,
                                spoken: String,
                                off: bool,
                                x: f32,
                                n: u32| {
                let rect = Rect::new(x, y + (row_h - small) / 2.0, small, small);
                let (fill, ink) = if off {
                    (theme.background.with_opacity(0.45), theme.text_secondary.with_opacity(0.45))
                } else {
                    (theme.background, theme.text)
                };
                let paint =
                    Paint::Box { fill: Fill::Solid(fill), radius: small / 2.0, border: Some((1.0, theme.border)) };
                let node = scene.push(key, rect, scroller, paint);
                node.focus = Some(Focus { order: order + at as u32 * 4 + n, group: None });
                node.action = (!off).then_some(Action::App(key));
                node.access = Some(Access::new(Role::Button, spoken).disabled(off).inside(group));
                let style = TextStyle::new(size, ink).bold().centered();
                let inside = Rect::new(rect.x, rect.y + (small - size * 1.3) / 2.0, small, size * 1.3);
                scene.push(&format!("{key}/label"), inside, scroller, Paint::Text { text: glyph.to_owned(), style });
            };
            small_button(scene, up, "↑", format!("Move {} up", entry.line), at == 0, x, 1);
            x += small + size * 0.3;
            small_button(scene, down, "↓", format!("Move {} down", entry.line), at + 1 == count, x, 2);
            x += small + size * 0.3;
            small_button(scene, remove, "×", format!("Remove {}", entry.line), false, x, 3);
        }
        y += pitch;
    }
    if coming.more > 0 {
        let words = format!("{} more not shown", coming.more);
        let style = TextStyle::new(size * 0.9, theme.text_secondary);
        let rect = Rect::new(size * 0.2, y + size * 0.2, list.w, size * 1.4);
        scene.push("queue/more", rect, scroller, Paint::Text { text: words.clone(), style }).access =
            Some(Access::new(Role::Text, words.clone()));
    }
    scene.default_focus = focus_now.or(Some(NodeId::of(SHUFFLE)));
}

/// Opens the arranging of a page.
pub const CUSTOMISE: &str = "customise";
pub const UNDO: &str = "customise/undo";
pub const RESET: &str = "customise/reset";
pub const DONE: &str = "customise/done";
pub const FOR_ME: &str = "customise/me";
pub const FOR_EVERYONE: &str = "customise/everyone";
pub const REDO: &str = "customise/redo";
pub const GROUPED: &str = "customise/grouped";
pub const SCROLLS: &str = "customise/scrolls";
/// The arrangements this device keeps: the field for a name or a shared one, and what is done with it.
pub const MINE: &str = "customise/mine";
pub const MINE_KEEP: &str = "customise/mine/keep";
pub const MINE_IMPORT: &str = "customise/mine/import";
/// Puts this page, the others and the menu back.
pub const RESET_ALL: &str = "customise/reset-all";
/// A kept arrangement's buttons: these and its place in the list.
pub const MINE_KINDS: [&str; 3] = ["mine/use/", "mine/share/", "mine/delete/"];

pub fn mine_name(kind: usize, at: usize) -> Option<&'static str> {
    static NAMES: [OnceLock<Vec<&'static str>>; 3] = [const { OnceLock::new() }; 3];
    numbered(&NAMES[kind], MINE_KINDS[kind], crate::customise::MOST_MINE).get(at).copied()
}

/// The buttons of a section's lines are named by what they do and the section's place in the list.
pub const ROW_KINDS: [&str; 10] = [
    "row/up/",
    "row/down/",
    "row/hide/",
    "row/pin/",
    "row/small/",
    "row/medium/",
    "row/large/",
    "row/carry/",
    "row/tab/",
    "row/top/",
];
pub const UP: usize = 0;
pub const DOWN: usize = 1;
pub const HIDE: usize = 2;
pub const PIN: usize = 3;
/// The three card sizes follow, in the order of [`Size::ALL`].
pub const SIZES: usize = 4;
/// Picks the section up, or puts it down.
pub const CARRY: usize = 7;
pub const TAB: usize = 8;
pub const TOP: usize = 9;

fn row_names(kind: usize) -> &'static [&'static str] {
    static NAMES: [OnceLock<Vec<&'static str>>; 10] = [const { OnceLock::new() }; 10];
    numbered(&NAMES[kind], ROW_KINDS[kind], MOST_ROWS)
}

/// The name of the button of one kind on the section in this place.
pub fn row_name(kind: usize, at: usize) -> Option<&'static str> {
    row_names(kind).get(at).copied()
}

/// What a button of a section's line is, and which section: `None` for any other name.
pub fn row_button(name: &str) -> Option<(usize, usize)> {
    ROW_KINDS.iter().enumerate().find_map(|(kind, prefix)| Some((kind, numbered_by(name, prefix)?)))
}

/// The most presets the list offers.
pub const MOST_PRESETS: usize = 16;
/// A preset's button is named by this and its place in the list the page offers.
pub const PRESET: &str = "customise/preset/";

/// The name of the button of the preset in this place.
pub fn preset_name(at: usize) -> Option<&'static str> {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, PRESET, MOST_PRESETS).get(at).copied()
}

pub fn density_key(density: Density) -> &'static str {
    match density {
        Density::Compact => "density/compact",
        Density::Comfortable => "density/comfortable",
        Density::Spacious => "density/spacious",
    }
}

/// The choices that are one of each other: a node of no size of its own, that holds them for a screen reader.
pub(crate) fn choices(
    scene: &mut Scene,
    key: &str,
    rect: Rect,
    scroller: Option<usize>,
    label: impl Into<String>,
) -> NodeId {
    let node = scene.push(key, rect, scroller, Paint::None);
    node.access = Some(Access::new(Role::RadioGroup, label));
    node.id
}

/// A rounded button with words in it, in the style of the screens of the app.
pub(crate) struct Chip<'a> {
    pub(crate) key: &'static str,
    pub(crate) words: &'a str,
    pub(crate) spoken: String,
    pub(crate) rect: Rect,
    pub(crate) works: bool,
    /// `None` for a button; for one of several choices, whether it is the one chosen.
    pub(crate) chosen: Option<bool>,
    /// The choices it is one of, when it is one.
    pub(crate) group: Option<NodeId>,
    pub(crate) focus: Focus,
    pub(crate) scroller: Option<usize>,
    /// The colours when it's neither chosen nor the main one.
    pub(crate) plain: (Rgba, Rgba),
}

pub(crate) fn chip(scene: &mut Scene, theme: &Theme, size: f32, chip: Chip<'_>) {
    let Chip { key, words, spoken, rect, works, chosen, group, focus, scroller, plain } = chip;
    let (fill, ink) = match (chosen == Some(true), works) {
        (true, _) => (theme.accent, theme.on_accent),
        (false, true) => plain,
        (false, false) => (plain.0, theme.text_secondary),
    };
    let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: Some((1.0, theme.border)) };
    let node = scene.push(key, rect, scroller, paint);
    node.focus = Some(focus);
    node.action = works.then_some(Action::App(key));
    let access = match chosen {
        Some(on) => Access::new(Role::Radio, spoken).checked(on),
        None => Access::new(Role::Button, spoken),
    };
    let access = if let Some(group) = group { access.inside(group) } else { access };
    node.access = Some(access.disabled(!works));
    let style = TextStyle::new(size * 0.9, ink).bold().centered();
    let inside = Rect::new(rect.x, rect.y + (rect.h - size * 1.2) / 2.0, rect.w, size * 1.2);
    scene.push(&format!("{key}/label"), inside, scroller, Paint::Text { text: words.into(), style });
}

/// Buttons side by side across a width, all as wide as each other.
pub(crate) fn across(x: f32, y: f32, width: f32, height: f32, gap: f32, count: usize) -> impl Iterator<Item = Rect> {
    let each = (width - gap * count.saturating_sub(1) as f32) / count.max(1) as f32;
    (0..count).map(move |at| Rect::new(x + at as f32 * (each + gap), y, each, height))
}

/// Arranging a page: each section with what can be done to it, the page's density, and Undo, Reset and Done.
pub fn customise(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Customise) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 34.0);
    let mut scene = Scene::new("Customize", viewport.size, theme);
    let (chip_h, gap) = (size * 2.6, size * 0.5);
    let plain = (theme.card, theme.text);
    let mut y = viewport.insets.top + size;

    let words = format!("Customize {}", view.title);
    let style = TextStyle::new(size * 1.4, theme.text).bold().lines(2);
    let height = text.measure(&words, &style, width).height;
    let paint = Paint::Text { text: words.clone(), style };
    scene.push("customise/title", Rect::new(x, y, width, height), None, paint).access =
        Some(Access::new(Role::Heading, words));
    y += height + size * 0.8;

    let working = !view.busy && !view.loading;
    let mut order = 0;
    let mut next_focus = |group: &str| {
        order += 1;
        Focus { order, group: Some(group.to_owned()) }
    };
    if view.admin {
        let scopes = [(FOR_ME, "For me", PersonalFor::Me), (FOR_EVERYONE, "For everyone", PersonalFor::Everyone)];
        let group = choices(&mut scene, "customise/scope", Rect::new(x, y, width, chip_h), None, "Who it is for");
        for (rect, (key, words, scope)) in across(x, y, width, chip_h, gap, scopes.len()).zip(scopes) {
            let focus = next_focus("customise/scope");
            let chosen = view.scope == scope;
            chip(
                &mut scene,
                theme,
                size,
                Chip {
                    key,
                    words,
                    spoken: words.into(),
                    rect,
                    works: working,
                    chosen: Some(chosen),
                    group: Some(group),
                    focus,
                    scroller: None,
                    plain,
                },
            );
        }
        y += chip_h + size * 0.8;
    }
    if view.allow.density {
        let style = TextStyle::new(size * 0.85, theme.text_secondary);
        scene.push(
            "customise/density",
            Rect::new(x, y, width, size * 1.2),
            None,
            Paint::Text { text: "Density".into(), style },
        );
        y += size * 1.4;
        let group = choices(&mut scene, "customise/densities", Rect::new(x, y, width, chip_h), None, "Density");
        for (rect, density) in across(x, y, width, chip_h, gap, Density::ALL.len()).zip(Density::ALL) {
            let focus = next_focus("customise/density");
            let spoken = format!("Density {}", density.label());
            let chosen = view.now.density == density;
            let (key, words) = (density_key(density), density.label());
            chip(
                &mut scene,
                theme,
                size,
                Chip {
                    key,
                    words,
                    spoken,
                    rect,
                    works: working,
                    chosen: Some(chosen),
                    group: Some(group),
                    focus,
                    scroller: None,
                    plain,
                },
            );
        }
        y += chip_h + size * 0.8;
    }

    if view.allow.group || view.allow.overflow {
        let mut turns = Vec::new();
        if view.allow.group {
            turns.push((GROUPED, "Under headings", view.now.grouped));
        }
        if view.allow.overflow {
            turns.push((SCROLLS, "Scroll instead of More", view.now.scrolls));
        }
        for (rect, (key, words, on)) in across(x, y, width, chip_h, gap, turns.len()).zip(turns) {
            let focus = next_focus("customise/turns");
            let shown = if on { format!("✓ {words}") } else { words.to_owned() };
            let paint = Chip {
                key,
                words: &shown,
                spoken: words.into(),
                rect,
                works: working,
                chosen: Some(on),
                group: None,
                focus,
                scroller: None,
                plain,
            };
            chip(&mut scene, theme, size, paint);
            if let Some(access) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of(key)) {
                access.access = Some(Access::new(Role::Switch, words).checked(on).disabled(!working));
            }
        }
        y += chip_h + size * 0.8;
    }

    // What there is to say, and the buttons that end it, at the foot.
    let bar_y = viewport.size.1 - viewport.insets.bottom - size - chip_h;
    let mut foot = bar_y;
    if let Some(note) = &view.note {
        let style = TextStyle::new(size * 0.95, theme.danger).lines(3);
        let height = text.measure(note, &style, width).height;
        foot -= height + size * 0.6;
        let paint = Paint::Text { text: note.clone(), style };
        scene.push("customise/note", Rect::new(x, foot, width, height), None, paint).access =
            Some(Access::new(Role::Alert, note.as_str()));
    }
    let scope_words = if view.scope == PersonalFor::Everyone { "for everyone" } else { "for me" };
    let bar = [
        (UNDO, "Undo", "Undo the last change".to_owned(), view.can_undo() && working, false),
        (REDO, "Redo", "Do the change again".to_owned(), view.can_redo() && working, false),
        (RESET, "Reset", format!("Reset this page {scope_words} to how it was"), working, false),
        (DONE, "Done", "Done".to_owned(), working, true),
    ];
    for (rect, (key, words, spoken, works, main)) in across(x, bar_y, width, chip_h, gap, bar.len()).zip(bar) {
        let focus = Focus { order: 100_000 + rect.x as u32, group: Some("customise/bar".into()) };
        let colours = if main { (theme.accent, theme.on_accent) } else { plain };
        chip(
            &mut scene,
            theme,
            size,
            Chip { key, words, spoken, rect, works, chosen: None, group: None, focus, scroller: None, plain: colours },
        );
    }

    // The sections, in a list that scrolls when it's longer than the room.
    let list = Rect::new(x, y, width, (foot - size * 0.6 - y).max(chip_h));
    let (pad, between) = (size * 0.7, size * 0.6);
    let rows = &view.now.rows[..view.now.rows.len().min(MOST_ROWS)];
    let title_h = size * 1.4;
    let height_of = |row: &Line| {
        let off = matches!(row.top, Some((_, false)));
        let lines = usize::from(!row.locked && !off && (view.allow.reorder || view.allow.hide || view.allow.pin))
            + usize::from(!row.locked && row.size.is_some())
            + usize::from(!row.tabs.is_empty())
            + usize::from(row.top.is_some());
        pad * 2.0 + title_h + lines as f32 * (chip_h + gap)
    };
    // Presets, when the page has any and lets sections move or hide, are the first card of the list.
    let presets = if view.can_preset() { &view.presets()[..view.presets().len().min(MOST_PRESETS)] } else { &[] };
    let presets_h =
        if presets.is_empty() { 0.0 } else { pad * 2.0 + title_h + presets.len() as f32 * (chip_h + gap) + between };
    let mine_h = pad * 2.0 + title_h + size * 3.0 + (chip_h + gap) * (view.mine.len() as f32 + 2.0) + between;
    let rows_h = rows.iter().map(|row| height_of(row) + between).sum::<f32>().max(list.h.min(chip_h));
    let content: f32 = presets_h + rows_h + mine_h;
    let most = (content - list.h).max(0.0);
    scene.scrollers.push(Scroller {
        id: NodeId::of("customise/list"),
        parent: None,
        viewport: list,
        axis: Axis::Vertical,
        content,
        offset: view.scrolled.unwrap_or(0.0).clamp(0.0, most),
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    let mut top = 0.0;
    let mut first = None;
    if !presets.is_empty() {
        let card = Rect::new(0.0, 0.0, list.w, presets_h - between);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.8, border: Some((1.0, theme.border)) };
        scene.push("customise/presets", card, scroller, paint).access =
            Some(Access::new(Role::Group, "Presets"));
        let inner = Rect::new(pad, pad, list.w - pad * 2.0, title_h);
        let paint = Paint::Text { text: "Start from a preset".into(), style: TextStyle::new(size, theme.text).bold() };
        scene.push("customise/presets/title", inner, scroller, paint).access =
            Some(Access::new(Role::Heading, "Start from a preset"));
        let mut line = pad + title_h + gap;
        for (at, preset) in presets.iter().enumerate() {
            let Some(key) = preset_name(at) else { continue };
            let rect = Rect::new(pad, line, list.w - pad * 2.0, chip_h);
            let spoken = if preset.description.is_empty() {
                format!("Arrange like {}", preset.label)
            } else {
                format!("Arrange like {}: {}", preset.label, preset.description)
            };
            let focus = Focus { order: 500 + at as u32, group: Some("customise/presets".into()) };
            let paint = Chip {
                key,
                words: &preset.label,
                spoken,
                rect,
                works: working,
                chosen: None,
                group: None,
                focus,
                scroller,
                plain: (theme.background, theme.text),
            };
            chip(&mut scene, theme, size, paint);
            line += chip_h + gap;
        }
        top = presets_h;
    }
    for (at, row) in rows.iter().enumerate() {
        let card = Rect::new(0.0, top, list.w, height_of(row));
        let carried = view.carrying() == Some(at);
        let edge = if carried { (3.0, theme.accent) } else { (1.0, theme.border) };
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.8, border: Some(edge) };
        scene.push(&format!("customise/row/{at}"), card, scroller, paint).access =
            Some(Access::new(Role::Group, row.title.clone()));
        let off = matches!(row.top, Some((_, false)));

        let mut notes = Vec::new();
        for (on, word) in [
            (row.locked, "fixed in place"),
            (row.hidden, "hidden"),
            (row.pinned, "pinned"),
            (row.empty, "nothing in it now"),
            (carried, "picked up"),
            (off, "not in the menu"),
        ] {
            if on {
                notes.push(word);
            }
        }
        let spoken = if notes.is_empty() { row.title.clone() } else { format!("{}, {}", row.title, notes.join(", ")) };
        let ink = if row.hidden { theme.text_secondary } else { theme.text };
        let inner = Rect::new(pad, top + pad, list.w - pad * 2.0, title_h);
        let paint = Paint::Text { text: row.title.clone(), style: TextStyle::new(size, ink).bold() };
        scene.push(&format!("customise/row/{at}/title"), inner, scroller, paint).access =
            Some(Access::new(Role::Text, spoken));
        if !notes.is_empty() {
            let mut style = TextStyle::new(size * 0.8, theme.text_secondary);
            style.align = Align::Right;
            let words = notes.join(" · ");
            let side = Rect::new(inner.x + inner.w * 0.5, inner.y + size * 0.15, inner.w * 0.5, size);
            scene.push(&format!("customise/row/{at}/notes"), side, scroller, Paint::Text { text: words, style });
        }
        let mut line = top + pad + title_h + gap;
        let mut stops = 0;
        if !row.locked && !off && (view.allow.reorder || view.allow.hide || view.allow.pin) {
            let mut buttons: Vec<(usize, &str, String, bool)> = Vec::new();
            let title = &row.title;
            if view.allow.reorder {
                let (words, spoken) = if carried {
                    ("Put down", format!("Put {title} down here"))
                } else {
                    ("Move", format!("Pick {title} up and move it with the arrows"))
                };
                buttons.push((CARRY, words, spoken, true));
                buttons.push((UP, "Up", format!("Move {title} up"), view.can_step(at, true)));
                buttons.push((DOWN, "Down", format!("Move {title} down"), view.can_step(at, false)));
            }
            if view.allow.hide {
                let (words, spoken) =
                    if row.hidden { ("Show", format!("Show {title}")) } else { ("Hide", format!("Hide {title}")) };
                buttons.push((HIDE, words, spoken, true));
            }
            if view.allow.pin {
                let (words, spoken) = if row.pinned {
                    ("Unpin", format!("Unpin {title}"))
                } else {
                    ("Pin", format!("Pin {title} to top"))
                };
                buttons.push((PIN, words, spoken, true));
            }
            for (rect, (kind, words, spoken, works)) in
                across(pad, line, list.w - pad * 2.0, chip_h, gap, buttons.len()).zip(buttons)
            {
                let Some(key) = row_name(kind, at) else { continue };
                stops += 1;
                let focus =
                    Focus { order: 1_000 + at as u32 * 10 + stops, group: Some(format!("customise/row/{at}/a")) };
                first = first.or(works.then_some(key));
                let works = works && working;
                let paint = Chip {
                    key,
                    words,
                    spoken,
                    rect,
                    works,
                    chosen: None,
                    group: None,
                    focus,
                    scroller,
                    plain: (theme.background, theme.text),
                };
                chip(&mut scene, theme, size, paint);
            }
            line += chip_h + gap;
        }
        if let (false, Some(now)) = (row.locked, row.size.filter(|_| view.allow.card_size)) {
            let rects = across(pad, line, list.w - pad * 2.0, chip_h, gap, Size::ALL.len());
            let whole = Rect::new(pad, line, list.w - pad * 2.0, chip_h);
            let sizes = choices(
                &mut scene,
                &format!("customise/row/{at}/sizes"),
                whole,
                scroller,
                format!("Card size for {}", row.title),
            );
            for (rect, (place, size_of)) in rects.zip(Size::ALL.into_iter().enumerate()) {
                let Some(key) = row_name(SIZES + place, at) else { continue };
                stops += 1;
                let focus =
                    Focus { order: 1_000 + at as u32 * 10 + stops, group: Some(format!("customise/row/{at}/b")) };
                let spoken = format!("Card size {} for {}", size_of.label(), row.title);
                let paint = Chip {
                    key,
                    words: size_of.label(),
                    spoken,
                    rect,
                    works: working,
                    chosen: Some(now == size_of),
                    group: Some(sizes),
                    focus,
                    scroller,
                    plain: (theme.background, theme.text),
                };
                chip(&mut scene, theme, size, paint);
                first = first.or(Some(key));
            }
        }
        let mut wide = |kind: usize, words: String, spoken: String, on: Option<bool>| {
            let Some(key) = row_name(kind, at) else { return };
            stops += 1;
            let paint = Chip {
                key,
                words: &words,
                spoken,
                rect: Rect::new(pad, top + card.h - pad - gap - chip_h, list.w - pad * 2.0, chip_h),
                works: working,
                chosen: on,
                group: None,
                focus: Focus { order: 1_000 + at as u32 * 10 + stops, group: Some(format!("customise/row/{at}/c")) },
                scroller,
                plain: (theme.background, theme.text),
            };
            chip(&mut scene, theme, size, paint);
        };
        if !row.tabs.is_empty() {
            let tab = row.tab.as_ref().and_then(|tab| row.tabs.iter().find(|(id, _)| id == tab));
            let words = format!("Opens on: {}", tab.map_or("As the page says", |(_, label)| label.as_str()));
            let spoken = format!("{}. {words}. Press for the next tab", row.title);
            wide(TAB, words, spoken, None);
        }
        if let Some((_, on)) = &row.top {
            let words = if *on { "✓ In the top menu" } else { "Put it in the top menu" };
            wide(TOP, words.into(), format!("{} in the top menu", row.title), Some(*on));
        }
        top += card.h + between;
    }

    // The arrangements this device keeps, and putting everything back.
    let card = Rect::new(0.0, top, list.w, mine_h - between);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.8, border: Some((1.0, theme.border)) };
    scene.push("customise/mine/card", card, scroller, paint).access =
        Some(Access::new(Role::Group, "My arrangements"));
    let inner = Rect::new(pad, top + pad, list.w - pad * 2.0, title_h);
    let paint = Paint::Text { text: "My arrangements".into(), style: TextStyle::new(size, theme.text).bold() };
    scene.push("customise/mine/title", inner, scroller, paint).access =
        Some(Access::new(Role::Heading, "My arrangements"));
    let mut line = top + pad + title_h + gap;
    let mut order = 90_000;
    let mut focus = |group: String| {
        order += 1;
        Focus { order, group: Some(group) }
    };
    let field = Typed {
        key: MINE,
        label: "A name for this arrangement, or the words of a shared one",
        shown: if view.typed.is_empty() { "Name, or paste a shared one" } else { &view.typed },
        spoken: view.typed.clone(),
        rect: Rect::new(pad, line, list.w - pad * 2.0, size * 2.7),
        focus: focus("customise/mine/field".into()),
        scroller,
    };
    typed(&mut scene, theme, size, field);
    line += size * 2.7 + gap;
    let plain = (theme.background, theme.text);
    let mut line_of = |scene: &mut Scene, y: f32, buttons: Vec<(&'static str, String, String)>, group: String| {
        for (rect, (key, words, spoken)) in
            across(pad, y, list.w - pad * 2.0, chip_h, gap, buttons.len()).zip(buttons)
        {
            let focus = focus(group.clone());
            let paint =
                Chip { key, words: &words, spoken, rect, works: working, chosen: None, group: None, focus, scroller, plain };
            chip(scene, theme, size, paint);
        }
    };
    let ends = vec![
        (MINE_KEEP, "Keep it".to_owned(), "Keep this arrangement on this device".to_owned()),
        (MINE_IMPORT, "Import".to_owned(), "Use the shared arrangement that is pasted".to_owned()),
    ];
    line_of(&mut scene, line, ends, "customise/mine/ends".into());
    line += chip_h + gap;
    for (at, mine) in view.mine.iter().enumerate() {
        let name = &mine.name;
        let names = [0, 1, 2].map(|kind| mine_name(kind, at));
        let [Some(apply), Some(share), Some(delete)] = names else { continue };
        let buttons = vec![
            (apply, name.clone(), format!("Use the arrangement {name}")),
            (share, "Share".to_owned(), format!("Copy {name} to share it")),
            (delete, "Delete".to_owned(), format!("Delete the arrangement {name}")),
        ];
        line_of(&mut scene, line, buttons, format!("customise/mine/{at}"));
        line += chip_h + gap;
    }
    let words = if view.sure { "Press again to put everything back" } else { "Reset everything: every page and the menu" };
    line_of(&mut scene, line, vec![(RESET_ALL, words.to_owned(), words.to_owned())], "customise/mine/all".into());
    scene.default_focus = Some(NodeId::of(first.unwrap_or(DONE)));
    scene
}

/// Draws one of the app's own screens the way the system asks, with the same rules `witty-screens` uses for the
/// server's pages: under high contrast the softer ink is the full one and edges are the text's colour, and bold text
/// is 200 heavier. The text is measured as heavy as it is drawn, so nothing is cut.
pub fn own(
    comfort: &Comfort,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    draw: impl FnOnce(&Theme, &mut dyn TextMeasure) -> Scene,
) -> Scene {
    let theme = comfortable(comfort, theme);
    let mut heavier = Heavier { text, bold: comfort.bold_text };
    let mut scene = draw(&theme, &mut heavier);
    heavy(comfort, &mut scene);
    scene
}

/// The theme the system's settings ask for.
pub fn comfortable(comfort: &Comfort, theme: &Theme) -> Theme {
    let mut theme = theme.clone();
    if comfort.high_contrast {
        // Black or white behind, the opposite in front.
        let dark = u32::from(theme.background.0[0]) + u32::from(theme.background.0[1]) + u32::from(theme.background.0[2]) < 384;
        let (ground, ink) = (Rgba([0, 0, 0, 255]), Rgba([255; 4]));
        let (ground, ink) = if dark { (ground, ink) } else { (ink, ground) };
        (theme.background, theme.card, theme.text) = (ground, ground, ink);
        theme.text_secondary = theme.text;
        theme.border = theme.text;
    }
    theme
}

/// Makes a drawn screen's words as heavy as bold text asks.
pub fn heavy(comfort: &Comfort, scene: &mut Scene) {
    if !comfort.bold_text {
        return;
    }
    for node in &mut scene.nodes {
        if let Paint::Text { style, .. } = &mut node.paint {
            *style = heavier(*style);
        }
    }
}

const fn heavier(mut style: TextStyle) -> TextStyle {
    style.weight = if style.weight + 200 > 900 { 900 } else { style.weight + 200 };
    style
}

// Kept by the thread that draws, as two journeys run side by side are two devices.
thread_local! {
    static LEAST: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// No words are smaller than this, in points: 24 on a television's screen 1080 high, read across a room, and what can
/// be read in a window that eyes point at. 0 where a screen is held or sat at.
pub(crate) fn least_letters(viewport: &Viewport) -> f32 {
    if viewport.tv {
        TV_TEXT * viewport.size.1 / 1296.0
    } else if gazed(viewport) {
        13.0
    } else {
        0.0
    }
}

/// Whether what is pressed is looked at, as on Apple's headset, which asks for the most room of all.
pub(crate) fn gazed(viewport: &Viewport) -> bool {
    viewport.comfort.min_target >= 60.0
}

/// Says how small words may be before a screen is laid out, so that they are measured as large as they are drawn.
pub(crate) fn drawn_for(viewport: &Viewport) {
    LEAST.set(least_letters(viewport));
}

/// The style as large as it has to be. The names of keys stand in caps drawn to their size.
pub(crate) fn large_enough(style: &TextStyle, least: f32) -> TextStyle {
    let small = style.size < least && style.family != witty_scene::Family::Mono;
    TextStyle { size: if small { least } else { style.size }, ..*style }
}

struct Heavier<'a> {
    text: &'a mut dyn TextMeasure,
    bold: bool,
}

impl TextMeasure for Heavier<'_> {
    fn measure(&mut self, text: &str, style: &TextStyle, max_width: f32) -> TextSize {
        let style = if self.bold { heavier(*style) } else { *style };
        let style = large_enough(&style, LEAST.get());
        self.text.measure(text, &style, max_width)
    }
}

/// The buttons and fields of a settings page's rows are named by this and their place in the page.
pub const FORM_CONTROL: &str = "modform/c/";
/// The most buttons and fields a settings page has.
pub const MOST_CONTROLS: usize = 128;
/// A swatch of the colour picker, and a folder of the folder picker, are named by these and their place.
pub const SWATCH: &str = "modform/swatch/";
pub const FOLDER: &str = "modform/folder/";
/// The most folders one folder lists.
pub const MOST_FOLDERS: usize = 128;
pub const FORM_DONE: &str = "modform/done";
pub const PICK_USE: &str = "modform/use";
pub const PICK_CANCEL: &str = "modform/cancel";
pub const FOLDER_UP: &str = "modform/up";
/// The field for a colour's code.
pub const HEX: &str = "modform/hex";

/// The name of the button or field in this place of a settings page.
pub fn control_name(at: usize) -> Option<&'static str> {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, FORM_CONTROL, MOST_CONTROLS).get(at).copied()
}

pub fn swatch_name(at: usize) -> Option<&'static str> {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, SWATCH, crate::modform::SWATCHES.len()).get(at).copied()
}

pub fn folder_name(at: usize) -> Option<&'static str> {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, FOLDER, MOST_FOLDERS).get(at).copied()
}

/// A colour written as `#rrggbb`.
pub fn colour_of(hex: &str) -> Option<Rgba> {
    let hex = hex.strip_prefix('#')?;
    (hex.len() == 6).then_some(())?;
    let byte = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    Some(Rgba([byte(0)?, byte(2)?, byte(4)?, 255]))
}

/// A little square of a colour, as a picture of it. It says nothing to a screen reader: the words beside it do.
pub(crate) fn sample(scene: &mut Scene, key: &str, rect: Rect, hex: &str, theme: &Theme, scroller: Option<usize>) {
    let fill = colour_of(hex).unwrap_or(theme.card);
    let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h * 0.2, border: Some((2.0, theme.border)) };
    scene.push(key, rect, scroller, paint);
}

/// A field that is typed into, in the style of the sign-in's.
pub(crate) struct Typed<'a> {
    pub(crate) key: &'static str,
    pub(crate) label: &'a str,
    pub(crate) shown: &'a str,
    pub(crate) spoken: String,
    pub(crate) rect: Rect,
    pub(crate) focus: Focus,
    pub(crate) scroller: Option<usize>,
}

pub(crate) fn typed(scene: &mut Scene, theme: &Theme, size: f32, field: Typed<'_>) {
    let Typed { key, label, shown, spoken, rect, focus, scroller } = field;
    // The edge of a box to type in has to be seen on a light theme too.
    let paint = Paint::Box { fill: Fill::Solid(theme.background), radius: 10.0, border: Some((1.0, theme.text_secondary)) };
    let node = scene.push(key, rect, scroller, paint);
    node.focus = Some(focus);
    node.action = Some(Action::App(key));
    node.access = Some(Access::new(Role::TextField, label).value(spoken));
    let inside = Rect::new(rect.x + size * 0.8, rect.y + (rect.h - size * 1.3) / 2.0, rect.w - size * 1.6, size * 1.3);
    let paint = Paint::Text { text: shown.to_owned(), style: TextStyle::new(size, theme.text) };
    scene.push(&format!("{key}/{FIELDS}"), inside, scroller, paint);
}

/// A module's settings page: each row with what changes it, and Done.
pub fn module_settings(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    form: &crate::modform::Form,
) -> Scene {
    use crate::modform::Do;
    let size = base(viewport);
    let (x, width) = column(viewport, size * 34.0);
    let mut scene = Scene::new("Settings", viewport.size, theme);
    let (chip_h, gap) = (size * 2.6, size * 0.5);
    let plain = (theme.background, theme.text);
    let mut y = viewport.insets.top + size;

    let title = if form.page.title.is_empty() { "Settings" } else { form.page.title.as_str() };
    let style = TextStyle::new(size * 1.4, theme.text).bold().lines(2);
    let height = text.measure(title, &style, width).height;
    scene
        .push("modform/title", Rect::new(x, y, width, height), None, Paint::Text { text: title.into(), style })
        .access = Some(Access::new(Role::Heading, title));
    y += height + size * 0.8;

    let bar_y = viewport.size.1 - viewport.insets.bottom - size - chip_h;
    let mut foot = bar_y;
    let said = if form.loading { Some(("Loading…", theme.text_secondary)) } else { None };
    let said = said.or(form.note.as_deref().map(|note| (note, theme.danger)));
    if let Some((note, ink)) = said {
        let style = TextStyle::new(size * 0.95, ink).lines(3);
        let height = text.measure(note, &style, width).height;
        foot -= height + size * 0.6;
        let paint = Paint::Text { text: note.to_owned(), style };
        scene.push("modform/note", Rect::new(x, foot, width, height), None, paint).access =
            Some(Access::new(Role::Alert, note));
    }
    let focus = Focus { order: 100_000, group: Some("modform/bar".into()) };
    let done = Chip {
        key: FORM_DONE,
        words: "Done",
        spoken: "Done".into(),
        rect: Rect::new(x, bar_y, width, chip_h),
        works: true,
        chosen: None,
        group: None,
        focus,
        scroller: None,
        plain: (theme.accent, theme.on_accent),
    };
    chip(&mut scene, theme, size, done);

    let controls = form.controls();
    let rows = form.rows();
    let list = Rect::new(x, y, width, (foot - size * 0.6 - y).max(chip_h));
    let (pad, between) = (size * 0.7, size * 0.6);
    let inner_w = list.w - pad * 2.0;
    let help_style = TextStyle::new(size * 0.85, theme.text_secondary).lines(4);
    // What each row needs: the height of its words, how many lines of buttons, and whether it has a field.
    let danger_style = TextStyle::new(size * 0.85, theme.danger).lines(4);
    let plans: Vec<(f32, usize, bool, f32)> = rows
        .iter()
        .enumerate()
        .map(|(at, (_, row))| {
            let mine = || controls.iter().filter(|control| control.row == at);
            let buttons = mine().filter(|control| control.does != Do::Type).count();
            let field = mine().any(|control| control.does == Do::Type);
            let words = if row.kind == "info" { &row.label } else { &row.help };
            let help = if words.is_empty() { 0.0 } else { text.measure(words, &help_style, inner_w).height };
            let why = form.refused.get(&row.key).map_or(0.0, |why| text.measure(why, &danger_style, inner_w).height);
            (help, buttons.div_ceil(3), field, why)
        })
        .collect();
    let title_h = size * 1.4;
    let height_of = |at: usize, row: &witty_screens::SettingRow| {
        let value_line = if matches!(row.kind.as_str(), "info" | "string") { 0.0 } else { size * 1.3 };
        let (help, lines, field, why) = plans[at];
        let label = if row.kind == "info" { 0.0 } else { title_h };
        let field = if field { chip_h + gap } else { 0.0 };
        pad * 2.0 + label + help + value_line + lines as f32 * (chip_h + gap) + field + why
    };
    let mut heads = 0;
    let mut content = 0.0;
    for (at, (group, row)) in rows.iter().enumerate() {
        if at == 0 || rows[at - 1].0 != *group {
            heads += 1;
        }
        content += height_of(at, row) + between;
    }
    content += heads as f32 * size * 2.4;
    let most = (content - list.h).max(0.0);
    scene.scrollers.push(Scroller {
        id: NodeId::of("modform/list"),
        parent: None,
        viewport: list,
        axis: Axis::Vertical,
        content,
        offset: form.scrolled.unwrap_or(0.0).clamp(0.0, most),
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    let mut top = 0.0;
    let mut first = None;
    let mut stop = 0u32;
    for (at, (group, row)) in rows.iter().enumerate() {
        if at == 0 || rows[at - 1].0 != *group {
            let words = form.page.groups[*group].title.clone();
            if !words.is_empty() {
                let style = TextStyle::new(size * 0.85, theme.text_secondary).bold();
                let paint = Paint::Text { text: words.clone(), style };
                let rect = Rect::new(0.0, top + size * 0.6, list.w, size * 1.2);
                scene.push(&format!("modform/group/{group}"), rect, scroller, paint).access =
                    Some(Access::new(Role::Heading, words));
            }
            top += size * 2.4;
        }
        let height = height_of(at, row);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.8, border: Some((1.0, theme.border)) };
        let held = if row.label.is_empty() { "Setting" } else { row.label.as_str() };
        scene.push(&format!("modform/row/{at}"), Rect::new(0.0, top, list.w, height), scroller, paint).access =
            Some(Access::new(Role::Group, held));
        let mut line = top + pad;
        if row.kind != "info" {
            let may = form.may(row);
            let ink = if may { theme.text } else { theme.text_secondary };
            let paint = Paint::Text { text: row.label.clone(), style: TextStyle::new(size, ink).bold() };
            let spoken = if may { row.label.clone() } else { format!("{}, set by an administrator", row.label) };
            scene
                .push(&format!("modform/row/{at}/label"), Rect::new(pad, line, inner_w, title_h), scroller, paint)
                .access = Some(Access::new(Role::Text, spoken));
            line += title_h;
        }
        let words = if row.kind == "info" { row.label.as_str() } else { row.help.as_str() };
        if !words.is_empty() {
            let rect = Rect::new(pad, line, inner_w, plans[at].0);
            let paint = Paint::Text { text: words.to_owned(), style: help_style };
            scene.push(&format!("modform/row/{at}/help"), rect, scroller, paint).access =
                Some(Access::new(Role::Text, words));
            line += plans[at].0;
        }
        if !matches!(row.kind.as_str(), "info" | "string") {
            let told = form.told(row);
            let mut left = pad;
            if row.kind == "colour" {
                let square = size * 1.1;
                let rect = Rect::new(left, line + size * 0.05, square, square);
                sample(
                    &mut scene,
                    &format!("modform/row/{at}/sample"),
                    rect,
                    form.value(row).as_str().unwrap_or(""),
                    theme,
                    scroller,
                );
                left += square + size * 0.5;
            }
            let rect = Rect::new(left, line, list.w - left - pad, size * 1.2);
            let paint = Paint::Text { text: told.clone(), style: TextStyle::new(size * 0.95, theme.text_secondary) };
            scene.push(&format!("modform/row/{at}/value"), rect, scroller, paint).access =
                Some(Access::new(Role::Text, format!("{}: {told}", row.label)));
            line += size * 1.3;
        }
        let mine: Vec<(usize, &crate::modform::Control)> =
            controls.iter().enumerate().filter(|(_, control)| control.row == at).collect();
        let buttons: Vec<&(usize, &crate::modform::Control)> =
            mine.iter().filter(|(_, control)| control.does != Do::Type).collect();
        let group = mine.iter().any(|(_, control)| control.chosen.is_some()).then(|| {
            let high = buttons.chunks(3).len() as f32 * (chip_h + gap) - gap;
            let whole = Rect::new(pad, line, inner_w, high);
            choices(&mut scene, &format!("modform/row/{at}/choices"), whole, scroller, row.label.as_str())
        });
        for chunk in buttons.chunks(3) {
            for (rect, (number, control)) in
                across(pad, line, inner_w, chip_h, gap, chunk.len()).zip(chunk.iter().copied())
            {
                let Some(key) = control_name(*number) else { continue };
                stop += 1;
                let focus = Focus { order: 1_000 + stop, group: Some(format!("modform/row/{at}")) };
                first = first.or(control.works.then_some(key));
                let paint = Chip {
                    key,
                    words: &control.words,
                    spoken: control.spoken.clone(),
                    rect,
                    works: control.works,
                    chosen: control.chosen,
                    group,
                    focus,
                    scroller,
                    plain,
                };
                chip(&mut scene, theme, size, paint);
            }
            line += chip_h + gap;
        }
        for (number, control) in mine.iter().filter(|(_, control)| control.does == Do::Type) {
            let Some(key) = control_name(*number) else { continue };
            stop += 1;
            let focus = Focus { order: 1_000 + stop, group: Some(format!("modform/row/{at}")) };
            let now = form.text(row);
            let count = now.chars().count();
            // A secret says how much is typed, and nothing of what.
            let (shown, spoken) = if row.kind == "secret" {
                ("•".repeat(count), format!("{count} characters"))
            } else {
                (now.clone(), now)
            };
            let rect = Rect::new(pad, line, inner_w, chip_h);
            typed(
                &mut scene,
                theme,
                size,
                Typed { key, label: &control.spoken, shown: &shown, spoken, rect, focus, scroller },
            );
            first = first.or(control.works.then_some(key));
            line += chip_h + gap;
        }
        if let Some(why) = form.refused.get(&row.key) {
            let rect = Rect::new(pad, line, inner_w, plans[at].3);
            let paint = Paint::Text { text: why.clone(), style: danger_style };
            scene.push(&format!("modform/row/{at}/refused"), rect, scroller, paint).access =
                Some(Access::new(Role::Alert, format!("{}: {why}", row.label)));
        }
        top += height + between;
    }
    scene.default_focus = Some(NodeId::of(first.unwrap_or(FORM_DONE)));
    scene
}

/// Picking a colour: the swatches in a grid, the code, and the colour that would be used.
pub fn pick_colour(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    pick: &crate::modform::ColourPick,
    note: Option<&str>,
) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 26.0);
    let mut scene = Scene::new("PickColour", viewport.size, theme);
    let (chip_h, gap) = (size * 2.6, size * 0.5);
    let mut y = viewport.insets.top + size;
    let words = format!("Color for {}", pick.label);
    let style = TextStyle::new(size * 1.4, theme.text).bold().lines(2);
    let height = text.measure(&words, &style, width).height;
    let paint = Paint::Text { text: words.clone(), style };
    scene.push("modform/title", Rect::new(x, y, width, height), None, paint).access =
        Some(Access::new(Role::Heading, words));
    y += height + size * 0.8;

    // Four across and four down, as big as the room allows and no bigger than a thumb needs.
    let columns = 4;
    let cell = ((width - gap * (columns - 1) as f32) / columns as f32).min(size * 4.5);
    let grid_w = cell * columns as f32 + gap * (columns - 1) as f32;
    let mut order = 0;
    let mut first = None;
    let grid = Rect::new(x + (width - grid_w) / 2.0, y, grid_w, 4.0 * (cell + gap) - gap);
    let group = choices(&mut scene, "modform/swatches", grid, None, "Colors");
    for (at, (name, hex)) in crate::modform::SWATCHES.iter().enumerate() {
        let (col, row) = (at % columns, at / columns);
        let (left, above) = (x + (width - grid_w) / 2.0 + col as f32 * (cell + gap), y + row as f32 * (cell + gap));
        let rect = Rect::new(left, above, cell, cell);
        let Some(key) = swatch_name(at) else { continue };
        order += 1;
        let chosen = pick.colour().as_deref() == Some(*hex);
        let border = if chosen { (4.0, theme.accent) } else { (1.0, theme.border) };
        let fill = Fill::Solid(colour_of(hex).unwrap_or(theme.card));
        let node = scene.push(key, rect, None, Paint::Box { fill, radius: cell * 0.2, border: Some(border) });
        node.focus = Some(Focus { order, group: Some("modform/swatches".into()) });
        node.action = Some(Action::App(key));
        node.access = Some(
            Access::new(Role::Radio, format!("{name}, {hex}"))
                .checked(chosen)
                .inside(group)
                .at(at + 1, crate::modform::SWATCHES.len()),
        );
        first = first.or(Some(key));
    }
    y += 4.0 * (cell + gap) + size * 0.4;

    let label = TextStyle::new(size * 0.85, theme.text_secondary);
    let paint = Paint::Text { text: "Code, such as #3a7bd5".into(), style: label };
    scene.push("modform/hex/label", Rect::new(x, y, width, size * 1.2), None, paint);
    y += size * 1.4;
    sample(
        &mut scene,
        "modform/sample",
        Rect::new(x, y, chip_h, chip_h),
        pick.colour().as_deref().unwrap_or(""),
        theme,
        None,
    );
    order += 1;
    let rect = Rect::new(x + chip_h + gap, y, width - chip_h - gap, chip_h);
    let focus = Focus { order, group: Some("modform/code".into()) };
    let field = Typed {
        key: HEX,
        label: "Color code",
        shown: &pick.text,
        spoken: pick.text.clone(),
        rect,
        focus,
        scroller: None,
    };
    typed(&mut scene, theme, size, field);
    y += chip_h + gap;
    if let Some(note) = note {
        let style = TextStyle::new(size * 0.95, theme.danger).lines(3);
        let height = text.measure(note, &style, width).height;
        let paint = Paint::Text { text: note.to_owned(), style };
        scene.push("modform/note", Rect::new(x, y, width, height), None, paint).access =
            Some(Access::new(Role::Alert, note));
    }
    let bar_y = viewport.size.1 - viewport.insets.bottom - size - chip_h;
    let bar = [(PICK_CANCEL, "Cancel", false), (PICK_USE, "Use this color", true)];
    for (rect, (key, words, main)) in across(x, bar_y, width, chip_h, gap, bar.len()).zip(bar) {
        let focus = Focus { order: 100_000 + rect.x as u32, group: Some("modform/bar".into()) };
        let plain = if main { (theme.accent, theme.on_accent) } else { (theme.card, theme.text) };
        let paint = Chip {
            key,
            words,
            spoken: words.into(),
            rect,
            works: true,
            chosen: None,
            group: None,
            focus,
            scroller: None,
            plain,
        };
        chip(&mut scene, theme, size, paint);
    }
    scene.default_focus = first.map(NodeId::of);
    scene
}

/// Picking a folder of the server's computer: where it is, the way up, and the folders in it.
pub fn pick_folder(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    pick: &crate::modform::FolderPick,
) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 34.0);
    let mut scene = Scene::new("PickFolder", viewport.size, theme);
    let (chip_h, gap) = (size * 2.6, size * 0.5);
    let mut y = viewport.insets.top + size;
    let words = format!("Folder for {}", pick.label);
    let style = TextStyle::new(size * 1.4, theme.text).bold().lines(2);
    let height = text.measure(&words, &style, width).height;
    let paint = Paint::Text { text: words.clone(), style };
    scene.push("modform/title", Rect::new(x, y, width, height), None, paint).access =
        Some(Access::new(Role::Heading, words));
    y += height + size * 0.6;

    let here = if pick.path.is_empty() { "The server's places".to_owned() } else { pick.path.clone() };
    let style = TextStyle::new(size * 0.95, theme.text_secondary).lines(2);
    let height = text.measure(&here, &style, width).height;
    let paint = Paint::Text { text: here.clone(), style };
    scene.push("modform/here", Rect::new(x, y, width, height), None, paint).access =
        Some(Access::new(Role::Text, format!("Looking in {here}")));
    y += height + size * 0.6;

    let bar_y = viewport.size.1 - viewport.insets.bottom - size - chip_h;
    let mut foot = bar_y;
    let said = if pick.loading { Some(("Loading…", theme.text_secondary)) } else { None };
    let cut = "This folder has more than the list holds, so some of it isn't shown.";
    let said = said.or(pick.more.then_some((cut, theme.text_secondary)));
    let said = said.or(pick.note.as_deref().map(|note| (note, theme.danger)));
    if let Some((note, ink)) = said {
        let style = TextStyle::new(size * 0.95, ink).lines(3);
        let height = text.measure(note, &style, width).height;
        foot -= height + size * 0.6;
        let paint = Paint::Text { text: note.to_owned(), style };
        scene.push("modform/note", Rect::new(x, foot, width, height), None, paint).access =
            Some(Access::new(Role::Alert, note));
    }
    let can_use = !pick.path.is_empty() && !pick.loading;
    let bar = [(PICK_CANCEL, "Cancel", false, true), (PICK_USE, "Use this folder", true, can_use)];
    for (rect, (key, words, main, works)) in across(x, bar_y, width, chip_h, gap, bar.len()).zip(bar) {
        let focus = Focus { order: 100_000 + rect.x as u32, group: Some("modform/bar".into()) };
        let plain = if main { (theme.accent, theme.on_accent) } else { (theme.card, theme.text) };
        let spoken = if main { format!("Use {here}") } else { words.to_owned() };
        let paint = Chip { key, words, spoken, rect, works, chosen: None, group: None, focus, scroller: None, plain };
        chip(&mut scene, theme, size, paint);
    }

    // The way up first, then the folders, in a list that scrolls.
    let list = Rect::new(x, y, width, (foot - size * 0.6 - y).max(chip_h));
    let mut entries: Vec<(&'static str, String, String)> = Vec::new();
    if pick.parent.is_some() || !pick.path.is_empty() {
        entries.push((FOLDER_UP, "Up one folder".into(), "Up one folder".into()));
    }
    let shown = pick.folders.len().min(MOST_FOLDERS);
    for (at, (name, _)) in pick.folders[..shown].iter().enumerate() {
        if let Some(key) = folder_name(at) {
            entries.push((key, name.clone(), format!("Open {name}")));
        }
    }
    let content = entries.len() as f32 * (chip_h + gap);
    let most = (content - list.h).max(0.0);
    scene.scrollers.push(Scroller {
        id: NodeId::of("modform/folders"),
        parent: None,
        viewport: list,
        axis: Axis::Vertical,
        content,
        offset: pick.scrolled.unwrap_or(0.0).clamp(0.0, most),
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    let mut first = None;
    for (at, (key, words, spoken)) in entries.iter().enumerate() {
        let rect = Rect::new(0.0, at as f32 * (chip_h + gap), list.w, chip_h);
        let focus = Focus { order: at as u32 + 1, group: Some("modform/folders".into()) };
        let plain = (theme.card, theme.text);
        let paint = Chip {
            key,
            words,
            spoken: spoken.clone(),
            rect,
            works: !pick.loading,
            chosen: None,
            group: None,
            focus,
            scroller,
            plain,
        };
        chip(&mut scene, theme, size, paint);
        first = first.or(Some(*key));
    }
    scene.default_focus = Some(NodeId::of(first.unwrap_or(PICK_CANCEL)));
    scene
}

fn saved_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, SAVED, MOST_SERVERS)
}

fn found_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, FOUND, MOST_SERVERS)
}

fn remove_old_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, REMOVE_OLD, 8)
}

fn more_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, MORE_OF, MOST_SERVERS)
}

pub use crate::servers::Reach;

/// Something short that a server's card says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    InUse,
    LastUsed,
    Stale,
}

impl Tag {
    pub fn words(self) -> &'static str {
        match self {
            Self::InUse => "This server",
            Self::LastUsed => "Last used",
            Self::Stale => "Not reached lately",
        }
    }
}

/// One server on the list: how it looks, a line under its name, and what else is to be known of it.
pub struct Card {
    pub face: face::Face,
    /// The server's own name in its colours, when this device shows another.
    pub own: Option<face::Face>,
    /// What to do about why it couldn't be reached when it was last asked.
    pub help: Option<String>,
    /// Where it is, and who is signed in to it here, each when there is something to say.
    pub address: String,
    pub who: Option<String>,
    pub line: String,
    pub tags: Vec<Tag>,
    /// It is being asked whether it is there, and which dot of the ring is lit then.
    pub asked: Option<usize>,
    /// Where it is from here.
    pub reach: Reach,
}

/// What the list of servers shows.
pub struct Servers<'a> {
    pub saved: &'a [Card],
    pub found: &'a [Card],
    /// Whether those used before are listed above those found.
    pub saved_first: bool,
    pub scrolled: Option<f32>,
    /// What was just taken off the list, said with a button to put it back.
    pub undo: Option<&'a str>,
    pub search: Search,
    /// The server chosen last, by its place among those used before: a remote starts there.
    pub chosen: Option<usize>,
    /// Whether there is somewhere to go back to: somebody is signed in.
    pub back: bool,
    /// What is in the field a server is added by.
    pub typed: &'a str,
    /// The last press was a finger's: nothing is said of dragging a file.
    pub finger: bool,
}

/// How looking for servers on the network goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Search {
    Looking,
    /// Long enough for every server to have answered. The list says so when there is none.
    Looked,
    /// The system doesn't let the app look, as the person hasn't allowed it.
    Denied,
}

/// What the bar over a page is for.
pub enum BarKind<'a> {
    /// What plays here: Previous and Next when the title is the queue's, Play or Pause, Open and Stop.
    /// Folded, it is the round button in the corner.
    Now { paused: bool, steps: Option<crate::queue::Steps>, collapsed: bool },
    /// What another device of this profile plays, to carry on from here.
    Continue { device: &'a str },
}

pub struct Bar<'a> {
    pub kind: BarKind<'a>,
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
    /// The address of its picture.
    pub picture: Option<&'a str>,
    /// Whether it has buttons for the volume, where there is room.
    pub volume: bool,
    /// The language reads right to left: the parts change sides.
    pub rtl: bool,
    /// How far it is, from 0 to 1, for the line along its top.
    pub done: Option<f32>,
    /// What a wide window has besides, for music from the queue.
    pub extras: Option<BarExtras>,
}

/// The bar's further parts, where there is room for them.
#[derive(Clone)]
pub struct BarExtras {
    /// A song, and not a book or an episode: it can be shuffled and repeated.
    pub song: bool,
    /// It has words to show.
    pub lyrics: bool,
    pub shuffle: bool,
    /// As [`crate::queue::repeat_words`] says it.
    pub repeat: &'static str,
    /// `None` while it isn't known.
    pub liked: Option<bool>,
    /// Where it is and how long it is.
    pub time: String,
}

/// How much of the foot of the window the bar takes, with its margin.
pub fn bar_height(viewport: &Viewport) -> f32 {
    base(viewport) * 9.0
}

/// The room for it where it only offers to carry on from another device: a television has its button beside the words.
/// Music on a narrow window has one row too.
pub fn bar_room(viewport: &Viewport, carries_on: bool, music: bool) -> f32 {
    let one = if slim(viewport) { carries_on } else { music };
    if one { base(viewport) * 6.0 } else { bar_height(viewport) }
}

/// Wide enough for the offer to carry on to be one slim row, its buttons beside the words.
fn slim(viewport: &Viewport) -> bool {
    viewport.tv || viewport.size.0 >= base(viewport) * 40.0
}

/// The round Back over a page that was opened from another, on a device that is touched: at the start edge, under
/// what the frame keeps at the top.
pub fn page_back(scene: &mut Scene, theme: &Theme, (x, y): (f32, f32), side: f32, rtl: bool) {
    let button = Pill {
        off: false,
        key: PAGE_BACK,
        words: "",
        spoken: "Back",
        rect: Rect::new(x, y, side, side),
        action: Action::Back,
        fill: theme.card.with_opacity(0.9),
        color: theme.text,
        focus: Some(Focus { order: 200_000, group: None }),
    };
    let shape =
        if rtl { "M8.5 4L7 5.5L13.5 12L7 18.5L8.5 20l8-8z" } else { "M15.5 4L17 5.5L10.5 12l6.5 6.5L15.5 20l-8-8z" };
    music::round(scene, button, shape);
}

/// The room the folded bar takes: the round button and its margins.
pub fn folded_room(viewport: &Viewport) -> f32 {
    base(viewport) * 5.2
}

/// Draws the bar over the foot of a page, above `lift`: what the page leaves at the window's edge (the safe area, and a
/// frame's own bar of tabs or key hints when there is one). The
/// nodes it makes are named so that the app can find them: the ids of its buttons are returned, in the order they are
/// reached.
pub fn bar(scene: &mut Scene, viewport: &Viewport, theme: &Theme, bar: &Bar<'_>, lift: f32) -> Vec<NodeId> {
    if let BarKind::Now { paused, steps, collapsed } = bar.kind {
        if collapsed {
            return music::folded(scene, viewport, theme, bar, paused, lift);
        }
        return music::bar(scene, viewport, theme, bar, (paused, steps), lift);
    }
    let size = base(viewport);
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let beside = slim(viewport) && matches!(bar.kind, BarKind::Continue { .. });
    // Where an offer to continue names its device over the whole card: beside the picture a phone cut it.
    let headed = !beside && matches!(bar.kind, BarKind::Continue { .. });
    let head = if headed { size * 1.2 } else { 0.0 };
    let high = size * if beside { 5.2 } else { 8.2 } + head;
    let rect = Rect::new(
        inset.left + size,
        height - inset.bottom.max(lift) - high - size * 0.6,
        width - inset.left - inset.right - size * 2.0,
        high,
    );
    let label = match &bar.kind {
        BarKind::Now { .. } => "Now playing".to_owned(),
        BarKind::Continue { device } => format!("Continue from {device}"),
    };
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    let node = scene.push("bar", rect, None, paint);
    node.access = Some(Access::new(Role::Region, label.clone()));
    let pad = size * 0.8;
    let side = size * 3.6;
    let picture = Rect::new(rect.x + pad, rect.y + pad + head, side, side);
    match bar.picture {
        Some(url) => {
            let paint = Paint::Image { url: url.to_owned(), fill: true, radius: size * 0.5, placeholder: theme.border };
            scene.push("bar/picture", picture, None, paint);
        }
        None => {
            let paint = Paint::Box { fill: Fill::Solid(theme.border), radius: size * 0.5, border: None };
            scene.push("bar/picture", picture, None, paint);
        }
    }
    let text_x = picture.right() + pad;
    // Where the button stands beside the words, they end before it.
    let kept = if beside { size * 14.0 } else { 0.0 };
    let text_w = rect.right() - pad - text_x - kept;
    let spoken = match bar.subtitle {
        Some(subtitle) => format!("{}, {subtitle}", bar.title),
        None => bar.title.to_owned(),
    };
    let mut y = rect.y + pad + head;
    if matches!(bar.kind, BarKind::Continue { .. }) {
        let style = TextStyle::new(size * 0.8, theme.text_secondary);
        let at = if headed {
            Rect::new(rect.x + pad, rect.y + pad - size * 0.1, rect.w - pad * 2.0, size * 1.0)
        } else {
            Rect::new(text_x, y - size * 0.1, text_w, size * 1.0)
        };
        scene.push("bar/label", at, None, Paint::Text { text: label.clone(), style });
        if !headed {
            y += size * 0.9;
        }
    }
    let title = TextStyle::new(size, theme.text).bold();
    let node = scene.push(
        "bar/title",
        Rect::new(text_x, y, text_w, size * 1.4),
        None,
        Paint::Text { text: bar.title.to_owned(), style: title },
    );
    node.access = Some(Access::new(Role::Text, spoken));
    if let Some(subtitle) = bar.subtitle {
        let style = TextStyle::new(size * 0.85, theme.text_secondary);
        scene.push(
            "bar/sub",
            Rect::new(text_x, y + size * 1.5, text_w, size * 1.2),
            None,
            Paint::Text { text: subtitle.to_owned(), style },
        );
    }

    // The buttons along the bottom of the bar, as many as fit.
    let tall = size * 2.6;
    let row = if beside { rect.y + (rect.h - tall) / 2.0 } else { rect.bottom() - pad - tall };
    let group = Some("bar".to_owned());
    let mut buttons: Vec<(&'static str, &str, &str, Action, bool, bool)> = Vec::new();
    match &bar.kind {
        BarKind::Now { paused, steps, .. } => {
            let play = if *paused { "Play" } else { "Pause" };
            if steps.is_some() {
                buttons.push((BAR_PREVIOUS, "Prev", "Previous", Action::App(BAR_PREVIOUS), false, false));
            }
            buttons.push((BAR_PLAY_PAUSE, play, play, Action::App(BAR_PLAY_PAUSE), true, false));
            if let Some(steps) = steps {
                buttons.push((BAR_NEXT, "Next", "Next", Action::App(BAR_NEXT), false, !steps.next));
            }
            buttons.push((BAR_OPEN, "Open", "Back to the player", Action::App(BAR_OPEN), false, false));
            buttons.push((BAR_STOP, "Stop", "Stop", Action::App(BAR_STOP), false, false));
            if bar.volume && rect.w > size * 38.0 {
                buttons.push((BAR_QUIETER, "Vol −", "Volume down", Action::App(BAR_QUIETER), false, false));
                buttons.push((BAR_LOUDER, "Vol +", "Volume up", Action::App(BAR_LOUDER), false, false));
            }
        }
        BarKind::Continue { .. } => {
            buttons.push((BAR_CONTINUE, "Continue", "Continue", Action::App(BAR_CONTINUE), true, false));
            buttons.push((BAR_DISMISS, "Not now", "Not now: hide this offer", Action::App(BAR_DISMISS), false, false));
        }
    }
    let spoken_continue = format!("Continue from {}: {}", label.trim_start_matches("Continue from "), bar.title);
    let words_of = |words: &str| words.chars().count() as f32;
    let total: f32 =
        buttons.iter().map(|button| words_of(button.1) * 0.62 + 1.8).sum::<f32>() + 0.5 * buttons.len() as f32;
    let text = (size * 0.9).min((rect.w - pad * 2.0) / total.max(1.0));
    // Beside the words they end at the far edge.
    let mut x = if beside { rect.right() - pad - (total - 0.5) * text } else { rect.x + pad };
    let mut ids = Vec::new();
    for (at, (key, words, spoken, action, main, off)) in buttons.into_iter().enumerate() {
        let wide = (words_of(words) * 0.62 + 1.8) * text;
        let spoken = if key == BAR_CONTINUE { spoken_continue.as_str() } else { spoken };
        let (fill, color) = if main { (theme.accent, theme.on_accent) } else { (theme.background, theme.text) };
        let button = Pill {
            off,
            key,
            words,
            spoken,
            rect: Rect::new(x, row, wide, tall),
            action,
            fill,
            color,
            focus: Some(Focus { order: 100_000 + at as u32, group: group.clone() }),
        };
        pill(scene, text, button);
        ids.push(NodeId::of(key));
        x += wide + text * 0.5;
    }
    ids
}

#[cfg(test)]
mod size_tests {
    use super::*;

    #[test]
    fn subtitle_sizes_stand_side_by_side_over_every_language() {
        let row = |label: &str| Row { label: label.into(), works: true, ..Row::default() };
        let rows: Vec<Row> = std::iter::once(row("Off"))
            .chain((0..20).map(|_| row("English · Text")))
            .chain(["Small", "Normal", "Large", "Huge"].map(|size| row(&format!("{size} text · Subtitle size"))))
            .collect();
        let laid = lay(&rows, 16.0, 350.0, true);
        let sizes = &laid.places[21..];
        assert!(sizes.iter().all(|place| place.1 == sizes[0].1 && place.1 < laid.places[0].1));
        assert!(sizes[3].0 + sizes[3].2 <= 350.5);
        assert_eq!(size_word(&rows[24]), Some("Huge"));
    }
}

#[cfg(test)]
mod skeleton_tests {
    use super::*;

    #[test]
    fn what_is_coming_is_shapes_that_stand_still_with_less_motion() {
        let theme = Theme::default();
        let comfort = Comfort::default();
        let mut viewport = Viewport { size: (1440.0, 900.0), scale: 1.0, insets: Default::default(), tv: false, comfort };
        let scene = skeleton(&viewport, &theme);
        assert!(scene.nodes.len() > 3 && scene.nodes.iter().all(|node| node.look.pulses));
        assert!(scene.nodes.iter().all(|node| node.focus.is_none() && !matches!(node.paint, Paint::Text { .. })));
        assert!(scene.pulse.is_some_and(|pulse| pulse.ms > 0));
        viewport.comfort.reduce_motion = true;
        assert!(skeleton(&viewport, &theme).pulse.is_some_and(|pulse| pulse.ms == 0));
    }
}
