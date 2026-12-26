//! Everything that happens in the room, with no headset known here: the app's panel, the keyboard, the menu, the cinema
//! and the hands. `xr/session.rs` gives it a headset's hands and shows what it says; `look.rs` draws it to pictures.
//!
//! All places are as the person sits (`cinema.rs`): the base says where that is in the headset's own space.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use glam::{Mat4, Quat, Vec2, Vec3};
use witty_client::engine::ThreeD;
use witty_client::{Client, FilmNow, Now, Place as Where, Run, comfortable, heavy, picture_nodes};
use witty_paint::{Gpu, Marks, Overlay, Pictures, Placement, Text, View as Drawn, Views};
use witty_scene::{Action, Direction, Insets, NodeId, Paint, Rect, Rgba, Scene};
use witty_shell::hosted::{Held as Keys, Hosted, Wish};
use witty_shell::{App as _, Comfort, Key, NamedKey, Pointer, Viewport};

use crate::around::{Around, Walls};
use crate::bar;
use crate::board::{Board, Kit};
use crate::cinema::{self, EYE};
use crate::film::{self, Hints, Layout, Stereo, View};
use crate::gaze::{Anchor, Dwell, Gaze};
use crate::hands::{Closes, Edge, Input, Poke, Steady, leading};
use crate::keyboard::{self, Keyboard, Purpose};
use crate::menu::{self, Menu, Person};
use crate::plate::{self, UNDERSTOOD};
use crate::prefs::{HEIGHTS, Place, Posture, Prefs};
use crate::render::{Behind, Glow, Guest, Hand, Held, World};
use crate::sheet::{PAINT, Plain, Sheet};
use crate::space::{Met, Pose, Shape, Surface, WHOLE, Which, meet, touch};
use crate::tv::Deed;

mod console;
mod telly;

/// How wide and high the app's panel is at first, in millimetres seen at a metre (across
/// [`crate::prefs::PANEL_WIDE`]).
const WIDE: (f32, f32) = (1400.0, 1000.0);
/// Millimetres to a point of the panel. This is the headset's one step over the sizes every screen shares: what a
/// finger's target is on a phone, 44 points, is 65 mm here, and words of 11 points are 1.2 degrees high.
const MM: f32 = 65.0 / 44.0;
/// The app's panel in points, at the usual size of words: room enough for the layout of a tablet or a computer.
const PANEL: (f32, f32) = (WIDE.0 / MM, WIDE.1 / MM);
/// How wide the words and controls on the cinema's screen are laid out, in millimetres: narrower than the panel, as
/// the screen is narrower to the eye.
const ON_SCREEN: f32 = 1000.0;
/// How many points across the app's window is while WittyPlay's world is on it: it is drawn for a television.
const WORLD_WIDE: f32 = 1600.0;
/// Its shape.
const PANEL_ASPECT: f32 = PANEL.0 / PANEL.1;
/// The visualizer's picture is wider than the panel: its guard counts parts of a picture of this shape (see `around.rs`).
const MUSIC_ASPECT: f32 = 1.6;
/// Pixels to a point at [`FINE_DENSITY`].
const SHARP: f32 = 2.0 * MM;
/// Pixels to a degree of the flat pictures (the app's panel and a film) on a computer, for the sharpest headsets.
pub const FINE_DENSITY: f32 = 35.0;
/// The same on Android: a little more than a Quest 2's or 3's own display has (about 21 and 25). More than that costs
/// memory and time, and the compositor, which has no smaller sizes of these pictures, makes it shimmer.
pub const QUEST_DENSITY: f32 = 26.0;
/// How bright what is behind the menu or the first card is left.
const BEHIND: f32 = 0.4;
/// How wide the panel is while the app's player is on it, and how far under its foot the row of buttons stands, in
/// degrees.
const PLAYER_WIDE: f32 = 60.0;
const BAR_GAP: f32 = 2.0;
/// How wide the visualizer's own picture may be, in degrees: its guard counts on no more than 35 (see `around.rs`).
const MUSIC: f32 = 34.0;
/// How long a hand has to be still before it and its ray go away over a film.
const STILL: Duration = Duration::from_secs(3);
/// A key held this long offers its accents, or begins to repeat.
const HOLD: Duration = Duration::from_millis(450);
const REPEAT: Duration = Duration::from_millis(60);
/// The trigger held on nothing this long, or the stick held in, opens the headset's menu: every hand has it so, also one
/// whose controller has no menu button.
const LONG: Duration = Duration::from_millis(800);
/// How fast a stick scrolls at its end, in points a second.
const SCROLL: f32 = 1500.0;
/// The tip of the first finger, of a hand's joints.
const TIP: usize = 10;
/// How often the walls look at the film again.
const LOOK: Duration = Duration::from_millis(120);

/// What the host has to do.
#[derive(Clone, Debug, Default)]
pub struct Out {
    /// A short buzz in each hand, from 0 to 1.
    pub buzz: [f32; 2],
    pub quit: bool,
    /// The display's rate was chosen.
    pub rate: Option<Option<u32>>,
    /// Looking was turned on: a system that has to ask the person for their eyes does so now.
    pub ask_eyes: bool,
}

/// What the headset can do.
#[derive(Clone, Debug, Default)]
pub struct Can {
    pub real: bool,
    pub rates: Vec<u32>,
    /// The system's language, such as `de-AT`.
    pub language: String,
    /// The widest picture worth making for a film, in pixels.
    pub film: u32,
    /// Pixels to a degree worth making of the app's panel and of a film.
    pub density: f32,
    /// It can tell where the eyes look.
    pub eyes: bool,
}

/// What a hand that presses has hold of.
#[derive(Clone, Debug)]
enum Hold {
    App,
    Key {
        action: Action,
        since: Instant,
        again: Option<Instant>,
        open: bool,
    },
    Slider,
    /// The panel, this far along the ray, and where its middle is from there.
    Carry {
        along: f32,
        from: Vec3,
    },
    /// The television or its remote.
    Tv,
    /// The trigger, pulled at nothing.
    Nothing {
        since: Instant,
    },
    /// Something that was done as it was pressed.
    Done,
}

#[derive(Default)]
struct HandState {
    /// What it points with: its own ray, or where the person looks.
    ray: Option<Pose>,
    /// Its own ray, whichever of the two is used.
    own: Option<Pose>,
    /// A pinch that began on what was looked at.
    anchor: Option<Anchor>,
    steady: Steady,
    select: Closes,
    squeeze: Closes,
    first: bool,
    second: bool,
    menu: bool,
    stick_in: bool,
    /// Since when it is held in, until that has opened the menu.
    stick_since: Option<Instant>,
    /// Its finger, and what that is near.
    poke: Poke,
    poked: Option<Which>,
    /// The stick went over to one side and hasn't come back.
    flicked: bool,
    on: Option<(Which, Met)>,
    hold: Option<Hold>,
    pressed: f32,
    moved: Option<Instant>,
    /// Where it pointed when it last counted as moving.
    was: Vec3,
    held: Option<Held>,
}

/// What a look can choose.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LookedAt {
    Node(Which, NodeId),
    Tv(&'static str),
    /// The top of a film with nothing on it, which brings its controls.
    Film,
}

/// Where the app's panel is, as an angle to the side and up, and metres.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    turn: f32,
    rise: f32,
    far: f32,
}

/// A picture that something else than a board draws.
#[derive(Default)]
struct Canvas {
    painter: Option<(Gpu, (u32, u32))>,
    sheet: Option<Sheet>,
}

impl Canvas {
    /// Whether it has to be drawn whole, because it is new.
    fn fit(&mut self, kit: &mut Kit<'_>, which: Which, size: (u32, u32), shape: &Shape) -> Result<bool, String> {
        let layered = kit.sheets.layers(shape);
        if self.sheet.as_ref().is_some_and(|sheet| sheet.size == size && sheet.layered == layered) {
            return Ok(false);
        }
        self.sheet = None;
        self.sheet = Some(kit.sheets.make(kit.device, which, size, shape)?);
        if self.painter.as_ref().is_none_or(|(_, made)| *made != size) {
            self.painter = Some((Gpu::new(kit.device, kit.queue, PAINT, size.0, size.1), size));
        }
        Ok(true)
    }

    fn sheet(&self) -> Option<&Sheet> {
        self.sheet.as_ref().filter(|sheet| sheet.drawn)
    }

    fn sent(&mut self) {
        if let Some(sheet) = &mut self.sheet {
            sheet.sent();
        }
    }
}

struct Film {
    canvas: Canvas,
    serial: Option<u64>,
    /// The frame's size and which picture subtitles are on it.
    frame: (u32, u32),
    words: Vec<u64>,
    layout: Layout,
    aspect: f32,
    looked: Option<Instant>,
}

/// Everything in one frame that the painter and the runtime are told.
pub struct Seen {
    pub surfaces: Vec<Surface>,
    pub layered: Vec<Which>,
    behind: Behind,
    room: Mat4,
    lamps: f32,
    real: f32,
    glow: Glow,
    hands: Vec<Hand>,
    guests: Vec<Guest>,
    around: Option<wgpu::TextureView>,
    vignette: f32,
    seen: f32,
}

impl Seen {
    pub fn world(&self) -> World<'_> {
        World {
            behind: self.behind,
            room: self.room,
            lamps: self.lamps,
            real: self.real,
            glow: self.glow,
            surfaces: &self.surfaces,
            layered: &self.layered,
            hands: &self.hands,
            guests: &self.guests,
            around: self.around.as_ref(),
            ahead: 0.0,
            vignette: self.vignette,
            seen: self.seen,
        }
    }

    pub fn is_real(&self) -> bool {
        self.behind == Behind::Real
    }
}

