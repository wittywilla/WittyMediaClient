//! The headset's own menu: where one sits, how large the screen is, how a film is shown, the visualizer, who else is
//! there, and what makes it comfortable. Sections are tabs along the top, each in two columns, and a row at the bottom
//! leads back.
//!
//! It holds the [`Prefs`] it is given and says what changed; the app keeps them.

use witty_paint::Text;
use witty_scene::{Access, Action, Fill, NodeId, Paint, Range, Rect, Rgba, Role, Scene, TextMeasure, TextStyle, Theme};

use crate::consoles::Model;
use crate::plate::{Button, Look, Ui};
use crate::prefs::{DWELLS, HEIGHTS, Place, Posture, Prefs, TURNS};
use crate::rooms::Kind;
use crate::sets::Era;
use crate::tv::{Reception, years};

/// The picture's size in points.
pub const SIZE: (f32, f32) = (1000.0, 880.0);
/// How much larger to the eye a point of it is than one of the cards': it is read from the seat, past a lit television.
pub const LARGER: f32 = 1.25;

/// The least anything to press is across: 67 mm seen at a metre, a point being larger here than on a card.
const TARGET: f32 = 64.0;
/// Between two things to press: 17 mm at a metre.
const APART: f32 = 16.0;
/// The three sizes of words. To the eye they are the app's own: its body is as high as `BODY`, and its quieter words a
/// little under `SECONDARY`.
const HEADING: f32 = 26.0;
const BODY: f32 = 23.0;
const SECONDARY: f32 = 20.0;

const EDGE: f32 = 32.0;
const GUTTER: f32 = 40.0;
const COLUMN: f32 = (SIZE.0 - EDGE * 2.0 - GUTTER) / 2.0;
const LEFT: f32 = EDGE;
const RIGHT: f32 = EDGE + COLUMN + GUTTER;
/// Where what a tab holds starts, and where that goes on under a heading.
const TOP: f32 = 124.0;
const UNDER: f32 = TOP + 50.0;
const FOOT: f32 = SIZE.1 - EDGE - TARGET;
/// Between one group of things and the next in a column.
const GROUP: f32 = 28.0;
/// From one slider to the next, and from a slider's top to its bar.
const SLIDER: f32 = 124.0;
const TO_BAR: f32 = 42.0;
/// The buttons at a slider's ends.
const STEPPER: f32 = TARGET;

/// How a picture that isn't flat or single is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stereo {
    #[default]
    Mono,
    SideBySide,
    OverUnder,
}

/// What a picture is wrapped on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Flat,
    /// Half of all around.
    Half,
    Full,
}

/// How a film is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shape {
    pub stereo: Stereo,
    pub view: View,
    /// The right eye's picture comes first.
    pub swapped: bool,
    /// Each eye's picture is whole width, not squeezed into half. `None`: as the film's size suggests.
    pub full_width: Option<bool>,
}

impl Shape {
    /// In a few words.
    pub fn words(&self) -> String {
        let stereo = match self.stereo {
            Stereo::Mono => "Flat",
            Stereo::SideBySide => "Side by side",
            Stereo::OverUnder => "Top and bottom",
        };
        match self.view {
            View::Flat => stereo.to_owned(),
            View::Half => format!("{stereo}, 180°"),
            View::Full => format!("{stereo}, 360°"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Place,
    Screen,
    Picture,
    Music,
    Together,
    Comfort,
    Tv,
    /// The console beside the television, and its games.
    Games,
}

impl Tab {
    pub const ALL: [Self; 8] =
        [Self::Place, Self::Screen, Self::Picture, Self::Music, Self::Tv, Self::Games, Self::Together, Self::Comfort];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Place => "Place",
            Self::Screen => "Screen",
            Self::Picture => "Picture",
            Self::Music => "Music",
            Self::Together => "Together",
            Self::Comfort => "Comfort",
            Self::Tv => "TV",
            Self::Games => "Games",
        }
    }
}

/// Somebody in the watch party.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub colour: [u8; 3],
    pub state: String,
}

/// The sliders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    Lamps,
    Screen,
    Distance,
    Curve,
    Seat,
    Depth,
    Vignette,
    Text,
    /// How light the real room is, where the lamps are otherwise.
    Real,
    /// The app's panel.
    Panel,
    Near,
    Height,
    Tilt,
}

impl Slider {
    const ALL: [Self; 13] = [
        Self::Lamps,
        Self::Screen,
        Self::Distance,
        Self::Curve,
        Self::Seat,
        Self::Depth,
        Self::Vignette,
        Self::Text,
        Self::Real,
        Self::Panel,
        Self::Near,
        Self::Height,
        Self::Tilt,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Lamps => "lamps",
            Self::Screen => "screen",
            Self::Distance => "distance",
            Self::Curve => "curve",
            Self::Seat => "seat",
            Self::Depth => "depth",
            Self::Vignette => "vignette",
            Self::Text => "text",
            Self::Real => "real-light",
            Self::Panel => "panel",
            Self::Near => "near",
            Self::Height => "height",
            Self::Tilt => "tilt",
        }
    }

    const fn words(self) -> &'static str {
        match self {
            Self::Lamps => "Lamps",
            Self::Screen => "Screen size",
            Self::Distance => "Distance",
            Self::Curve => "Curve",
            Self::Seat => "Seat",
            Self::Depth => "Subtitles stand out",
            Self::Vignette => "Narrow view when moving",
            Self::Text => "Size of words and buttons",
            Self::Real => "Brightness of your room",
            Self::Panel => "Panel size",
            Self::Near => "Panel distance",
            Self::Height => "Panel height",
            Self::Tilt => "Panel tilt",
        }
    }

    /// Least, most, and how far one step goes: what [`Prefs::within`] holds them to.
    const fn range(self) -> (f32, f32, f32) {
        match self {
            Self::Lamps | Self::Vignette => (0.0, 1.0, 0.1),
            Self::Screen => (30.0, 110.0, 5.0),
            Self::Distance => (2.0, 20.0, 0.5),
            Self::Curve => (0.0, 1.0, 0.25),
            Self::Seat => (-2.0, 2.0, 1.0),
            Self::Depth => (0.0, 0.5, 0.05),
            Self::Text => (0.8, 1.8, 0.1),
            Self::Real => (0.2, 1.0, 0.1),
            Self::Panel => (35.0, 100.0, 5.0),
            Self::Near => (0.6, 5.0, 0.1),
            Self::Height => (HEIGHTS.0, HEIGHTS.1, 5.0),
            Self::Tilt => (-30.0, 30.0, 5.0),
        }
    }

    fn get(self, prefs: &Prefs) -> f32 {
        match self {
            Self::Lamps => prefs.lamps,
            Self::Screen => prefs.screen,
            Self::Distance => prefs.distance,
            Self::Curve => prefs.curve,
            Self::Seat => prefs.seat as f32,
            Self::Depth => prefs.words_depth,
            Self::Vignette => prefs.vignette,
            Self::Text => prefs.text,
            Self::Real => prefs.real_light,
            Self::Panel => prefs.panel,
            Self::Near => prefs.panel_distance,
            Self::Height => prefs.panel_height,
            Self::Tilt => prefs.panel_tilt,
        }
    }

    fn set(self, prefs: &mut Prefs, value: f32) {
        let (least, most, step) = self.range();
        // To a whole number of steps, so that they add up to the same numbers again.
        let value = (((value - least) / step).round() * step + least).clamp(least, most);
        let value = (value * 1000.0).round() / 1000.0;
        match self {
            Self::Lamps => prefs.lamps = value,
            Self::Screen => prefs.screen = value,
            Self::Distance => prefs.distance = value,
            Self::Curve => prefs.curve = value,
            Self::Seat => prefs.seat = value as i32,
            Self::Depth => prefs.words_depth = value,
            Self::Vignette => prefs.vignette = value,
            Self::Text => prefs.text = value,
            Self::Real => prefs.real_light = value,
            Self::Panel => prefs.panel = value,
            Self::Near => prefs.panel_distance = value,
            Self::Height => prefs.panel_height = value,
            Self::Tilt => prefs.panel_tilt = value,
        }
    }

    fn said(self, prefs: &Prefs) -> String {
        let value = self.get(prefs);
        let percent = |share: f32| format!("{}%", (share * 100.0).round());
        match self {
            Self::Screen | Self::Panel => format!("{}°", value.round()),
            Self::Height => match value.round() as i32 {
                0 => "Eye level".into(),
                n if n < 0 => format!("{}° below your eyes", -n),
                n => format!("{n}° above your eyes"),
            },
            Self::Tilt => match value.round() as i32 {
                0 => "Straight".into(),
                n if n < 0 => format!("Top {}° away", -n),
                n => format!("Top {n}° toward you"),
            },
            Self::Distance | Self::Near => format!("{} m", (value * 10.0).round() / 10.0),
            Self::Curve if value <= 0.0 => "Flat".into(),
            Self::Seat => match prefs.seat {
                0 => "Middle row".into(),
                -1 => "1 row nearer".into(),
                1 => "1 row farther".into(),
                n if n < 0 => format!("{} rows nearer", -n),
                n => format!("{n} rows farther"),
            },
            _ => percent(value),
        }
    }

    /// Where it stands: its tab and its top left corner.
    fn place(self) -> (Tab, f32, f32) {
        match self {
            Self::Lamps => (Tab::Place, RIGHT, UNDER),
            Self::Screen => (Tab::Screen, LEFT, TOP),
            Self::Distance => (Tab::Screen, LEFT, TOP + SLIDER),
            Self::Curve => (Tab::Screen, LEFT, TOP + SLIDER * 2.0),
            Self::Seat => (Tab::Screen, LEFT, TOP + SLIDER * 3.0),
            Self::Depth => (Tab::Screen, LEFT, TOP + SLIDER * 4.0),
            Self::Vignette => (Tab::Comfort, LEFT, PAGE),
            Self::Text => (Tab::Comfort, LEFT, PAGE + SLIDER),
            Self::Real => (Tab::Place, RIGHT, UNDER),
            Self::Panel => (Tab::Screen, LEFT, TOP),
            Self::Near => (Tab::Screen, LEFT, TOP + SLIDER),
            Self::Height => (Tab::Screen, LEFT, TOP + SLIDER * 2.0),
            Self::Tilt => (Tab::Screen, LEFT, TOP + SLIDER * 3.0),
        }
    }

    /// The part of the bar that can be pressed.
    fn bar(self) -> Rect {
        let (_, x, y) = self.place();
        Rect::new(x + STEPPER + APART, y + TO_BAR, COLUMN - (STEPPER + APART) * 2.0, STEPPER)
    }
}

