//! The app's own settings: your account (password, two-step sign-in), this device (where the app opens, text, motion,
//! what it does while watching), and for an administrator the server's name and badge, its network and who signs in how.
//! Everything the server's own settings pages hold stays there: they come through WittyScreens.
//!
//! This is what each page holds and does, without drawing it: [`View::items`] says what is on the screen and
//! [`View::press`] what pressing something does, so both are tested without a window. `settings_screens` draws the
//! items, and the app carries out what a press asks for.

use witty_scene::NodeId;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use witty_client_api::Secret;
use witty_client_api::types::{
    Account, FormFactor, LookChoice, NameMarkKind, Network, PersonalFor, PortSetBy, Preferences, PreferencesChange,
    Settings, SettingsChange, SignInScreen, SpoilerChoice, TwoFactor, TwoFactorSetup,
};
use witty_scene::{Range, Rgba, Scene};
use witty_screens::ServerName;

use crate::brand::{self, Draft, GRADIENTS, Hue, Quick, TOKENS};
use crate::first::{self, First};
use crate::habits::{Habits, Subtitles};
use crate::looks::{self, Appearance, Sample, Scope, Trial};
use crate::modform::SWATCHES;
use crate::ops::{Answer, Op, Refused, Why};
use crate::people::avatar::Avatar;
use crate::people::{self, Room, Turn};
use crate::prefs::{ArtLook, Letters, Prefs, TEXT_SIZES};
use crate::app::leaving::Then;
use crate::settings_home;
use crate::video::filters::{self, KINDS, Rule, Rules};
use crate::{notes, style, watching};

/// How fast a film may play, and how far the buttons step.
pub const SPEEDS: [f64; 15] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0];
const STEPS_BACK: [f64; 5] = [5.0, 10.0, 15.0, 30.0, 60.0];
const STEPS_ON: [f64; 5] = [10.0, 15.0, 30.0, 60.0, 120.0];
/// Languages offered for sound and subtitles, by their two letters. A language someone chose before is offered too.
const LANGUAGES: [&str; 10] = ["en", "fr", "de", "es", "it", "nl", "pt", "ja", "ko", "zh"];
/// The least a password may be, as the server says.
pub const LEAST_PASSWORD: usize = 8;
const MOST_PASSWORD: usize = 256;

/// The project's own notice: who made it, and its licence. What it is built from is in the credits, which the build makes.
const NOTICE: &str = include_str!("../../../NOTICE");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Password,
    TwoFactor,
    /// The password asked for again, for what the server wants confirmed.
    Confirm,
    Name,
    /// The server's libraries, and the three steps that add one.
    Libraries,
    AddLibrary,
    Network,
    /// Where the app opens, and the comfort settings of this device.
    Device,
    /// The look and the theme.
    Look,
    /// The first time somebody uses the app: which look, and then which theme.
    FirstLook,
    FirstTheme,
    /// What the app does while watching.
    Playing,
    /// Who signs in how, for an administrator.
    Household,
    /// The profiles, their limits, and the devices signed in.
    People(people::Page),
    /// Colours, themes, the frame and the menu.
    Style(style::Page),
    /// Deleting everything the app keeps here.
    Wipe,
    /// What to be told about, and where.
    Notes,
    /// Signing out on every device.
    Everywhere,
    /// One module's own pages, by its id's place among the modules.
    Module(usize),
    /// What the server is doing.
    Activity,
    /// The parts the pages are built from, for whoever draws the app.
    Gallery,
    /// Every key, button and remote press the app takes.
    Keys,
    About,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Settings",
            Self::Activity => "Activity",
            Self::Module(_) => "Module",
            Self::Gallery => "App screens",
            Self::Password => "Password",
            Self::TwoFactor => "Two-step sign-in",
            Self::Confirm => "Your password again",
            Self::Name => "Name and logo",
            Self::Network => "Network",
            Self::Libraries => "Libraries",
            Self::AddLibrary => "Add a library",
            Self::Device => "This device",
            Self::Look => "Look and theme",
            Self::FirstLook => "Choose a layout",
            Self::FirstTheme => "Choose colors",
            Self::Playing => "Playing on this device",
            Self::Household => "Signing in and kids",
            Self::People(page) => page.title(),
            Self::Style(page) => page.title(),
            Self::Wipe => "Delete everything on this device",
            Self::Notes => "Notifications",
            Self::Everywhere => "Sign out everywhere",
            Self::Keys => "Keyboard shortcuts",
            Self::About => "About and licenses",
        }
    }
}

/// A line someone types into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    CurrentPassword,
    NewPassword,
    RepeatPassword,
    TwoCode,
    /// The password, for new recovery codes.
    TwoPassword,
    ConfirmPassword,
    ConfirmCode,
    ServerName,
    Hex,
    /// One colour of a gradient of one's own, by its place.
    Stop(usize),
    MarkText,
    Port,
    Pin,
    /// A watch party's code, or the link of an invitation to one.
    PartyCode,
    /// What a watch party is called.
    PartyName,
    /// Words for the line in focus on the device a remote steers.
    RemoteText,
    /// The password again, a code of two-step sign-in, and a television's code, on the private connection's screen.
    AwayPassword,
    AwaySecond,
    AwayCode,
    /// A line of the pages about invitations.
    Invite(crate::away::invite_pages::Line),
    /// A line of a page about people.
    People(people::Line),
    Style(style::Line),
    /// The search over the settings' rows.
    Find,
    /// A path typed on the way to adding a library, and the library's name.
    LibraryPath,
    LibraryName,
}

impl Field {
    /// Whether what is typed is kept from view.
    pub fn secret(self) -> bool {
        matches!(
            self,
            Self::CurrentPassword
                | Self::NewPassword
                | Self::RepeatPassword
                | Self::ConfirmPassword
                | Self::TwoPassword
                | Self::Pin
                | Self::AwayPassword
        ) || matches!(self, Self::People(line) if line.secret())
            || matches!(self, Self::Invite(line) if line.secret())
    }

    fn most(self) -> usize {
        match self {
            Self::CurrentPassword | Self::NewPassword | Self::RepeatPassword | Self::ConfirmPassword | Self::TwoPassword => {
                MOST_PASSWORD
            }
            Self::TwoCode => 8,
            Self::ConfirmCode => 32,
            Self::ServerName => brand::MOST_LETTERS,
            Self::Hex | Self::Stop(_) => 7,
            Self::Find => 64,
            Self::LibraryPath => 4096,
            Self::LibraryName => crate::libraries::MOST_NAME,
            Self::MarkText => 2,
            Self::Port => 5,
            Self::Pin => 12,
            Self::PartyCode => crate::party::pages::LONGEST_LINK,
            Self::PartyName => crate::party::pages::LONGEST_NAME,
            Self::RemoteText => crate::remote::pages::MOST_TYPED,
            Self::AwayPassword => MOST_PASSWORD,
            Self::AwaySecond => 32,
            Self::AwayCode => crate::away::pages::CODE + 1,
            Self::Invite(line) => line.most(),
            Self::People(line) => line.most(),
            Self::Style(line) => line.most(),
        }
    }

    /// What may be typed: a code is digits, a port is digits, a colour is a colour.
    fn takes(self, letter: char) -> bool {
        match self {
            Self::TwoCode | Self::Port | Self::Pin => letter.is_ascii_digit(),
            Self::ConfirmCode => letter.is_ascii_alphanumeric() || letter == '-',
            Self::Hex | Self::Stop(_) => letter.is_ascii_hexdigit() || letter == '#',
            Self::MarkText | Self::ServerName => !letter.is_control(),
            Self::Invite(line) => line.takes(letter),
            Self::People(line) => line.takes(letter),
            Self::Style(line) => line.takes(letter),
            _ => !letter.is_control(),
        }
    }
}

/// What a button does.
/// What the server's icon is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Logo,
    Letters,
    Picture,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    Open(Page),
    /// Something on the pages of the libraries.
    Library(crate::libraries::Do),
    /// The open-source credits screen.
    Credits,
    ChangePassword,
    TwoStart,
    TwoTurnOn,
    TwoOff,
    /// New recovery codes: first the password and a code, then the asking.
    TwoRenew,
    TwoRenewGo,
    TwoCancel,
    TwoDone,
    /// The recovery codes go to the clipboard.
    TwoCopy,
    /// The setup's otpauth link: to the clipboard, or opened in an authenticator app.
    TwoLink(bool),
    ConfirmGo,
    ConfirmCancel,
    // The name's editor.
    Letter(usize),
    SelectAll,
    SelectNone,
    SelectWord,
    Paint(Hue),
    UseHex,
    /// Any colour for the name, from the system's own picker.
    AskSystem,
    Direction(i32),
    Gradient(usize),
    /// Opens or closes the editor of a gradient's colours.
    EditStops,
    AddStop,
    RemoveStop(usize),
    UseStops,
    Bold(bool),
    Colouring(Quick),
    Preset(Preset),
    Badge(Icon),
    SaveName,
    UndoName,
    // The network.
    SavePort,
    RestartAsk,
    RestartGo,
    RestartCancel,
    // This device.
    /// Shows or puts away the rare settings of one of its groups.
    Fold(Group),
    OpensOn(Option<String>),
    TextSize(Option<f32>),
    Motion(Option<bool>),
    Canvas(bool),
    Contrast(Option<bool>),
    Bolder(Option<bool>),
    Solid(Option<bool>),
    Captioned(Option<bool>),
    Described(Option<bool>),
    TvMode(Option<bool>),
    OwnGames(Option<bool>),
    SwapConfirm(bool),
    Letters(Option<Letters>),
    Language(Option<String>),
    AlbumArt(ArtLook),
    // The look.
    LookFor(PersonalFor),
    LookOn(Option<FormFactor>),
    Look(String),
    Theme(Option<String>),
    ResetLook,
    /// Chooses the look and theme that are tried on.
    WearLook,
    /// Goes back to the look and theme that are worn.
    LeaveLook,
    // The first time.
    FirstLook(String),
    FirstTheme(String),
    FirstNext,
    FirstUse,
    // While watching.
    Speed(f64),
    StepBack(f64),
    StepOn(f64),
    Subtitles(Subtitles),
    Sound(Option<String>),
    // Who signs in how.
    AdultsManage(bool),
    PairingPin(bool),
    SignInScreen(SignInScreen),
    ProfilesAway(bool),
    SetPin,
    RemovePin,
    /// Something about the server's tasks.
    Tasks(crate::activity::Do),
    /// Another state for the parts of the gallery.
    Gallery(usize),
    // The session.
    SignOut,
    /// No, to being asked about signing out.
    StaySignedIn,
    SignOutEverywhere,
    ChooseServer,
    /// The servers this device knows, with this sign-in kept.
    Servers,
    /// A page of the server, by its route.
    Route(String),
    /// Connect a device from this one.
    ApproveDevice,
    /// A button of the help and diagnostics pages.
    Diagnostics(crate::diagnostics::Do),
    /// A button of the screen of other devices.
    Remote(crate::remote::pages::Do),
    Party(crate::party::pages::Do),
    Away(crate::away::pages::Do),
    /// A button of a page about people.
    People(people::Do),
    Style(style::Do),
    /// Choose a file for the server's icon.
    UploadIcon,
    RemoveIcon,
    /// Something every film on this device goes by.
    Watching(watching::Set),
    // The account's, kept on the server.
    Spoilers(SpoilerChoice),
    /// After how many episodes played by themselves to ask whether anyone is still watching.
    StillWatching(i32),
    /// What a content filter does, by its kind's place in the list of them.
    Filter(usize, Rule),
    Together(bool),
    Wipe,
    Notes(notes::Do),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    TwoTone,
    Accent,
    Rainbow,
}

/// How a line of words is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    /// What the page has to say, in its middle.
    Lead,
    Quiet,
    Bad,
    Good,
}

/// A button in a row of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    pub words: String,
    pub spoken: String,
    pub press: Press,
    pub chosen: bool,
    /// One of several choices, of which one is chosen, rather than a button that does something.
    pub radio: bool,
    pub works: bool,
    /// Colours shown in the button, each as `#rrggbb`.
    pub swatches: Vec<String>,
    /// A shape shown in the button, as an outline on a grid of 24.
    pub shape: Option<&'static str>,
    /// The one most likely wanted.
    pub main: bool,
    pub danger: bool,
}

/// One place of the window on the drawing of it, with what stands there.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// The server's word for the place.
    pub at: String,
    pub words: String,
    pub chips: Vec<Chip>,
}

impl Chip {
    pub(crate) fn new(words: impl Into<String>, press: Press) -> Self {
        let words = words.into();
        Self {
            spoken: words.clone(),
            words,
            press,
            chosen: false,
            radio: false,
            works: true,
            swatches: Vec::new(),
            shape: None,
            main: false,
            danger: false,
        }
    }

    pub(crate) fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self.radio = true;
        self
    }

    pub(crate) fn works(mut self, works: bool) -> Self {
        self.works = works;
        self
    }

    pub(crate) fn main(mut self) -> Self {
        self.main = true;
        self
    }

    pub(crate) fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub(crate) fn shape(mut self, outline: &'static str) -> Self {
        self.shape = Some(outline);
        self
    }

    pub(crate) fn swatch(mut self, hex: &str) -> Self {
        self.swatches = vec![hex.to_owned()];
        self
    }

    pub(crate) fn swatches(mut self, colours: Vec<String>) -> Self {
        self.swatches = colours;
        self
    }

    pub(crate) fn spoken(mut self, words: impl Into<String>) -> Self {
        self.spoken = words.into();
        self
    }
}

/// One letter of the name, as a button.
#[derive(Clone, Debug, PartialEq)]
pub struct Letter {
    pub letter: char,
    pub at: usize,
    pub chosen: bool,
}

/// The groups of "This device" that have rarely changed settings folded away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Look,
    Text,
    Control,
}