pub struct Stage {
    pub hosted: Hosted<Client>,
    pub prefs: Prefs,
    folder: Option<PathBuf>,
    can: Can,
    text: Text,
    base: Option<Pose>,
    /// The head, as the person sits.
    head: Pose,
    spot: Spot,
    /// Where it was as the menu came up: the menu stays there while its own sliders move the panel.
    menu_spot: Spot,
    /// The panel is being carried, and what that comes to isn't kept yet.
    carried: bool,
    hidden: bool,
    app: Canvas,
    /// Nothing of the app's panel shows, so it isn't there.
    bare: bool,
    cinema: bool,
    keyboard: Keyboard,
    typing: Option<NodeId>,
    /// The person put the keyboard away while this field had focus.
    put_away: Option<NodeId>,
    keys: Board,
    keys_new: bool,
    /// What the person asks of how things are shown, as the app has it.
    comfort: Comfort,
    menu: Menu,
    menu_open: bool,
    hint: bool,
    cards: Board,
    cards_new: bool,
    /// The first card speaks of bare hands, and not of controllers.
    hint_bare: bool,
    bar: Board,
    film: Film,
    /// The layout somebody picked, for the film of this title.
    picked: Option<(String, menu::Shape)>,
    music: Canvas,
    playing_music: bool,
    /// The app's player is what the panel shows: it is narrower then, so that no control takes a turn of the head.
    player: bool,
    /// WittyPlay's world is what it shows.
    world: bool,
    around: Option<Around>,
    walls: Option<Walls>,
    guests: Vec<(Person, bool, Board)>,
    hands: [HandState; 2],
    /// The hand that chose something last, and the one the app's pointer follows now.
    chose: usize,
    leads: usize,
    gaze: Gaze,
    /// The pointer's ray from looking, and whether it is the eyes'. `None` while the hands point.
    looked: Option<(Pose, bool)>,
    dwell: Dwell<LookedAt>,
    /// How much of the time that chooses went by.
    dwelt: f32,
    /// Two hands that pull the panel while looking: how far apart they were, and how wide it was.
    spread: Option<(f32, f32)>,
    now: Option<(u64, Now)>,
    telly: telly::Telly,
    console: console::Corner,
    behind: Behind,
    seen: f32,
    lamps: f32,
    /// How bright what is behind the menu or the first card is.
    dim: f32,
    vignette: f32,
    changed: bool,
    /// Where the computer's mouse points, to the side and up, while it is in the headset.
    #[cfg(any(windows, target_os = "linux"))]
    mouse: Option<Vec2>,
}

fn colour(id: &str) -> [u8; 3] {
    const ALL: [[u8; 3]; 8] = [
        [240, 138, 93],
        [106, 176, 240],
        [142, 206, 120],
        [226, 122, 178],
        [240, 200, 96],
        [152, 140, 236],
        [92, 204, 196],
        [222, 110, 110],
    ];
    let sum = id.bytes().fold(7_usize, |sum, byte| sum.wrapping_mul(31).wrapping_add(usize::from(byte)));
    ALL[sum % ALL.len()]
}

fn linear([r, g, b]: [u8; 3]) -> Vec3 {
    Vec3::new(f32::from(r), f32::from(g), f32::from(b)).map(|part| (part / 255.0).powf(2.2))
}

fn towards(now: f32, to: f32, by: f32) -> f32 {
    if now < to { (now + by).min(to) } else { (now - by).max(to) }
}

fn from_menu(shape: &menu::Shape, found: &Layout) -> Layout {
    let stereo = match shape.stereo {
        menu::Stereo::Mono => Stereo::Mono,
        menu::Stereo::SideBySide => Stereo::SideBySide,
        menu::Stereo::OverUnder => Stereo::OverUnder,
    };
    let view = match shape.view {
        menu::View::Flat => View::Flat,
        menu::View::Half => View::Half,
        menu::View::Full => View::Full,
    };
    Layout { stereo, view, swapped: shape.swapped, full: shape.full_width.unwrap_or(found.full) }
}

fn to_menu(layout: &Layout) -> menu::Shape {
    menu::Shape {
        stereo: match layout.stereo {
            Stereo::Mono => menu::Stereo::Mono,
            Stereo::SideBySide => menu::Stereo::SideBySide,
            Stereo::OverUnder => menu::Stereo::OverUnder,
        },
        view: match layout.view {
            View::Flat => menu::View::Flat,
            View::Half => menu::View::Half,
            View::Full => menu::View::Full,
        },
        swapped: layout.swapped,
        full_width: None,
    }
}

/// Subtitles that are pictures, where each eye sees them once and at a size that can be read.
fn overlays(all: &[Overlay], layout: &Layout) -> Vec<Overlay> {
    let share = match layout.view {
        View::Flat => 1.0,
        View::Half => 0.4,
        View::Full => 0.2,
    };
    let eyes: &[[f32; 4]] = match layout.stereo {
        Stereo::Mono => &[WHOLE],
        Stereo::SideBySide => &[[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]],
        Stereo::OverUnder => &[[0.0, 0.0, 1.0, 0.5], [0.0, 0.5, 1.0, 0.5]],
    };
    let mut out = Vec::new();
    for overlay in all {
        let [x, y, w, h] = overlay.rect;
        let (x, y, w, h) = (0.5 + (x - 0.5) * share, 0.5 + (y - 0.5) * share, w * share, h * share);
        for (at, eye) in eyes.iter().enumerate() {
            let mut one = overlay.clone();
            one.rect = [eye[0] + x * eye[2], eye[1] + y * eye[3], w * eye[2], h * eye[3]];
            one.key ^= (at as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            out.push(one);
        }
    }
    out
}

/// Takes the visualizer's picture out of the app's screen, with what is only the ground behind it, wherever it would be
/// wider to the eye than its guard allows for. Returns whether there was one.
fn without_visualizer(scene: &mut Scene, panel: f32) -> bool {
    let (w, h) = scene.size;
    let wide = |rect: Rect| rect.w / w * panel > MUSIC;
    let found = scene
        .nodes
        .iter()
        .position(|node| matches!(&node.paint, Paint::View { slot } if slot == "visualizer") && wide(node.rect));
    let Some(at) = found else { return false };
    let mut index = 0;
    scene.nodes.retain(|node| {
        let whole = node.scroller.is_none() && node.rect.w >= w - 1.0 && node.rect.h >= h - 1.0;
        let ground = index < at && whole && node.action.is_none() && matches!(node.paint, Paint::Box { .. });
        index += 1;
        !(ground || index == at + 1)
    });
    scene.background = Rgba::TRANSPARENT;
    true
}

fn purpose(field: &witty_shell::hosted::Field) -> Purpose {
    let label = field.label.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| label.contains(word));
    if says(&["password", "passphrase"]) {
        Purpose::Password
    } else if says(&["address", "server", "url", "link"]) {
        // Before a code: a field that takes an address or a code needs the letters too.
        Purpose::Address
    } else if says(&["pin", "code"]) && !says(&["typing", "encoder"]) {
        Purpose::Code
    } else if field.search {
        Purpose::Search
    } else {
        Purpose::Words
    }
}

impl Stage {
    pub fn new(mut hosted: Hosted<Client>, folder: Option<PathBuf>, can: Can) -> Self {
        let prefs = Prefs::load(folder.as_deref());
        hosted.app_mut().set_calm(prefs.calm);
        let mut menu = Menu::new(prefs.clone());
        (menu.real, menu.eyes, menu.rates) = (can.real, can.eyes, can.rates.clone());
        let spot = Spot { turn: 0.0, rise: prefs.panel_height.to_radians(), far: prefs.panel_distance };
        let hint = !prefs.met;
        let lamps = prefs.lamps;
        let mut stage = Self {
            hosted,
            folder,
            text: Text::default(),
            base: None,
            head: Pose::new(EYE, Quat::IDENTITY),
            spot,
            menu_spot: spot,
            carried: false,
            hidden: false,
            app: Canvas::default(),
            bare: false,
            cinema: false,
            keyboard: Keyboard::new(&can.language, Purpose::Words, ""),
            typing: None,
            put_away: None,
            keys: Board::new(Which::Keyboard, 1.4),
            keys_new: false,
            comfort: Comfort::USUAL,
            menu,
            menu_open: false,
            hint,
            cards: Board::new(Which::Menu, 1.4),
            cards_new: true,
            hint_bare: false,
            bar: Board::new(Which::Bar, 1.4),
            film: Film {
                canvas: Canvas::default(),
                serial: None,
                frame: (0, 0),
                words: Vec::new(),
                layout: Layout::default(),
                aspect: 16.0 / 9.0,
                looked: None,
            },
            picked: None,
            music: Canvas::default(),
            playing_music: false,
            player: false,
            world: false,
            around: None,
            walls: None,
            guests: Vec::new(),
            hands: Default::default(),
            chose: usize::from(!prefs.left_handed),
            leads: usize::from(!prefs.left_handed),
            gaze: Gaze::default(),
            looked: None,
            dwell: Dwell::default(),
            dwelt: 0.0,
            spread: None,
            now: None,
            telly: telly::Telly::default(),
            console: console::Corner::default(),
            behind: Behind::Dark,
            seen: 0.0,
            dim: 1.0,
            lamps,
            vignette: 0.0,
            changed: true,
            #[cfg(any(windows, target_os = "linux"))]
            mouse: None,
            prefs,
            can,
        };
        stage.fit_app();
        // A set that was left standing is there again, switched off.
        if stage.prefs.tv.stands {
            stage.telly.stood = true;
            stage.hosted.app_mut().set_television(true);
        }
        stage
    }

    /// The viewport an app begins with.
    pub fn viewport() -> Viewport {
        // No step for words: at this size the smallest of them are 1.2 degrees high already, and titles stay calm.
        Viewport { size: PANEL, scale: SHARP, insets: Insets::default(), tv: false, comfort: Comfort::USUAL }
    }

    /// Where the person sits, in the headset's own space.
    pub fn base(&self) -> Pose {
        self.base.unwrap_or_default()
    }

    /// Puts everything in front of the person as they are now. For somebody lying down that is where they look, up or to
    /// the side too.
    pub fn recentre(&mut self, head: Pose) {
        let turn = head.rest(self.prefs.posture == Posture::Lying);
        self.sit(Pose::new(head.at - turn * EYE, turn));
        // Whoever stands on the real floor stands on the room's.
        if let (Posture::Standing, Some(up)) = (self.prefs.posture, self.over_floor(head.at.y))
            && up > EYE.y + 0.15
        {
            self.prefs.stands = (up - EYE.y).min(0.9);
        }
    }

    fn sit(&mut self, base: Pose) {
        self.base = Some(base);
        self.hands.iter_mut().for_each(|hand| (hand.steady, hand.anchor) = Default::default());
        self.gaze = Gaze::default();
    }

    /// What everything is put in front of again by a button.
    fn recentre_here(&mut self) {
        self.recentre(self.base().then(&self.head));
    }

    /// The headset's own space moved under everything: what was in front has to be put there again.
    pub fn moved(&mut self) {
        self.base = None;
    }

    /// The runtime's own picture of a surface, for its layer.
    #[cfg(any(windows, target_os = "linux", target_os = "android"))]
    pub fn chain(&self, which: Which) -> Option<&crate::xr::Chain> {
        let sheet = match which {
            Which::Film => self.film.canvas.sheet(),
            Which::Music => self.music.sheet(),
            Which::App => self.app.sheet(),
            Which::Bar => self.bar.sheet(),
            Which::Menu => self.cards.sheet(),
            Which::Keyboard => self.keys.sheet(),
        }?;
        match &sheet.kind {
            crate::sheet::Kind::Chain(chain) => Some(chain),
            crate::sheet::Kind::Own(_) => None,
        }
    }