/// Where a column goes on under the choice of a tab's page.
const PAGE: f32 = TOP + TARGET + GROUP;
/// The knob's width: the bar's ends are half of it in from the ends of what is pressed.
const KNOB: f32 = 28.0;

/// What a press came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    Prefs(Prefs),
    /// The person picked how the film is shown.
    Shape(Shape),
    /// The person gave that back to what is found in the film.
    AutoShape,
    Recentre,
    ResetPlace,
    /// Puts the television's aerial straight again.
    ResetAerial,
    /// Puts this one of the listed games in the console.
    PutIn(usize),
    TakeOut,
    Close,
    HidePanel,
    Leave,
    /// Only the menu itself looks different.
    Look,
}

/// How many games the list shows at once.
const ROWS: usize = 5;

/// Between the rows of a long list.
const CLOSE: f32 = 10.0;

/// What the menu knows of the console's games.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shelved {
    pub titles: Vec<String>,
    /// The one that is in the console.
    pub inside: Option<usize>,
    /// Why there is no list yet.
    pub note: String,
    pub page: usize,
}

#[derive(Clone, Debug)]
pub struct Menu {
    pub tab: Tab,
    /// The Screen tab is about the app's panel, and not about the movie's screen.
    pub panel: bool,
    /// The Comfort tab is about hands and eyes.
    pub pointing: bool,
    pub prefs: Prefs,
    /// What the person picked for this film; `None` is Automatic.
    pub shape: Option<Shape>,
    /// What was found in the film.
    pub found: Shape,
    /// The headset can show the real room.
    pub real: bool,
    /// The headset can tell where the eyes look.
    pub eyes: bool,
    /// The rates the display can run at.
    pub rates: Vec<u32>,
    pub people: Vec<Person>,
    /// The games the console takes.
    pub games: Shelved,
    /// The row that asks before calm mode is turned off.
    asking: bool,
}

/// A button with the menu's size of words.
fn sized(words: &str, action: Action) -> Button<'_> {
    Button { size: SECONDARY, radius: 30.0, ..Button::new(words, action) }
}

fn press_of(item: impl Into<String>) -> Action {
    Action::command("menu", item)
}

/// Whether this is one end of a slider, which is pressed again and again.
pub fn steps(action: &Action) -> bool {
    item_of(action).is_some_and(|item| item.starts_with("less:") || item.starts_with("more:"))
}

fn item_of(action: &Action) -> Option<&str> {
    match action {
        Action::Command { op, item, .. } if op == "menu" => Some(item),
        _ => None,
    }
}

impl Menu {
    pub fn new(prefs: Prefs) -> Self {
        Self {
            tab: Tab::Place,
            panel: false,
            pointing: false,
            prefs: prefs.within(),
            shape: None,
            found: Shape::default(),
            real: false,
            eyes: false,
            rates: Vec::new(),
            people: Vec::new(),
            games: Shelved::default(),
            asking: false,
        }
    }

    /// The panel's place is being chosen: it has to be seen.
    pub fn previews(&self) -> bool {
        self.tab == Tab::Screen && self.panel
    }

    /// Whether a slider is on the page that shows.
    fn has(&self, slider: Slider) -> bool {
        slider.place().0 == self.tab
            && match slider {
                Slider::Lamps => self.prefs.place == Place::Room,
                Slider::Real => self.prefs.place == Place::Real,
                Slider::Panel | Slider::Near | Slider::Height | Slider::Tilt => self.panel,
                Slider::Vignette | Slider::Text => !self.pointing,
                Slider::Screen | Slider::Distance | Slider::Curve | Slider::Seat | Slider::Depth => !self.panel,
            }
    }

    /// Whether the row that asks about calm mode is open.
    pub fn asking(&self) -> bool {
        self.asking
    }

    fn changed(&mut self, change: impl FnOnce(&mut Prefs)) -> Option<Did> {
        let before = self.prefs.clone();
        change(&mut self.prefs);
        self.prefs = self.prefs.clone().within();
        Some(if self.prefs == before { Did::Look } else { Did::Prefs(self.prefs.clone()) })
    }

    fn shaped(&mut self, change: impl FnOnce(&mut Shape)) -> Option<Did> {
        // A first pick starts from what was found.
        let mut shape = self.shape.unwrap_or(self.found);
        change(&mut shape);
        self.shape = Some(shape);
        Some(Did::Shape(shape))
    }

    /// A ray was pressed at a point of the menu: on a slider's bar, the value there.
    pub fn pointed(&mut self, x: f32, y: f32) -> Option<Did> {
        let slider = Slider::ALL.into_iter().find(|s| self.has(*s) && s.bar().contains(x, y))?;
        let bar = slider.bar();
        let share = ((x - bar.x - KNOB / 2.0) / (bar.w - KNOB)).clamp(0.0, 1.0);
        let (least, most, _) = slider.range();
        self.changed(|prefs| slider.set(prefs, least + (most - least) * share))
    }

    /// Left (-1) or right (1) on the thumbstick while a slider's bar has focus.
    pub fn nudge(&mut self, action: &Action, way: i32) -> Option<Did> {
        let name = item_of(action)?.strip_prefix("bar:")?;
        let slider = Slider::ALL.into_iter().find(|s| s.name() == name)?;
        self.step(slider, way as f32)
    }

    fn step(&mut self, slider: Slider, ways: f32) -> Option<Did> {
        let to = slider.get(&self.prefs) + slider.range().2 * ways;
        self.changed(|prefs| slider.set(prefs, to))
    }