/// What is on a page, top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Heading(String),
    Text(String, Tone),
    /// Who is signed in, on a card across the top with the buttons that follow.
    Header {
        avatar: Avatar,
        label: String,
        value: String,
    },
    /// A whole-width button: what it opens, and what that holds now.
    Row {
        label: String,
        value: String,
        press: Press,
    },
    /// A line of a list whose lines stand together on one card.
    Tile(Tile),
    Chips(Vec<Chip>),
    /// A drawing of the window with the parts around the pages where they are, in the order it is drawn in.
    Map(Vec<Slot>),
    /// A setting's name with its choices, of which one is chosen.
    Choice {
        label: String,
        chips: Vec<Chip>,
    },
    /// A whole-width button for somebody: their picture, what they're called, and what they are.
    Person {
        avatar: Avatar,
        label: String,
        value: String,
        press: Press,
    },
    /// A large drawing over a few large words: what a child is told when the time is up.
    Big {
        outline: &'static str,
        words: &'static str,
    },
    /// Somebody's picture, large, and whose it is.
    Avatar(Avatar, String),
    /// Something that is on or off: pressing it turns it the other way.
    Switch {
        label: String,
        on: bool,
        press: Press,
        works: bool,
    },
    /// Something set along a bar: with the arrows a step at a time, or by a press where it is to be.
    Slider {
        label: String,
        value: String,
        range: Range,
        press: Press,
    },
    /// A picture of the server's, as tall as a few lines.
    Picture(String),
    /// A surface to move a finger over: a swipe is a direction, a tap is OK. The buttons beside it do the same.
    Pad,
    Letters(Vec<Letter>),
    Field {
        field: Field,
        label: String,
        value: String,
    },
    /// How far something is, in percent, and what. `None`: it isn't known.
    Progress(Option<i32>, String),
    /// A QR code for a camera, and what it is for a screen reader.
    Code(String, &'static str),
    /// A picture and digits that another screen shows too, for a person to compare.
    Compare {
        picture: String,
        digits: String,
    },
    /// A few digits or letters to read out or type somewhere else, as large as they fit.
    Digits(String),
    /// Words to copy, one to a line, in a fixed-width face.
    Mono(Vec<String>),
    /// The server's name as the frame draws it.
    /// The preview of the server's name, and the picture its badge has when it isn't letters.
    Name(Box<ServerName>, String),
    /// A screen, made small, and what it is of.
    Sample(Arc<Scene>, String),
    /// Choices with a picture each, side by side.
    Cards(Vec<Card>),
}

/// A line of a grouped list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tile {
    /// A shape as `Paint::Icon` names it, and the colour behind it as `#rrggbb`.
    pub icon: String,
    pub tint: String,
    pub label: String,
    /// What it holds now, on the right.
    pub value: String,
    /// More about it, under its name.
    pub detail: String,
    /// It is about the device in somebody's hands.
    pub here: bool,
    /// It takes something away: drawn in red.
    pub danger: bool,
    /// What pressing it does. `None`: it only tells.
    pub press: Option<Press>,
}

/// A choice with a picture: a screen made small, once it's there.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub words: String,
    pub detail: String,
    pub scene: Option<Arc<Scene>>,
    /// Where there's no drawn screen: the look's layout, as a wireframe.
    pub wire: Option<Wire>,
    pub chosen: bool,
    pub works: bool,
    pub press: Press,
}

/// A look's layout in few shapes, as the catalogue says a picker draws it on one kind of device, and its colors.
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    /// `top`, `side`, `rail`, `bottom` or `none`, where the categories are part of the page.
    pub nav: String,
    /// A side menu that stays open.
    pub open: bool,
    /// How the menu's entries are drawn.
    pub style: String,
    /// How Home starts.
    pub home: String,
    /// The shape of the cards.
    pub cards: String,
    /// A dock of keys at the foot.
    pub dock: bool,
    pub ground: Rgba,
    pub surface: Rgba,
    pub accent: Rgba,
    pub ink: Rgba,
}

/// The wireframe of a look on a kind of device, in the colors of `theme` where the app has it, else of the look's own.
fn wire_of(look: &str, form: FormFactor, theme: Option<&str>) -> Option<Wire> {
    let catalogue = witty_screens::catalogue::catalogue();
    let look = catalogue.experiences.iter().find(|each| each.id == look)?;
    let form = match form {
        FormFactor::Tv => "tv",
        FormFactor::Phone => "phone",
        FormFactor::Tablet => "tablet",
        _ => "desktop",
    };
    let said = look.wire.get(form).or_else(|| look.wire.get("web"))?;
    let word = |name: &str, usual: &str| said.get(name).and_then(serde_json::Value::as_str).unwrap_or(usual).to_owned();
    let yes = |name: &str| said.get(name).and_then(serde_json::Value::as_bool).unwrap_or(false);
    let built = witty_screens::themes::built_in;
    let theme = theme.and_then(built).or_else(|| built(&look.theme));
    let house = witty_screens::scene::Theme::sample();
    let theme = theme.map_or_else(|| house.clone(), |theme| house.with(&theme.colours));
    let color = |role: &str| Rgba(theme.role("Frame", role).parts());
    Some(Wire {
        nav: word("nav", "top"),
        open: yes("open"),
        style: word("style", "pill"),
        home: word("home", "hero"),
        cards: word("cards", "poster"),
        dock: yes("dock"),
        ground: color("background"),
        surface: color("surface"),
        accent: color("brand"),
        ink: color("name"),
    })
}

/// Something on a page to press or type into, in the order the page has them.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Press(Press),
    Field(Field),
}

/// A look and theme that are tried on: what it looks like, once the server drew it and the app made a small one of it.
pub struct Trying {
    pub trial: Trial,
    pub sample: Option<Box<Sample>>,
    /// The window it was drawn for, and the drawing.
    pub drawn: Option<((f32, f32), Arc<Scene>)>,
}

/// What is wanted from the app to carry out.
#[derive(Debug)]
pub enum Effect {
    None,
    Run(Op),
    Confirm {
        password: String,
        code: String,
        then: Op,
    },
    /// Restart the server, and come back to it: at the same address, or at one with this port.
    Restart {
        port: i32,
    },
    Prefs(Prefs),
    /// Canvas videos wanted here, or not.
    Canvas(bool),
    Habits(Habits),
    Viewing(Box<crate::video::viewing::Kept>),
    /// Delete everything the app keeps on this device.
    Wipe,
    /// One of this device's switches of what it shows.
    Notes(notes::Do),
    SignOut,
    /// The profile was let go with the parents' PIN, so its sign-in is over.
    Left(Then),
    ChooseServer,
    /// Every other device is signed out: this one follows.
    SignedOutEverywhere,
    Servers,
    Route(String),
    /// Ask the system for a file, for [`View::chosen`].
    Choose(style::File),
    /// Put words on the clipboard.
    Copy(String),
    /// Hand an address to whatever on this device takes it.
    /// The setup of two-step sign-in, for an authenticator app on this device.
    Authenticator(String),
    /// Settings are done with: back to the page under them.
    Leave,
    /// Open the open-source credits, over the settings.
    Credits,
    /// Open the screen that approves another device's sign-in.
    ApproveDevice,
    /// Something on the help and diagnostics pages, which the app carries out.
    Diagnostics(crate::diagnostics::Do),
    /// The screen of other devices, which the app opens over the settings.
    Remote(crate::remote::pages::Do),
    /// Something about the server's tasks.
    Tasks(crate::activity::Do),
    Party(crate::party::pages::Do),
    Away(crate::away::pages::Do),
    /// Who's watching?
    SwitchProfile,
    /// Return in a field with nothing to send: on to the next.
    Next,
}

/// What has to be told, and to whom: anything wrong in danger colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub words: String,
    pub bad: bool,
}

/// What the app knows that the pages show.
pub struct Context<'a> {
    pub prefs: &'a Prefs,
    pub habits: &'a Habits,
    pub viewing: &'a crate::video::viewing::Kept,
    /// The places the main menu has, as a route and its name.
    pub destinations: &'a [(String, String)],
    /// The account's sign-in name, and the server's name and address.
    pub who: &'a str,
    pub server_name: &'a str,
    pub address: &'a str,
    pub version: &'a str,
    /// The look the server draws with here, and the kind of device this is.
    pub look: &'a str,
    pub form: FormFactor,
    /// The main menu's entries and what may be changed about them.
    pub arranged: Option<&'a witty_screens::PersonalInfo>,
    /// How many notifications this person hasn't read.
    pub unread: i64,
    /// The server's fingerprint, to compare with the one it shows.
    pub fingerprint: Option<&'a str>,
    /// How that server is connected.
    pub reach: crate::servers::Reach,
    /// What this device shows in the system's notifications.
    pub shows: notes::Shows,
    /// Whether canvas videos are wanted here.
    pub canvas: bool,
}

/// How far two-step sign-in is.
#[derive(Clone, Debug, PartialEq)]
enum Two {
    Loading,
    Status(TwoFactor),
    /// A secret to scan, and a code from it to type.
    Setup(TwoFactorSetup),
    /// The password and a code, for new recovery codes.
    Renewing,
    /// Recovery codes, shown once.
    Saved(Vec<String>),
}

struct Confirming {
    then: Op,
    needs_code: bool,
    back: Page,
}

/// The server's name being edited.
struct Naming {
    /// "Your own picture" was chosen, though there is none yet.
    wants_picture: bool,
    /// What the server has.
    base: Option<Settings>,
    draft: Option<Draft>,
    picked: BTreeSet<usize>,
    angle: i32,
    /// The colours of a gradient of one's own, and whether they are being edited.
    stops: Vec<String>,
    editing_stops: bool,
}

impl Naming {
    fn new() -> Self {
        let stops = GRADIENTS[0].1.iter().map(|stop| (*stop).to_owned()).collect();
        Self { wants_picture: false, base: None, draft: None, picked: BTreeSet::new(), angle: 90, stops, editing_stops: false }
    }
}

/// The network, and a restart that's under way.
#[derive(Default)]
struct Networking {
    network: Option<Network>,
    asked: bool,
    /// Waiting for the server to come back, and at what.
    restarting: bool,
}

/// What was last said of what happened to something that was asked of the server.
pub enum Settled {
    Op(Op, Result<Answer, Refused>),
    Confirmed(Op, Result<(), Why>),
    /// The server came back, or didn't.
    Back(Result<(), String>),
}

pub struct View {
    pub page: Page,
    /// The picture of this server's badge among the pictures.
    pub logo: String,
    trail: Vec<Page>,
    admin: bool,
    account: Option<Account>,
    people: Room,
    shelves: crate::libraries::Shelves,
    style: style::Room,
    /// The kinds a profile is told about: asked for, and then what the server has, if anything.
    told_of: Option<Option<Vec<notes::Choice>>>,
    news: notes::News,
    more: Option<serde_json::Value>,
    /// What happens once the parents' PIN let the profile go.
    leaving: Option<Then>,
    two: Two,
    texts: BTreeMap<Field, String>,
    confirming: Option<Confirming>,
    /// "Sign out" was pressed on the first page, and is asked about.
    leaving_asked: bool,
    naming: Naming,
    networking: Networking,
    /// The server's settings the household page shows.
    household: Option<Settings>,
    /// The account's choices about watching, once the server said them.
    preferences: Option<Preferences>,
    appearance: Option<Appearance>,
    /// Whom a look is being chosen for, and on what.
    look_for: PersonalFor,
    look_on: Option<Option<FormFactor>>,
    /// The look and theme that are tried on, and not chosen yet.
    pub trying: Option<Trying>,
    /// What is picked the first time, while that is being asked.
    pub first: Option<First>,
    /// The colours of the surfaces the name sits on, with their names, for the check of what can be read.
    surfaces_of: Vec<(&'static str, [u8; 3])>,
    pub note: Option<Note>,
    busy: u32,
    /// How far the list is scrolled, as the last scene had it.
    pub scrolled: Option<f32>,
    pub fresh: bool,
    /// What the server is doing, as the app last heard.
    pub doing: Arc<crate::activity::Kept>,
    /// What the server has of what not every server has.
    pub features: crate::features::Features,
    /// The installed modules, and what each has for this person.
    modules: Vec<settings_home::ModuleHere>,
    /// The answers that decide which rows the first page has aren't all in. No row is shown until they are, so none
    /// moves under a press.
    gathering: bool,
    gallery: usize,
    /// What has focus, for Back to come to it again.
    pub focused: Option<NodeId>,
    /// What had focus on each page that another was opened from.
    places: Vec<(Page, NodeId)>,
    /// What Back came to, for the next scene to give focus to.
    pub returning: Option<NodeId>,
    /// The groups of "This device" whose rare settings are shown.
    unfolded: Vec<Group>,
}

impl View {
    /// Settings, opened at their first page. `admin`: whether the account runs the server.
    pub fn open(admin: bool) -> (Self, Op) {
        let view = Self {
            page: Page::Home,
            trail: Vec::new(),
            admin,
            account: None,
            people: Room::new(admin),
            shelves: Default::default(),
            style: style::Room::new(admin),
            told_of: None,
            news: notes::News::default(),
            more: None,
            leaving: None,
            two: Two::Loading,
            texts: BTreeMap::new(),
            confirming: None,
            leaving_asked: false,
            logo: crate::artwork::MARK.to_owned(),
            naming: Naming::new(),
            networking: Networking::default(),
            household: None,
            preferences: None,
            appearance: None,
            look_for: PersonalFor::Me,
            look_on: None,
            trying: None,
            first: None,
            surfaces_of: Vec::new(),
            note: None,
            busy: 1,
            scrolled: None,
            fresh: true,
            doing: Arc::default(),
            features: Default::default(),
            modules: Vec::new(),
            gathering: true,
            gallery: 0,
            focused: None,
            places: Vec::new(),
            returning: None,
            unfolded: Vec::new(),
        };
        (view, Op::Me)
    }

    /// One page with nothing read from a server, for the pictures of the screens.
    #[cfg(test)]
    pub(crate) fn sample(page: Page) -> Self {
        Self { page, busy: 0, gathering: false, ..Self::open(true).0 }
    }

    /// The notifications with made-up news and choices, for the pictures of the screens.
    #[cfg(test)]
    pub(crate) fn sample_notes() -> Self {
        let note = |id, title: &str, body: &str, read| notes::Note {
            id,
            title: title.into(),
            body: Some(body.into()),
            read,
            link: None,
            created_at: String::new(),
            kind: "episodes".into(),
            urgent: false,
            show: String::new(),
            lock_title: None,
            count: 0,
            expires_at: None,
            actions: Vec::new(),
        };
        let choice = |kind: &str, on| notes::Choice { kind: kind.into(), on };
        let mut view = Self::sample(Page::Notes);
        let notifications = vec![
            note(3, "Harbour Lights", "A new episode is ready.", false),
            note(2, "Recording finished", "The Evening Garden", false),
            note(1, "Server update", "A new version is out.", true),
        ];
        view.news.list = Some(notes::List { notifications, unread: 2 });
        view.told_of = Some(Some(vec![choice("episodes", true), choice("recordings", true), choice("server", false)]));
        view.more = Some(serde_json::json!({
            "person": {
                "choices": [{"kind": "episodes", "on": true}, {"kind": "recordings", "on": true}],
                "quietHours": {"on": true, "from": "22:00", "to": "07:00", "letUrgent": true},
                "lockScreen": "kind"
            },
            "device": {"on": true, "muted": ["recordings"], "permission": "allowed"}
        }));
        view
    }