    /// The headset came on or off.
    pub fn worn(&mut self, on: bool) {
        self.hosted.shown(on);
        if on {
            self.hosted.app_mut().resume_for_host();
        } else {
            self.hosted.app_mut().pause_for_host();
            for at in 0..2 {
                self.let_go(at);
                self.telly.set.let_go(at);
            }
            self.console_lost(0);
            self.console_lost(1);
        }
    }

    /// What a hand held is let go of without having been chosen.
    fn let_go(&mut self, at: usize) {
        match self.hands[at].hold.take() {
            Some(Hold::App) => self.hosted.cancel(),
            Some(Hold::Key { .. }) => self.keys.release(),
            Some(_) => {
                self.cards.release();
                self.bar.release();
            }
            None => {}
        }
    }

    pub fn close(&mut self) {
        self.prefs.save(self.folder.as_deref());
        self.hosted.close();
    }

    /// Takes the app's panel away, or brings it back.
    pub fn hide_panel(&mut self, hidden: bool) {
        self.hidden = hidden;
    }

    #[cfg(test)]
    pub(crate) fn menu_is_open(&self) -> bool {
        self.menu_open
    }

    pub fn open_menu(&mut self, tab: menu::Tab) {
        (self.menu.tab, self.menu_open, self.cards_new) = (tab, true, true);
        self.menu_spot = self.spot;
        self.menu.panel = !self.cinema;
        self.hint = false;
    }

    // ---- Where things are ----

    /// How wide the app's panel is now, in degrees.
    fn panel_wide(&self) -> f32 {
        let beside = self.player || self.telly.stood;
        if beside { self.prefs.panel.min(PLAYER_WIDE) } else { self.prefs.panel }
    }

    fn fit_app(&mut self) {
        // Narrower is fewer points across, and not smaller ones.
        let share = self.panel_wide() / self.prefs.panel;
        let mut size = (PANEL.0 * share / self.prefs.text, PANEL.1 / self.prefs.text);
        if self.on_screen() {
            size.0 = ON_SCREEN / MM / self.prefs.text;
            size.1 = size.0 * 9.0 / 16.0;
        }
        if self.world && !self.on_screen() {
            // Larger words make it a little narrower, as far as its rows still fit beside each other.
            let wide = WORLD_WIDE / self.prefs.text.min(1.25);
            size = (wide, wide * size.1 / size.0);
        }
        let size = (size.0.round(), size.1.round());
        let pixels = if self.on_screen() { PANEL.0 } else { PANEL.0 * share };
        let comfort = self.comfort;
        let sharp = SHARP * self.can.density / FINE_DENSITY;
        self.hosted.set_viewport(Viewport { size, scale: sharp * pixels / size.0, comfort, ..Self::viewport() });
    }

    /// A flat film is on the cinema's screen.
    fn on_screen(&self) -> bool {
        self.cinema && self.film.layout.view == View::Flat
    }

    fn app_place(&self) -> (Pose, Shape) {
        if self.on_screen() {
            let (film, shape) = cinema::screen(&self.film.layout, &self.prefs, self.film.aspect);
            let (pose, shape) = cinema::words(&film, &shape, self.prefs.words_depth);
            return match shape {
                Shape::Panel { size, radius } => {
                    (pose, Shape::Panel { size: Vec2::new(size.x, size.x * 9.0 / 16.0), radius })
                }
                other => (pose, other),
            };
        }
        let Spot { turn, rise, far } = self.spot;
        let share = self.panel_wide() / self.prefs.panel;
        (self.tipped(turn, rise, far), cinema::bent(self.panel_wide(), PANEL_ASPECT * share, far))
    }

    /// A place that faces the person, tipped as they want the panel.
    fn tipped(&self, turn: f32, rise: f32, far: f32) -> Pose {
        let pose = cinema::facing(turn, rise, far);
        Pose { turn: pose.turn * Quat::from_rotation_x(self.prefs.panel_tilt.to_radians()), ..pose }
    }

    /// Where the row of buttons goes: under the foot of the app's panel, wherever that is and however it is turned.
    fn bar_place(&self) -> (Pose, Shape) {
        let Spot { far, .. } = self.spot;
        let (pose, shape) = self.app_place();
        let (wide, high) = if self.prefs.dwells() { bar::WIDER } else { bar::SIZE };
        let size = Vec2::new(wide, high) * (far * self.prefs.panel.to_radians() / WIDE.0);
        let high = match shape {
            Shape::Panel { size, .. } => size.y,
            _ => 0.0,
        };
        let foot = pose.point(Vec3::new(0.0, -high / 2.0, 0.0)) - EYE;
        let rise = (foot.y / foot.length().max(0.01)).clamp(-1.0, 1.0).asin();
        // Half the bar's own height, and a clear gap over it.
        let under = rise - (size.y / 2.0 / (far * 0.98)).atan() - BAR_GAP.to_radians();
        let turn = (-foot.x).atan2(-foot.z);
        (cinema::facing(turn, under, far * 0.98), Shape::Panel { size, radius: far })
    }

    /// The headset's menu or card is in front of where the panel stands. The panel is wider than they are, so it goes
    /// while they are up instead of showing its cut edges beside them. On the cinema's screen it has no edges to show.
    fn covered(&self) -> bool {
        self.cards.is_shown() && !self.on_screen() && !self.previews()
    }

    /// The menu is where the panel is set up: that shows behind it, to be seen as it moves.
    fn previews(&self) -> bool {
        self.menu_open && self.menu.previews()
    }

    /// What can be pointed at now, nearest things last.
    fn places(&self) -> Vec<(Which, Pose, Shape)> {
        let mut all = Vec::new();
        if !self.covered() {
            if !self.hidden {
                let (pose, shape) = self.app_place();
                all.push((Which::App, pose, shape));
            }
            if self.bar.is_shown() {
                let (pose, shape) = self.bar_place();
                all.push((Which::Bar, pose, shape));
            }
        }
        let spot = if self.menu_open { self.menu_spot } else { self.spot };
        let far = spot.far.min(1.9);
        // Larger text is asked for: the headset's own cards come larger whole, so nothing on them is cut.
        let big = self.comfort.text_scale.clamp(1.0, 1.25);
        if self.cards.is_shown() {
            let (w, h) = self.cards.size();
            let (turn, rise) = if self.on_screen() { (0.0, 0.0) } else { (spot.turn, spot.rise) };
            // The menu is read from the seat, past a lit television: it is as large as the app's own window reads.
            let large = if self.menu_open { (big * menu::LARGER).min(1.35) } else { big };
            let wide = w * plate::DEGREES * large;
            all.push((Which::Menu, cinema::facing(turn, rise, far * 0.78), cinema::bent(wide, w / h, far * 0.78)));
        }
        if self.keys.is_shown() {
            let turn = if self.on_screen() { 0.0 } else { self.spot.turn };
            // Low and near, tipped up to the eyes, as a keyboard on a lap is.
            let pose = cinema::facing(turn, -0.50, keyboard::AWAY);
            let (w, h) = keyboard::SIZE;
            let size = Vec2::new(keyboard::WIDTH, keyboard::WIDTH * h / w) * big;
            all.push((Which::Keyboard, pose, Shape::Panel { size, radius: keyboard::AWAY }));
        }
        all
    }

    // ---- What happens ----

    /// One frame of the hands and the clock. `head` and the hands are in the headset's own space.
    pub fn step(&mut self, input: &Input, head: Option<Pose>, dt: f32) -> Out {
        let mut out = Out::default();
        if let Some(head) = head {
            if self.base.is_none() {
                self.recentre(head);
            }
            self.head = self.base().inverse().then(&head);
        }
        self.hosted.tick();
        self.look_around();
        self.hear(input, dt, &mut out);
        self.tv_step(dt);
        self.console_step(dt, &mut out);
        self.keep_keyboard();
        for wish in self.hosted.take_wishes() {
            match wish {
                Wish::Quit => out.quit = true,
                Wish::Keyboard => {
                    self.put_away = None;
                    self.open_keyboard();
                }
                Wish::Shake(rumble) => {
                    let strong = rumble.strong.max(rumble.weak);
                    out.buzz = out.buzz.map(|buzz| buzz.max(strong));
                }
                Wish::Say(_) => {}
            }
        }
        self.fade(dt);
        if !self.prefs.buzz {
            out.buzz = [0.0; 2];
        }
        out
    }

    /// Learns what plays now.
    fn look_around(&mut self) {
        let comfort = self.hosted.app().comfort();
        if comfort != self.comfort {
            self.telly.set.still = comfort.reduce_motion;
            (self.comfort, self.changed, self.cards_new, self.keys_new) = (comfort, true, true, true);
        }
        let changed = self.hosted.app().now_changed();
        if self.now.as_ref().is_none_or(|(at, _)| *at != changed) {
            let now = self.hosted.app().now();
            self.film_changed(now.film.as_ref());
            self.party_changed(&now);
            self.now = Some((changed, now));
            (self.cards_new, self.keys_new) = (true, true);
        }
        let shows = self.hosted.scene().is_some_and(|scene| !picture_nodes(scene).is_empty());
        let there = self.film.serial.is_some();
        let film = self.now.as_ref().and_then(|(_, now)| now.film.as_ref());
        let player = film.is_some_and(|film| film.place == Where::Player);
        let cinema = shows && (there || player);
        if self.player != player {
            (self.player, self.changed) = (player, true);
        }
        let world = self.hosted.app().in_game_world();
        if self.world != world {
            (self.world, self.changed) = (world, true);
        }
        if self.cinema != cinema {
            self.cinema = cinema;
            if !cinema {
                (self.film.canvas, self.film.serial) = (Canvas::default(), None);
            }
            self.hosted.redraw();
            // The row under the panel goes and comes with it.
            (self.changed, self.cards_new) = (true, true);
        }
        if std::mem::take(&mut self.changed) {
            self.fit_app();
        }
    }

    fn film_changed(&mut self, film: Option<&FilmNow>) {
        let Some(film) = film else { return };
        let (width, height) = film.frame.unwrap_or_default();
        let hints = Hints {
            title: &film.title,
            file_name: film.file_name.as_deref(),
            path_folder: film.folder.as_deref(),
            server_stereo: film.stereo3d.map(Into::into),
            spherical: None,
            width,
            height,
            sample: (1, 1),
        };
        let (found, _) = film::find(&hints);
        self.menu.found = to_menu(&found);
        let picked = self.picked.as_ref().filter(|(title, _)| *title == film.title).map(|(_, shape)| *shape);
        self.menu.shape = picked;
        let mut layout = picked.map_or(found, |shape| from_menu(&shape, &found));
        let aspect = match (layout.stereo, film.aspect) {
            (Stereo::Mono, Some(aspect)) if layout.view == View::Flat => aspect,
            _ => film::shape_of(&layout, width, height, (1, 1)),
        };
        // The app's own 3D setting has made one picture of the two already.
        if film.three_d != ThreeD::Stored {
            layout.stereo = Stereo::Mono;
        }
        if (layout, aspect) != (self.film.layout, self.film.aspect) {
            (self.film.layout, self.film.aspect) = (layout, aspect.clamp(0.4, 5.0));
            // The picture subtitles are laid out for the eyes.
            self.film.serial = None;
            self.changed = true;
        }
    }