    pub fn press(&mut self, action: &Action) -> Option<Did> {
        let item = item_of(action)?;
        let was_asking = std::mem::take(&mut self.asking);
        let (what, which) = item.split_once(':').unwrap_or((item, ""));
        match what {
            "tab" => {
                self.tab = Tab::ALL.into_iter().find(|tab| tab.words() == which)?;
                Some(Did::Look)
            }
            "less" | "more" => {
                let slider = Slider::ALL.into_iter().find(|s| s.name() == which)?;
                self.step(slider, if what == "less" { -1.0 } else { 1.0 })
            }
            "room" => {
                let kind = Kind::ALL.into_iter().find(|kind| kind.words() == which)?;
                self.changed(|p| (p.place, p.room) = (Place::Room, kind))
            }
            "real" if self.real => self.changed(|p| p.place = Place::Real),
            "glow" => self.changed(|p| p.glow = !p.glow),
            "recentre" => Some(Did::Recentre),
            "posture" => {
                let posture = match which {
                    "standing" => Posture::Standing,
                    "lying" => Posture::Lying,
                    _ => Posture::Sitting,
                };
                // Again the same is for somebody who has moved since.
                if self.prefs.posture == posture {
                    return Some(Did::Recentre);
                }
                self.changed(|p| p.posture = posture)
            }
            "page" => {
                match which {
                    "movie" | "panel" => self.panel = which == "panel",
                    _ => self.pointing = which == "pointing",
                }
                Some(Did::Look)
            }
            "turns" => {
                let turns = which.parse().ok()?;
                self.changed(|p| p.turns = turns)
            }
            // Looking alone needs looking to point.
            "dwell" => {
                let dwell: f32 = which.parse().ok()?;
                self.changed(|p| (p.dwell, p.look_to_point) = (dwell, p.look_to_point || dwell > 0.0))
            }
            "reset" => Some(Did::ResetPlace),
            "auto" => {
                self.shape = None;
                Some(Did::AutoShape)
            }
            "stereo" => {
                let stereo = match which {
                    "mono" => Stereo::Mono,
                    "sbs" => Stereo::SideBySide,
                    _ => Stereo::OverUnder,
                };
                self.shaped(|shape| shape.stereo = stereo)
            }
            "view" => {
                let view = match which {
                    "flat" => View::Flat,
                    "half" => View::Half,
                    _ => View::Full,
                };
                self.shaped(|shape| shape.view = view)
            }
            "swap" => self.shaped(|shape| shape.swapped = !shape.swapped),
            "width" => {
                let full = match which {
                    "half" => Some(false),
                    "full" => Some(true),
                    _ => None,
                };
                self.shaped(|shape| shape.full_width = full)
            }
            "around" => self.changed(|p| p.around = !p.around),
            "calm" if !self.prefs.calm => self.changed(|p| p.calm = true),
            // Turning it off takes a second press, on the row that says why.
            "calm" => {
                self.asking = !was_asking;
                Some(Did::Look)
            }
            "calm-keep" => Some(Did::Look),
            "calm-off" if was_asking => self.changed(|p| p.calm = false),
            "hand" => self.changed(|p| p.left_handed = which == "left"),
            "buzz" => self.changed(|p| p.buzz = !p.buzz),
            "look" => self.changed(|p| p.look_to_point = !p.look_to_point),
            "rate" => {
                let rate = which.parse().ok().filter(|rate| self.rates.contains(rate));
                self.changed(|p| p.rate = rate)
            }
            "tv" => self.changed(|p| p.tv.stands = !p.tv.stands),
            "set" => {
                let era = Era::ALL.into_iter().find(|era| era.file() == which)?;
                self.changed(|p| (p.tv.era, p.tv.stands) = (era, true))
            }
            "remote" => {
                let style = Era::ALL.into_iter().find(|era| era.file() == which);
                self.changed(|p| p.tv.remote_style = style)
            }
            "held" => self.changed(|p| p.tv.remote = !p.tv.remote),
            "reception" => {
                let reception = Reception::ALL.into_iter().find(|one| one.words() == which)?;
                self.changed(|p| p.tv.reception = reception)
            }
            "aerial" => Some(Did::ResetAerial),
            "console" => {
                let console = Model::ALL.into_iter().find(|model| model.file() == which);
                self.games.page = 0;
                self.changed(|p| p.console = console.map(|model| model.file().to_owned()))
            }
            "put" => which.parse().ok().map(Did::PutIn),
            "take" => Some(Did::TakeOut),
            "games-page" => {
                let last = self.games.titles.len().saturating_sub(1) / ROWS;
                self.games.page = match which {
                    "next" => (self.games.page + 1).min(last),
                    _ => self.games.page.min(last).saturating_sub(1),
                };
                Some(Did::Look)
            }
            "tv-back" => self.changed(|p| {
                (p.tv.spots, p.tv.size) = ([None; 4], crate::tv::USUAL_SIZE);
                (p.tv.remote, p.tv.rest) = (true, None);
            }),
            "close" => Some(Did::Close),
            "hide" => Some(Did::HidePanel),
            "leave" => Some(Did::Leave),
            // A slider's bar is pressed with [`Self::pointed`].
            _ => None,
        }
    }

    pub fn scene(&self, theme: &Theme, text: &mut Text) -> Scene {
        let mut ui = Ui::new("Headset menu", SIZE, theme);
        self.tabs(&mut ui, text);
        // Its tab is gone where no TV can stand.
        let tab = if self.shows(self.tab) { self.tab } else { Tab::Place };
        match tab {
            Tab::Place => self.place(&mut ui, text),
            Tab::Screen => self.screen(&mut ui, text),
            Tab::Picture => self.picture(&mut ui, text),
            Tab::Music => self.music(&mut ui, text),
            Tab::Together => self.together(&mut ui, text),
            Tab::Comfort => self.comfort(&mut ui, text),
            Tab::Tv => self.television(&mut ui, text),
            Tab::Games => self.consoles(&mut ui, text),
        }
        self.leaving(&mut ui, text);
        let tab = format!("tab/{}", self.tab.words());
        ui.scene.default_focus = Some(NodeId::of(&tab));
        if self.asking {
            // The safe answer has the focus.
            ui.scene.claim = Some(NodeId::of("calm/keep"));
        }
        ui.scene
    }

    fn tabs(&self, ui: &mut Ui<'_>, text: &mut Text) {
        let theme = ui.theme;
        let strip = Rect::new(EDGE, 20.0, SIZE.0 - EDGE * 2.0, TARGET + 12.0);
        ui.boxed("tabs", strip, theme.card.with_opacity(0.6), strip.h / 2.0, Some((1.0, theme.border)));
        // No TV's tab where no TV can stand, and no games' without one standing.
        let shown: Vec<Tab> = Tab::ALL.into_iter().filter(|tab| self.shows(*tab)).collect();
        // Each as wide as its word and 18 either side, what's left over shared alike: the words stand evenly apart.
        let style = TextStyle::new(SECONDARY, theme.text_secondary).bold();
        let wide: Vec<f32> = shown.iter().map(|tab| text.measure(tab.words(), &style, 10_000.0).width + 36.0).collect();
        let spare = (strip.w - 12.0 - wide.iter().sum::<f32>()) / shown.len() as f32;
        let mut x = strip.x + 6.0;
        for (tab, wide) in shown.into_iter().zip(wide) {
            let rect = Rect::new(x, strip.y + 6.0, wide + spare, TARGET);
            x += rect.w;
            let key = format!("tab/{}", tab.words());
            let chosen = tab == self.tab;
            let action = press_of(format!("tab:{}", tab.words()));
            if chosen {
                let button = Button {
                    look: Look::Main,
                    radius: 28.0,
                    role: Role::Tab,
                    on: Some(true),
                    ..sized(tab.words(), action)
                };
                ui.button(text, &key, rect, Some("tabs"), button);
            } else {
                let access = Access::new(Role::Tab, tab.words()).selected(false);
                ui.target(&key, rect, 28.0, Rgba::TRANSPARENT, None, (action, access, Some("tabs")));
                let style = TextStyle::new(SECONDARY, theme.text_secondary).bold().centered();
                let paint = Paint::Text { text: tab.words().into(), style };
                ui.scene.push(&format!("{key}/words"), crate::plate::middle(rect, SECONDARY * 1.3), None, paint);
            }
        }
    }