    /// Opens the notifications alone, from the bell: Back leaves them.
    pub fn notes_page(&mut self) -> Effect {
        let effect = self.go(Page::Notes);
        self.trail.clear();
        effect
    }

    /// Opens the signed-in devices, for a notice about a new sign-in.
    pub fn devices_page(&mut self) -> Effect {
        self.go(Page::People(people::Page::Devices))
    }

    /// The page that says a profile's screen time is over, over whatever was on the screen.
    pub fn time_over(time: witty_client_api::types::ScreenTime) -> Self {
        let (mut view, _) = Self::open(false);
        view.page = Page::People(people::Page::Over);
        view.people.time_over(time);
        view
    }

    /// The first time somebody uses the app here: the look, then the theme.
    pub fn first(first: First) -> (Self, Effect) {
        let page = if first::picks_look(&first.there.list) { Page::FirstLook } else { Page::FirstTheme };
        let (view, _) = Self::open(false);
        let view = Self { page, first: Some(first), busy: 0, ..view };
        let effect = view.next_drawing();
        (view, effect)
    }

    /// Asks for the next drawing of the first-time page, if there's one that isn't there.
    fn next_drawing(&self) -> Effect {
        let next = self.first.as_ref().and_then(|first| first.next(self.page == Page::FirstTheme));
        next.map_or(Effect::None, |trial| Effect::Run(Op::Sample(trial)))
    }

    /// What the button at the foot says.
    pub fn leaving(&self) -> &'static str {
        match (self.deeper(), &self.first) {
            (true, _) => "Back",
            (false, Some(_)) => "Follow the server",
            (false, None) => "Done",
        }
    }

    /// Where the page is, above its title: the pages that were gone through to it. Nothing on the first page.
    pub fn over(&self) -> String {
        let words: Vec<_> = self.trail.iter().map(|page| crate::words::tr(page.title())).collect();
        words.join(" \u{b7} ")
    }

    /// Whether there's a page to go back to.
    pub fn deeper(&self) -> bool {
        !self.trail.is_empty()
    }

    pub fn busy(&self) -> bool {
        self.busy > 0
    }

    /// The pages that may be gone to. An administrator has more.
    pub fn may(&self, page: Page) -> bool {
        match page {
            Page::Name | Page::Network | Page::Household | Page::Libraries | Page::AddLibrary => self.admin,
            Page::Style(page) => self.admin || !page.admins(),
            _ => true,
        }
    }

    /// Whether a finger may pull this page down to have it asked for again: the You page, and those that only show
    /// what the server says, a profile's report among them.
    pub fn pulls(&self) -> bool {
        use people::Page::{Devices, History, List, Report};
        self.busy == 0 && matches!(self.page, Page::Home | Page::Notes | Page::People(List | Report | History | Devices))
    }

    /// The page was pulled down.
    pub fn pulled(&mut self) -> Effect {
        if !self.pulls() {
            return Effect::None;
        }
        let op = match self.page {
            Page::Home => Some(Op::Me),
            Page::Notes => Some(Op::NoteChoices),
            Page::People(page) => self.people.enter(page).map(Op::People),
            _ => None,
        };
        op.map_or(Effect::None, |op| self.run(op))
    }

    /// Goes to a page, and says what it needs from the server.
    /// Opens a page from elsewhere in the app.
    pub fn show(&mut self, page: Page) {
        _ = self.go(page);
    }

    fn go(&mut self, page: Page) -> Effect {
        if !self.may(page) {
            return Effect::None;
        }
        self.places.extend(self.focused.take().map(|id| (self.page, id)));
        self.returning = None;
        self.trail.push(self.page);
        self.page = page;
        self.note = None;
        self.scrolled = None;
        self.fresh = true;
        self.texts.clear();
        let op = match page {
            Page::Libraries => Some(Op::Library(crate::libraries::Ask::List)),
            Page::TwoFactor => {
                self.two = Two::Loading;
                Some(Op::TwoFactor)
            }
            Page::Name => {
                self.naming = Naming::new();
                Some(Op::Settings)
            }
            Page::Network => {
                self.networking = Networking::default();
                Some(Op::Network)
            }
            Page::Household => {
                self.household = None;
                Some(Op::Settings)
            }
            Page::Look => {
                (self.appearance, self.look_for, self.look_on) = (None, PersonalFor::Me, None);
                self.trying = None;
                Some(Op::Looks)
            }
            Page::Playing => {
                self.preferences = None;
                Some(Op::Preferences)
            }
            Page::People(page) => self.people.enter(page).map(Op::People),
            Page::Style(page) => self.style.enter(page).map(Op::Style),
            Page::Notes => {
                (self.told_of, self.news) = (None, notes::News::default());
                Some(Op::NoteChoices)
            }
            _ => None,
        };
        match op {
            Some(op) => {
                self.busy += 1;
                Effect::Run(op)
            }
            None => Effect::None,
        }
    }

    /// Back out of the page, if it's not the first. Not moving while the server is being waited for.
    pub fn back(&mut self) -> bool {
        if self.networking.restarting {
            return true;
        }
        // The steps of adding a library are gone back through one at a time.
        if self.page == Page::AddLibrary && self.shelves.back() {
            (self.note, self.scrolled, self.fresh) = (None, None, true);
            return true;
        }
        let Some(page) = self.trail.pop() else { return false };
        // A password, a code and what was shown once aren't kept.
        self.texts.clear();
        self.people.forget_typed();
        self.confirming = None;
        if matches!(self.two, Two::Setup(_) | Two::Saved(_) | Two::Renewing) {
            self.two = Two::Loading;
        }
        self.page = page;
        self.note = None;
        self.scrolled = None;
        self.fresh = true;
        let at = self.places.iter().rposition(|(each, _)| *each == page);
        self.returning = at.and_then(|at| self.places.drain(at..).next()).map(|(_, id)| id);
        true
    }

    fn text_of(&self, field: Field) -> String {
        match field {
            Field::ServerName => self.naming.draft.as_ref().map(|draft| draft.name.clone()).unwrap_or_default(),
            Field::MarkText => self.naming.draft.as_ref().map(|draft| draft.mark.text.clone()).unwrap_or_default(),
            Field::Stop(at) => self.naming.stops.get(at).cloned().unwrap_or_default(),
            Field::People(line) => self.people.text(line),
            Field::Style(line) => self.style.text(line),
            Field::LibraryPath | Field::LibraryName => self.shelves.text(field),
            _ => self.texts.get(&field).cloned().unwrap_or_default(),
        }
    }

    pub fn type_into(&mut self, field: Field, words: &str) {
        let mut text = self.text_of(field);
        for letter in words.chars().filter(|letter| field.takes(*letter)) {
            if text.chars().count() < field.most() {
                text.push(letter);
            }
        }
        self.store(field, text);
    }

    pub fn erase_from(&mut self, field: Field) {
        let mut text = self.text_of(field);
        text.pop();
        self.store(field, text);
    }

    fn store(&mut self, field: Field, text: String) {
        match field {
            Field::ServerName => {
                if let Some(draft) = &mut self.naming.draft {
                    draft.rename(&text);
                    let length = draft.length();
                    self.naming.picked.retain(|&at| at < length);
                }
            }
            Field::MarkText => {
                if let Some(draft) = &mut self.naming.draft {
                    // With nothing typed it is the initials again.
                    draft.mark.kind = if text.is_empty() { NameMarkKind::Initials } else { NameMarkKind::Text };
                    draft.mark.text = text;
                }
            }
            Field::Stop(at) => {
                if let Some(stop) = self.naming.stops.get_mut(at) {
                    *stop = text;
                }
            }
            Field::People(line) => self.people.store(line, text),
            Field::Style(line) => self.style.store(line, text),
            Field::LibraryPath | Field::LibraryName => self.shelves.store(field, text),
            _ => {
                self.texts.insert(field, text);
            }
        }
        self.note = None;
    }

    // ------------------------------------------------------------------------------------------------ what is shown

    /// What the page holds.
    pub fn items(&self, cx: &Context<'_>) -> Vec<Item> {
        match self.page {
            Page::Home => self.home(cx),
            Page::Password => self.password_page(),
            Page::TwoFactor => self.two_page(),
            Page::Confirm => self.confirm_page(),
            Page::Name => self.name_page(),
            Page::Network => self.network_page(),
            Page::Libraries => self.shelves.list(),
            Page::AddLibrary => self.shelves.adding(self.busy == 0),
            Page::Device => self.device_page(cx),
            Page::Look => self.look_page(cx),
            Page::FirstLook => self.first_look_page(cx),
            Page::FirstTheme => self.first_theme_page(),
            Page::Playing => self.playing_page(cx),
            Page::Household => self.household_page(),
            Page::People(page) => self.people.items(page, self.busy == 0),
            Page::Style(page) => {
                let mut items = self.style.items(page, self.busy == 0);
                // The server's name is part of how the pages are laid out, and only an administrator's to change.
                if page == style::Page::Regions && self.admin {
                    let press = Press::Open(Page::Name);
                    items.push(Item::Row { label: "Edit name and logo".into(), value: String::new(), press });
                }
                items
            }
            Page::Wipe => self.wipe_page(),
            Page::Notes => {
                let choices = self.told_of.as_ref().map(Option::as_deref);
                notes::items(self.more.as_ref(), cx.shows, &self.news, choices, self.busy == 0)
            }
            Page::Everywhere => self.everywhere_page(),
            Page::Activity => self.doing.items(),
            Page::Module(at) => self.module_page(at, cx),
            Page::Gallery => crate::design::items(self.gallery),
            Page::Keys => crate::keys_page::items(),
            Page::About => about_page(cx),
        }
    }

    /// Everything on the page that is pressed or typed into, in order.
    pub fn acts(&self, cx: &Context<'_>) -> Vec<Act> {
        acts_of(&self.items(cx))
    }

    fn module_page(&self, at: usize, cx: &Context<'_>) -> Vec<Item> {
        self.at_home(cx, |home| settings_home::module_items(home, at))
    }

    fn home(&self, cx: &Context<'_>) -> Vec<Item> {
        if self.gathering {
            return Vec::new();
        }
        self.at_home(cx, |home| settings_home::items(home, cx))
    }