    fn party_changed(&mut self, now: &Now) {
        let members = now.party.iter().flat_map(|party| &party.members).filter(|member| !member.you);
        let people: Vec<(Person, bool)> = members
            .map(|member| {
                let state = if member.behind {
                    "Catching up"
                } else if member.paused {
                    "Paused"
                } else {
                    ""
                };
                let person = Person { name: member.name.clone(), colour: colour(&member.id), state: state.into() };
                (person, member.behind || member.paused)
            })
            .collect();
        self.menu.people = people.iter().map(|(person, _)| person.clone()).collect();
        if self.guests.iter().map(|(person, away, _)| (person, away)).eq(people.iter().map(|(p, a)| (p, a))) {
            return;
        }
        self.guests = people
            .into_iter()
            .take(12)
            .map(|(person, away)| {
                let mut plate = Board::new(Which::Menu, plate::NAME_SCALE);
                plate.show(plate::name_plate(&person.name, person.colour, &person.state, &mut self.text));
                (person, away, plate)
            })
            .collect();
    }

    fn hear(&mut self, input: &Input, dt: f32, out: &mut Out) {
        let now = Instant::now();
        // Hands are often first found some frames after the card is up: it then speaks of what is really held.
        if let Some(bare) = input.hands.iter().flatten().map(crate::hands::Hand::is_bare).next()
            && self.hint
            && bare != self.hint_bare
        {
            (self.hint_bare, self.cards_new) = (bare, true);
        }
        let back = self.base().inverse();
        let mut places = self.places();
        if self.previews() {
            // It is only to be seen.
            places.retain(|(which, ..)| !matches!(which, Which::App | Which::Bar));
        }
        let under = |ray: Pose| {
            let hits = places.iter().filter_map(|(which, pose, shape)| Some((*which, meet(&ray, pose, shape)?)));
            hits.min_by(|a, b| a.1.far.total_cmp(&b.1.far))
        };
        // The computer's mouse points for itself.
        let looks = self.prefs.look_to_point && !input.hands.iter().flatten().any(|hand| hand.mouse);
        self.looked = looks.then(|| self.gaze.step(input.eyes.map(|eyes| back.then(&eyes)), self.head, dt));
        if !looks {
            self.gaze = Gaze::default();
        }
        let there = input.hands.each_ref().map(Option::is_some);
        if looks {
            self.leads = leading(self.chose, there, [false; 2], [false; 2]);
        }
        let (leads, on_screen) = (self.leads, self.on_screen());
        // X at the glass is the cable box's info key, and not a press.
        let info = self.tv_info();
        let mut boxed = [false; 2];
        let mut edges = [(None, None); 2];
        let mut taps = [[false; 4]; 2];
        for at in 0..2 {
            if input.hands[at].is_none() {
                self.let_go(at);
            }
            let state = &mut self.hands[at];
            let Some(hand) = &input.hands[at] else {
                *state = HandState { moved: state.moved, ..HandState::default() };
                self.telly.set.let_go(at);
                self.telly.aim[at] = None;
                // With the hands down there is still something to see where one looks.
                if let Some((look, _)) = self.looked
                    && at == leads
                    && input.hands[1 - at].is_none()
                {
                    (state.ray, state.on) = (Some(look), under(look));
                }
                continue;
            };
            let ray = hand.aim.map(|aim| back.then(&aim));
            if ray.is_none() {
                state.steady.lost();
            }
            state.own = ray.map(|ray| if hand.mouse { ray } else { state.steady.step(ray, dt) });
            state.held = match (&hand.joints, hand.grip) {
                (Some(joints), _) => {
                    let mut joints = joints.clone();
                    joints.iter_mut().for_each(|(at, _)| *at = back.point(*at));
                    Some(Held::Hand { joints })
                }
                (None, Some(grip)) => Some(Held::Controller { grip: back.then(&grip), left: at == 0 }),
                (None, None) => hand.mouse.then_some(Held::Nothing),
            };
            boxed[at] = at == 0 && info && !hand.is_bare() && !hand.mouse;
            state.pressed = hand.select.max(if hand.first && !boxed[at] { 1.0 } else { 0.0 });
            // A finger that comes up to something is what counts, and not where the hand points past it.
            let tip = match &state.held {
                Some(Held::Hand { joints }) if state.poked.is_some() || !state.select.down => Some(joints[TIP].0),
                _ => None,
            };
            let near = tip.and_then(|tip| {
                let all = places.iter().filter(|(which, ..)| state.poke == Poke::Away || state.poked == Some(*which));
                let near = all.filter_map(|(which, pose, shape)| Some((*which, touch(tip, pose, shape)?)));
                near.min_by(|a, b| a.1.before.abs().total_cmp(&b.1.before.abs()))
            });
            let poke = state.poke.step(near.map(|(_, near)| near.before));
            let near = near.filter(|_| poke != Poke::Away);
            state.poked = near.map(|(which, _)| which);
            if near.is_some() {
                state.pressed = if poke == Poke::Down { 1.0 } else { 0.0 };
            }
            edges[at] = (state.select.step(state.pressed), state.squeeze.step(hand.squeeze));
            for (tap, (is, was)) in taps[at].iter_mut().zip([
                (hand.second, &mut state.second),
                (hand.menu, &mut state.menu),
                (hand.stick_in, &mut state.stick_in),
                (hand.first, &mut state.first),
            ]) {
                // What it was is kept either way: a button that was let go has to be pressed anew.
                *tap = !std::mem::replace(was, is) && is;
            }
            state.ray = match self.looked {
                None => state.own,
                Some((look, _)) => {
                    // A squeeze holds on only where it takes something: a hand that rests closed still lets the eyes go.
                    let grips = edges[at].1 == Some(Edge::Down) || state.squeeze.down && on_screen;
                    if state.select.down || state.hold.is_some() || grips {
                        let own = state.own;
                        Some(state.anchor.get_or_insert_with(|| Anchor::new(look, own)).ray(own))
                    } else {
                        state.anchor = None;
                        (at == leads).then_some(look)
                    }
                }
            };
            if let Some((_, near)) = near {
                (state.ray, state.anchor) = (Some(near.ray), None);
            }
            state.on = match near {
                Some((which, near)) => Some((which, Met { uv: near.uv, far: 0.03, at: near.ray.at })),
                None => state.ray.and_then(under),
            };
            let ahead = state.own.map_or(state.was, |ray| ray.ahead());
            let busy =
                state.pressed > 0.2 || hand.squeeze > 0.2 || hand.stick.length() > 0.3 || taps[at].contains(&true);
            if busy || ahead.angle_between(state.was) > 0.12 {
                (state.moved, state.was) = (Some(now), ahead);
            }
        }
        if !looks {
            let on_app = self.hands.each_ref().map(|hand| hand.on.is_some_and(|(which, _)| which == Which::App));
            let holds = self.hands.each_ref().map(|hand| hand.hold.is_some());
            self.leads = leading(self.chose, there, on_app, holds);
        }
        for at in 0..2 {
            let Some(hand) = &input.hands[at] else {
                self.console_lost(at);
                if self.looked.is_some() {
                    self.telly.aim[at] = self.tv_aim(at);
                    if self.telly.aim[at].is_some() {
                        self.hands[at].on = None;
                    }
                }
                // Also when it points at nothing any more: what it was on doesn't stay lit.
                self.point(at, out);
                continue;
            };
            let [second, menu, stick_in, first] = taps[at];
            self.tv_poke(at, out);
            if self.console_hand(at, edges[at], menu, out) {
                continue;
            }
            if self.hands[at].hold.is_none() {
                let aim = self.tv_aim(at);
                if let Some(aim) = aim {
                    // It is nearer than whatever of the app is behind it.
                    self.hands[at].on = None;
                    if self.looked.is_none()
                        && self.telly.aim[at].is_none_or(|was| was.target.words != aim.target.words)
                    {
                        out.buzz[at] = out.buzz[at].max(0.12);
                    }
                }
                self.telly.aim[at] = aim;
            }
            // The controller as the cable box has it, while it points at a set with a channel on: A OK, X info, Y the small
            // guide, B back, and the menu button the channel's options. Else they are the headset's.
            let cable = self.tv_cable(at) && self.tv_channel();
            if menu {
                if cable {
                    self.tv_deed(Deed::Options);
                } else {
                    self.toggle_menu();
                }
            }
            if second {
                if cable && at == 0 {
                    self.tv_deed(Deed::Guide);
                } else {
                    self.back();
                }
            }
            if first && boxed[at] {
                self.tv_deed(Deed::Info);
            }
            if stick_in {
                self.recentre_here();
                self.hands[at].stick_since = Some(now);
            } else if !hand.stick_in {
                self.hands[at].stick_since = None;
            } else if self.hands[at].stick_since.is_some_and(|since| now - since > LONG) {
                self.hands[at].stick_since = None;
                self.toggle_menu();
            }
            let (select, squeeze) = edges[at];
            if select == Some(Edge::Down) {
                (self.chose, self.leads) = (at, at);
            }
            self.point(at, out);
            let on_tv = matches!(self.hands[at].hold, Some(Hold::Tv));
            match select {
                Some(Edge::Down) if self.hands[at].hold.is_none() && self.telly.aim[at].is_some() => {
                    self.tv_press(at, false, out);
                }
                Some(Edge::Down) => self.press(at, now, out),
                Some(Edge::Up) if on_tv => self.tv_release(at, out),
                Some(Edge::Up) => self.release(at, out),
                None if on_tv => self.tv_held(at, hand.stick, hand.is_bare(), dt, out),
                None => self.held(at, now, out),
            }
            self.tv_closed(at, squeeze, hand.is_bare(), dt, out);
            match squeeze {
                Some(Edge::Down) if self.hands[at].hold.is_none() && self.telly.aim[at].is_some() => {
                    self.tv_press(at, true, out);
                }
                Some(Edge::Down) if self.hands[at].hold.is_none() && self.hands[at].poked.is_none() => self.grab(at),
                Some(Edge::Up) if matches!(self.hands[at].hold, Some(Hold::Carry { .. })) => self.hands[at].hold = None,
                Some(Edge::Up) if self.telly.set.is_squeezed(at) => self.tv_release(at, out),
                _ => {}
            }
            if !matches!(self.hands[at].hold, Some(Hold::Tv)) {
                self.stick(at, hand.stick, dt);
            }
        }
        self.look_long(now, dt, out);
        self.tv_pull();
        self.console_pads(input);
        self.carry(dt, input);
    }