    /// The row that is always there.
    fn leaving(&self, ui: &mut Ui<'_>, text: &mut Text) {
        let theme = ui.theme;
        ui.boxed("foot/rule", Rect::new(EDGE, FOOT - 22.0, SIZE.0 - EDGE * 2.0, 1.0), theme.border, 0.0, None);
        let (wide, gap) = (270.0, APART);
        let x = (SIZE.0 - wide * 3.0 - gap * 2.0) / 2.0;
        let buttons = [
            ("close", "Back to the app", Look::Main),
            ("hide", "Hide panel", Look::Plain),
            ("leave", "Leave the app", Look::Danger),
        ];
        for (at, (item, words, look)) in buttons.into_iter().enumerate() {
            let rect = Rect::new(x + at as f32 * (wide + gap), FOOT, wide, TARGET);
            let button = Button { look, ..sized(words, press_of(item)) };
            ui.button(text, &format!("foot/{item}"), rect, Some("foot"), button);
        }
    }

    fn place(&self, ui: &mut Ui<'_>, text: &mut Text) {
        let theme = ui.theme;
        heading(ui, "place/where", LEFT, TOP, "Where you are");
        let in_room = self.prefs.place == Place::Room;
        let mut cards: Vec<(String, &str, &str, bool, bool, Scenery)> = Kind::ALL
            .into_iter()
            .map(|kind| {
                let (about, scenery) = match kind {
                    Kind::Theatre => ("Rows of seats in the dark", Scenery::Theatre),
                    Kind::Living => ("A sofa and a lamp, evening", Scenery::Living),
                    Kind::Night => ("A quiet hill under the stars", Scenery::Night),
                };
                let chosen = in_room && self.prefs.room == kind;
                (format!("room:{}", kind.words()), kind.words(), about, chosen, true, scenery)
            })
            .collect();
        let about = if self.real { "See the room around you" } else { "This headset can't show it" };
        cards.push(("real".into(), "The real room", about, !in_room, self.real, Scenery::Real));

        let group = NodeId::of("place/rooms");
        for (at, (item, words, about, chosen, works, scenery)) in cards.into_iter().enumerate() {
            let key = format!("place/{at}");
            let rect = Rect::new(LEFT, UNDER + at as f32 * 120.0, COLUMN, 104.0);
            let fill = if chosen { theme.accent.with_opacity(0.2) } else { theme.card };
            let border = if chosen { (3.0, theme.accent) } else { (1.0, theme.border) };
            let access =
                Access::new(Role::Radio, format!("{words}. {about}")).checked(chosen).disabled(!works).inside(group);
            ui.target(&key, rect, 20.0, fill, Some(border), (press_of(item), access, None));
            picture_of(ui, &key, Rect::new(rect.x + 14.0, rect.y + 14.0, 76.0, 76.0), scenery, works);
            let ink = if works { theme.text } else { theme.text_secondary };
            let x = rect.x + 110.0;
            let room = rect.right() - x - 48.0;
            label(ui, &format!("{key}/name"), (x, rect.y + 21.0, room), words, TextStyle::new(BODY, ink).bold());
            let quiet = TextStyle::new(SECONDARY, theme.text_secondary);
            label(ui, &format!("{key}/about"), (x, rect.y + 57.0, room + 32.0), about, quiet);
            if chosen {
                let tick = Rect::new(rect.right() - 44.0, rect.y + 22.0, 26.0, 26.0);
                ui.icon(&format!("{key}/tick"), tick, "check", theme.text);
            }
        }

        heading(ui, "place/light", RIGHT, TOP, "Light");
        self.slider(ui, text, if in_room { Slider::Lamps } else { Slider::Real });
        let y = UNDER + TO_BAR + STEPPER + GROUP;
        let about = "The movie lights the walls around you.";
        let high = switch(ui, text, "glow", (RIGHT, y), "Light from the picture", about, self.prefs.glow, true);
        if self.prefs.takes_tv() {
            let about = "A television set in this room, to cast to.";
            switch(ui, text, "tv", (RIGHT, y + high + APART), "TV", about, self.prefs.tv.stands, true);
        }
    }

    fn television(&self, ui: &mut Ui<'_>, text: &mut Text) {
        let theme = ui.theme;
        let tv = &self.prefs.tv;
        let quiet = TextStyle::new(SECONDARY, theme.text_secondary);
        heading(ui, "tv/which", LEFT, TOP, "The set");
        for (at, era) in Era::ALL.into_iter().enumerate() {
            let on = tv.stands && tv.era == era;
            let words = format!("{}: {}", years(era), era.name());
            let button = Button {
                look: if on { Look::Main } else { Look::Plain },
                role: Role::Radio,
                on: Some(on),
                ..sized(&words, press_of(format!("set:{}", era.file())))
            };
            let rect = Rect::new(LEFT, UNDER + at as f32 * (TARGET + APART), COLUMN, TARGET);
            ui.button(text, &format!("tv/set/{at}"), rect, Some("tv/sets"), button);
        }
        let y = UNDER + Era::ALL.len() as f32 * (TARGET + APART) + GROUP - APART;
        let wide = (COLUMN - APART) / 2.0;
        let words = if tv.stands { "Put it away" } else { "Put it there" };
        let button = Button { ..sized(words, press_of("tv")) };
        ui.button(text, "tv/stands", Rect::new(LEFT, y, wide, TARGET), None, button);
        let button = Button { works: tv.stands, ..sized("Move it back", press_of("tv-back")) };
        ui.button(text, "tv/back", Rect::new(LEFT + wide + APART, y, wide, TARGET), None, button);

        heading(ui, "tv/remote", RIGHT, TOP, "Remote");
        let styles: Vec<(String, &str, bool)> = std::iter::once((None, "The set's"))
            .chain(Era::ALL.into_iter().map(|era| (Some(era), years(era))))
            .map(|(era, words)| (format!("remote:{}", era.map_or("own", Era::file)), words, tv.remote_style == era))
            .collect();
        let mut y = UNDER;
        for (row, some) in styles.chunks(3).enumerate() {
            chips(ui, text, &format!("tv/remotes/{row}"), (RIGHT, y), some, true);
            y += TARGET + APART;
        }
        let about = if tv.remote { "Close that hand to put it down." } else { "Point at it to pick it up." };
        y += switch(ui, text, "held", (RIGHT, y), "Hold the remote", about, tv.remote, true) + GROUP;
        label(ui, "tv/picture", (RIGHT, y, COLUMN), "Picture", quiet);
        y += 38.0;
        let calm = self.prefs.calm;
        // The long word has the room it needs.
        let short = (COLUMN - APART * 2.0) * 0.28;
        let mut x = RIGHT;
        for (one, wide) in Reception::ALL.into_iter().zip([short, short, COLUMN - APART * 2.0 - short * 2.0]) {
            let on = !calm && tv.reception == one;
            let button = Button {
                look: if on { Look::Main } else { Look::Plain },
                role: Role::Radio,
                on: Some(on),
                works: !calm,
                ..sized(one.words(), press_of(format!("reception:{}", one.words())))
            };
            let rect = Rect::new(x, y, wide, TARGET);
            ui.button(text, &format!("tv/reception/{}", one.words()), rect, Some("tv/reception"), button);
            x += wide + APART;
        }
        y += TARGET + 12.0;
        let about = if calm {
            "Calm mode (under Music) keeps static and interference off."
        } else {
            "Move the antenna's rods by hand to spoil the signal."
        };
        let style = TextStyle::new(SECONDARY, theme.text_secondary).lines(2);
        y += ui.flow(text, "tv/picture/about", (RIGHT, y, COLUMN), about, style) + 18.0;
        let button = Button { ..sized("Reset the antenna", press_of("aerial")) };
        ui.button(text, "tv/aerial", Rect::new(RIGHT, y, COLUMN, TARGET), None, button);
    }

    fn shows(&self, tab: Tab) -> bool {
        match tab {
            Tab::Tv => self.prefs.takes_tv(),
            Tab::Games => self.prefs.takes_tv() && self.prefs.tv.stands,
            _ => true,
        }
    }