    fn at_home<T>(&self, cx: &Context<'_>, work: impl FnOnce(&settings_home::Home<'_>) -> T) -> T {
        let home = settings_home::Home {
            account: self.account.as_ref(),
            admin: self.admin,
            looks_after: self.people.looks_after(),
            features: &self.features,
            modules: &self.modules,
            mine: &self.people.mine,
            find: self.texts.get(&Field::Find).map_or("", String::as_str),
            leaving: self.leaving_asked,
        };
        work(&home)
    }

    /// Signing out everywhere: what it does, and the button.
    fn wipe_page(&self) -> Vec<Item> {
        let words = "Every sign-in, everything downloaded, every choice and the app's own log are deleted from this \
            device, for everybody who uses it. Nothing on a server is deleted. This can't be undone.";
        let delete = Chip::new("Delete everything", Press::Wipe).spoken("Delete everything on this device");
        vec![
            Item::Text(words.into(), Tone::Plain),
            Item::Chips(vec![delete.danger().works(self.busy == 0)]),
        ]
    }

    fn everywhere_page(&self) -> Vec<Item> {
        let words = "Every device that is signed in as you is signed out, and this one last. What is kept on this \
            device to play without the server goes too.";
        vec![
            Item::Text(words.into(), Tone::Plain),
            Item::Chips(vec![Chip::new("Sign out everywhere", Press::SignOutEverywhere).danger().works(self.busy == 0)]),
        ]
    }

    /// A line to type into, with what it holds.
    fn line(&self, field: Field, label: &str) -> Item {
        Item::Field { field, label: label.to_owned(), value: self.text_of(field) }
    }

    fn password_page(&self) -> Vec<Item> {
        vec![
            Item::Text(
                format!(
                    "A password of at least {LEAST_PASSWORD} characters. Every other device you're signed in on is \
                     signed out."
                ),
                Tone::Quiet,
            ),
            self.line(Field::CurrentPassword, "Current password"),
            self.line(Field::NewPassword, "New password"),
            self.line(Field::RepeatPassword, "Repeat the new password"),
            Item::Chips(vec![Chip::new("Change password", Press::ChangePassword).main().works(self.busy == 0)]),
        ]
    }

    fn two_page(&self) -> Vec<Item> {
        match &self.two {
            Two::Loading => vec![Item::Text("Loading…".into(), Tone::Quiet)],
            Two::Status(state) if !state.available => vec![Item::Text(
                "Two-step sign-in isn't available for this profile. Adults and administrators can turn it on.".into(),
                Tone::Plain,
            )],
            Two::Status(state) if state.on => vec![
                Item::Text(
                    "Two-step sign-in is on. Signing in asks for a code from your authenticator app.".into(),
                    Tone::Good,
                ),
                Item::Text(format!("{} recovery codes left. Each works once.", state.recovery_left), Tone::Quiet),
                Item::Chips(vec![
                    Chip::new("New recovery codes", Press::TwoRenew),
                    Chip::new("Turn off", Press::TwoOff).danger().works(self.busy == 0),
                ]),
            ],
            Two::Renewing => vec![
                Item::Text("The codes you have now stop working once there are new ones.".into(), Tone::Plain),
                self.line(Field::TwoPassword, "Your password"),
                self.line(Field::TwoCode, "The six digits your authenticator app shows"),
                Item::Chips(vec![
                    Chip::new("Get new codes", Press::TwoRenewGo).main().works(self.busy == 0),
                    Chip::new("Cancel", Press::TwoCancel),
                ]),
            ],
            Two::Status(_) => vec![
                Item::Text(
                    "Signing in will ask for a code from an authenticator app as well as your password. You'll scan a \
                     code, check it works, and be given recovery codes in case the phone is lost."
                        .into(),
                    Tone::Plain,
                ),
                Item::Chips(vec![Chip::new("Turn on", Press::TwoStart).main().works(self.busy == 0)]),
            ],
            Two::Setup(setup) => vec![
                Item::Text("Scan this with an authenticator app. Or type the key into it.".into(), Tone::Plain),
                Item::Code(setup.uri.clone(), "A QR code for your authenticator app"),
                Item::Text("Key".into(), Tone::Quiet),
                Item::Mono(vec![groups_of_four(&setup.secret)]),
                Item::Chips(two_links()),
                self.line(Field::TwoCode, "The six digits the app shows"),
                Item::Chips(vec![
                    Chip::new("Turn on", Press::TwoTurnOn).main().works(self.busy == 0),
                    Chip::new("Cancel", Press::TwoCancel),
                ]),
            ],
            Two::Saved(codes) => vec![
                Item::Text("Two-step sign-in is on.".into(), Tone::Good),
                Item::Text(
                    "Keep these recovery codes somewhere safe. Each works once, instead of a code from the app. They \
                     won't be shown again."
                        .into(),
                    Tone::Plain,
                ),
                Item::Mono(codes.clone()),
                Item::Chips(vec![
                    Chip::new("I've saved them", Press::TwoDone).main(),
                    Chip::new("Copy them", Press::TwoCopy),
                ]),
            ],
        }
    }

    fn confirm_page(&self) -> Vec<Item> {
        let needs_code = self.confirming.as_ref().is_some_and(|confirming| confirming.needs_code);
        let mut items = vec![
            Item::Text(
                "This can't be undone, so the server wants your password again. It asks only now and then.".into(),
                Tone::Quiet,
            ),
            self.line(Field::ConfirmPassword, "Your password"),
        ];
        if needs_code {
            items.push(self.line(Field::ConfirmCode, "A code from your authenticator app, or a recovery code"));
        }
        items.push(Item::Chips(vec![
            Chip::new("Confirm", Press::ConfirmGo).main().works(self.busy == 0),
            Chip::new("Cancel", Press::ConfirmCancel),
        ]));
        items
    }

    /// Whether the server has a picture of its owner's among those kept here.
    fn own_picture(&self) -> bool {
        self.logo != crate::artwork::MARK
    }

    /// Which of the three icons is chosen. A picture kind with no picture is the logo, and so is `letter`.
    fn icon(&self, draft: &Draft) -> Icon {
        match draft.mark.kind {
            NameMarkKind::Initials | NameMarkKind::Text => Icon::Letters,
            NameMarkKind::Image if self.own_picture() || self.naming.wants_picture => Icon::Picture,
            _ => Icon::Logo,
        }
    }

    /// The picture of the preview's badge, where it isn't letters.
    fn icon_picture(&self, draft: &Draft) -> String {
        match self.icon(draft) {
            Icon::Picture => self.logo.clone(),
            _ => crate::artwork::MARK.to_owned(),
        }
    }

    fn icon_items(&self, draft: &Draft) -> Vec<Item> {
        let chosen = self.icon(draft);
        let choice = |icon: Icon, words: &str| Chip::new(words, Press::Badge(icon)).chosen(chosen == icon);
        let mut items = vec![
            Item::Heading("Server icon".into()),
            Item::Text("Beside the name in every app and in the browser tab".into(), Tone::Quiet),
            Item::Chips(vec![
                choice(Icon::Logo, "WittyMediaServer logo"),
                choice(Icon::Letters, "Letters"),
                choice(Icon::Picture, "Your own picture"),
            ]),
        ];
        match chosen {
            Icon::Logo => {}
            Icon::Letters => {
                let initials = brand::Mark { kind: NameMarkKind::Initials, text: String::new() }.shown(&draft.name);
                items.push(Item::Text(format!("Left empty, the initials are used: {initials}"), Tone::Quiet));
                items.push(self.line(Field::MarkText, "Your own one or two characters"));
            }
            Icon::Picture => {
                let own = self.own_picture();
                let words = if own { "Replace the picture…" } else { "Upload a picture…" };
                let upload = Chip::new(words, Press::UploadIcon).works(self.busy == 0 && crate::picker::PICTURES);
                let remove = own.then(|| Chip::new("Remove the picture", Press::RemoveIcon).danger().works(self.busy == 0));
                items.push(Item::Chips(std::iter::once(upload).chain(remove).collect()));
                items.push(Item::Text("A PNG, JPEG, WebP or SVG picture up to 2 MB.".into(), Tone::Quiet));
            }
        }
        items
    }

    /// The name page: a preview, the name, how it's coloured, the letters, the colours and the badge.
    fn name_page(&self) -> Vec<Item> {
        let Some(draft) = &self.naming.draft else {
            return vec![Item::Text("Loading…".into(), Tone::Quiet)];
        };
        let picked = &self.naming.picked;
        let mut items = vec![
            Item::Heading("Preview".into()),
            Item::Name(Box::new(draft.server_name()), self.icon_picture(draft)),
            Item::Text(
                "Every app draws it like this, in every look. Colors that follow the theme change with the theme; \
                 fixed colors stay as they are."
                    .into(),
                Tone::Quiet,
            ),
            self.line(Field::ServerName, "Name"),
        ];
        items.extend(self.icon_items(draft));
        items.extend([
            Item::Heading("Coloring".into()),
            Item::Chips(vec![
                Chip::new("Every second word", Press::Colouring(Quick::Auto)).chosen(draft.quick == Quick::Auto),
                Chip::new("All plain", Press::Colouring(Quick::One)).chosen(draft.quick == Quick::One),
                Chip::new("Letter by letter", Press::Colouring(Quick::Hand)).chosen(draft.quick == Quick::Hand),
            ]),
            Item::Chips(vec![
                Chip::new("Two-tone", Press::Preset(Preset::TwoTone)),
                Chip::new("All in the accent", Press::Preset(Preset::Accent)),
                Chip::new("Rainbow", Press::Preset(Preset::Rainbow)),
            ]),
            Item::Heading("Letters".into()),
            Item::Text(
                if picked.is_empty() {
                    "Choose letters to color. With none chosen, a color goes on the whole name."
                } else {
                    "These letters are chosen."
                }
                .into(),
                Tone::Quiet,
            ),
            Item::Letters(
                draft
                    .letters()
                    .into_iter()
                    .enumerate()
                    .map(|(at, letter)| Letter { letter, at, chosen: picked.contains(&at) })
                    .collect(),
            ),
            Item::Chips(vec![
                Chip::new("All letters", Press::SelectAll),
                Chip::new("A word", Press::SelectWord),
                Chip::new("None", Press::SelectNone).works(!picked.is_empty()),
            ]),
            Item::Heading("Color".into()),
            Item::Text("Follows the theme".into(), Tone::Quiet),
        ]);
        let mut follows =
            vec![Chip::new("Text", Press::Paint(Hue::Text)), Chip::new("Accent", Press::Paint(Hue::Accent))];
        follows
            .extend(TOKENS.iter().map(|(token, name)| Chip::new(*name, Press::Paint(Hue::Token((*token).to_owned())))));
        items.push(Item::Chips(follows));
        items.push(Item::Text("Fixed: the same in every theme".into(), Tone::Quiet));
        items.push(Item::Chips(
            SWATCHES
                .iter()
                .map(|(name, hex)| {
                    Chip::new(*name, Press::Paint(Hue::Fixed((*hex).to_owned())))
                        .swatch(hex)
                        .spoken(format!("{name}, {hex}"))
                })
                .collect(),
        ));
        items.push(self.line(Field::Hex, "Or a color code, such as #3a7bd5"));
        items.push(Item::Chips(
            std::iter::once(Chip::new("Use this code", Press::UseHex))
                .chain(crate::colour::THERE.then(|| Chip::new("More colors…", Press::AskSystem)))
                .collect(),
        ));
        items.push(Item::Text("Gradients: from the start of the letters to the end".into(), Tone::Quiet));
        items.push(Item::Chips(
            GRADIENTS
                .iter()
                .enumerate()
                .map(|(at, (name, stops))| Chip::new(*name, Press::Gradient(at)).swatch(stops[0]))
                .collect(),
        ));
        let editing = self.naming.editing_stops;
        let words = if editing { "Done with the colors" } else { "Edit the colors…" };
        items.push(Item::Chips(vec![Chip::new(words, Press::EditStops)]));
        if editing {
            let stops = &self.naming.stops;
            for at in 0..stops.len() {
                items.push(self.line(Field::Stop(at), &format!("Color {} of the gradient", at + 1)));
            }
            let remove = (stops.len() > brand::LEAST_STOPS).then(|| {
                stops.iter().enumerate().map(|(at, stop)| {
                    let words = format!("Remove color {}", at + 1);
                    Chip::new(words, Press::RemoveStop(at)).swatch(stop)
                })
            });
            items.push(Item::Chips(
                remove
                    .into_iter()
                    .flatten()
                    .chain((stops.len() < brand::MOST_STOPS).then(|| Chip::new("Add a color", Press::AddStop)))
                    .chain([Chip::new("Use this gradient", Press::UseStops)])
                    .collect(),
            ));
        }
        items.push(Item::Chips(
            brand::DIRECTIONS
                .iter()
                .map(|(name, angle)| Chip::new(*name, Press::Direction(*angle)).chosen(self.naming.angle == *angle))
                .collect(),
        ));
        let bold = draft.all_bold(picked);
        items.push(Item::Switch { label: "Bold".into(), on: bold, press: Press::Bold(!bold), works: true });
        let surfaces = self.surfaces();
        let hard = draft.contrast(&surfaces);
        if !hard.is_empty() {
            items.push(Item::Heading("Check".into()));
            items.extend(hard.into_iter().take(3).map(|words| Item::Text(words, Tone::Bad)));
            items.push(Item::Text("You can still save it.".into(), Tone::Quiet));
        }
        let themes = draft.hard_themes();
        if !themes.is_empty() {
            let more = themes.len().saturating_sub(4);
            let mut names = themes.into_iter().take(4).collect::<Vec<_>>().join(", ");
            if more > 0 {
                names = format!("{names} and {more} more");
            }
            items.push(Item::Text(format!("People who use these themes may find it hard to read: {names}."), Tone::Quiet));
        }
        let dirty = self.name_dirty();
        let works = dirty && draft.problem().is_none() && self.busy == 0;
        items.push(Item::Chips(vec![
            Chip::new("Save", Press::SaveName).main().works(works),
            Chip::new("Undo changes", Press::UndoName).works(dirty),
        ]));
        items
    }

    /// The surfaces the name sits on, for the check of what can be read. Set by the app from the theme.
    fn surfaces(&self) -> Vec<(&'static str, [u8; 3])> {
        self.surfaces_of.clone()
    }

    fn name_dirty(&self) -> bool {
        match (&self.naming.draft, &self.naming.base) {
            (Some(draft), Some(base)) => *draft != Draft::from_settings(base),
            _ => false,
        }
    }

    fn network_page(&self) -> Vec<Item> {
        let Some(network) = &self.networking.network else {
            return vec![Item::Text(
                if self.busy > 0 { "Loading…" } else { "The network can't be read." }.into(),
                Tone::Quiet,
            )];
        };
        if self.networking.restarting {
            return vec![
                Item::Heading("Restarting".into()),
                Item::Text(
                    "The server is starting again. This app waits for it, and picks up where it left off, at the new \
                     port if it has one."
                        .into(),
                    Tone::Plain,
                ),
            ];
        }
        let by = match network.set_by {
            PortSetBy::Default => "Nothing sets it, so it is the usual port.",
            PortSetBy::File => "Set in the server's config.toml.",
            PortSetBy::Command => {
                "Set by a flag or a variable the server was started with. That can't be changed from here."
            }
            PortSetBy::Unknown => "",
        };
        let changeable = matches!(network.set_by, PortSetBy::Default | PortSetBy::File);
        let waiting = network.next_port != network.port;
        let mut items = vec![
            Item::Heading("Where it is".into()),
            Item::Text(format!("The server answers on port {}.", network.port), Tone::Plain),
            Item::Text(by.into(), Tone::Quiet),
        ];
        if waiting {
            items.push(Item::Text(
                format!("After its next start it answers on port {}.", network.next_port),
                Tone::Good,
            ));
        }
        if changeable {
            items.push(Item::Heading("Change the port".into()));
            items.push(Item::Text(
                "Every app, television and browser that uses the old address loses the server until it's given \
                 the new one. This app follows it on this device; the others have to be told."
                    .into(),
                Tone::Bad,
            ));
            items.push(self.line(Field::Port, "New port, from 1 to 65535"));
            items.push(Item::Chips(vec![Chip::new("Use this port", Press::SavePort).main().works(self.busy == 0)]));
        }
        items.push(Item::Heading("Restart".into()));
        if self.networking.asked {
            items.push(Item::Text(
                if waiting {
                    "The server stops for a few seconds, and starts again on the new port. Everyone watching is cut off."
                } else {
                    "The server stops for a few seconds, and starts again. Everyone watching is cut off."
                }
                .into(),
                Tone::Bad,
            ));
            items.push(Item::Chips(vec![
                Chip::new("Restart now", Press::RestartGo).danger().works(self.busy == 0),
                Chip::new("Cancel", Press::RestartCancel),
            ]));
        } else {
            items.push(Item::Text(
                if waiting {
                    "A new port takes effect when the server starts again."
                } else {
                    "Starts the server again. Apps lose it for a few seconds."
                }
                .into(),
                Tone::Quiet,
            ));
            items.push(Item::Chips(vec![Chip::new("Restart the server", Press::RestartAsk).works(self.busy == 0)]));
        }
        items
    }

    fn device_page(&self, cx: &Context<'_>) -> Vec<Item> {
        let prefs = cx.prefs;
        let choice = |label: &str, chips: Vec<Chip>| Item::Choice { label: label.into(), chips };
        let tri = |label: &str, now: Option<bool>, make: fn(Option<bool>) -> Press, words: [&str; 2]| {
            let chips = vec![
                Chip::new("Automatic", make(None)).chosen(now.is_none()),
                Chip::new(words[0], make(Some(true))).chosen(now == Some(true)),
                Chip::new(words[1], make(Some(false))).chosen(now == Some(false)),
            ];
            choice(label, chips)
        };
        // The rare settings of a group, behind a line that names them.
        let fold = |items: &mut Vec<Item>, group: Group, names: &str, rare: Vec<Item>| {
            let open = self.unfolded.contains(&group);
            items.push(Item::Row {
                label: if open { "Fewer".into() } else { "More".into() },
                value: if open { String::new() } else { names.into() },
                press: Press::Fold(group),
            });
            if open {
                items.extend(rare);
            }
        };
        let mut items = vec![
            Item::Text("Kept on this device; the server never hears of them. Automatic follows the system.".into(), Tone::Quiet),
            Item::Heading("Look".into()),
            tri("Contrast", prefs.contrast, Press::Contrast, ["Stronger", "Usual"]),
            tri("Motion", prefs.motion, Press::Motion, ["Reduce", "Don't reduce"]),
            Item::Switch { label: "Canvas video".into(), on: cx.canvas, press: Press::Canvas(!cx.canvas), works: true },
        ];
        let art = ArtLook::ALL
            .into_iter()
            .map(|look| Chip::new(look.name(), Press::AlbumArt(look)).chosen(prefs.art.unwrap_or_default() == look))
            .collect();
        let see_through = tri("See-through panels and effects", prefs.solid, Press::Solid, ["Solid", "As designed"]);
        fold(&mut items, Group::Look, "See-through, album art", vec![see_through, choice("Album art", art)]);

        let mut sizes = vec![Chip::new("Automatic", Press::TextSize(None)).chosen(prefs.text.is_none())];
        sizes.extend(TEXT_SIZES.iter().map(|(name, size)| {
            Chip::new(*name, Press::TextSize(Some(*size)))
                .chosen(prefs.text.is_some_and(|now| (now - size).abs() < 0.01))
        }));
        let languages = std::iter::once(Chip::new("Automatic", Press::Language(None)).chosen(prefs.language.is_none()))
            .chain(crate::words::languages().map(|(tag, name)| {
                Chip::new(name, Press::Language(Some(tag.into()))).chosen(prefs.language.as_deref() == Some(tag))
            }))
            .collect();
        items.extend([
            Item::Heading("Text".into()),
            choice("Text size", sizes),
            tri("Bold text", prefs.bold, Press::Bolder, ["Bold", "Usual"]),
            choice("Language of the app", languages),
        ]);
        let letters = std::iter::once(Chip::new("From the theme", Press::Letters(None)).chosen(prefs.letters.is_none()))
            .chain(Letters::ALL.into_iter().map(|set| {
                Chip::new(set.name(), Press::Letters(Some(set))).chosen(prefs.letters == Some(set))
            }))
            .collect();
        fold(&mut items, Group::Text, "Letters", vec![choice("Letters", letters)]);

        items.extend([
            Item::Heading("Sound".into()),
            tri("Captions", prefs.captions, Press::Captioned, ["Always on", "Only when chosen"]),
            tri("Audio description", prefs.described, Press::Described, ["Use it", "Don't"]),
            Item::Heading("Control".into()),
        ]);
        let mut opens = vec![Chip::new("Home", Press::OpensOn(None)).chosen(prefs.opens_on.is_none())];
        opens.extend(cx.destinations.iter().filter(|(route, _)| route != "/").map(|(route, name)| {
            Chip::new(name.clone(), Press::OpensOn(Some(route.clone())))
                .chosen(prefs.opens_on.as_deref() == Some(route))
        }));
        items.push(choice("Opens on", opens));
        if crate::app::television::CHOOSES {
            items.push(tri("TV mode", prefs.tv, Press::TvMode, ["On", "Off"]));
        }
        let swapped = prefs.swapped == Some(true);
        let rare = vec![
            tri("Play games in", prefs.own_games, Press::OwnGames, ["The app’s own screen", "The module’s view"]),
            Item::Switch { label: "Swap confirm and back".into(), on: swapped, press: Press::SwapConfirm(!swapped), works: true },
        ];
        fold(&mut items, Group::Control, "Games, controller buttons", rare);

        items.push(Item::Heading("Data".into()));
        if crate::diagnostics::outside::get().can_show_folder() {
            items.push(Item::Row {
                label: "Open logs folder".into(),
                value: String::new(),
                press: Press::Diagnostics(crate::diagnostics::Do::OpenFolder),
            });
        }
        items.push(Item::Row {
            label: Page::Wipe.title().into(),
            value: String::new(),
            press: Press::Open(Page::Wipe),
        });
        items
    }

    fn playing_page(&self, cx: &Context<'_>) -> Vec<Item> {
        let habits = cx.habits;
        let mut subtitles = vec![
            Chip::new("The server's choice", Press::Subtitles(Subtitles::Server))
                .chosen(habits.subtitles == Subtitles::Server),
            Chip::new("Off", Press::Subtitles(Subtitles::Off)).chosen(habits.subtitles == Subtitles::Off),
        ];
        let subtitles_now = match &habits.subtitles {
            Subtitles::Language(tag) => Some(tag.as_str()),
            _ => None,
        };
        subtitles.extend(language_chips(subtitles_now, |tag| Press::Subtitles(Subtitles::Language(tag))));
        let mut sound = vec![Chip::new("The server's choice", Press::Sound(None)).chosen(habits.audio.is_none())];
        sound.extend(language_chips(habits.audio.as_deref(), |tag| Press::Sound(Some(tag))));
        let mut items = vec![
            Item::Text(
                "What this device does when a movie starts. A movie's own choice, made while it plays, comes first."
                    .into(),
                Tone::Quiet,
            ),
            Item::Heading("Speed".into()),
            Item::Chips(
                SPEEDS
                    .iter()
                    .map(|speed| {
                        Chip::new(speed_words(*speed), Press::Speed(*speed))
                            .chosen((habits.speed - speed).abs() < 0.001)
                    })
                    .collect(),
            ),
            Item::Text("Above 4×, sound may be muted. A title never goes faster than the server allows.".into(), Tone::Quiet),
            Item::Heading("Skip back".into()),
            Item::Chips(
                STEPS_BACK
                    .iter()
                    .map(|step| {
                        Chip::new(format!("{step:.0} s"), Press::StepBack(*step))
                            .chosen((habits.back - step).abs() < 0.5)
                    })
                    .collect(),
            ),
            Item::Heading("Skip forward".into()),
            Item::Chips(
                STEPS_ON
                    .iter()
                    .map(|step| {
                        Chip::new(format!("{step:.0} s"), Press::StepOn(*step))
                            .chosen((habits.forward - step).abs() < 0.5)
                    })
                    .collect(),
            ),
            Item::Heading("Subtitles".into()),
            Item::Chips(subtitles),
            Item::Heading("Language of the sound".into()),
            Item::Chips(sound),
        ];
        let adult = self.admin
            || self.account.as_ref().is_some_and(|account| matches!(account.role, witty_client_api::types::Role::Adult | witty_client_api::types::Role::Admin));
        items.extend(watching::items(cx.viewing, adult));
        if let Some(kept) = &self.preferences {
            let chip = |words: &str, choice| {
                let chip = Chip::new(words, Press::Spoilers(choice)).chosen(kept.spoilers == choice);
                chip.works(self.busy == 0)
            };
            items.push(Item::Heading("Ask \"Are you still watching?\"".into()));
            let asks = crate::video::around::ASKS.map(|most| {
                let words = if most == 0 { "Off".to_owned() } else { format!("After {most} episodes") };
                let chip = Chip::new(words, Press::StillWatching(most)).chosen(kept.still_watching == most);
                chip.works(self.busy == 0)
            });
            items.push(Item::Chips(asks.to_vec()));
            items.push(Item::Heading("Episodes you haven't seen".into()));
            items.push(Item::Chips(vec![
                chip("Shown", SpoilerChoice::Shown),
                chip("No picture or summary", SpoilerChoice::Hidden),
                chip("No name either", SpoilerChoice::NamesToo),
            ]));
            items.push(Item::Switch {
                label: "Watching with others".into(),
                on: kept.together,
                press: Press::Together(!kept.together),
                works: self.busy == 0,
            });
            let words = "Others here may count you in when they look for something to watch, and mark what you watched \
                together. These two are your account's, on every device.";
            items.push(Item::Text(words.into(), Tone::Quiet));
            // A child's or a guest's are chosen by whoever looks after the profile.
            if self.people.looks_after() {
                items.extend(self.filter_items(&Rules::of(&kept.content_filters)));
            }
        }
        items
    }

    /// The account's content filters: what is done at each kind of part, and from how strong a mark.
    fn filter_items(&self, rules: &Rules) -> Vec<Item> {
        let words = "What to do about parts of a video. Titles only have these when their .wittyinfo file marks them.";
        let mut items = vec![Item::Heading("Content filters".into()), Item::Text(words.into(), Tone::Quiet)];
        for (kind, (_, name)) in KINDS.iter().enumerate() {
            let rule = rules.rule(kind);
            let chip = |words: &str, to: Rule| {
                let chip = Chip::new(words, Press::Filter(kind, to)).chosen(to == rule);
                chip.spoken(format!("{name}: {words}")).works(self.busy == 0)
            };
            items.push(Item::Heading((*name).to_owned()));
            items.push(Item::Chips(filters::Act::ALL.map(|act| chip(act.words(), Rule { act, ..rule })).to_vec()));
            if rule.act != filters::Act::Off {
                let strengths = [1, 2, 3].map(|from| chip(Rule::strength_words(from), Rule { from, ..rule }));
                items.push(Item::Chips(strengths.to_vec()));
            }
        }
        items
    }

    /// Whom and what a choice of look is for: this kind of device, until told otherwise.
    fn look_scope(&self, cx: &Context<'_>) -> Scope {
        Scope { whose: self.look_for, device: self.look_on.unwrap_or(Some(cx.form)) }
    }

    fn first_look_page(&self, cx: &Context<'_>) -> Vec<Item> {
        let Some(first) = &self.first else { return Vec::new() };
        let mut items = Vec::new();
        if !cx.who.is_empty() {
            items.push(Item::Text(format!("Welcome, {}", cx.who), Tone::Lead));
        }
        let detail = "You can change this any time in Settings.";
        items.push(Item::Text(detail.into(), Tone::Quiet));
        let looks = first.there.list.looks.iter().filter(|info| info.allowed);
        let cards = looks.map(|info| Card {
            words: info.name.clone(),
            detail: info.tagline.clone(),
            scene: first.of_look(&info.id),
            wire: None,
            works: true,
            chosen: info.id == first.look,
            press: Press::FirstLook(info.id.clone()),
        });
        items.push(Item::Cards(cards.collect()));
        // One press is enough: the colors come with the look, and choosing others is there for who wants to.
        if first.picks_theme() {
            items.push(Item::Chips(vec![Chip::new("Choose colors", Press::FirstNext).works(self.busy == 0)]));
        }
        items.push(Item::Chips(vec![Chip::new("Use this", Press::FirstUse).main().works(self.busy == 0)]));
        items
    }

    fn first_theme_page(&self) -> Vec<Item> {
        let Some(first) = &self.first else { return Vec::new() };
        let detail = "Pick your colors.";
        let worn = first.worn();
        let cards = first.there.themes.iter().map(|theme| Card {
            words: theme.name.clone(),
            detail: if theme.scheme == "light" { "Light" } else { "Dark" }.into(),
            scene: first.of_theme(&theme.id),
            wire: None,
            works: true,
            chosen: worn.as_ref() == Some(&theme.id),
            press: Press::FirstTheme(theme.id.clone()),
        });
        vec![
            Item::Text(detail.into(), Tone::Quiet),
            Item::Cards(cards.collect()),
            Item::Chips(vec![Chip::new("Use this", Press::FirstUse).main().works(self.busy == 0)]),
        ]
    }

    /// The looks and the themes to choose from, whom for and on what.
    fn look_page(&self, cx: &Context<'_>) -> Vec<Item> {
        let Some(there) = &self.appearance else {
            return vec![Item::Text("Loading…".into(), Tone::Quiet)];
        };
        let scope = self.look_scope(cx);
        let idle = self.busy == 0;
        let mut items = Vec::new();
        if self.admin {
            let whose = |words: &str, whose| Chip::new(words, Press::LookFor(whose)).chosen(scope.whose == whose);
            items.push(Item::Chips(vec![
                whose("For me", PersonalFor::Me),
                whose("For everyone", PersonalFor::Everyone),
            ]));
        }
        let kind = match cx.form {
            FormFactor::Tv => "On televisions",
            FormFactor::Phone => "On phones",
            FormFactor::Tablet => "On tablets",
            _ => "On computers",
        };
        let on = |words: &str, device| Chip::new(words, Press::LookOn(device)).chosen(scope.device == device);
        items.push(Item::Chips(vec![on(kind, Some(cx.form)), on("On every device", None)]));
        if scope.device.is_none() {
            items.push(Item::Text("A device with a choice of its own keeps it.".into(), Tone::Quiet));
        }

        let trying = self.trying.as_ref();
        let look = trying.map_or_else(|| there.look(scope, cx.look), |trying| &trying.trial.choice.look);
        items.push(Item::Heading("Look".into()));
        if scope.whose == PersonalFor::Me && there.list.required_look.is_some() {
            items.push(Item::Text("An administrator chose the look here.".into(), Tone::Plain));
        }
        // Each look as its layout on the kind of device the choice is for, in the theme it would be worn in.
        let form = scope.device.unwrap_or(cx.form);
        let wearing = trying
            .map(|trying| trying.trial.choice.theme.clone())
            .unwrap_or_else(|| looks::kept(&there.list, scope).and_then(|chosen| chosen.theme.clone()));
        let looks = there.list.looks.iter().map(|info| Card {
            words: info.name.clone(),
            detail: info.tagline.clone(),
            scene: None,
            wire: wire_of(&info.id, form, wearing.as_deref()),
            chosen: info.id == look,
            works: idle && there.may_look(scope, info),
            press: Press::Look(info.id.clone()),
        });
        items.push(Item::Cards(looks.collect()));

        let kept = looks::kept(&there.list, scope);
        let theme = match trying {
            Some(trying) => trying.trial.choice.theme.as_deref(),
            None => kept.and_then(|chosen| chosen.theme.as_deref()),
        };
        items.push(Item::Heading("Theme".into()));
        if scope.whose == PersonalFor::Me && there.list.required_theme.is_some() {
            items.push(Item::Text("An administrator chose the theme here.".into(), Tone::Plain));
        }
        let own = Chip::new("The look's own", Press::Theme(None))
            .chosen(theme.is_none())
            .works(idle && there.may_theme(scope, None));
        let themes = there.themes.iter().map(|one| {
            let chip = Chip::new(one.name.clone(), Press::Theme(Some(one.id.clone())))
                .spoken(format!("{}, {}", one.name, one.scheme))
                .chosen(theme == Some(&one.id))
                .works(idle && there.may_theme(scope, Some(&one.id)));
            chip.swatches(style::preview(one))
        });
        let automatic = looks::AUTOMATIC.to_owned();
        let follows = Chip::new("Automatic", Press::Theme(Some(automatic.clone())))
            .spoken("Automatic: dark or light, as this device is")
            .chosen(theme == Some(&automatic))
            .works(idle && there.may_theme(scope, Some(&automatic)));
        items.push(Item::Chips([own, follows].into_iter().chain(themes).collect()));
        if let Some(trying) = trying {
            items.push(Item::Heading("How it looks".into()));
            if let Some((_, scene)) = &trying.drawn {
                let label = format!("Home in {look}, with made-up titles");
                items.push(Item::Sample(scene.clone(), label));
            }
            items.push(Item::Chips(vec![
                Chip::new("Use this", Press::WearLook).works(idle),
                Chip::new("Leave it as it was", Press::LeaveLook).works(idle),
            ]));
            return items;
        }
        if kept.is_some() {
            let words = match scope.whose {
                PersonalFor::Everyone => "Put back the usual look",
                _ => "Use the server's choice",
            };
            items.push(Item::Chips(vec![Chip::new(words, Press::ResetLook).works(idle)]));
        }
        items.push(Item::Heading("Make it your own".into()));
        for page in [
            style::Page::Colours,
            style::Page::Themes,
            style::Page::Regions,
            style::Page::Menu,
            style::Page::Policy,
            style::Page::Logo,
        ] {
            if self.may(Page::Style(page)) {
                let press = Press::Open(Page::Style(page));
                items.push(Item::Row { label: page.title().into(), value: String::new(), press });
            }
        }
        items
    }

    fn household_page(&self) -> Vec<Item> {
        let Some(settings) = &self.household else {
            return vec![Item::Text(
                if self.busy > 0 { "Loading…" } else { "These can't be read." }.into(),
                Tone::Quiet,
            )];
        };
        let works = self.busy == 0;
        let on_off = |label: &str, now: bool, make: fn(bool) -> Press| Item::Switch {
            label: label.into(),
            on: now,
            press: make(!now),
            works,
        };
        vec![
            Item::Heading("Who looks after the kids' accounts".into()),
            Item::Text("Adults without limits may look after them too, or only administrators do.".into(), Tone::Quiet),
            on_off("Adults without limits look after kids", settings.adults_manage_kids, Press::AdultsManage),
            on_off("Approving a device takes the PIN it shows", settings.pairing_pin, Press::PairingPin),
            Item::Heading("The sign-in screen".into()),
            Item::Chips(vec![
                Chip::new("Pictures to pick from", Press::SignInScreen(SignInScreen::Profiles))
                    .chosen(settings.sign_in_screen == SignInScreen::Profiles),
                Chip::new("Name and password", Press::SignInScreen(SignInScreen::Names))
                    .chosen(settings.sign_in_screen == SignInScreen::Names),
            ]),
            Item::Heading("Profiles away from home".into()),
            Item::Text("Whether the sign-in screen shows profiles away from home too. There, every profile needs its password.".into(), Tone::Quiet),
            on_off("Show profiles away from home", settings.profiles_away, Press::ProfilesAway),
            Item::Heading("Parents' PIN".into()),
            Item::Text(
                if settings.parents_pin_set { "A PIN is set." } else { "No PIN is set." }.into(),
                if settings.parents_pin_set { Tone::Good } else { Tone::Quiet },
            ),
            self.line(Field::Pin, "Four to twelve digits"),
            Item::Chips(vec![
                Chip::new(if settings.parents_pin_set { "Change PIN" } else { "Set PIN" }, Press::SetPin).works(self.busy == 0),
                Chip::new("Remove PIN", Press::RemovePin).danger().works(settings.parents_pin_set && self.busy == 0),
            ]),
        ]
    }

    // ------------------------------------------------------------------------------------------------ what is done

    /// Does what pressing something on the page does.
    pub fn press(&mut self, press: Press, cx: &Context<'_>) -> Effect {
        self.note = None;
        // Signing out is asked about first; anything else pressed meanwhile is the answer no.
        let asked = std::mem::take(&mut self.leaving_asked);
        match press {
            Press::SignOut if !asked => self.leaving_asked = true,
            Press::StaySignedIn => {}
            Press::Open(page) => {
                self.style.around(style::Around { form: cx.form, look: cx.look, menu: cx.arranged });
                return self.go(page);
            }
            Press::Library(what) => {
                let turn = self.shelves.press(what);
                return self.shelved(turn);
            }
            Press::Credits => return Effect::Credits,
            Press::Tasks(what) => return Effect::Tasks(what),
            Press::Gallery(state) => self.gallery = state,
            Press::Fold(group) => match self.unfolded.iter().position(|open| *open == group) {
                Some(at) => drop(self.unfolded.remove(at)),
                None => self.unfolded.push(group),
            },
            Press::Diagnostics(what) => return Effect::Diagnostics(what),
            Press::Remote(what) => return Effect::Remote(what),
            Press::Party(what) => return Effect::Party(what),
            Press::Away(what) => return Effect::Away(what),
            Press::People(what) => {
                let turn = self.people.press(what);
                return self.turn(turn);
            }
            Press::UploadIcon => return Effect::Choose(style::File::Logo),
            Press::RemoveIcon => {
                self.naming.wants_picture = false;
                if let Some(draft) = &mut self.naming.draft {
                    draft.mark = brand::Mark { kind: NameMarkKind::Letter, text: String::new() };
                }
                return self.run(Op::Style(style::Ask::NoLogo));
            }
            Press::Style(what) => {
                let Page::Style(page) = self.page else { return Effect::None };
                let turn = self.style.press(page, what);
                return self.styled(turn);
            }
            Press::Spoilers(spoilers) => {
                let change = PreferencesChange { spoilers: Some(spoilers), ..PreferencesChange::default() };
                return self.run(Op::ChangePreferences(Box::new(change)));
            }
            Press::StillWatching(most) => {
                let change = PreferencesChange { still_watching: Some(most), ..PreferencesChange::default() };
                return self.run(Op::ChangePreferences(Box::new(change)));
            }
            Press::Filter(kind, rule) => {
                let changed = Some(filters::change(kind, rule));
                let change = PreferencesChange { content_filters: changed, ..PreferencesChange::default() };
                return self.run(Op::ChangePreferences(Box::new(change)));
            }
            Press::Together(together) => {
                let change = PreferencesChange { together: Some(together), ..PreferencesChange::default() };
                return self.run(Op::ChangePreferences(Box::new(change)));
            }
            Press::Watching(set) => return Effect::Viewing(Box::new(watching::with(cx.viewing, set))),
            Press::Wipe => return Effect::Wipe,
            Press::Notes(notes::Do::Kind(kind, on)) => {
                let Some(Some(choices)) = &self.told_of else { return Effect::None };
                let mut choices = choices.clone();
                if let Some(choice) = choices.iter_mut().find(|choice| choice.kind == kind) {
                    choice.on = on;
                }
                return self.run(Op::SetNoteChoices(choices));
            }
            Press::Notes(notes::Do::Put(device, value)) => return self.run(Op::PutNotes(device, value)),
            Press::Notes(notes::Do::ReadAll) => return self.run(Op::Notes(notes::Ask::Read(None))),
            Press::Notes(notes::Do::Remove(id)) => return self.run(Op::Notes(notes::Ask::Remove(id))),
            Press::Notes(notes::Do::Removing(on)) => self.news.removing = on,
            Press::Notes(notes::Do::Older) => self.news.older = true,
            Press::Notes(notes::Do::Clear(asked)) => self.news.clears = asked,
            Press::Notes(notes::Do::ClearGo) => {
                if self.news.clears {
                    return self.run(Op::Notes(notes::Ask::Clear));
                }
            }
            Press::Notes(what) => return Effect::Notes(what),
            Press::SignOut => return Effect::SignOut,
            Press::SignOutEverywhere => return self.run(Op::SignOutEverywhere),
            Press::ChooseServer => return Effect::ChooseServer,
            Press::Servers => return Effect::Servers,
            Press::Route(route) => return Effect::Route(route),
            Press::ApproveDevice => return Effect::ApproveDevice,
            Press::ChangePassword => return self.change_password(),
            Press::TwoStart => return self.run(Op::StartTwoFactor),
            Press::TwoTurnOn => {
                let code = self.text_of(Field::TwoCode);
                if code.chars().count() != 6 {
                    return self.say("The code is the six digits the app shows.", true);
                }
                return self.run(Op::TurnOnTwoFactor(code));
            }
            Press::TwoOff => return self.run(Op::TurnOffTwoFactor),
            Press::TwoRenew => {
                self.texts.clear();
                self.two = Two::Renewing;
            }
            Press::TwoRenewGo => {
                let (password, code) = (self.text_of(Field::TwoPassword), self.text_of(Field::TwoCode));
                if password.is_empty() || code.chars().count() != 6 {
                    return self.say("Type your password and the six digits the app shows.", true);
                }
                return self.run(Op::NewCodes { password: Secret::new(password), code: Secret::new(code) });
            }
            Press::TwoLink(open) => {
                if let Two::Setup(setup) = &self.two {
                    let uri = setup.uri.clone();
                    return if open { Effect::Authenticator(uri) } else { Effect::Copy(uri) };
                }
            }
            Press::TwoCopy => {
                if let Two::Saved(codes) = &self.two {
                    return Effect::Copy(codes.join("\n"));
                }
            }
            Press::TwoCancel | Press::TwoDone => {
                self.texts.clear();
                self.two = Two::Loading;
                self.busy += 1;
                return Effect::Run(Op::TwoFactor);
            }
            Press::ConfirmGo => return self.confirm_go(),
            Press::ConfirmCancel => {
                self.back();
            }
            Press::SavePort => return self.save_port(),
            Press::RestartAsk => self.networking.asked = true,
            Press::RestartCancel => self.networking.asked = false,
            Press::RestartGo => return self.restart(),
            Press::SaveName => return self.save_name(),
            Press::UndoName => {
                if let Some(base) = &self.naming.base {
                    self.naming.draft = Some(Draft::from_settings(base));
                    self.naming.picked.clear();
                }
            }
            Press::OpensOn(route) => return Effect::Prefs(Prefs { opens_on: route, ..cx.prefs.clone() }),
            Press::TextSize(size) => return Effect::Prefs(Prefs { text: size, ..cx.prefs.clone() }),
            Press::Canvas(on) => return Effect::Canvas(on),
            Press::Motion(on) => return Effect::Prefs(Prefs { motion: on, ..cx.prefs.clone() }),
            Press::Contrast(on) => return Effect::Prefs(Prefs { contrast: on, ..cx.prefs.clone() }),
            Press::TvMode(on) => return Effect::Prefs(Prefs { tv: on, ..cx.prefs.clone() }),
            Press::SwapConfirm(on) => return Effect::Prefs(Prefs { swapped: on.then_some(true), ..cx.prefs.clone() }),
            Press::Letters(set) => return Effect::Prefs(Prefs { letters: set, ..cx.prefs.clone() }),
            Press::Language(tag) => return Effect::Prefs(Prefs { language: tag, ..cx.prefs.clone() }),
            Press::AlbumArt(look) => return Effect::Prefs(Prefs { art: Some(look), ..cx.prefs.clone() }),
            Press::Bolder(on) => return Effect::Prefs(Prefs { bold: on, ..cx.prefs.clone() }),
            Press::Solid(on) => return Effect::Prefs(Prefs { solid: on, ..cx.prefs.clone() }),
            Press::Captioned(on) => return Effect::Prefs(Prefs { captions: on, ..cx.prefs.clone() }),
            Press::Described(on) => return Effect::Prefs(Prefs { described: on, ..cx.prefs.clone() }),
            Press::OwnGames(on) => return Effect::Prefs(Prefs { own_games: on, ..cx.prefs.clone() }),
            Press::LookFor(whose) => (self.look_for, self.trying) = (whose, None),
            Press::LookOn(device) => (self.look_on, self.trying) = (Some(device), None),
            Press::Look(look) => {
                let choice = Appearance::choose_look(self.look_scope(cx), &look);
                return self.try_on(choice, cx);
            }
            Press::Theme(theme) => {
                let scope = self.look_scope(cx);
                let Some(there) = &self.appearance else { return Effect::None };
                let choice = match &self.trying {
                    Some(trying) => LookChoice { theme, ..trying.trial.choice.clone() },
                    None => there.choose_theme(scope, cx.look, theme),
                };
                return self.try_on(choice, cx);
            }
            Press::WearLook => {
                let Some(trying) = &self.trying else { return Effect::None };
                return self.run(Op::ChooseLook(trying.trial.choice.clone()));
            }
            Press::LeaveLook => self.trying = None,
            Press::FirstLook(look) => {
                if let Some(first) = &mut self.first {
                    first.pick_look(look);
                }
            }
            Press::FirstTheme(theme) => {
                if let Some(first) = &mut self.first {
                    first.pick_theme(theme);
                }
            }
            Press::FirstNext => {
                _ = self.go(Page::FirstTheme);
                return self.next_drawing();
            }
            Press::FirstUse => {
                let Some(first) = &self.first else { return Effect::None };
                return self.run(Op::ChooseLook(first.picked()));
            }
            Press::ResetLook => return self.run(Op::ResetLook(self.look_scope(cx))),
            Press::Speed(speed) => return Effect::Habits(Habits { speed, ..cx.habits.clone() }),
            Press::StepBack(back) => return Effect::Habits(Habits { back, ..cx.habits.clone() }),
            Press::StepOn(forward) => return Effect::Habits(Habits { forward, ..cx.habits.clone() }),
            Press::Subtitles(subtitles) => return Effect::Habits(Habits { subtitles, ..cx.habits.clone() }),
            Press::Sound(audio) => return Effect::Habits(Habits { audio, ..cx.habits.clone() }),
            Press::PairingPin(on) => {
                return self.household_change(SettingsChange { pairing_pin: Some(on), ..SettingsChange::default() });
            }
            Press::AdultsManage(on) => {
                return self
                    .household_change(SettingsChange { adults_manage_kids: Some(on), ..SettingsChange::default() });
            }
            Press::SignInScreen(screen) => {
                return self
                    .household_change(SettingsChange { sign_in_screen: Some(screen), ..SettingsChange::default() });
            }
            Press::ProfilesAway(on) => {
                return self.household_change(SettingsChange { profiles_away: Some(on), ..SettingsChange::default() });
            }
            Press::SetPin => {
                let pin = self.text_of(Field::Pin);
                if !(4..=12).contains(&pin.len()) {
                    return self.say("A PIN is four to twelve digits.", true);
                }
                self.texts.remove(&Field::Pin);
                return self.household_change(SettingsChange {
                    parents_pin: Some(Secret::new(pin)),
                    ..SettingsChange::default()
                });
            }
            Press::RemovePin => {
                return self.household_change(SettingsChange {
                    parents_pin: Some(Secret::new("")),
                    ..SettingsChange::default()
                });
            }
            Press::AskSystem => {
                let Some(draft) = &self.naming.draft else { return Effect::None };
                // It starts at the colour of the first chosen letter, where that is a fixed one.
                let at = self.naming.picked.iter().next().copied().unwrap_or(0);
                let now = draft.looks.get(at).and_then(|look| match &look.hue {
                    Hue::Fixed(hex) => crate::screens::colour_of(hex),
                    _ => None,
                });
                let [red, green, blue, _] = now.map_or([128, 128, 128, 255], |now| now.0);
                return Effect::Choose(style::File::NameColour([red, green, blue]));
            }
            naming => self.name_press(naming),
        }
        Effect::None
    }

    fn name_press(&mut self, press: Press) {
        let Some(draft) = &mut self.naming.draft else { return };
        let everyone: BTreeSet<usize> = (0..draft.length()).collect();
        // With no letters chosen, a colour is for the whole name.
        let chosen = |picked: &BTreeSet<usize>| if picked.is_empty() { everyone.clone() } else { picked.clone() };
        match press {
            Press::Letter(at) => {
                if !self.naming.picked.remove(&at) && at < draft.length() {
                    self.naming.picked.insert(at);
                }
            }
            Press::SelectAll => self.naming.picked = everyone.clone(),
            Press::SelectNone => self.naming.picked.clear(),
            Press::SelectWord => {
                let near = self.naming.picked.iter().next().copied().unwrap_or(0);
                self.naming.picked = brand::words(&draft.name)
                    .into_iter()
                    .find(|&(from, to)| (from..to).contains(&near))
                    .map_or_else(BTreeSet::new, |(from, to)| (from..to).collect());
            }
            Press::Paint(hue) => draft.paint(&chosen(&self.naming.picked), &hue),
            Press::UseHex => match brand::normal_hex(&self.texts.get(&Field::Hex).cloned().unwrap_or_default()) {
                Some(hex) => {
                    draft.paint(&chosen(&self.naming.picked), &Hue::Fixed(hex));
                    self.texts.remove(&Field::Hex);
                }
                None => {
                    self.note = Some(Note {
                        words: "A color is # and six letters or numbers, such as #3a7bd5.".into(),
                        bad: true,
                    });
                }
            },
            Press::Direction(angle) => self.naming.angle = angle,
            Press::Gradient(at) => {
                if let Some((_, stops)) = GRADIENTS.get(at) {
                    self.naming.stops = stops.iter().map(|stop| (*stop).to_owned()).collect();
                    let hue = Hue::Gradient { stops: self.naming.stops.clone(), angle: self.naming.angle };
                    draft.paint(&chosen(&self.naming.picked), &hue);
                }
            }
            Press::EditStops => {
                self.naming.editing_stops = !self.naming.editing_stops;
                // It starts from the gradient of the first chosen letter, where that has one.
                let at = self.naming.picked.iter().next().copied().unwrap_or(0);
                if self.naming.editing_stops
                    && let Some(Hue::Gradient { stops, angle }) = draft.looks.get(at).map(|look| &look.hue)
                    && (brand::LEAST_STOPS..=brand::MOST_STOPS).contains(&stops.len())
                {
                    (self.naming.stops, self.naming.angle) = (stops.clone(), *angle);
                }
            }
            Press::AddStop => {
                if self.naming.stops.len() < brand::MOST_STOPS {
                    self.naming.stops.push("#ffd84a".to_owned());
                }
            }
            Press::RemoveStop(at) => {
                if self.naming.stops.len() > brand::LEAST_STOPS && at < self.naming.stops.len() {
                    self.naming.stops.remove(at);
                }
            }
            Press::UseStops => {
                let stops: Option<Vec<String>> = self.naming.stops.iter().map(|stop| brand::normal_hex(stop)).collect();
                match stops {
                    Some(stops) => {
                        self.naming.stops = stops.clone();
                        let hue = Hue::Gradient { stops, angle: self.naming.angle };
                        draft.paint(&chosen(&self.naming.picked), &hue);
                    }
                    None => {
                        self.note = Some(Note {
                            words: "A color is # and six letters or numbers, such as #3a7bd5.".into(),
                            bad: true,
                        });
                    }
                }
            }
            Press::Bold(on) => draft.embolden(&chosen(&self.naming.picked), on),
            Press::Colouring(Quick::Auto) => draft.set_auto(),
            Press::Colouring(Quick::One) => draft.set_one(),
            Press::Colouring(Quick::Hand) => draft.quick = Quick::Hand,
            Press::Preset(Preset::TwoTone) => draft.preset_two_tone(),
            Press::Preset(Preset::Accent) => draft.preset_accent(),
            Press::Preset(Preset::Rainbow) => draft.preset_rainbow(),
            Press::Badge(icon) => {
                self.naming.wants_picture = icon == Icon::Picture;
                let letters = matches!(draft.mark.kind, NameMarkKind::Initials | NameMarkKind::Text);
                match icon {
                    Icon::Logo => draft.mark = brand::Mark { kind: NameMarkKind::Letter, text: String::new() },
                    Icon::Letters if letters => {}
                    Icon::Letters => draft.mark = brand::Mark { kind: NameMarkKind::Initials, text: String::new() },
                    Icon::Picture => draft.mark = brand::Mark { kind: NameMarkKind::Image, text: String::new() },
                }
            }
            _ => {}
        }
    }

    fn say(&mut self, words: &str, bad: bool) -> Effect {
        self.note = Some(Note { words: words.into(), bad });
        Effect::None
    }

    /// Tries a look and theme on: the page shows them on a made-up Home, and nothing is chosen.
    fn try_on(&mut self, choice: LookChoice, cx: &Context<'_>) -> Effect {
        let Some(there) = &self.appearance else { return Effect::None };
        // What is worn already needs no trying.
        let scope = self.look_scope(cx);
        let worn = there.look(scope, cx.look) == choice.look
            && looks::kept(&there.list, scope).and_then(|kept| kept.theme.as_ref()) == choice.theme.as_ref();
        if worn {
            self.trying = None;
            return Effect::None;
        }
        let trial = there.trial(choice, cx.form);
        self.trying = Some(Trying { trial: trial.clone(), sample: None, drawn: None });
        self.run(Op::Sample(trial))
    }

    /// Does what came of something on the pages of the libraries.
    fn shelved(&mut self, turn: crate::libraries::Turn) -> Effect {
        use crate::libraries::Turn as Shelved;
        match turn {
            Shelved::None => Effect::None,
            Shelved::Ask(ask) => self.run(Op::Library(ask)),
            Shelved::Adding => {
                if self.page == Page::AddLibrary {
                    (self.note, self.scrolled, self.fresh) = (None, None, true);
                    Effect::None
                } else {
                    // Which libraries there are decides whether folders may go into one of them.
                    let effect = self.go(Page::AddLibrary);
                    match effect {
                        Effect::None => self.run(Op::Library(crate::libraries::Ask::List)),
                        other => other,
                    }
                }
            }
            Shelved::Say(words) => self.say(words, true),
            Shelved::Manage => Effect::Route("/settings/libraries".into()),
            Shelved::View(id) => Effect::Route(format!("/library/{id}")),
            Shelved::Back => {
                if self.page == Page::AddLibrary {
                    self.page = self.trail.pop().unwrap_or(Page::Libraries);
                    (self.note, self.scrolled, self.fresh) = (None, None, true);
                }
                match self.page {
                    Page::Libraries => self.run(Op::Library(crate::libraries::Ask::List)),
                    _ => Effect::None,
                }
            }
        }
    }

    /// Does what came of something on a page about people.
    fn turn(&mut self, turn: Turn) -> Effect {
        match turn {
            Turn::None => Effect::None,
            Turn::Ask(ask) => self.run(Op::People(ask)),
            Turn::Go(page) => self.go(Page::People(page)),
            Turn::Back(words) => {
                self.back();
                self.say(&words, false)
            }
            Turn::Say(words, bad) => self.say(&words, bad),
            Turn::Switch => Effect::SwitchProfile,
            Turn::Leave => Effect::Leave,
            Turn::Left => Effect::Left(self.leaving.take().unwrap_or(Then::Out)),
        }
    }

    /// The same, for the pages about how the app looks.
    fn styled(&mut self, turn: style::Turn) -> Effect {
        match turn {
            style::Turn::None => Effect::None,
            style::Turn::Ask(ask) => self.run(Op::Style(ask)),
            style::Turn::Go(page) => self.go(Page::Style(page)),
            style::Turn::Back(words) => {
                self.back();
                self.say(&words, false)
            }
            style::Turn::Say(words, bad) => self.say(&words, bad),
            style::Turn::Copy(words) => Effect::Copy(words),
            style::Turn::Choose(file) => Effect::Choose(file),
        }
    }

    /// The file that was asked for came, or why it can't be used.
    pub fn chosen(&mut self, file: style::File, chosen: Result<style::Chosen, String>) -> Effect {
        // A colour for the name goes on the letters that are chosen, or on all of them.
        if let (style::File::NameColour(_), Ok((colour, ..))) = (file, &chosen) {
            if let Some(draft) = &mut self.naming.draft {
                let mut picked = self.naming.picked.clone();
                if picked.is_empty() {
                    picked = (0..draft.length()).collect();
                }
                draft.paint(&picked, &Hue::Fixed(colour.clone()));
            }
            return Effect::None;
        }
        let turn = self.style.chosen(file, chosen);
        self.styled(turn)
    }

    /// The profile is kept on this device: the page that takes the parents' PIN to leave it, and go on to `then`.
    pub fn ask_pin(&mut self, then: Then) {
        self.leaving = Some(then);
        if self.page != Page::People(people::Page::LeaveByPin) {
            _ = self.go(Page::People(people::Page::LeaveByPin));
        }
    }

    /// Something the app did for a page, or couldn't.
    pub fn told(&mut self, words: &str, bad: bool) {
        self.say(words, bad);
    }

    /// Modules may have changed: their rows are asked for again.
    pub fn ask_module_menus(&mut self) -> Effect {
        self.run(Op::Modules)
    }

    fn run(&mut self, op: Op) -> Effect {
        self.busy += 1;
        Effect::Run(op)
    }

    fn change_password(&mut self) -> Effect {
        let (current, new, again) = (
            self.text_of(Field::CurrentPassword),
            self.text_of(Field::NewPassword),
            self.text_of(Field::RepeatPassword),
        );
        if current.is_empty() {
            return self.say("Type the password you have now.", true);
        }
        if new.chars().count() < LEAST_PASSWORD {
            return self.say(&format!("A new password needs at least {LEAST_PASSWORD} characters."), true);
        }
        if new != again {
            return self.say("The two new passwords are different.", true);
        }
        self.run(Op::ChangePassword { current: Secret::new(current), new: Secret::new(new) })
    }

    fn save_port(&mut self) -> Effect {
        let port = self.text_of(Field::Port);
        match port.parse::<i32>() {
            Ok(port) if (1..=65535).contains(&port) => self.run(Op::ChangePort(port)),
            _ => self.say("A port is a number from 1 to 65535.", true),
        }
    }

    fn restart(&mut self) -> Effect {
        let Some(network) = &self.networking.network else { return Effect::None };
        self.networking.asked = false;
        self.networking.restarting = true;
        Effect::Restart { port: network.next_port }
    }

    fn save_name(&mut self) -> Effect {
        let Some(draft) = &self.naming.draft else { return Effect::None };
        if let Some(problem) = draft.problem() {
            return self.say(&problem, true);
        }
        let change = draft.change();
        self.run(Op::SaveSettings(Box::new(change)))
    }

    fn household_change(&mut self, change: SettingsChange) -> Effect {
        self.run(Op::SaveSettings(Box::new(change)))
    }

    fn confirm_go(&mut self) -> Effect {
        let (password, code) = (self.text_of(Field::ConfirmPassword), self.text_of(Field::ConfirmCode));
        let Some((then, needs_code)) =
            self.confirming.as_ref().map(|confirming| (confirming.then.clone(), confirming.needs_code))
        else {
            return Effect::None;
        };
        if password.is_empty() {
            return self.say("Type your password.", true);
        }
        if needs_code && code.is_empty() {
            return self.say("Type a code from your authenticator app, or a recovery code.", true);
        }
        self.busy += 1;
        Effect::Confirm { password, code, then }
    }

    /// Return in a line: what it ends, or the next line.
    pub fn enter(&mut self, field: Field, cx: &Context<'_>) -> Effect {
        match field {
            Field::RepeatPassword => self.press(Press::ChangePassword, cx),
            Field::TwoCode if self.two == Two::Renewing => self.press(Press::TwoRenewGo, cx),
            Field::TwoCode => self.press(Press::TwoTurnOn, cx),
            Field::TwoPassword => Effect::Next,
            Field::ConfirmPassword | Field::ConfirmCode => self.press(Press::ConfirmGo, cx),
            Field::Port => self.press(Press::SavePort, cx),
            Field::Hex => self.press(Press::UseHex, cx),
            Field::Stop(_) => self.press(Press::UseStops, cx),
            Field::Pin => self.press(Press::SetPin, cx),
            Field::CurrentPassword | Field::NewPassword | Field::ServerName | Field::MarkText => Effect::Next,
            // These lines are on the party's own screen, which hears of them itself.
            Field::PartyCode
            | Field::PartyName
            | Field::RemoteText
            | Field::AwayPassword
            | Field::AwaySecond
            | Field::AwayCode
            | Field::Invite(_)
            | Field::Find => {
                Effect::Next
            }
            Field::LibraryPath => self.press(Press::Library(crate::libraries::Do::Typed), cx),
            Field::LibraryName => self.press(Press::Library(crate::libraries::Do::Make), cx),
            Field::People(line) => {
                let Page::People(page) = self.page else { return Effect::Next };
                match self.people.enter_line(page, line) {
                    Some(turn) => self.turn(turn),
                    None => Effect::Next,
                }
            }
            Field::Style(line) => {
                let Page::Style(page) = self.page else { return Effect::Next };
                let turn = self.style.enter_line(page, line);
                self.styled(turn)
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ what came back

    /// The server answered something asked for.
    pub fn settled(&mut self, settled: Settled) -> Effect {
        match settled {
            Settled::Op(op, result) => {
                // The drawings of the first time come by themselves: nothing waits for them.
                if self.first.is_none() || !matches!(op, Op::Sample(_)) {
                    self.busy = self.busy.saturating_sub(1);
                }
                self.answered(op, result)
            }
            Settled::Confirmed(then, result) => {
                self.busy = self.busy.saturating_sub(1);
                match result {
                    Ok(()) => {
                        // It's confirmed, and what was wanted is tried again where it was asked.
                        self.texts.remove(&Field::ConfirmPassword);
                        self.texts.remove(&Field::ConfirmCode);
                        let back = self.confirming.take().map(|confirming| confirming.back);
                        if let Some(back) = back {
                            self.trail.pop();
                            self.page = back;
                        }
                        self.busy += 1;
                        Effect::Run(then)
                    }
                    Err(why) => {
                        if why.code_needed
                            && let Some(confirming) = &mut self.confirming
                        {
                            confirming.needs_code = true;
                        }
                        self.say(&why.words, true)
                    }
                }
            }
            Settled::Back(result) => {
                self.networking.restarting = false;
                match result {
                    Ok(()) => {
                        self.busy += 1;
                        self.note = Some(Note { words: "The server is back.".into(), bad: false });
                        Effect::Run(Op::Network)
                    }
                    Err(words) => self.say(&words, true),
                }
            }
        }
    }

    fn answered(&mut self, op: Op, result: Result<Answer, Refused>) -> Effect {
        if let Some(first) = &mut self.first {
            match (&op, &result) {
                (Op::Sample(trial), _) => {
                    let sample = match result {
                        Ok(Answer::Sample(sample)) => Some(sample),
                        _ => None,
                    };
                    first.came(trial.choice.clone(), sample);
                    return self.next_drawing();
                }
                (Op::ChooseLook(_), Ok(_)) => return Effect::Leave,
                _ => {}
            }
        }
        // The last of what the first page waits for: what the account may do, or no account at all.
        let last = matches!(op, Op::People(people::Ask::Mine)) && self.account.is_some();
        if self.gathering && (last || matches!(op, Op::Me) && result.is_err()) {
            self.gathering = false;
            // Focus goes to the rows now that there are some.
            self.fresh |= self.page == Page::Home;
        }
        let answer = match result {
            Ok(answer) => answer,
            Err(Refused::Confirm) => {
                let needs_code = self.account.as_ref().is_some_and(|account| account.two_factor)
                    || matches!(&self.two, Two::Status(state) if state.on);
                self.confirming = Some(Confirming { then: op, needs_code, back: self.page });
                self.trail.push(self.page);
                self.page = Page::Confirm;
                self.texts.clear();
                self.scrolled = None;
                self.fresh = true;
                return Effect::None;
            }
            Err(Refused::Words(words)) => {
                // What was being waited for isn't any more.
                if let Op::People(ask) = &op {
                    let turn = self.people.refused(ask, &words);
                    return self.turn(turn);
                }
                if matches!(op, Op::Library(crate::libraries::Ask::List)) {
                    self.shelves.list_failed();
                }
                if matches!(op, Op::NoteChoices) {
                    self.told_of = Some(None);
                }
                if matches!(op, Op::Notes(notes::Ask::List)) {
                    self.news.list = Some(notes::List::default());
                }
                // Neither is left there for somebody else to send again.
                if matches!(op, Op::NewCodes { .. }) {
                    self.texts.remove(&Field::TwoPassword);
                    self.texts.remove(&Field::TwoCode);
                }
                if matches!(op, Op::TwoFactor) {
                    self.two = Two::Status(TwoFactor { on: false, recovery_left: 0, available: false });
                }
                return self.say(&words, true);
            }
        };
        match (op, answer) {
            (Op::Me, Answer::Me(account)) => {
                self.people.me = Some(account.clone());
                self.account = Some(account);
                // What the modules have here, then what the account may do.
                return self.run(Op::Modules);
            }
            (Op::Modules, Answer::Modules(modules)) => {
                self.modules = modules;
                return self.run(Op::People(people::Ask::Mine));
            }
            (Op::People(ask), Answer::People(told)) => {
                let turn = self.people.told(ask, told);
                return self.turn(turn);
            }
            (Op::Library(_), Answer::Library(told)) => {
                self.fresh |= !matches!(told, crate::libraries::Told::List(_));
                self.scrolled = None;
                self.shelves.told(told);
            }
            (Op::Style(ask), Answer::Style(told)) => {
                let turn = self.style.told(ask, told);
                return self.styled(turn);
            }
            (Op::TwoFactor, Answer::TwoFactor(state)) => {
                if let Some(account) = &mut self.account {
                    account.two_factor = state.on;
                }
                self.two = Two::Status(state);
            }
            (Op::NoteChoices, Answer::NoteChoices(choices)) => {
                self.told_of = Some(choices);
                return self.run(Op::Notes(notes::Ask::List));
            }
            (Op::NoteMore | Op::PutNotes(..), Answer::NoteMore(more)) => self.more = more,
            (Op::Notes(ask), Answer::Notes(list)) => {
                self.news.removing &= !list.notifications.is_empty() && ask != notes::Ask::Clear;
                (self.news.list, self.news.clears) = (Some(list), false);
                if ask == notes::Ask::List && self.more.is_none() {
                    return self.run(Op::NoteMore);
                }
            }
            (Op::SetNoteChoices(choices), Answer::Done) => self.told_of = Some(Some(choices)),
            (Op::SignOutEverywhere, Answer::Done) => return Effect::SignedOutEverywhere,
            (Op::StartTwoFactor, Answer::Setup(setup)) => {
                self.texts.clear();
                self.two = Two::Setup(setup);
            }
            (Op::TurnOnTwoFactor(_), Answer::Codes(codes)) => {
                self.texts.clear();
                if let Some(account) = &mut self.account {
                    account.two_factor = true;
                }
                self.two = Two::Saved(codes.codes);
            }
            (Op::NewCodes { .. }, Answer::Codes(codes)) => {
                self.texts.clear();
                self.two = Two::Saved(codes.codes);
            }
            (Op::TurnOffTwoFactor, Answer::Done) => {
                if let Some(account) = &mut self.account {
                    account.two_factor = false;
                }
                self.two = Two::Status(TwoFactor { on: false, recovery_left: 0, available: true });
                return self.say("Two-step sign-in is off.", false);
            }
            (Op::ChangePassword { .. }, Answer::Done) => {
                self.texts.clear();
                return self.say("Your password is changed. Every other device was signed out.", false);
            }
            (Op::Settings, Answer::Settings(settings)) => match self.page {
                Page::Name => {
                    self.naming.draft = Some(Draft::from_settings(&settings));
                    self.naming.base = Some(*settings);
                }
                _ => self.household = Some(*settings),
            },
            (Op::SaveSettings(_), Answer::Settings(settings)) => {
                if self.page == Page::Name {
                    self.naming.draft = Some(Draft::from_settings(&settings));
                    self.naming.picked.clear();
                    self.naming.base = Some(*settings);
                    return self.say("Saved. Every screen shows it now.", false);
                }
                self.household = Some(*settings);
                return self.say("Saved.", false);
            }
            (Op::Network, Answer::Network(network)) => self.networking.network = Some(network),
            (Op::Preferences | Op::ChangePreferences(_), Answer::Preferences(kept)) => {
                self.preferences = kept.map(|kept| *kept);
            }
            (Op::Looks, Answer::Looks(there)) => self.appearance = Some(*there),
            (Op::Sample(trial), Answer::Sample(sample)) => {
                // One that is no longer tried on came too late.
                if let Some(trying) = self.trying.as_mut().filter(|trying| trying.trial.choice == trial.choice) {
                    (trying.sample, trying.drawn) = (Some(sample), None);
                }
            }
            // What is chosen now is the server's to say.
            (Op::ChooseLook(_) | Op::ResetLook(_), Answer::Done) => {
                self.trying = None;
                self.note = Some(Note { words: "Saved.".into(), bad: false });
                self.busy += 1;
                return Effect::Run(Op::Looks);
            }
            (Op::ChangePort(_), Answer::Network(network)) => {
                self.texts.remove(&Field::Port);
                let words = format!("Saved. The server uses port {} after it starts again.", network.next_port);
                self.networking.network = Some(network);
                return self.say(&words, false);
            }
            _ => {}
        }
        Effect::None
    }

    /// Tells the page the colours of the surfaces the name sits on, for its check of what can be read.
    pub fn set_surfaces(&mut self, surfaces: Vec<(&'static str, [u8; 3])>) {
        self.surfaces_of = surfaces;
    }
}

/// What a page has to press or type into, in order.
/// Ways to hand the setup's link over without a camera. A television has no authenticator app to open.
fn two_links() -> Vec<Chip> {
    let mut chips = vec![Chip::new("Copy the setup link", Press::TwoLink(false))];
    if crate::notes::system::THERE {
        chips.push(Chip::new("Open in an authenticator app", Press::TwoLink(true)));
    }
    chips
}

pub fn acts_of(items: &[Item]) -> Vec<Act> {
    let mut out = Vec::new();
    for item in items {
        match item {
            Item::Row { press, .. }
            | Item::Switch { press, .. }
            | Item::Person { press, .. }
            | Item::Slider { press, .. } => out.push(Act::Press(press.clone())),
            Item::Chips(chips) | Item::Choice { chips, .. } => {
                out.extend(chips.iter().map(|chip| Act::Press(chip.press.clone())));
            }
            Item::Tile(tile) => out.extend(tile.press.clone().map(Act::Press)),
            Item::Cards(cards) => out.extend(cards.iter().map(|card| Act::Press(card.press.clone()))),
            Item::Letters(letters) => out.extend(letters.iter().map(|letter| Act::Press(Press::Letter(letter.at)))),
            Item::Map(slots) => {
                out.extend(slots.iter().flat_map(|slot| &slot.chips).map(|chip| Act::Press(chip.press.clone())));
            }
            Item::Field { field, .. } => out.push(Act::Field(*field)),
            _ => {}
        }
    }
    out
}

pub(crate) fn device_summary(cx: &Context<'_>) -> String {
    let opens = cx
        .prefs
        .opens_on
        .as_deref()
        .and_then(|route| cx.destinations.iter().find(|(there, _)| there == route))
        .map_or("Home", |(_, name)| name.as_str());
    format!("Opens on {opens}")
}

pub(crate) fn playing_summary(habits: &Habits) -> String {
    format!("{}, back {:.0} s, on {:.0} s", speed_words(habits.speed), habits.back, habits.forward)
}

/// A button for each language that is offered, and for the one chosen before when it isn't among them.
fn language_chips(now: Option<&str>, make: fn(String) -> Press) -> Vec<Chip> {
    let mut tags: Vec<String> = LANGUAGES.iter().map(|tag| (*tag).to_owned()).collect();
    if let Some(tag) = now.filter(|tag| !tags.iter().any(|known| crate::languages::same(known, tag))) {
        tags.push(tag.to_owned());
    }
    tags.into_iter()
        .map(|tag| {
            let words = crate::languages::name(&tag).map_or_else(|| tag.clone(), str::to_owned);
            let chosen = now.is_some_and(|now| crate::languages::same(now, &tag));
            Chip::new(words, make(tag)).chosen(chosen)
        })
        .collect()
}

/// A speed as it's told: 1.5×.
pub fn speed_words(speed: f64) -> String {
    let words = format!("{speed:.2}");
    format!("{}×", words.trim_end_matches('0').trim_end_matches('.'))
}

fn about_page(cx: &Context<'_>) -> Vec<Item> {
    let mut items = vec![
        Item::Text(format!("WittyMediaClient {}", cx.version), Tone::Quiet),
        Item::Text(format!("Signed in to {} at {}.", cx.server_name, cx.address), Tone::Quiet),
    ];
    if let Some(fingerprint) = cx.fingerprint {
        items.push(Item::Text("The server's fingerprint, to compare with the one it shows:".into(), Tone::Quiet));
        items.push(Item::Mono(vec![fingerprint.to_owned()]));
    }
    items.push(Item::Heading("Licenses".into()));
    // Only the notice's own part: the rest of the file is for the other apps, and this one's list is the credits.
    let own = NOTICE.split("Third-party components").next().unwrap_or(NOTICE);
    items.extend(
        own.split("\n\n")
            .map(str::trim)
            .filter(|paragraph| !paragraph.is_empty())
            .enumerate()
            // After the name and its two lines, the file's line ends are only its own width: the screen wraps.
            .map(|(at, paragraph)| {
                let words = if at == 0 { paragraph.to_owned() } else { paragraph.replace('\n', " ") };
                Item::Text(words, Tone::Quiet)
            }),
    );
    items.push(Item::Row {
        label: "Open-source credits".into(),
        value: "Every library this app is built from, and its license".into(),
        press: Press::Credits,
    });
    items
}

/// A secret for an authenticator app, in groups of four so it can be typed.
pub fn groups_of_four(secret: &str) -> String {
    secret.as_bytes().chunks(4).map(|chunk| String::from_utf8_lossy(chunk).into_owned()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod stop_tests {
    use super::*;

    #[test]
    fn a_gradient_of_ones_own_has_from_two_to_four_colors() {
        let mut view = View::sample(Page::Name);
        let looks = vec![brand::Look::PLAIN; 4];
        let mark = brand::Mark::default();
        view.naming.draft = Some(Draft { name: "Home".into(), looks, quick: Quick::Hand, mark });
        for _ in 0..5 {
            view.name_press(Press::AddStop);
        }
        assert_eq!(view.naming.stops.len(), brand::MOST_STOPS);
        for _ in 0..5 {
            view.name_press(Press::RemoveStop(0));
        }
        assert_eq!(view.naming.stops.len(), brand::LEAST_STOPS);
        view.type_into(Field::Stop(0), "");
        view.name_press(Press::UseStops);
        let look = &view.naming.draft.as_ref().unwrap().looks[0];
        assert!(matches!(&look.hue, Hue::Gradient { stops, .. } if stops.len() == 2));
    }
}

#[cfg(test)]
mod pull_tests {
    use super::*;

    #[test]
    fn the_first_page_has_no_rows_until_what_decides_them_is_in_or_cannot_be_had() {
        let account: Account = serde_json::from_value(serde_json::json!({
            "id": "1", "name": "sam", "role": "admin", "hasPassword": true, "twoFactor": false,
            "showUsername": false, "createdAt": "2030-01-01T00:00:00Z",
        }))
        .unwrap();
        let (mut view, op) = View::open(true);
        view.settled(Settled::Op(op, Ok(Answer::Me(account))));
        view.settled(Settled::Op(Op::Modules, Ok(Answer::Modules(Vec::new()))));
        assert!(view.gathering);
        view.settled(Settled::Op(Op::People(people::Ask::Mine), Err(Refused::Words("No answer.".into()))));
        assert!(!view.gathering);
        let (mut view, op) = View::open(true);
        view.settled(Settled::Op(op, Err(Refused::Words("No answer.".into()))));
        assert!(!view.gathering);
    }

    #[test]
    fn a_report_is_asked_for_again_by_a_pull_but_not_while_it_is_on_its_way() {
        let mut view = View::sample(Page::Home);
        assert!(matches!(view.pulled(), Effect::Run(Op::Me)));
        assert!(!view.pulls(), "one asking at a time");
        let mut view = View::sample(Page::Password);
        assert!(matches!(view.pulled(), Effect::None));
    }
}