    /// What the computer's mouse and keyboard did. While the mouse is in the headset it stands in for the main hand.
    #[cfg(any(windows, target_os = "linux"))]
    pub fn desk(&mut self, came: crate::desk::Came, input: &mut Input) {
        for typed in came.keys {
            self.hosted.key(typed.key, typed.words.as_deref(), typed.again, typed.held);
        }
        if came.let_go {
            self.hosted.let_go();
        }
        if self.typing.is_some()
            && let Some(field) = self.hosted.field()
            && self.keyboard.typed() != field.value
        {
            self.keyboard.set_typed(field.value);
            self.keys_new = true;
        }
        if !came.on {
            self.mouse = None;
            return;
        }
        let ahead = || Vec2::new(self.head.heading(), self.head.pitch());
        let mut at = self.mouse.unwrap_or_else(ahead);
        at = Vec2::new(at.x - came.by.x, (at.y + came.by.y).clamp(-1.4, 1.4));
        self.mouse = Some(at);
        let main = usize::from(!self.prefs.left_handed);
        let look = Quat::from_rotation_y(at.x) * Quat::from_rotation_x(at.y);
        let click = came.clicks > 0 && !came.down && !self.hands[main].select.down;
        let press = if came.down || click { 1.0 } else { 0.0 };
        input.hands[main] = Some(crate::hands::Hand {
            aim: Some(self.base().then(&Pose::new(self.head.at, look))),
            grip: None,
            select: press,
            squeeze: 0.0,
            stick: Vec2::ZERO,
            stick_in: false,
            first: false,
            second: false,
            menu: false,
            joints: None,
            mouse: true,
        });
        if came.wheel != Vec2::ZERO {
            self.hosted.scroll(-came.wheel.x, -came.wheel.y);
        }
        if came.context {
            self.hosted.context_here();
        }
    }

    /// Tells what is pointed at where each hand is.
    fn point(&mut self, at: usize, out: &mut Out) {
        let on = self.hands[at].on;
        let uv = |which: Which| on.filter(|(is, _)| *is == which).map(|(_, met)| met.uv);
        let mut new = self.keys.hover(at, uv(Which::Keyboard));
        new |= self.cards.hover(at, uv(Which::Menu));
        new |= self.bar.hover(at, uv(Which::Bar));
        // The app has one pointer: the hand that pressed last.
        if at == self.leads {
            let (w, h) = self.hosted.viewport().size;
            let spot = uv(Which::App).map(|uv| (uv.x * w, uv.y * h));
            // Over a film with nothing on it, only a press brings the controls.
            let asleep =
                self.cinema && self.controls_hidden() && self.hands[at].select.down == self.hands[at].hold.is_none();
            if !asleep || spot.is_none() {
                new |= self.hosted.point(spot).is_some();
            }
        }
        // A buzz at everything the eyes pass over would never stop.
        if new && self.looked.is_none() {
            out.buzz[at] = out.buzz[at].max(0.12);
        }
    }

    /// Chooses what was looked at for long enough, for somebody who has asked for that.
    fn look_long(&mut self, now: Instant, dt: f32, out: &mut Out) {
        self.dwelt = 0.0;
        let at = self.leads;
        let ray = self.hands[at].ray.filter(|_| self.looked.is_some() && self.prefs.dwells());
        let Some(ray) = ray else {
            self.dwell = Dwell::default();
            return;
        };
        // A hand that does something is what counts.
        let busy = self.hands.iter().any(|hand| hand.hold.is_some() || hand.poked.is_some() || hand.pressed > 0.2);
        let on = if busy { None } else { self.looked_at(at) };
        let again = on.is_some_and(|(_, again)| again);
        let (went, chosen) = self.dwell.step(on.map(|(on, _)| on), ray, again, self.prefs.dwell, dt);
        self.dwelt = went;
        match chosen {
            Some(LookedAt::Tv(_)) => {
                self.tv_press(at, false, out);
                self.tv_release(at, out);
            }
            Some(_) => {
                self.press(at, now, out);
                self.release(at, out);
            }
            None => {}
        }
    }

    /// What a look is on that it can choose, and whether that is chosen over and over while the look stays.
    fn looked_at(&self, at: usize) -> Option<(LookedAt, bool)> {
        if let Some(aim) = &self.telly.aim[at] {
            // The set isn't thumped or its aerial bent by looking.
            let works = !matches!(aim.target.deed, Deed::Body | Deed::Rod(_));
            let again = matches!(aim.target.deed, Deed::Channel(_) | Deed::Volume(_));
            return works.then_some((LookedAt::Tv(aim.target.words), again));
        }
        if self.console_plays() {
            return None;
        }
        let (which, met) = self.hands[at].on?;
        let board = match which {
            Which::Keyboard => &self.keys,
            Which::Menu => &self.cards,
            Which::Bar => &self.bar,
            Which::App if self.cinema && self.controls_hidden() => {
                return (met.uv.y < 0.15).then_some((LookedAt::Film, false));
            }
            Which::App => {
                let scene = self.hosted.scene()?;
                let (w, h) = self.hosted.viewport().size;
                let node = scene.hit(met.uv.x * w, met.uv.y * h)?;
                // What is as large as the panel lies behind everything, and isn't what somebody looks at.
                let behind = node.rect.w * node.rect.h > 0.6 * w * h;
                return (!behind).then_some((LookedAt::Node(which, node.id), false));
            }
            Which::Film | Which::Music => return None,
        };
        let (id, action) = board.over(at)?;
        let again = match which {
            Which::Keyboard => true,
            Which::Menu => menu::steps(&action),
            _ => match bar::did(&action) {
                // It is held to carry the panel, which a look can't.
                Some(bar::Did::Handle) => return None,
                did => matches!(did, Some(bar::Did::Up | bar::Did::Down)),
            },
        };
        Some((LookedAt::Node(which, id), again))
    }

    fn controls_hidden(&self) -> bool {
        self.now.as_ref().and_then(|(_, now)| now.film.as_ref()).is_some_and(|film| !film.controls_visible)
    }

    fn press(&mut self, at: usize, now: Instant, out: &mut Out) {
        if self.hands[at].hold.is_some() {
            return;
        }
        let Some((which, met)) = self.hands[at].on else {
            // With the panel put away there is nothing to point at: any press brings it back.
            if self.hidden {
                (self.hidden, self.cards_new) = (false, true);
                self.hands[at].hold = Some(Hold::Done);
                return;
            }
            // A bare hand that pinches while its person looks at the room means nothing by it.
            let idle = self.looked.is_some()
                && self.hands[at].held.as_ref().is_some_and(|held| matches!(held, Held::Hand { .. }));
            self.hands[at].hold = Some(if idle { Hold::Done } else { Hold::Nothing { since: now } });
            return;
        };
        out.buzz[at] = out.buzz[at].max(0.35);
        let hold = match which {
            Which::App => {
                let (w, h) = self.hosted.viewport().size;
                self.hosted.point(Some((met.uv.x * w, met.uv.y * h)));
                self.hosted.press(Pointer::Touch);
                Hold::App
            }
            Which::Keyboard => match self.keys.press(at) {
                Some(action) => {
                    let erases = action == Action::command("keyboard", "erase");
                    if erases {
                        self.key(&action);
                    }
                    Hold::Key { action, since: now, again: erases.then(|| now + HOLD), open: false }
                }
                None => Hold::Done,
            },
            Which::Menu => {
                let (x, y) = self.cards.point(met.uv);
                let slid = if self.menu_open { self.menu.pointed(x, y) } else { None };
                if let Some(did) = slid {
                    self.menu_did(did, out);
                    Hold::Slider
                } else {
                    if let Some(action) = self.cards.press(at) {
                        self.card(&action, out);
                    }
                    Hold::Done
                }
            }
            Which::Bar => match self.bar.press(at).and_then(|action| bar::did(&action)) {
                // A finger can't carry what it pushes: the pinch and the grip do.
                Some(bar::Did::Handle) if self.hands[at].poked.is_some() => Hold::Done,
                Some(bar::Did::Handle) => return self.grab(at),
                Some(bar::Did::Back) => {
                    self.back();
                    Hold::Done
                }
                Some(bar::Did::Keyboard) => {
                    if self.typing.is_some() {
                        self.hide_keyboard();
                    } else {
                        self.put_away = None;
                        self.open_keyboard();
                    }
                    Hold::Done
                }
                Some(bar::Did::Recentre) => {
                    self.recentre_here();
                    Hold::Done
                }
                Some(way @ (bar::Did::Up | bar::Did::Down)) => {
                    let by = self.hosted.viewport().size.1 * 0.6;
                    self.hosted.scroll(0.0, if way == bar::Did::Up { -by } else { by });
                    Hold::Done
                }
                Some(bar::Did::Menu) => {
                    self.toggle_menu();
                    Hold::Done
                }
                None => Hold::Done,
            },
            Which::Film | Which::Music => Hold::Done,
        };
        self.hands[at].hold = Some(hold);
    }

    fn release(&mut self, at: usize, out: &mut Out) {
        self.keys.release();
        self.cards.release();
        self.bar.release();
        match self.hands[at].hold.take() {
            Some(Hold::App) => self.hosted.release(),
            Some(Hold::Key { action, again: None, open: false, .. }) => self.key(&action),
            // Pointing at nothing, the trigger presses what the stick is on.
            Some(Hold::Nothing { .. }) => match self.cards.focused.and_then(|id| self.cards.action(id)) {
                Some(action) => self.card(&action, out),
                None => self.hosted.confirm(),
            },
            _ => {}
        }
    }

    /// Still pressed, a frame later.
    fn held(&mut self, at: usize, now: Instant, out: &mut Out) {
        let on = self.hands[at].on;
        match &mut self.hands[at].hold {
            Some(Hold::Key { action, again: Some(again), .. }) if *again <= now => {
                *again = now + REPEAT;
                let action = action.clone();
                self.key(&action);
            }
            Some(Hold::Key { action, since, again: None, open }) if !*open && now - *since > HOLD => {
                *open = self.keyboard.held(action).is_some();
                // Without accents it is an ordinary press, once it is let go.
                *since = now + Duration::from_secs(3600);
                self.keys_new = true;
            }
            Some(Hold::Nothing { since }) if now - *since > LONG => {
                self.hands[at].hold = Some(Hold::Done);
                self.toggle_menu();
            }
            Some(Hold::Slider) => {
                let Some((Which::Menu, met)) = on else { return };
                let (x, y) = self.cards.point(met.uv);
                if let Some(did) = self.menu.pointed(x, y) {
                    self.menu_did(did, out);
                }
            }
            _ => {}
        }
    }