    fn consoles(&self, ui: &mut Ui<'_>, text: &mut Text) {
        let theme = ui.theme;
        let quiet = TextStyle::new(SECONDARY, theme.text_secondary).lines(3);
        let chosen = self.prefs.console.as_deref();
        heading(ui, "games/console", LEFT, TOP, "Console by the TV");
        let models = std::iter::once(None).chain(Model::ALL.into_iter().map(Some));
        for (at, model) in models.enumerate() {
            let file = model.map(Model::file);
            let on = chosen == file;
            let words = model.map_or("None", |model| model.about().name);
            let button = Button {
                look: if on { Look::Main } else { Look::Plain },
                role: Role::Radio,
                on: Some(on),
                ..sized(words, press_of(format!("console:{}", file.unwrap_or("off"))))
            };
            let rect = Rect::new(LEFT, UNDER + at as f32 * (TARGET + CLOSE), COLUMN, TARGET);
            ui.button(text, &format!("games/console/{at}"), rect, Some("games/consoles"), button);
        }

        heading(ui, "games/yours", RIGHT, TOP, "Your games");
        let games = &self.games;
        let mut y = UNDER;
        if chosen.is_none() || games.titles.is_empty() {
            let words = match (chosen, games.note.as_str()) {
                (None, _) => "Choose a console and it stands beside the TV, with your games in a rack.",
                (Some(_), "") => "You have no games for this console.",
                (Some(_), note) => note,
            };
            ui.flow(text, "games/note", (RIGHT, y, COLUMN), words, quiet);
            return;
        }
        let page = games.page.min((games.titles.len() - 1) / ROWS);
        for (at, title) in games.titles.iter().enumerate().skip(page * ROWS).take(ROWS) {
            let on = games.inside == Some(at);
            let words = if on { format!("In: {title}") } else { title.clone() };
            let button = Button {
                look: if on { Look::Main } else { Look::Plain },
                on: Some(on),
                ..sized(&words, press_of(format!("put:{at}")))
            };
            ui.button(
                text,
                &format!("games/put/{at}"),
                Rect::new(RIGHT, y, COLUMN, TARGET),
                Some("games/list"),
                button,
            );
            y += TARGET + CLOSE;
        }
        y = UNDER + ROWS as f32 * (TARGET + CLOSE);
        if games.titles.len() > ROWS {
            let wide = (COLUMN - APART) / 2.0;
            let last = (games.titles.len() - 1) / ROWS;
            for (x, words, item, works) in
                [(RIGHT, "Earlier", "back", page > 0), (RIGHT + wide + APART, "More", "next", page < last)]
            {
                let button = Button { works, ..sized(words, press_of(format!("games-page:{item}"))) };
                ui.button(text, &format!("games/page/{item}"), Rect::new(x, y, wide, TARGET), None, button);
            }
            y += TARGET + CLOSE;
        }
        let works = games.inside.is_some();
        let button = Button { works, ..sized("Take it out", press_of("take")) };
        ui.button(text, "games/take", Rect::new(RIGHT, y, COLUMN, TARGET), None, button);
    }

    fn screen(&self, ui: &mut Ui<'_>, text: &mut Text) {
        for slider in Slider::ALL.into_iter().filter(|slider| self.has(*slider)) {
            self.slider(ui, text, slider);
        }
        let theme = ui.theme;
        let pages = [
            ("page:movie".to_owned(), "Movie screen", !self.panel),
            ("page:panel".to_owned(), "App panel", self.panel),
        ];
        chips(ui, text, "screen/pages", (RIGHT, TOP), &pages, true);
        let style = TextStyle::new(SECONDARY, theme.text_secondary).lines(2);
        let mut y = PAGE;
        let button = |ui: &mut Ui<'_>, text: &mut Text, y: f32, item: &str, words: &str, about: &str| {
            let rect = Rect::new(RIGHT, y, COLUMN, TARGET);
            ui.button(text, &format!("screen/{item}"), rect, None, sized(words, press_of(item)));
            let under = (RIGHT + 8.0, rect.bottom() + 10.0, COLUMN - 16.0);
            let high = ui.flow(text, &format!("screen/{item}/about"), under, about, style.centered());
            under.1 + high + GROUP
        };
        y = button(ui, text, y, "recentre", "Recenter", "Puts everything in front of you.");
        label(ui, "screen/posture", (RIGHT, y, COLUMN), "You are", style);
        let postures = [
            ("sitting", "Sitting", Posture::Sitting),
            ("standing", "Standing", Posture::Standing),
            ("lying", "Lying", Posture::Lying),
        ];
        let choices = postures.map(|(item, words, one)| (format!("posture:{item}"), words, self.prefs.posture == one));
        chips(ui, text, "screen/postures", (RIGHT, y + 38.0), &choices, true);
        y += 38.0 + TARGET + 10.0;
        let about = match self.prefs.posture {
            Posture::Sitting => "Rooms are as seen from a seat.",
            Posture::Standing => "Rooms are lower, so you stand on their floor.",
            Posture::Lying => "Everything turns to where you look, up or to the side.",
        };
        y += ui.flow(text, "screen/posture/about", (RIGHT, y, COLUMN), about, style) + GROUP;
        button(ui, text, y, "reset", "Reset", "Puts the screen and panel back.");
    }

    fn picture(&self, ui: &mut Ui<'_>, text: &mut Text) {
        let theme = ui.theme;
        let auto = self.shape.is_none();
        let shape = self.shape.unwrap_or(self.found);

        heading(ui, "picture/how", LEFT, TOP, "How the movie is shown");
        let rect = Rect::new(LEFT, UNDER, COLUMN, 98.0);
        let fill = if auto { theme.accent.with_opacity(0.2) } else { theme.card };
        let border = if auto { (3.0, theme.accent) } else { (1.0, theme.border) };
        let found = format!("Found: {}", self.found.words());
        let access = Access::new(Role::Radio, format!("Automatic. {found}")).checked(auto);
        ui.target("picture/auto", rect, 20.0, fill, Some(border), (press_of("auto"), access, None));
        let strong = TextStyle::new(BODY, theme.text).bold();
        label(ui, "picture/auto/name", (LEFT + 24.0, rect.y + 18.0, COLUMN - 80.0), "Automatic", strong);
        let quiet = TextStyle::new(SECONDARY, theme.text_secondary);
        label(ui, "picture/auto/found", (LEFT + 24.0, rect.y + 54.0, COLUMN - 48.0), &found, quiet);
        if auto {
            ui.icon(
                "picture/auto/tick",
                Rect::new(rect.right() - 44.0, rect.y + 18.0, 26.0, 26.0),
                "check",
                theme.text,
            );
        }

        let mut y = rect.bottom() + APART;
        let stereos = [
            ("mono", "Flat (one picture)", Stereo::Mono),
            ("sbs", "3D: side by side", Stereo::SideBySide),
            ("ou", "3D: top and bottom", Stereo::OverUnder),
        ];
        for (item, words, stereo) in stereos {
            let on = !auto && shape.stereo == stereo;
            let button = Button {
                look: if on { Look::Main } else { Look::Plain },
                role: Role::Radio,
                on: Some(on),
                ..sized(words, press_of(format!("stereo:{item}")))
            };
            ui.button(text, &format!("picture/{item}"), Rect::new(LEFT, y, COLUMN, TARGET), None, button);
            y += TARGET + APART;
        }
        label(ui, "picture/wrap", (LEFT, y + GROUP - APART, COLUMN), "Wrapped around you", quiet);
        let views = [("flat", "No", View::Flat), ("half", "180°", View::Half), ("full", "360°", View::Full)];
        let choices = views.map(|(item, words, view)| (format!("view:{item}"), words, !auto && shape.view == view));
        chips(ui, text, "picture/view", (LEFT, y + GROUP - APART + 38.0), &choices, true);

        heading(ui, "picture/eyes", RIGHT, TOP, "3D pictures");
        let three = shape.stereo != Stereo::Mono;
        let about = if three { "Try this if depth looks inside out." } else { "Only for 3D pictures." };
        let high = switch(ui, text, "swap", (RIGHT, UNDER), "Swap eyes", about, shape.swapped && three, three);
        let y = UNDER + high + GROUP;
        label(ui, "picture/width", (RIGHT, y, COLUMN), "Width of each eye's picture", quiet);
        let widths = [("auto", "Automatic", None), ("half", "Half", Some(false)), ("full", "Full", Some(true))];
        let choices =
            widths.map(|(item, words, full)| (format!("width:{item}"), words, three && shape.full_width == full));
        chips(ui, text, "picture/widths", (RIGHT, y + 38.0), &choices, three);
        let about = "Change it if people look too thin or too wide.";
        let style = TextStyle::new(SECONDARY, theme.text_secondary).lines(2);
        ui.flow(text, "picture/width/about", (RIGHT, y + 38.0 + TARGET + 14.0, COLUMN), about, style);
    }

    fn music(&self, ui: &mut Ui<'_>, text: &mut Text) {
        let theme = ui.theme;
        heading(ui, "music/light", LEFT, TOP, "Visualizer");
        let about = "Soft light that moves with the music.";
        switch(ui, text, "around", (LEFT, UNDER), "Visualizer around me", about, self.prefs.around, true);

        heading(ui, "music/calm", RIGHT, TOP, "Flashing and movement");
        self.calm_mode(ui, text, UNDER);
    }

    /// Calm mode's switch in the right column, and what it asks before it goes off. Returns where that ends.
    fn calm_mode(&self, ui: &mut Ui<'_>, text: &mut Text, top: f32) -> f32 {
        let theme = ui.theme;
        let about = "Gentler light and movement. Recommended.";
        let calm = self.prefs.calm;
        let high = switch(ui, text, "calm", (RIGHT, top), "Calm mode", about, calm, true);
        if !self.asking {
            return top + high;
        }
        let y = top + high + APART;
        let words = "Flashing pictures can harm people with photosensitive epilepsy.";
        let style = TextStyle::new(SECONDARY, theme.text).bold().lines(3);
        let height = text.measure(words, &style, COLUMN - 92.0).height;
        let buttons = 24.0 + height.max(32.0) + 24.0;
        let card = Rect::new(RIGHT, y, COLUMN, buttons + TARGET * 2.0 + APART + 20.0);
        ui.boxed("calm/ask", card, theme.card, 20.0, Some((2.0, theme.danger)));
        ui.icon("calm/ask/sign", Rect::new(card.x + 20.0, y + 24.0, 32.0, 32.0), "warning", theme.danger);
        ui.words(
            "calm/ask/words",
            Rect::new(card.x + 68.0, y + 24.0, COLUMN - 92.0, height),
            words,
            style,
            Role::Alert,
        );
        let rect = Rect::new(card.x + 20.0, y + buttons, COLUMN - 40.0, TARGET);
        let button = Button { look: Look::Main, ..sized("Keep calm mode", press_of("calm-keep")) };
        ui.button(text, "calm/keep", rect, None, button);
        let rect = Rect::new(rect.x, rect.bottom() + APART, rect.w, rect.h);
        let button = Button { look: Look::Danger, ..sized("Turn calm mode off", press_of("calm-off")) };
        ui.button(text, "calm/off", rect, None, button);
        card.bottom()
    }

    fn together(&self, ui: &mut Ui<'_>, text: &mut Text) {
        let theme = ui.theme;
        if self.people.is_empty() {
            let badge = Rect::new(SIZE.0 / 2.0 - 56.0, TOP + 96.0, 112.0, 112.0);
            ui.boxed("together/badge", badge, theme.card, 56.0, Some((1.0, theme.border)));
            let sign = Rect::new(badge.x + 28.0, badge.y + 28.0, 56.0, 56.0);
            ui.icon("together/sign", sign, "users", theme.text_secondary);
            let style = TextStyle::new(HEADING, theme.text).bold().centered();
            let y = badge.bottom() + 28.0;
            ui.words(
                "together/none",
                Rect::new(EDGE, y, SIZE.0 - EDGE * 2.0, 40.0),
                "Nobody else is here",
                style,
                Role::Heading,
            );
            let style = TextStyle::new(SECONDARY, theme.text_secondary).centered().lines(3);
            let words = "Start or join a watch party in the app, and the others take a seat here.";
            ui.flow(text, "together/how", (SIZE.0 / 2.0 - 250.0, y + 54.0, 500.0), words, style);
            return;
        }
        heading(ui, "together/title", LEFT, TOP, "Watching with you");
        // Five to a column; who doesn't fit is counted.
        let most = 10;
        let shown = if self.people.len() > most { most - 1 } else { self.people.len() };
        for (at, person) in self.people.iter().take(shown).enumerate() {
            let x = if at % 2 == 0 { LEFT } else { RIGHT };
            let rect = Rect::new(x, UNDER + (at / 2) as f32 * 96.0, COLUMN, 84.0);
            let key = format!("together/{at}");
            ui.boxed(&key, rect, theme.card, 20.0, Some((1.0, theme.border)));
            let [r, g, b] = person.colour;
            ui.boxed(
                &format!("{key}/colour"),
                Rect::new(x + 18.0, rect.y + 18.0, 48.0, 48.0),
                Rgba([r, g, b, 255]),
                24.0,
                None,
            );
            let strong = TextStyle::new(BODY, theme.text).bold();
            label(ui, &format!("{key}/name"), (x + 84.0, rect.y + 13.0, COLUMN - 104.0), &person.name, strong);
            let quiet = TextStyle::new(SECONDARY, theme.text_secondary);
            label(ui, &format!("{key}/state"), (x + 84.0, rect.y + 45.0, COLUMN - 104.0), &person.state, quiet);
        }
        if shown < self.people.len() {
            let more = format!("and {} more", self.people.len() - shown);
            let quiet = TextStyle::new(SECONDARY, theme.text_secondary).centered();
            label(ui, "together/more", (RIGHT, UNDER + 4.0 * 96.0 + 28.0, COLUMN), &more, quiet);
        }
    }

    fn comfort(&self, ui: &mut Ui<'_>, text: &mut Text) {
        let quiet = TextStyle::new(SECONDARY, ui.theme.text_secondary);
        let pages = [
            ("page:comfort".to_owned(), "Comfort", !self.pointing),
            ("page:pointing".to_owned(), "Hands and eyes", self.pointing),
        ];
        chips(ui, text, "comfort/pages", (LEFT, TOP), &pages, true);
        if self.pointing {
            return self.pointers(ui, text);
        }
        self.slider(ui, text, Slider::Vignette);
        self.slider(ui, text, Slider::Text);
        let y = PAGE + SLIDER + TO_BAR + STEPPER + GROUP;
        label(ui, "comfort/turn", (LEFT, y, COLUMN), "Turn with the thumbstick", quiet);
        let mut turns = vec![("turns:0".to_owned(), "Off".to_owned(), self.prefs.turns == 0)];
        turns.extend(TURNS.map(|by| (format!("turns:{by}"), format!("{by}°"), self.prefs.turns == by)));
        let turns: Vec<_> = turns.iter().map(|(item, words, on)| (item.clone(), words.as_str(), *on)).collect();
        chips(ui, text, "comfort/turns", (LEFT, y + 38.0), &turns, true);
        let about = "Point at nothing and push it left or right: you turn in one step, with no sliding.";
        let y = y + 38.0 + TARGET + 10.0;
        ui.flow(text, "comfort/turn/about", (LEFT, y, COLUMN), about, quiet.lines(3));

        let y = self.calm_mode(ui, text, TOP) + GROUP;
        // The question has the room.
        if self.asking {
            return;
        }
        label(ui, "comfort/rate", (RIGHT, y, COLUMN), "Pictures a second", quiet);
        let mut rates: Vec<(String, String, bool)> =
            vec![("rate:fastest".into(), "Fastest".into(), self.prefs.rate.is_none())];
        rates.extend(self.rates.iter().map(|r| (format!("rate:{r}"), r.to_string(), self.prefs.rate == Some(*r))));
        // Four fit in one row; more are three to a row.
        let across = if rates.len() == 4 { 4 } else { 3 };
        for (row, some) in rates.chunks(across).take(3).enumerate() {
            let some: Vec<(String, &str, bool)> =
                some.iter().map(|(item, words, on)| (item.clone(), words.as_str(), *on)).collect();
            chips(
                ui,
                text,
                &format!("comfort/rates/{row}"),
                (RIGHT, y + 38.0 + row as f32 * (TARGET + APART)),
                &some,
                true,
            );
        }
    }

    /// What points and chooses.
    fn pointers(&self, ui: &mut Ui<'_>, text: &mut Text) {
        let quiet = TextStyle::new(SECONDARY, ui.theme.text_secondary);
        label(ui, "comfort/hand", (LEFT, PAGE, COLUMN), "Main hand", quiet);
        let left = self.prefs.left_handed;
        let hands = [("hand:left".to_owned(), "Left", left), ("hand:right".to_owned(), "Right", !left)];
        chips(ui, text, "comfort/hands", (LEFT, PAGE + 38.0), &hands, true);
        let y = PAGE + 38.0 + TARGET + 10.0;
        let about = "Both hands can do everything. The TV's remote is in the other one.";
        let y = y + ui.flow(text, "comfort/hand/about", (LEFT, y, COLUMN), about, quiet.lines(2)) + GROUP;
        let about = "A small buzz when you point.";
        switch(ui, text, "buzz", (LEFT, y), "Buzz in the hand", about, self.prefs.buzz, true);

        let about = if self.eyes {
            "Look at something, then pinch. Uses your eyes."
        } else {
            "Turn your head to something, then pinch."
        };
        let looks = self.prefs.look_to_point;
        let y = TOP + switch(ui, text, "look", (RIGHT, TOP), "Look to point", about, looks, true) + GROUP;
        label(ui, "comfort/dwell", (RIGHT, y, COLUMN), "Choose by looking alone, after", quiet);
        let mut waits = vec![("dwell:0".to_owned(), "Off".to_owned(), !self.prefs.dwells())];
        waits.extend(DWELLS.map(|long| {
            (format!("dwell:{long}"), format!("{long} s"), self.prefs.dwells() && self.prefs.dwell == long)
        }));
        let waits: Vec<_> = waits.iter().map(|(item, words, on)| (item.clone(), words.as_str(), *on)).collect();
        chips(ui, text, "comfort/dwells", (RIGHT, y + 38.0), &waits, true);
        let about = "No hands needed. The row under the panel then has buttons to scroll. \
                     Over a movie, look at its top edge for the controls.";
        let y = y + 38.0 + TARGET + 10.0;
        ui.flow(text, "comfort/dwell/about", (RIGHT, y, COLUMN), about, quiet.lines(4));
    }

    /// A slider: its name and value, a button at each end, and the bar between them.
    fn slider(&self, ui: &mut Ui<'_>, text: &mut Text, slider: Slider) {
        let theme = ui.theme;
        let (_, x, y) = slider.place();
        let name = slider.name();
        let said = slider.said(&self.prefs);
        let strong = TextStyle::new(BODY, theme.text).bold();
        let value = TextStyle { align: witty_scene::Align::Right, ..TextStyle::new(SECONDARY, theme.text_secondary) };
        let wide = text.measure(&said, &value, 10_000.0).width.ceil() + 4.0;
        label(ui, &format!("{name}/name"), (x, y, COLUMN - wide - 12.0), slider.words(), strong);
        // Smaller than the name, and set on the same line as it.
        let lower = y + (BODY - SECONDARY) * 1.3 * 0.8;
        label(ui, &format!("{name}/value"), (x + COLUMN - wide, lower, wide), &said, value);

        let (least, most, step) = slider.range();
        let now = slider.get(&self.prefs);
        let ends = [
            ("less", "outline:M5 10.5H19V13.5H5Z", "Less", x, now > least + 1e-4),
            ("more", "plus", "More", x + COLUMN - STEPPER, now < most - 1e-4),
        ];
        let group = format!("slider/{name}");
        let bar = slider.bar();
        for (way, icon, spoken, at, works) in ends {
            let spoken = format!("{spoken}: {}", slider.words());
            let button = Button {
                spoken: &spoken,
                icon: Some(icon),
                radius: STEPPER / 2.0,
                works,
                ..sized("", press_of(format!("{way}:{name}")))
            };
            ui.button(text, &format!("{name}/{way}"), Rect::new(at, bar.y, STEPPER, STEPPER), Some(&group), button);
        }
        let access = Access::new(Role::Slider, slider.words()).value(said).range(Range {
            min: f64::from(least),
            max: f64::from(most),
            now: f64::from(now),
            step: Some(f64::from(step)),
        });
        let press = (press_of(format!("bar:{name}")), access, Some(group.as_str()));
        ui.target(&format!("{name}/bar"), bar, 16.0, Rgba::TRANSPARENT, None, press);
        let along = ((now - least) / (most - least)).clamp(0.0, 1.0);
        let track = Rect::new(bar.x + KNOB / 2.0, bar.y + bar.h / 2.0 - 5.0, bar.w - KNOB, 10.0);
        let line = |color| Paint::Box { fill: Fill::Solid(color), radius: 5.0, border: None };
        ui.scene.push(&format!("{name}/track"), track, None, line(theme.text_secondary.with_opacity(0.28)));
        let done = Rect { w: track.w * along, ..track };
        ui.scene.push(&format!("{name}/done"), done, None, line(theme.accent));
        let knob = Rect::new(track.x + track.w * along - KNOB / 2.0, bar.y + (bar.h - KNOB) / 2.0, KNOB, KNOB);
        ui.boxed(&format!("{name}/knob"), knob, Rgba([255; 4]), KNOB / 2.0, Some((2.0, theme.accent)));
    }
}