    // ---- Carrying the panel ----

    fn grab(&mut self, at: usize) {
        let (Some(ray), Some((Which::App | Which::Bar, met))) = (self.hands[at].ray, self.hands[at].on) else { return };
        if self.on_screen() {
            return;
        }
        self.hosted.cancel();
        let middle = cinema::facing(self.spot.turn, self.spot.rise, self.spot.far).at;
        self.hands[at].hold = Some(Hold::Carry { along: met.far, from: middle - (ray.at + ray.ahead() * met.far) });
    }

    fn is_carrying(&self) -> bool {
        self.hands.iter().any(|hand| matches!(hand.hold, Some(Hold::Carry { .. })))
    }

    fn carry(&mut self, dt: f32, input: &Input) {
        let mut ends = [None; 2];
        for (at, end) in ends.iter_mut().enumerate() {
            let (Some(ray), Some(Hold::Carry { along, from })) = (self.hands[at].ray, &mut self.hands[at].hold) else {
                continue;
            };
            let push = input.hands[at].as_ref().map_or(0.0, |hand| hand.stick.y);
            if push.abs() > 0.2 {
                let by = (push * 1.4 * dt).exp();
                (*along, *from) = ((*along * by).clamp(0.4, 6.0), *from * by);
            }
            *end = Some(ray.at + ray.ahead() * *along + *from);
        }
        self.carried |= ends.iter().any(Option::is_some);
        if ends.iter().any(Option::is_none) {
            self.spread = None;
        }
        match ends {
            [Some(left), Some(right)] => {
                // Two hands pull it larger or smaller, and each takes hold anew as it goes.
                let apart = |a: &Pose, b: &Pose| a.ahead().angle_between(b.ahead()).to_degrees();
                if let (Some(a), Some(b)) = (self.hands[0].own, self.hands[1].own) {
                    let apart = apart(&a, &b);
                    let wide = if self.looked.is_some() {
                        // Both point at what is looked at, so only how they move apart counts.
                        let (from, was) = *self.spread.get_or_insert((apart, self.prefs.panel));
                        was + (apart - from) * 1.05
                    } else {
                        apart * 1.05
                    };
                    let wide = wide.clamp(35.0, 100.0);
                    self.prefs.panel += (wide - self.prefs.panel) * (1.0 - (-8.0 * dt).exp());
                }
                self.put((left + right) / 2.0, dt);
            }
            [Some(one), None] | [None, Some(one)] => self.put(one, dt),
            [None, None] => {}
        }
        if ends.iter().all(Option::is_none) && std::mem::take(&mut self.carried) {
            self.prefs.panel_distance = self.spot.far;
            self.prefs.panel_height = self.spot.rise.to_degrees();
            self.changed = true;
            self.prefs.save(self.folder.as_deref());
            self.menu.prefs = self.prefs.clone();
        }
    }

    fn put(&mut self, at: Vec3, dt: f32) {
        let to = at - EYE;
        let far = to.length().clamp(0.6, 5.0);
        let flat = to.normalize_or(Vec3::NEG_Z);
        let turn = (-flat.x).atan2(-flat.z);
        let rise = flat.y.clamp(-1.0, 1.0).asin().clamp(HEIGHTS.0.to_radians(), HEIGHTS.1.to_radians());
        // A soft hand: it doesn't shake with the person's.
        let share = 1.0 - (-18.0 * dt).exp();
        let round =
            (turn - self.spot.turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.spot.turn += round * share;
        self.spot.rise += (rise - self.spot.rise) * share;
        self.spot.far += (far - self.spot.far) * share;
    }

    fn stick(&mut self, at: usize, stick: Vec2, dt: f32) {
        if matches!(self.hands[at].hold, Some(Hold::Carry { .. })) {
            return;
        }
        // A squeeze and the stick over a film make its screen larger or smaller.
        if self.on_screen() && self.hands[at].squeeze.down {
            if stick.y.abs() > 0.2 {
                self.prefs.screen = (self.prefs.screen + stick.y * 30.0 * dt).clamp(30.0, 110.0);
                (self.menu.prefs, self.cards_new) = (self.prefs.clone(), true);
            }
            return;
        }
        let on = self.hands[at].on.map(|(which, _)| which);
        if on == Some(Which::App) && !self.cinema {
            let slow = |part: f32| part.signum() * ((part.abs() - 0.15) / 0.85).clamp(0.0, 1.0).powi(2);
            let (x, y) = (slow(stick.x), slow(stick.y));
            if x != 0.0 || y != 0.0 {
                // Either hand scrolls what it points at, and has the pointer from then on.
                if at != self.leads && self.hands[self.leads].hold.is_none() {
                    (self.chose, self.leads) = (at, at);
                    self.point(at, &mut Out::default());
                }
                self.hosted.scroll(x * SCROLL * dt, -y * SCROLL * dt);
            }
            return;
        }
        let most = stick.abs().max_element();
        if self.hands[at].flicked {
            self.hands[at].flicked = most > 0.35;
            return;
        }
        if most < 0.7 {
            return;
        }
        self.hands[at].flicked = true;
        let way = match (stick.x.abs() > stick.y.abs(), stick.x > 0.0, stick.y > 0.0) {
            (true, true, _) => Direction::Right,
            (true, false, _) => Direction::Left,
            (false, _, true) => Direction::Up,
            (false, _, false) => Direction::Down,
        };
        if self.menu_open || self.hint {
            let side = match way {
                Direction::Left => -1,
                Direction::Right => 1,
                _ => 0,
            };
            let focused = self.cards.focused.and_then(|id| self.cards.action(id));
            let slid =
                focused.filter(|_| side != 0 && self.menu_open).and_then(|action| self.menu.nudge(&action, side));
            match slid {
                Some(did) => self.menu_did(did, &mut Out::default()),
                None => drop(self.cards.step(way)),
            }
            return;
        }
        let key = match way {
            Direction::Left => NamedKey::ArrowLeft,
            Direction::Right => NamedKey::ArrowRight,
            Direction::Up => NamedKey::ArrowUp,
            _ => NamedKey::ArrowDown,
        };
        let left = match way {
            Direction::Left => 1.0,
            Direction::Right => -1.0,
            _ => 0.0,
        };
        // Only for who has asked for it, and at once: a slow turn is what makes people ill.
        if left != 0.0 && self.prefs.turns > 0 && on.is_none() && self.telly.aim[at].is_none() {
            let by = (self.prefs.turns as f32).to_radians() * left;
            return self.sit(self.base().turned(&self.head, by));
        }
        // With the set on, up and down change the channel, left is the small guide and right the recent ones.
        if on != Some(Which::App) && self.tv_cable(at) {
            if self.tv_channel() || self.tv_film() {
                self.tv_deed(Deed::Move(way));
            }
            return;
        }
        self.hosted.key(Key::Named(key), None, false, Keys::default());
        self.hosted.let_go();
    }

    /// Back, on a controller: what is in front goes first.
    pub fn back(&mut self) {
        if self.typing.is_some() {
            self.hide_keyboard();
        } else if self.menu_open || self.hint {
            self.close_cards();
        } else if self.hidden {
            // The row under it comes back too.
            (self.hidden, self.cards_new) = (false, true);
        } else {
            self.hosted.back();
        }
    }

    // ---- The keyboard ----

    fn open_keyboard(&mut self) {
        let Some(field) = self.hosted.field() else { return };
        self.keyboard.field(purpose(&field), field.label.clone(), field.value.clone());
        (self.typing, self.keys_new) = (Some(field.id), true);
    }

    /// Chooses what has the focus, to look at what opens.
    pub fn choose(&mut self) {
        self.hosted.key(Key::Named(NamedKey::Enter), None, false, Keys::default());
        self.hosted.let_go();
    }

    /// At the visualizer's question about flashing, whose focus is on "Not now": takes the calm choice beside it.
    pub fn accept_calm(&mut self) {
        self.hosted.key(Key::Named(NamedKey::ArrowRight), None, false, Keys::default());
        self.choose();
    }

    /// Goes to the first field of the screen and brings the keyboard for it, to look at.
    pub fn type_first(&mut self) {
        for _ in 0..40 {
            if self.hosted.field().is_some() {
                return self.open_keyboard();
            }
            self.hosted.key(Key::Named(NamedKey::Tab), None, false, Keys::default());
        }
    }

    fn hide_keyboard(&mut self) {
        self.put_away = self.typing.take();
        self.keys.hide();
    }

    fn keep_keyboard(&mut self) {
        let field = self.hosted.field();
        match (self.typing, field.as_ref().map(|field| field.id)) {
            (Some(was), Some(id)) if was != id => self.open_keyboard(),
            (Some(_), None) => {
                self.typing = None;
                self.keys.hide();
            }
            _ => {}
        }
        if self.put_away.is_some() && self.put_away != field.map(|field| field.id) {
            self.put_away = None;
        }
    }

    fn key(&mut self, action: &Action) {
        self.keys_new = true;
        match self.keyboard.press(action) {
            Some(keyboard::Did::Type(words)) => self.hosted.typed(&words),
            Some(keyboard::Did::Erase) => self.hosted.erase(),
            Some(keyboard::Did::Enter) => {
                self.hosted.key(Key::Named(NamedKey::Enter), None, false, Keys::default());
                self.hosted.let_go();
            }
            Some(keyboard::Did::Paste) => {
                self.hosted.paste();
                if let Some(field) = self.hosted.field() {
                    self.keyboard.set_typed(field.value);
                }
            }
            Some(keyboard::Did::Hide) => self.hide_keyboard(),
            Some(keyboard::Did::Look) | None => {}
        }
    }

    // ---- The headset's own menu ----

    fn toggle_menu(&mut self) {
        if self.menu_open {
            self.close_cards();
        } else {
            self.open_menu(self.menu.tab);
        }
    }

    fn close_cards(&mut self) {
        if std::mem::take(&mut self.hint) {
            self.prefs.met = true;
            self.menu.prefs = self.prefs.clone();
        }
        self.menu_open = false;
        self.cards.hide();
        self.prefs.save(self.folder.as_deref());
    }

    fn card(&mut self, action: &Action, out: &mut Out) {
        if matches!(action, Action::Command { op, item, .. } if op == "hint" && item == UNDERSTOOD) {
            return self.close_cards();
        }
        if let Some(did) = self.menu.press(action) {
            self.menu_did(did, out);
        }
    }

    fn menu_did(&mut self, did: menu::Did, out: &mut Out) {
        self.cards_new = true;
        match did {
            menu::Did::Prefs(prefs) => self.take_prefs(prefs, out),
            menu::Did::Shape(shape) => self.pick(Some(shape)),
            menu::Did::AutoShape => self.pick(None),
            menu::Did::Recentre => self.recentre_here(),
            menu::Did::ResetPlace => {
                let usual = Prefs::default();
                let prefs = Prefs {
                    screen: usual.screen,
                    distance: usual.distance,
                    curve: usual.curve,
                    seat: usual.seat,
                    panel: usual.panel,
                    panel_distance: usual.panel_distance,
                    panel_height: usual.panel_height,
                    panel_tilt: usual.panel_tilt,
                    ..self.prefs.clone()
                };
                self.menu.prefs = prefs.clone();
                self.take_prefs(prefs, out);
                let turn = if self.telly.stood { telly::WINDOW_ASIDE } else { 0.0 };
                (self.spot.turn, self.menu_spot) = (turn, Spot { turn, ..self.spot });
                self.recentre_here();
            }
            menu::Did::Close => self.close_cards(),
            menu::Did::HidePanel => {
                self.hidden = !self.hidden;
                self.close_cards();
            }
            menu::Did::Leave => out.quit = true,
            menu::Did::ResetAerial => self.telly.set.reset_aerial(),
            menu::Did::PutIn(game) => self.console_put(game),
            menu::Did::TakeOut => self.console_take_out(),
            menu::Did::Look => {}
        }
    }

    fn take_prefs(&mut self, prefs: Prefs, out: &mut Out) {
        let before = std::mem::replace(&mut self.prefs, prefs);
        if before.calm != self.prefs.calm {
            self.hosted.app_mut().set_calm(self.prefs.calm);
        }
        if before.rate != self.prefs.rate {
            out.rate = Some(self.prefs.rate);
        }
        out.ask_eyes |= self.can.eyes && self.prefs.look_to_point && !before.look_to_point;
        if before.left_handed != self.prefs.left_handed || !before.tv.remote && self.prefs.tv.remote {
            self.telly.holder = None;
        }
        if before.left_handed != self.prefs.left_handed {
            self.chose = usize::from(!self.prefs.left_handed);
        }
        self.changed |= (before.text, before.panel) != (self.prefs.text, self.prefs.panel);
        let place = |prefs: &Prefs| (prefs.panel_distance, prefs.panel_height);
        if place(&before) != place(&self.prefs) {
            (self.spot.far, self.spot.rise) = (self.prefs.panel_distance, self.prefs.panel_height.to_radians());
        }
        if before.posture != self.prefs.posture {
            self.recentre_here();
        }
        self.prefs.save(self.folder.as_deref());
    }

    fn pick(&mut self, shape: Option<menu::Shape>) {
        let film = self.now.as_ref().and_then(|(_, now)| now.film.clone());
        self.picked = film.as_ref().zip(shape).map(|(film, shape)| (film.title.clone(), shape));
        self.film_changed(film.as_ref());
    }

    // ---- Light ----

    fn film_runs(&self) -> bool {
        self.cinema
            && self.now.as_ref().and_then(|(_, now)| now.film.as_ref()).is_none_or(|film| film.run != Run::Paused)
    }

    /// Soft changes only: one room goes before the next comes, and lamps take their time.
    fn fade(&mut self, dt: f32) {
        let wanted = if self.cinema && self.film.layout.view != View::Flat {
            Behind::Dark
        } else if self.prefs.place == Place::Real && self.can.real {
            Behind::Real
        } else {
            Behind::Room(self.prefs.room)
        };
        if self.behind == wanted {
            self.seen = towards(self.seen, 1.0, dt / 0.4);
        } else {
            self.seen = towards(self.seen, 0.0, dt / 0.4);
            if self.seen <= 0.0 {
                self.behind = wanted;
            }
        }
        let lamps = if self.film_runs() {
            0.0
        } else if self.playing_music {
            self.prefs.lamps * 0.25
        } else {
            self.prefs.lamps
        };
        self.lamps = towards(self.lamps, lamps, dt / 1.5);
        let dim = if self.menu_open || self.hint { BEHIND } else { 1.0 };
        self.dim = towards(self.dim, dim, dt / 0.5);
        let closed = if self.is_carrying() { self.prefs.vignette } else { 0.0 };
        self.vignette = towards(self.vignette, closed, dt / 0.25);
    }

    // ---- Drawing ----

    /// Draws every picture that changed. The host hands in the encoder, and then calls [`Stage::sent`].
    pub fn draw(&mut self, kit: &mut Kit<'_>, dt: f32) -> Result<(), String> {
        self.draw_cards(kit)?;
        self.draw_app(kit)?;
        self.draw_film(kit, dt)?;
        self.draw_tv(kit, dt)?;
        self.draw_music(kit, dt)
    }

    fn draw_cards(&mut self, kit: &mut Kit<'_>) -> Result<(), String> {
        let theme = match &self.now {
            Some((_, now)) => comfortable(&self.comfort, &now.theme),
            None => return Ok(()),
        };
        let comfort = self.comfort;
        let weighed = |mut scene: Scene| {
            heavy(&comfort, &mut scene);
            scene
        };
        if std::mem::take(&mut self.keys_new) && self.typing.is_some() {
            self.keys.show(weighed(self.keyboard.scene(&theme, &mut self.text)));
        }
        if std::mem::take(&mut self.cards_new) {
            if self.menu_open {
                self.menu.prefs = self.prefs.clone();
                self.cards.show(weighed(self.menu.scene(&theme, &mut self.text)));
            } else if self.hint {
                self.cards.show(weighed(plate::first_steps(self.hint_bare, self.prefs.left_handed, &theme)));
            }
            // With no hand to press with, it stays: over a film with its controls, and where the panel is put away.
            let looks = self.prefs.dwells();
            let gone = if self.on_screen() { !looks || self.controls_hidden() } else { self.hidden && !looks };
            if gone {
                self.bar.hide();
            } else {
                self.bar.show(weighed(bar::scene(&theme, &mut self.text, looks)));
            }
        }
        let shapes = self.places();
        let shape = |which| shapes.iter().find(|(is, ..)| *is == which).map(|(.., shape)| *shape);
        for (board, which) in
            [(&mut self.keys, Which::Keyboard), (&mut self.cards, Which::Menu), (&mut self.bar, Which::Bar)]
        {
            if let Some(shape) = shape(which) {
                board.draw(kit, &mut self.text, &shape)?;
            }
        }
        for (.., plate) in &mut self.guests {
            let mut own = Kit { device: kit.device, queue: kit.queue, encoder: &mut *kit.encoder, sheets: &mut Plain };
            plate.draw(&mut own, &mut self.text, &Shape::Panel { size: Vec2::ONE, radius: f32::INFINITY })?;
            plate.settle();
        }
        Ok(())
    }

    fn draw_app(&mut self, kit: &mut Kit<'_>) -> Result<(), String> {
        if self.hidden {
            return Ok(());
        }
        let viewport = *self.hosted.viewport();
        let size = |points: f32| (points * viewport.scale).ceil() as u32;
        let (_, shape) = self.app_place();
        let new = self.app.fit(kit, Which::App, (size(viewport.size.0), size(viewport.size.1)), &shape)?;
        if !new && !self.hosted.needs_drawing() {
            return Ok(());
        }
        let (Some((painter, _)), Some(sheet)) = (&mut self.app.painter, &mut self.app.sheet) else { return Ok(()) };
        let target = sheet.begin()?;
        // On the cinema's screen the panel is as wide as that is.
        let panel = if self.cinema { self.prefs.screen.max(self.prefs.panel) } else { self.prefs.panel };
        let cinema = self.cinema;
        let (mut bare, mut music) = (false, false);
        self.hosted.draw(painter, kit.device, kit.queue, kit.encoder, &target, !cinema, |scene| {
            if cinema {
                let gone = picture_nodes(scene);
                scene.nodes.retain(|node| !gone.contains(&node.id));
                scene.background = Rgba::TRANSPARENT;
                bare = scene.nodes.is_empty();
            }
            music = without_visualizer(scene, panel);
        })?;
        (self.bare, self.playing_music, sheet.drawn) = (bare, music, true);
        Ok(())
    }

    /// The pixels worth making for a film: no more than it has, and no more than the headset can show.
    fn film_size(&self, (width, height): (u32, u32)) -> (u32, u32) {
        let layout = &self.film.layout;
        let across = match layout.view {
            View::Flat => {
                self.prefs.screen * self.can.density * if layout.stereo == Stereo::SideBySide { 2.0 } else { 1.0 }
            }
            _ => f32::INFINITY,
        };
        let most = across.min(self.can.film.max(1024) as f32);
        let share = (most / width.max(1) as f32).min(self.can.film.max(1024) as f32 / height.max(1) as f32).min(1.0);
        let side = |length: u32| ((length as f32 * share).round() as u32).max(2).next_multiple_of(2);
        (side(width), side(height))
    }

    fn draw_film(&mut self, kit: &mut Kit<'_>, dt: f32) -> Result<(), String> {
        let shape = cinema::screen(&self.film.layout, &self.prefs, self.film.aspect).1;
        let mut fresh = None;
        if self.cinema {
            let layout = self.film.layout;
            let known = self.hosted.app_mut().sources().1.map(|video| (video.width, video.height));
            let size = known.map(|frame| self.film_size(frame));
            let new = match size {
                // While its width is pulled by hand the picture's own size stays, unless it is far off.
                Some(size)
                    if self.film.canvas.sheet.as_ref().is_none_or(|sheet| {
                        self.film.frame != known.unwrap_or_default() || size.0.abs_diff(sheet.size.0) * 4 > sheet.size.0
                    }) =>
                {
                    self.film.canvas.fit(kit, Which::Film, size, &shape)?
                }
                _ => false,
            };
            let film = &mut self.film;
            let (_, video) = self.hosted.app_mut().sources();
            if let (Some(mut video), Some((painter, _)), Some(sheet)) =
                (video, &mut film.canvas.painter, &mut film.canvas.sheet)
            {
                let words: Vec<u64> = video.subtitles.iter().map(|one| one.key).collect();
                if new || film.serial != Some(video.serial) || film.words != words {
                    (film.serial, film.frame) = (Some(video.serial), (video.width, video.height));
                    film.words = words;
                    let laid = overlays(video.subtitles, &layout);
                    (video.placement, video.subtitles) = (Placement::default(), &laid);
                    let size = (sheet.size.0 as f32, sheet.size.1 as f32);
                    let mut scene = Scene::new("Film", size, &plate::over_the_room());
                    scene.background = Rgba([0, 0, 0, 255]);
                    scene.push("film", Rect::new(0.0, 0.0, size.0, size.1), None, Paint::Video);
                    let target = sheet.begin()?;
                    painter.render(
                        &scene,
                        1.0,
                        Marks::default(),
                        &mut self.text,
                        &mut Pictures::default(),
                        kit.device,
                        kit.queue,
                        kit.encoder,
                        &target,
                        Some(video),
                        &Views::default(),
                        1.0,
                    )?;
                    sheet.drawn = true;
                    let now = Instant::now();
                    if film.looked.is_none_or(|at| now - at > LOOK) {
                        (film.looked, fresh) = (Some(now), Some((target, sheet.layered)));
                    }
                }
            }
        }
        let on = self.on_screen() && self.film.canvas.sheet().is_some();
        if !on && self.walls.is_none() {
            return Ok(());
        }
        let walls = self.walls.get_or_insert_with(|| Walls::new(kit.device));
        let part = film::parts(&self.film.layout)[0];
        let picture = fresh.as_ref().map(|(view, _)| (view, part));
        walls.step(kit.device, kit.queue, kit.encoder, on.then_some(picture), dt);
        if let Some((view, true)) = &fresh {
            // The runtime takes its picture back as one that was drawn on, not one that was read.
            kit.encoder.transition_resources(
                std::iter::empty::<wgpu::BufferTransition<&wgpu::Buffer>>(),
                std::iter::once(wgpu::TextureTransition {
                    texture: view.texture(),
                    selector: None,
                    state: wgpu::TextureUses::COLOR_TARGET,
                }),
            );
        }
        Ok(())
    }

    fn music_place(&self) -> (Pose, Shape) {
        let Spot { turn, rise, far } = self.spot;
        let far = far * 1.12;
        (self.tipped(turn, rise, far), cinema::bent(MUSIC, MUSIC_ASPECT, far))
    }

    fn draw_music(&mut self, kit: &mut Kit<'_>, dt: f32) -> Result<(), String> {
        let guarded = match self.hosted.views().get("visualizer") {
            Some(Drawn::Texture { view, width, height }) if self.playing_music && !self.hidden => {
                Some((view.clone(), *width, *height))
            }
            _ => None,
        };
        if let Some((view, width, height)) = &guarded {
            let shape = self.music_place().1;
            self.music.fit(kit, Which::Music, (1024, (1024.0 / MUSIC_ASPECT) as u32), &shape)?;
            if let (Some((painter, _)), Some(sheet)) = (&mut self.music.painter, &mut self.music.sheet) {
                let size = (sheet.size.0 as f32, sheet.size.1 as f32);
                let mut scene = Scene::new("Visualizer", size, &plate::over_the_room());
                scene.background = Rgba([0, 0, 0, 255]);
                let paint = Paint::View { slot: "visualizer".into() };
                scene.push("visualizer", Rect::new(0.0, 0.0, size.0, size.1), None, paint);
                let mut views = Views::default();
                views.set("visualizer", Drawn::Texture { view: view.clone(), width: *width, height: *height });
                let target = sheet.begin()?;
                painter.render(
                    &scene,
                    1.0,
                    Marks::default(),
                    &mut self.text,
                    &mut Pictures::default(),
                    kit.device,
                    kit.queue,
                    kit.encoder,
                    &target,
                    None,
                    &views,
                    1.0,
                )?;
                sheet.drawn = true;
            }
        } else if self.music.sheet.is_some() {
            self.music = Canvas::default();
        }
        let light = guarded.as_ref().map(|(view, ..)| view).filter(|_| self.prefs.around);
        if light.is_some() || self.around.is_some() {
            let around = self.around.get_or_insert_with(|| Around::new(kit.device));
            around.step(kit.device, kit.queue, kit.encoder, light, dt);
        }
        Ok(())
    }

    /// The encoder of [`Stage::draw`] was handed in.
    pub fn sent(&mut self) {
        self.keys.sent();
        self.cards.sent();
        self.bar.sent();
        self.app.sent();
        self.film.canvas.sent();
        self.music.sent();
        self.tv_sent();
        if let Some(around) = &mut self.around {
            around.sent();
        }
        if let Some(walls) = &mut self.walls {
            walls.sent();
        }
    }

    /// What there is to see now, as the person sits.
    pub fn seen(&self) -> Seen {
        let mut surfaces = Vec::new();
        let mut layered = Vec::new();
        let mut add = |which, sheet: Option<&Sheet>, (pose, shape): (Pose, Shape), parts, opaque, corner| {
            let Some(sheet) = sheet else { return };
            if sheet.layered {
                layered.push(which);
            }
            let view = sheet.view().clone();
            // The menu, the keyboard and the row under the panel are in front; the rest steps back with the room.
            let seen = if matches!(which, Which::Menu | Which::Keyboard) { 1.0 } else { self.dim };
            surfaces.push(Surface { which, pose, shape, view, size: sheet.size, parts, opaque, corner, seen });
        };
        if self.cinema {
            let place = cinema::screen(&self.film.layout, &self.prefs, self.film.aspect);
            add(Which::Film, self.film.canvas.sheet(), place, film::parts(&self.film.layout), true, 0.0);
        }
        if self.playing_music && !self.hidden && !self.covered() {
            add(Which::Music, self.music.sheet(), self.music_place(), [WHOLE; 2], true, 0.0);
        }
        for (which, pose, shape) in self.places() {
            let sheet = match which {
                Which::App => self.app.sheet().filter(|_| !(self.cinema && self.bare)),
                Which::Bar => self.bar.sheet(),
                Which::Menu => self.cards.sheet(),
                Which::Keyboard => self.keys.sheet(),
                Which::Film | Which::Music => None,
            };
            let clear = which == Which::Bar || which == Which::App && (self.cinema || self.playing_music);
            add(which, sheet, (pose, shape), [WHOLE; 2], !clear, if clear { 0.0 } else { 0.03 });
        }
        let room = self.room_pose();
        let still = |hand: &HandState| hand.moved.is_none_or(|at| at.elapsed() > STILL);
        let quiet = self.film_runs() && self.controls_hidden() && self.hands.iter().all(still);
        let looks = self.looked.is_some();
        let hands = self.hands.iter().enumerate().filter(|_| !quiet).filter_map(|(at, hand)| {
            let held = hand.held.clone()?;
            // No controller through the set's remote; its ray shows where it points, once it points at something.
            let remote = matches!(held, Held::Controller { .. }) && self.holds_remote(at);
            let idle = remote && hand.on.is_none() && self.tv_far(at).is_none();
            let far = hand.on.map(|(_, met)| met.far).or_else(|| self.tv_far(at));
            // Out of the remote's far end, and not over its keys.
            let out = if remote { self.tv_ray_out(hand.ray) } else { 0.0 };
            let from = |ray: Pose| Pose::new(ray.at + ray.ahead() * out, ray.turn);
            Some(Hand {
                held: if remote { Held::Remote } else { held },
                ray: hand.ray.filter(|_| !looks && !idle).map(from),
                far: far.map(|far| (far - out).max(0.0)),
                pressed: hand.pressed,
                leads: at == self.leads,
            })
        });
        // Where one looks is a dot and no ray. The head's shows on nothing too, so that it can be aimed.
        let dot = self.looked.filter(|_| !quiet).and_then(|(_, by_eyes)| {
            let hand = &self.hands[self.leads];
            let far = hand.on.map(|(_, met)| met.far).or((!by_eyes).then_some(2.0))?;
            let (ray, far) = (Some(hand.ray?), Some(far));
            Some(Hand { held: Held::Nothing, ray, far, pressed: hand.pressed.max(self.dwelt), leads: true })
        });
        let guests = if matches!(self.behind, Behind::Room(_)) { &self.guests[..] } else { &[] };
        let guests =
            crate::rooms::plan(self.prefs.room).seats.iter().zip(guests).map(|(seat, (person, away, plate))| Guest {
                seat: room.then(seat),
                colour: linear(person.colour),
                name: plate.sheet().map(|sheet| (sheet.view().clone(), sheet.size)),
                away: *away,
            });
        Seen {
            hands: hands.chain(dot).collect(),
            guests: guests.collect(),
            surfaces,
            layered,
            behind: self.behind,
            room: room.matrix(),
            lamps: self.lamps,
            real: self.prefs.real_light,
            glow: self.tv_glow().unwrap_or_else(|| match &self.walls {
                Some(walls) if self.prefs.glow => walls.glow(1.0),
                _ => Glow::default(),
            }),
            around: self.around.as_ref().and_then(|around| around.view().cloned()),
            vignette: self.vignette,
            seen: self.seen * self.dim,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use witty_client::host;

    #[test]
    fn a_field_for_an_address_or_a_code_has_the_letters() {
        let field = |label: &str| witty_shell::hosted::Field {
            id: witty_scene::NodeId::of("field"),
            label: label.into(),
            value: String::new(),
            search: false,
            plain: true,
        };
        assert_eq!(purpose(&field("Address, code or invite link")), Purpose::Address);
        assert_eq!(purpose(&field("Pairing code")), Purpose::Code);
        assert_eq!(purpose(&field("Password")), Purpose::Password);
    }

    #[test]
    fn nothing_on_the_panel_is_small_to_read_or_to_press() {
        let folder = std::env::temp_dir().join(format!("witty-xr-read-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder of its own");
        let viewport = Stage::viewport();
        let mut hosted = Hosted::new(viewport, || {}, |waker| host::silent(&waker, Some(folder.clone())));
        // The first page, as the app lays it out for this panel: nothing has to be drawn for its sizes.
        let scene = hosted.app_mut().scene(&viewport, None, &mut Text::default());
        // Millimetres at a metre to a point, as wide as the panel stands before anyone pulls it.
        let millimetres = Prefs::default().panel.to_radians() * 1000.0 / viewport.size.0;
        assert!((millimetres / MM - 1.0).abs() < 1e-3, "{millimetres} mm to a point");
        // A line of the smallest words is 1.2 degrees high, which is 21 mm.
        for node in &scene.nodes {
            if let Paint::Text { style, text } = &node.paint {
                let high = style.size * 1.3 * millimetres;
                assert!(high >= 21.0, "{text:?} is {high} mm high");
            }
            if let (Some(_), Some(access)) = (&node.action, &node.access) {
                let high = node.rect.h * millimetres;
                assert!(high >= 63.9, "{:?} is {high} mm high", access.label);
            }
        }
        // The shared screens' buttons are at least 44 points where fingers press, and their smallest words 11.5.
        assert!(44.0 * millimetres >= 63.9);
        assert!(11.5 * 1.3 * millimetres >= 21.0);
        // The app's own screens: their quieter words are 0.75 of the body's 16 points.
        let quiet = 16.0 * 0.75 * viewport.comfort.text_scale * millimetres;
        assert!(quiet * 1.3 >= 21.0, "{quiet}");
        // Room for the layout of a tablet or a computer, and top and bottom in view without looking far.
        assert!(viewport.size.0.min(viewport.size.1) >= 600.0);
        assert!(2.0 * (WIDE.1 / 2000.0).atan() < 55.0_f32.to_radians());
        hosted.close();
        let _ = std::fs::remove_dir_all(&folder);
    }
}