/// One line of words.
fn label(ui: &mut Ui<'_>, key: &str, (x, y, w): (f32, f32, f32), words: &str, style: TextStyle) {
    ui.words(key, Rect::new(x, y, w, style.size * 1.3), words, style, Role::Text);
}

fn heading(ui: &mut Ui<'_>, key: &str, x: f32, y: f32, words: &str) {
    let style = TextStyle::new(HEADING, ui.theme.text).bold();
    ui.words(key, Rect::new(x, y, COLUMN, HEADING * 1.3), words, style, Role::Heading);
}

/// Several choices side by side across a column, of which one is chosen.
fn chips(
    ui: &mut Ui<'_>,
    text: &mut Text,
    key: &str,
    (x, y): (f32, f32),
    choices: &[(String, &str, bool)],
    works: bool,
) {
    let gap = APART;
    // A row that isn't full keeps the width of one that is.
    let count = choices.len().max(2) as f32;
    let wide = (COLUMN - gap * (count - 1.0)) / count;
    for (at, (item, words, on)) in choices.iter().enumerate() {
        let rect = Rect::new(x + at as f32 * (wide + gap), y, wide, TARGET);
        let button = Button {
            look: if *on { Look::Main } else { Look::Plain },
            role: Role::Radio,
            on: Some(*on),
            works,
            ..sized(words, press_of(item.clone()))
        };
        ui.button(text, &format!("{key}/{item}"), rect, Some(key), button);
    }
}

/// A card with a name, a sentence and a switch, pressed as a whole. Returns how high it is.
#[expect(clippy::too_many_arguments, reason = "what a switch says and is")]
fn switch(
    ui: &mut Ui<'_>,
    text: &mut Text,
    item: &str,
    (x, y): (f32, f32),
    name: &str,
    about: &str,
    on: bool,
    works: bool,
) -> f32 {
    let theme = ui.theme;
    let key = format!("switch/{item}");
    let strong = TextStyle::new(BODY, if works { theme.text } else { theme.text_secondary }).bold().lines(2);
    let quiet = TextStyle::new(SECONDARY, theme.text_secondary).lines(3);
    let (top, room) = (COLUMN - 44.0 - 80.0, COLUMN - 44.0);
    let named = text.measure(name, &strong, top).height;
    let told = text.measure(about, &quiet, room).height;
    let high = 20.0 + named + 6.0 + told + 20.0;
    let rect = Rect::new(x, y, COLUMN, high);
    let access = Access::new(Role::Switch, format!("{name}. {about}")).checked(on).disabled(!works);
    ui.target(&key, rect, 20.0, theme.card, Some((1.0, theme.border)), (press_of(item), access, None));
    ui.words(&format!("{key}/name"), Rect::new(x + 22.0, y + 20.0, top, named), name, strong, Role::Text);
    ui.words(&format!("{key}/about"), Rect::new(x + 22.0, y + 26.0 + named, room, told), about, quiet, Role::Text);
    ui.pill(&key, x + COLUMN - 86.0, y + 20.0 + named / 2.0, on, works);
    high
}

#[derive(Clone, Copy)]
enum Scenery {
    Theatre,
    Living,
    Night,
    Real,
}

/// A small picture of a place, made of boxes.
fn picture_of(ui: &mut Ui<'_>, key: &str, at: Rect, scenery: Scenery, works: bool) {
    type Piece = (f32, f32, f32, f32, f32, [u8; 3]);
    // On a grid of 76: left, top, width, height, how round, colour.
    let (ground, pieces): ([u8; 3], Vec<Piece>) = match scenery {
        Scenery::Theatre => {
            let mut pieces = vec![(10.0, 12.0, 56.0, 26.0, 3.0, [214, 222, 244])];
            for (row, (y, count)) in [(46.0, 4), (58.0, 5)].into_iter().enumerate() {
                let (wide, gap) = (10.0, 3.0);
                let left = (76.0 - count as f32 * (wide + gap) + gap) / 2.0;
                let colour = if row == 0 { [112, 40, 54] } else { [150, 52, 68] };
                pieces.extend((0..count).map(|at| (left + at as f32 * (wide + gap), y, wide, 9.0, 4.0, colour)));
            }
            ([18, 16, 24], pieces)
        }
        Scenery::Living => (
            [52, 40, 46],
            vec![
                (0.0, 60.0, 76.0, 3.0, 0.0, [112, 82, 62]),
                (10.0, 34.0, 40.0, 18.0, 7.0, [88, 112, 150]),
                (8.0, 46.0, 44.0, 13.0, 4.0, [110, 138, 180]),
                (5.0, 40.0, 8.0, 20.0, 4.0, [88, 112, 150]),
                (47.0, 40.0, 8.0, 20.0, 4.0, [88, 112, 150]),
                (63.0, 30.0, 3.0, 30.0, 1.0, [200, 178, 150]),
                (55.0, 16.0, 19.0, 17.0, 6.0, [255, 206, 128]),
            ],
        ),
        Scenery::Night => (
            [16, 24, 52],
            vec![
                (50.0, 11.0, 15.0, 15.0, 8.0, [238, 240, 220]),
                (14.0, 14.0, 3.0, 3.0, 2.0, [255, 255, 255]),
                (30.0, 24.0, 3.0, 3.0, 2.0, [255, 255, 255]),
                (38.0, 10.0, 2.0, 2.0, 1.0, [220, 226, 255]),
                (21.0, 36.0, 2.0, 2.0, 1.0, [220, 226, 255]),
                (60.0, 38.0, 2.0, 2.0, 1.0, [220, 226, 255]),
                (6.0, 50.0, 64.0, 26.0, 13.0, [32, 62, 62]),
                (0.0, 62.0, 76.0, 14.0, 0.0, [32, 62, 62]),
            ],
        ),
        Scenery::Real => (
            [70, 78, 92],
            vec![
                (14.0, 12.0, 48.0, 38.0, 3.0, [235, 238, 244]),
                (18.0, 16.0, 18.0, 30.0, 1.0, [142, 190, 232]),
                (40.0, 16.0, 18.0, 30.0, 1.0, [142, 190, 232]),
                (0.0, 60.0, 76.0, 16.0, 0.0, [150, 122, 96]),
                (22.0, 52.0, 32.0, 6.0, 2.0, [206, 184, 156]),
            ],
        ),
    };
    let seen = if works { 1.0 } else { 0.35 };
    let colour = |[r, g, b]: [u8; 3]| Rgba([r, g, b, 255]).with_opacity(seen);
    ui.boxed(&format!("{key}/picture"), at, colour(ground), 6.0, None);
    let k = at.w / 76.0;
    for (number, (x, y, w, h, round, rgb)) in pieces.into_iter().enumerate() {
        let rect = Rect::new(at.x + x * k, at.y + y * k, w * k, h * k);
        ui.boxed(&format!("{key}/picture/{number}"), rect, colour(rgb), round * k, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(menu: &mut Menu, item: &str) -> Option<Did> {
        menu.press(&press_of(item))
    }

    #[test]
    fn calm_mode_goes_off_only_on_the_second_press() {
        let mut menu = Menu::new(Prefs::default());
        assert_eq!(press(&mut menu, "calm-off"), None, "nothing was asked");
        assert_eq!(press(&mut menu, "calm"), Some(Did::Look));
        assert!(menu.prefs.calm && menu.asking());
        assert_eq!(press(&mut menu, "calm"), Some(Did::Look), "the switch again takes it back");
        assert!(!menu.asking());
        press(&mut menu, "calm");
        press(&mut menu, "tab:Comfort");
        assert!(!menu.asking(), "going elsewhere takes it back");
        press(&mut menu, "calm");
        assert!(matches!(press(&mut menu, "calm-off"), Some(Did::Prefs(prefs)) if !prefs.calm));
        assert!(matches!(press(&mut menu, "calm"), Some(Did::Prefs(prefs)) if prefs.calm), "on takes one");
    }

    #[test]
    fn prefs_stay_inside_their_range() {
        let mut menu = Menu::new(Prefs { screen: 9000.0, lamps: f32::NAN, seat: 40, ..Prefs::default() });
        assert_eq!(menu.prefs, menu.prefs.clone().within());
        for slider in Slider::ALL {
            menu.tab = slider.place().0;
            menu.panel = matches!(slider, Slider::Panel | Slider::Near | Slider::Height | Slider::Tilt);
            menu.prefs.place = if slider == Slider::Real { Place::Real } else { Place::Room };
            assert!(menu.has(slider), "{}", slider.name());
            let bar = slider.bar();
            for way in ["less", "more"] {
                for _ in 0..50 {
                    press(&mut menu, &format!("{way}:{}", slider.name()));
                    assert_eq!(menu.prefs, menu.prefs.clone().within(), "{}", slider.name());
                }
            }
            let (least, most, _) = slider.range();
            menu.pointed(bar.x, bar.y + 1.0);
            assert!((slider.get(&menu.prefs) - least).abs() < 1e-3, "{}", slider.name());
            menu.pointed(bar.right() - 0.5, bar.y + 1.0);
            assert!((slider.get(&menu.prefs) - most).abs() < 1e-3, "{}", slider.name());
        }
    }

    #[test]
    fn looking_to_point_is_off_until_it_is_chosen() {
        let mut menu = Menu::new(Prefs::default());
        assert!(!menu.prefs.look_to_point);
        assert!(matches!(press(&mut menu, "look"), Some(Did::Prefs(prefs)) if prefs.look_to_point));
        assert!(matches!(press(&mut menu, "look"), Some(Did::Prefs(prefs)) if !prefs.look_to_point));
    }

    #[test]
    fn choosing_by_looking_turns_looking_on() {
        let mut menu = Menu::new(Prefs::default());
        assert!(matches!(press(&mut menu, "dwell:1.5"), Some(Did::Prefs(prefs)) if prefs.dwells()));
        press(&mut menu, "look");
        assert!(!menu.prefs.dwells(), "without looking it does nothing");
        press(&mut menu, "dwell:0.01");
        assert!(!menu.prefs.dwells(), "too short to be meant");
    }

    #[test]
    fn a_page_has_only_its_own_and_all_of_it_is_over_the_foot() {
        let (theme, mut text) = (crate::plate::over_the_room(), Text::default());
        let mut menu = Menu::new(Prefs { posture: Posture::Lying, ..Prefs::default() });
        (menu.rates, menu.eyes) = (vec![72, 80, 90, 120], true);
        for (tab, page) in [(Tab::Screen, false), (Tab::Screen, true), (Tab::Comfort, false), (Tab::Comfort, true)] {
            (menu.tab, menu.panel, menu.pointing) = (tab, page, page);
            for ask in [false, true] {
                menu.asking = ask;
                let scene = menu.scene(&theme, &mut text);
                let mut ids = std::collections::HashSet::new();
                assert!(scene.nodes.iter().all(|node| ids.insert(node.id)), "{tab:?} {page}: a name is there twice");
                let low = scene.nodes.iter().filter(|node| node.rect.y < FOOT - 22.0).map(|node| node.rect.bottom());
                let low = low.fold(0.0, f32::max);
                assert!(low < FOOT - 22.0, "{tab:?} {page} {ask} goes down to {low}");
            }
        }
    }

    #[test]
    fn the_same_posture_again_brings_everything_in_front() {
        let mut menu = Menu::new(Prefs::default());
        assert!(
            matches!(press(&mut menu, "posture:lying"), Some(Did::Prefs(prefs)) if prefs.posture == Posture::Lying)
        );
        assert_eq!(press(&mut menu, "posture:lying"), Some(Did::Recentre));
    }

    #[test]
    fn a_slider_of_another_tab_is_not_pointed_at() {
        let mut menu = Menu::new(Prefs::default());
        menu.tab = Tab::Music;
        let bar = Slider::Screen.bar();
        assert_eq!(menu.pointed(bar.x + 5.0, bar.y + 5.0), None);
    }
}
