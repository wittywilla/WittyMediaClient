use crate::api::PlayAsk;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::engine::{Engine, Kind, State, Status};
use witty_client_api::Secret;
use witty_client_api::types::{
    FolderListing, FormFactor, NextUp, Pairing, PersonalFor, Playback, Profile, Queue, QueueAdvance, QueueDirection,
    QueueCurrent, QueueEntry, QueueSummary, Track,
};
use witty_page::{Chrome, CornerEnd, Page, Space, app_theme, parse_menu};
use witty_paint::{Handles, Typefaces, Views};
use witty_paint::{Pictures, Pixmap, Text, Video};
use witty_scene::{Action, Direction, Fill, NodeId, Paint, Rect, Scene, TextMeasure, TextStyle, Theme};
use witty_screens::scene::Theme as PageTheme;
use witty_screens::{Document, Menu, Personal, SectionItems, ServerName};
use witty_shell::{App, Ask, Event, RawWindowHandle, Viewport, Waker};
use witty_visualizer::Pack;
use witty_visualizer::core::settings::Settings;

use crate::prefs::Prefs;
use crate::settings::{Settled, View as Preferences};
use crate::visualizer::{self, Show};

mod airplaying;
mod artist_hint;
mod headset;
mod cast;
mod credits;
mod pref;

use crate::address::{self, host_of};
use crate::api::{Api, Left, Loaded, Refused, SignIn, Switch, Window};
use crate::artwork::{Artwork, decode, decode_reflection};
use crate::command::{Answer, Pending, Step, Tone};
use crate::corner::{self, CornerView, ViewHost};
use crate::customise::{Customise, Density, Size};
use crate::discover::{self, Browser, Rules};
use crate::downloads::screen as dscreen;
use crate::downloads::{self, Downloads, Offer, Spec, Who};
use crate::events::{Events, Heard};
use crate::frame;
use crate::habits::{self, Habits, Subtitles};
use crate::here::Here;
use crate::keep::{self, Kept};
use crate::modform::{Change, Do, Form, Pick};
use crate::party::wire::Command as PartyCommand;
use crate::queue::{self, Edit};
use crate::router;
use crate::screens::{
    self, Secrecy, BAR_COLLAPSE, BAR_CONTINUE, BAR_DISMISS, BAR_EXPAND, BAR_NEXT, BAR_OPEN, BAR_PLAY_PAUSE,
    BAR_PREVIOUS, BAR_STOP, CANCEL, CHANGE_SERVER, CHOOSE,
    CLOSE, CODE, CONNECT, CUSTOMISE, DONE, DOWN, ENTER, EntryButton, FOR_EVERYONE, FOR_ME, FORWARD,
    FOUND, Field, HIDE, NEXT, NEXT_CANCEL, NEXT_NOW, OTHER, PAIR, PIN, PLAY_PAUSE, PREVIOUS, PROFILE, Playing,
    MORE_OF, REMOVE_OLD, REPEAT, RESET, RETRY, REWIND, Row, SAVED, SAVED_FIRST, SEEK, SEEK_PARTS, SETTINGS, SHEET,
    SHUFFLE, SIGN_OUT, SIZES, Tab, UNDO, UP, UP_NEXT, VERIFY,
};
use crate::screens::face::{At, Face};
use crate::servers::{self, Book, Saved};
use crate::tracks::{self, Choice};
use crate::typefaces;
use crate::video::shortcuts::Command;
use crate::video::{self, Session};
use crate::work::Work;

mod away;
mod connecting;
mod corner_move;
pub mod covers;
mod diagnosing;
mod disc;
mod doing;
mod dressing;
mod filtering;
mod games;
pub use games::GameNow;
mod keeping;
mod arranging;
mod listening;
mod language;
mod livetv;
mod modules;
mod homing;
mod gallery;
mod gameworld;
mod party;
mod paging;
mod photos;
mod readers;
mod playing;
mod access;
mod adding;
mod around;
mod saver;
mod searching;
mod shortcuts;
use shortcuts::{KEYS_TITLE, back_of};
mod sharing;
mod streams;
mod reach;
mod remote;
pub(crate) mod sure;
mod system;
pub mod television;
mod noting;
#[path = "outside.rs"]
pub(crate) mod outside;
pub(crate) use connecting::{Outcome, verify};
pub(crate) mod leaving;
mod tabs;
mod timing;
mod title_art;
mod titlebar;
mod viewing;
mod visualizing;
mod worlds;

/// The place a corner's view is drawn in.
pub const CORNER_VIEW: &str = "frame/corner/view";
const ADDRESS: &str = "address";
const NAME: &str = "name";
/// Where this app keeps its own device settings among the modules'.
const HERE: &str = "witty-client";
/// How long after leaving a film the app, started again, goes back to it.
const BACK_TO_IT: u64 = 12 * 60 * 60 * 1000;
const PASSWORD: &str = "password";
/// The player's clock, and its controls going away.
const TICK: Duration = Duration::from_secs(1);
/// The same on every client: see "Rules every client shares" in the server's CLIENT-API.md.
const SAVE_EVERY: Duration = Duration::from_secs(10);
const SAVE_NOT_BEFORE: f64 = 5.0;
/// The speeds the sheet offers, as far as [`fastest`] lets it.
const SPEEDS: [f64; 15] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0];
/// The fastest a title may be watched: what the server allows, held to what the engine can do.
fn fastest(percent: Option<i32>) -> f64 {
    let engine = witty_player::SPEEDS.1;
    percent.filter(|percent| *percent >= 100).map_or(engine, |percent| (f64::from(percent) / 100.0).min(engine))
}

fn speeds(fastest: f64) -> impl Iterator<Item = f64> {
    SPEEDS.into_iter().take_while(move |speed| *speed <= fastest + 0.01)
}
/// How long to leave a page that is changing when it couldn't be had, at the least.
const RETRY_PAGE: Duration = Duration::from_secs(15);
/// How many pages stay in memory. Older ones are only remembered, and asked for again when Back reaches them.
const KEPT: usize = 8;
/// The command a page has for arranging it, which only this app can do.
pub(crate) const CUSTOMISE_OP: &str = "customise";
/// How long what a command said stays over the page.
const TOAST: Duration = Duration::from_secs(5);
use worlds::SETTLE;

/// How many places Back remembers.
const TRAIL: usize = 32;
/// How often a paused title in the bar is looked at: it asks for nothing, so hardly ever.
const QUIET: Duration = Duration::from_secs(30);

enum Done {
    /// A file from beside an album, written for the device to open.
    HandOver(Result<std::path::PathBuf, String>),
    /// A playback made for the system's player, and the second to go on from.
    Airing(Result<Playback, String>, f64),
    /// The profile's content filters were read again, or changed.
    Filters(Result<(), String>),
    /// The server was asked what the title of a copy marks.
    Learned(String),
    /// Whether the filters leave out a part of a disc: its route, its title.
    DiscMarks(String, String, Result<bool, String>),
    /// What the server is doing.
    Tasks(doing::Arrived),
    /// The modules' routes, and whose account asked for them.
    ModuleRoutes(Option<String>, crate::api::ModuleRoutes),
    /// Something live TV asked for.
    Live(Box<livetv::Arrived>),
    /// The looks and themes there are, for somebody who may be new here.
    Newcomer(Result<crate::ops::Answer, crate::ops::Refused>),
    /// What is set on a page that a television doesn't offer.
    Television(Box<television::Arrived>),
    /// Whether artists are looked up online, for the page of one with nothing about them: the page, when they aren't.
    ArtistLookup(u64, Option<Box<Document>>),
    /// A command was sent: what it asked for, and what the server answered.
    Command(Box<Pending>, Result<Box<Answer>, Refused>),
    /// One that was sent with the password, by the dialog that asked for it.
    Sure(u64, Box<Pending>, Box<sure::Came>),
    SignedIn(Result<(Api, SignIn), String>),
    /// The profiles to pick from, and whether the server lists them here; for signing in, or for moving to another.
    /// Moving to another one also says whether leaving the account takes the parents' PIN.
    Profiles(Result<(Api, bool, Vec<Profile>), String>, bool, bool),
    /// Signing out was tried on the server.
    Left(Result<Left, String>, leaving::Then),
    /// A profile was picked: the answer, and what to go back to if it isn't a yes.
    Picked(Result<(Api, Entered), String>, Box<Picked>),
    Pairing(Result<(Api, Pairing), String>),
    /// The device is signed in once this holds something.
    Claimed(String, Result<connecting::pairing::Claimed, crate::api::Failed>),
    /// A kept sign-in was tried. If it failed, whether the server said it's over.
    Resumed(Result<Api, (String, bool)>),
    /// A page, for the place in the trail with this number, asked for when it had `started` changes behind it.
    Page {
        id: u64,
        started: u32,
        result: Result<Box<Document>, String>,
        /// The copy kept on this device: the server didn't answer.
        kept: bool,
    },
    /// Some of a row's items, for the document of that time.
    Items {
        id: u64,
        epoch: u32,
        url: String,
        result: Result<Box<SectionItems>, String>,
    },
    /// The menu, and the server's name, for a window of this form. No menu: the server can't make one yet.
    /// The menu, the server's name, and the theme in force.
    Frame(
        FormFactor,
        Result<Box<Menu>, String>,
        Box<Result<ServerName, String>>,
        Result<Box<(PageTheme, Typefaces, crate::finish::Finish)>, String>,
    ),
    Playback(String, Result<(Playback, Named), String>),
    /// What was to be played is read instead: a book or a comic.
    Read(String),
    /// Something a module's stream asked for.
    Streamed(streams::Came),
    /// The same title asked for again, at another quality or in another way.
    Replayed(String, Result<(Playback, Named), String>),
    /// Something the player asked for beside the playing.
    Playing(playing::Got),
    /// The play queue, asked for in full.
    Queue(Result<Queue, String>),
    /// A change to the queue was made, or not, and what to do once it was.
    Queued(Result<queue::Made, String>, Then),
    /// What the profile's other sign-ins are playing.
    Others(Result<Vec<QueueSummary>, String>),
    /// The queue was asked to go to another entry, from this one.
    Advanced(Result<QueueAdvance, String>),
    /// The visualizer module's files, or why they aren't there.
    Visualizer(Result<Box<(Pack, Settings)>, String>),
    Picture(String, Option<Arc<Pixmap>>),
    /// How a page is arranged now, for whom it was asked.
    Kept(String, PersonalFor, Result<(Personal, Vec<(String, String)>), String>),
    /// An arrangement was kept or put back.
    Arranged(Result<(), String>),
    /// A module's settings page, with the values the server has.
    SettingsPage(String, String, Result<Loaded, String>),
    /// A value was kept by the server.
    SettingKept(String, Result<(), String>),
    /// What is in a folder of the server's computer.
    Folders(String, Result<FolderListing, String>),
    /// What the app's own settings asked of the server.
    Pref(Settled),
    /// What the server has to tell the profile this is about.
    Notes(String, Result<Option<crate::notes::Changes>, ()>),
    /// The file a page of the settings asked for.
    Chosen(crate::style::File, Result<crate::style::Chosen, String>),
    /// The server was told to restart: it's back, or it isn't.
    Restarted(pref::Restarted),
    /// What a title can be kept as, asked for by its number.
    Offer(String, Result<Offer, String>),
    /// What a job for a photo library brought.
    Gallery(String, Box<gallery::Brought>),
    GameWorld(Box<crate::gameworld::Brought>),
    /// What was asked about a photo went well, or it didn't.
    PhotoSaid(String, Result<String, String>),
    /// What the server said about share links.
    Shared(sharing::Told),
    /// What a job for the book that is open brought.
    Reader(String, Box<crate::readers::Arrived>),
    /// A photo was turned, or deleted.
    PhotoTurned(String, Result<(), String>),
    PhotoGone(String, Result<(), String>),
    /// A photo, and the two beside it.
    Photo(String, Result<Box<crate::photo::Shown>, String>),
    /// Something about playing on other devices came back, for the sign-in of this number.
    Remote(u32, Box<remote::Arrived>),
    /// Something about watch parties came back, for the sign-in of this number.
    Party(u32, Box<party::Arrived>),
    /// What the server said of private connections, and in which sign-in.
    Away(u32, Box<away::Arrived>),
    /// Something of connecting came back: a server said what it is, a code was tried, a camera looked.
    Connect(Box<connecting::Arrived>),
    /// Something a page asked for came back.
    Paged(Box<paging::Arrived>),
    /// Something about searching came back.
    Search(Box<searching::Arrived>),
    /// Something about music came back.
    Listening(Box<listening::Arrived>),
    /// How the screen time of an account stands, or nothing when the server didn't say.
    Time(String, Option<witty_client_api::types::ScreenTime>),
    Saved,
}

/// What the bar over a page says: what plays here, or what another device plays.
struct BarWords {
    /// The other device, when this is to continue from it.
    device: Option<String>,
    title: String,
    subtitle: Option<String>,
    picture: Option<String>,
    paused: bool,
    steps: Option<queue::Steps>,
    /// How far what plays here is, from 0 to 1.
    done: Option<f32>,
    extras: Option<screens::BarExtras>,
}

/// What tells one title offered from elsewhere from another: the server names it only by its words.
fn offer_name(now: &QueueCurrent) -> String {
    format!("{}\n{}", now.title, now.subtitle.as_deref().unwrap_or_default())
}

/// What a title is called, and what it is from.
#[derive(Clone, Debug, Default)]
struct Named {
    title: String,
    subtitle: Option<String>,
    picture: Option<String>,
    /// The series an episode is of, which keeps its own sound and subtitles.
    series: Option<String>,
}

impl Named {
    fn of(entry: &QueueEntry) -> Self {
        Self { title: entry.title.clone(), subtitle: entry.subtitle.clone(), picture: entry.picture.clone(), series: None }
    }

    fn next(next: &NextUp) -> Self {
        Self { title: next.title.clone(), subtitle: next.subtitle.clone(), picture: next.picture.clone(), series: None }
    }
}

/// What to do once a change to the queue is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Then {
    Nothing,
    /// Play the entry that is the queue's current one now, from the kept place or from the start.
    Play {
        resume: bool,
    },
}

/// Where the count to what plays next stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Up {
    /// Not near the end yet.
    Waiting,
    /// Counting down: it plays by itself at this moment.
    Counting(Instant),
    /// The person stopped it from going on.
    Cancelled,
}

enum Screen {
    /// The choice of language.
    Language(Box<language::Choosing>),
    Connect {
        problem: Option<String>,
        busy: bool,
    },
    Pair(Box<connecting::pairing::Code>),
    /// The second step of signing in, for an account that wants a code as well as its password.
    Code {
        api: Api,
        problem: Option<String>,
        busy: bool,
    },
    /// "Who's watching?": the profiles the server lists. Signed in already, it is for moving to another one.
    Who {
        api: Api,
        profiles: Vec<Profile>,
        problem: Option<String>,
        busy: bool,
        switching: bool,
    },
    /// The password a profile asks for, or the parents' PIN to leave the one that is being left.
    Secret(Box<Asking>),
    /// The password asked for again, over the page or view that needs it.
    Sure(Box<sure::Sure>),
    /// A question a button asks before its command is sent.
    Ask(Box<Pending>),
    Loading,
    /// The newest page that is there.
    Page,
    /// Search, a place in the trail that the app draws itself. What is typed and found is in `Client::search`.
    Search,
    /// The page on top of the trail couldn't be had: its words are in the entry.
    Failed,
    Message(String),
    /// The player, full screen. What plays is in `Client::film`, which goes on as a bar when this is left.
    Player,
    /// A disc, full screen. It is in `Client::disc`, which plays on in the corner when this is left.
    Disc,
    /// A game the app plays itself. It is in `Client::game`.
    Game,
    /// A channel, full screen. It is in `Client::live`, which may play on in the corner or in the guide.
    Live,
    /// Arranging the page that's under it.
    Customise(Box<Customise>),
    /// A module's settings page, over the page that's under it.
    Settings(Box<Form>),
    /// The app's own settings: the account, this device, and for an administrator the server's name and network.
    Preferences(Box<Preferences>),
    /// A module's own view, or a page of the server's, in the system's web view under a bar.
    Module(Box<modules::Opened>),
    /// A photo library: its timeline, albums, folders and places.
    Gallery(Box<crate::gallery::Gallery>),
    /// WittyPlay's own world, on a television.
    GameWorld(Box<crate::gameworld::World>),
    /// A book or a comic, in the app's own reader.
    Reader(Box<crate::readers::Reader>),
    /// A photo, full screen: its neighbours are a swipe away.
    Photo(Box<crate::photo::Photo>),
    /// What this device does with the app.
    Own,
    /// The servers used before and those found on the network, to choose one from.
    Servers(Choosing),
    /// What is kept on this device, over the page that's under it, or alone when the server can't be reached.
    Downloads(Box<dscreen::List>),
    /// A server being reached, or why it can't be used yet.
    Status(Box<connecting::Shown>),
    /// A server whose identity is new, or isn't the one remembered.
    Trust(Box<connecting::Trusting>),
    /// The boxes a code is typed in.
    Enter(Box<connecting::Entering>),
    /// Approving another device's sign-in from this one.
    Approve(Box<connecting::Approving>),
    /// The camera, looking for a QR code.
    Scan(Box<connecting::Scanning>),
    /// The choice of a size to keep a title at.
    Sizes(Box<dscreen::Choosing>),
    /// The open-source credits, over the screen they were opened from.
    Credits(Box<credits::Open>),
    /// Help, the app's log, the connection check and crash reports, over the screen they were opened from.
    Diagnostics(Box<diagnosing::Looking>),
    /// The other devices, and a remote for one of them, over the screen they were opened from.
    Remote(Box<remote::Over>),
    /// The watch party, or how to start or join one, over the screen it was opened from.
    Party(Box<party::Over>),
    /// The private connection: whether the server is reached from away, or that it is being looked for.
    Away(Box<away::Over>),
}

/// The list of servers, and how it is shown.
#[derive(Default)]
struct Choosing {
    /// How far the list is scrolled, as the last scene had it.
    scrolled: Option<f32>,
    /// The list was just opened, so there is no scene of it to read the scroll from.
    fresh: bool,
    /// What is in the field a server is added by.
    typed: String,
}

/// What is asked of someone who picked a profile.
struct Asking {
    api: Api,
    profiles: Vec<Profile>,
    at: usize,
    /// The PIN is being asked for, and the password, if there was one, was typed before.
    pin: bool,
    password: Option<String>,
    problem: Option<String>,
    busy: bool,
    switching: bool,
}

/// What came of picking a profile.
enum Entered {
    Done,
    /// The account wants a code as well.
    Code,
    CodeWrong,
    /// The profile being left takes the parents' PIN.
    Pin,
}

/// What is known when the answer to picking a profile comes.
struct Picked {
    profiles: Vec<Profile>,
    at: usize,
    password: Option<String>,
    pin: Option<String>,
    /// The code of its two-factor sign-in, once it was asked for.
    code: Option<String>,
    switching: bool,
}

/// A module's settings page opened by a route: `/settings/{module}/{page}`.
fn settings_route(route: &str) -> Option<(&str, &str)> {
    let mut parts = route.strip_prefix("/settings/")?.split('/');
    let (module, page) = (parts.next()?, parts.next()?);
    (parts.next().is_none() && !module.is_empty() && !page.is_empty()).then_some((module, page))
}

/// One place Back can return to. A page that's kept is its document and where it was scrolled; one let go is only its
/// route.
struct Entry {
    id: u64,
    route: String,
    page: Option<Box<Page>>,
    /// How many times something happened that made the page out of date, and the count the page was asked for at.
    /// They differ while a page is out of date and nobody has asked for it again.
    changed: u32,
    fresh: u32,
    /// How many documents have come, so items asked for one don't land in the next.
    epoch: u32,
    flying: bool,
    /// What the page was asked for: the kind of window, and whether a phone was on its side. The server lays a page
    /// out for the window it is told of.
    form: Option<(FormFactor, bool)>,
    /// Why it couldn't be had.
    problem: Option<String>,
    /// Addresses of items that have been asked for, so each is asked for once.
    asked: HashSet<String>,
    /// It opened over the page under it, whose controls its choices are for.
    layer: bool,
    /// Someone changed its address by a filter, so they are told when that doesn't work.
    by_hand: bool,
    /// Its page is in a module's world.
    world: bool,
    /// When to ask for the page again, and how often: it shows something that is changing (`meta.refreshSec`).
    again: Option<(Instant, Duration)>,
}

/// The sheet of audio, subtitles and speed, over the film.
struct Sheet {
    tab: Tab,
    audio: Vec<Choice>,
    subtitles: Vec<Choice>,
    /// How far the list is scrolled, as the last scene had it.
    scrolled: Option<f32>,
    /// The tab just changed, so what the last scene had is another list's.
    fresh: bool,
}

struct Film {
    item: String,
    /// Music, which has the visualizer where a film has its picture.
    audio_only: bool,
    /// Its address, for the visualizer to read the sound from.
    url: String,
    /// The visualizer was turned down for this one.
    declined: bool,
    /// What the server says is in it, to name the engine's tracks by.
    audio: Vec<Track>,
    subtitles: Vec<Track>,
    /// Whether what this device likes has been put to the film, which waits until the engine knows its tracks.
    applied: bool,
    speed: f64,
    /// The fastest it may be watched.
    fastest: f64,
    sheet: Option<Sheet>,
    /// The phone's Options sheet is open.
    options: bool,
    /// The server's name for this playing of it, to end it by. Empty for a copy kept on this device.
    playback: String,
    /// The copy on this device it is played from, when it is.
    local: Option<String>,
    duration: Option<f64>,
    status: Status,
    controls_until: Option<Instant>,
    saved: Instant,
    /// Whether the last report of the place said it was paused.
    told_paused: bool,
    next_tick: Instant,
    /// The subtitles' words on the picture now.
    captions: Vec<String>,
    title: String,
    series: Option<String>,
    subtitle: Option<String>,
    picture: Option<String>,
    /// What the server says plays after it, and how far the count to it has got.
    next: Option<NextUp>,
    up: Up,
    /// The queue was asked for the next or the previous entry, and hasn't answered.
    advancing: bool,
    /// What the title marks, what the filters do, and how it is shown.
    view: Session,
    /// When what the title marks is next to be looked at.
    view_at: Option<Instant>,
    /// Sound was turned off by hand.
    hushed: bool,
    /// A finger's taps on the picture, for the double tap that skips.
    taps: screens::skip_mark::TapRun,
}

impl Film {
    /// Whether the card with the count to what plays next is drawn.
    fn card(&self) -> bool {
        matches!(self.up, Up::Counting(_))
    }

    /// Whether the controls are over the picture: while they're wanted, and always when the film isn't going.
    fn visible(&self) -> bool {
        self.sheet.is_none() && (self.controls_until.is_some() || self.status.state != State::Playing)
    }

    fn show_controls(&mut self) {
        self.controls_until = Some(Instant::now() + self.view.stay);
    }

    /// How long before the end what plays next is offered: with the count the server asks for, and for a film whose
    /// server names no place, not later than half a minute before.
    fn offer_before(&self, next: &NextUp) -> f64 {
        let count = f64::from(next.countdown_sec);
        if self.audio_only || self.view.served.next_at.is_some() { count } else { count.max(video::OFFER_BEFORE_END) }
    }

    /// When to look at the player next. The clock only runs while there's one to see, and the controls' going away is
    /// its own moment. A film that's playing with nothing over it is looked at when its place is next due to be kept,
    /// or when it'll end, and not before.
    fn due(&self, now: Instant) -> Instant {
        if self.status.state != State::Playing {
            return now + TICK;
        }
        if self.sheet.is_none()
            && let Some(until) = self.controls_until
        {
            return (now + TICK).min(until);
        }
        if self.card() {
            return now + TICK;
        }
        let left = self.status.duration.map(|all| (all - self.status.position).max(0.0) / self.speed.max(0.1));
        let end = left.map(|left| now + Duration::from_secs_f64(left.min(86_400.0) + 0.3));
        // The count to what plays next starts this long before the end.
        let count = match (&self.next, left) {
            (Some(next), Some(left)) if self.up == Up::Waiting && next.autoplay && next.countdown_sec > 0 => {
                Some(now + Duration::from_secs_f64((left - self.offer_before(next)).clamp(0.0, 86_400.0)))
            }
            _ => None,
        };
        let due = [Some(self.saved + SAVE_EVERY), end, count, self.view_at]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(now + SAVE_EVERY);
        due.max(now + Duration::from_millis(250))
    }
}

/// Makes the words that are too small for where they are read as large as [`screens::least_letters`] says. Words that
/// had room for all of them get the room they need now; those that go on over lines, or are cut, keep to their place.
pub(crate) fn readable(scene: &mut Scene, viewport: &Viewport, text: &mut dyn TextMeasure) {
    let least = screens::least_letters(viewport);
    for node in &mut scene.nodes {
        let Paint::Text { text: words, style } = &mut node.paint else { continue };
        let larger = screens::large_enough(style, least);
        let more = larger.size - style.size;
        if more <= 0.0 {
            continue;
        }
        let mut across = |style: &TextStyle| text.measure(words, style, 10_000.0).width;
        let needs = across(&larger);
        // Room for a second line was left for words that were measured this large: they go on there.
        let goes_on = style.max_lines > 1 && node.rect.h >= least * 2.2;
        let cramped = needs > node.rect.w && !goes_on && across(style) <= node.rect.w + 1.0;
        let wider = if cramped { needs - node.rect.w } else { 0.0 };
        *style = larger;
        node.rect.y -= more * 0.6;
        node.rect.h += more * 1.3;
        match style.align {
            witty_scene::Align::Center => node.rect.x -= wider / 2.0,
            witty_scene::Align::Right => node.rect.x -= wider,
            _ => {}
        }
        node.rect.w += wider;
    }
}

/// What stands where the corner's view goes until a host draws the view there: its ground.
fn corner_placeholder(scene: &mut Scene, view: Rect, theme: &Theme) {
    let paint = Paint::Box { fill: Fill::Solid(theme.background), radius: 6.0, border: None };
    scene.push(CORNER_VIEW, view, None, paint);
}

/// A password that was typed, and none when nothing was: a tap signs in.
fn typed(password: &str) -> Option<&str> {
    (!password.is_empty()).then_some(password)
}

/// The profile last signed in as on this server, if it was this one.
/// Gives the player the sign-in, which a module's stream (a live channel) is only given to.
fn signs_in(player: &mut dyn Engine, api: Option<&Api>) {
    player.sign_in(api.and_then(|api| api.token().map(|token| (api.server(), token.expose()))));
}

fn keep_last<'a>(last: &'a Option<keep::Last>, server: &str) -> Option<&'a str> {
    last.as_ref().filter(|last| last.server == server).map(|last| last.name.as_str())
}

fn space(viewport: &Viewport, letters: u64) -> Space {
    Space {
        size: viewport.size,
        insets: screens::page_insets(viewport),
        text_scale: viewport.comfort.text_scale,
        min_target: if viewport.tv { 0.0 } else { viewport.comfort.min_target },
        right_to_left: crate::words::mirrored(),
        reduce_motion: viewport.comfort.reduce_motion,
        high_contrast: viewport.comfort.high_contrast,
        bold_text: viewport.comfort.bold_text,
        reduce_transparency: viewport.comfort.reduce_transparency,
        letters,
    }
}

/// The opposite way.
fn against(direction: Direction) -> Option<Direction> {
    Some(match direction {
        Direction::Up => Direction::Down,
        Direction::Down => Direction::Up,
        Direction::Left => Direction::Right,
        Direction::Right => Direction::Left,
        Direction::Next | Direction::Previous => return None,
    })
}

/// Starts the page's scroller under the status bar, so that nothing scrolls behind the clock. What stands where it
/// did stays in place. A picture that reaches the top edge is left to do so.
fn clip_under_status(scene: &mut Scene, top: f32) {
    let width = scene.size.0;
    let Some(page) = scene.scrollers.first() else { return };
    let by = top - page.viewport.y;
    let hero = scene.nodes.iter().any(|node| {
        node.scroller == Some(0)
            && node.rect.y <= 0.0
            && node.rect.w >= width * 0.9
            && matches!(node.paint, Paint::Image { .. })
    });
    if by <= 0.0 || page.axis != witty_scene::Axis::Vertical || page.parent.is_some() || hero {
        return;
    }
    for node in scene.nodes.iter_mut().filter(|node| node.scroller == Some(0)) {
        node.rect.y -= by;
    }
    for inner in scene.scrollers.iter_mut().filter(|inner| inner.parent == Some(0)) {
        inner.viewport.y -= by;
    }
    let page = &mut scene.scrollers[0];
    page.viewport.y += by;
    page.viewport.h -= by;
    page.content = (page.content - by).max(page.viewport.h);
}

/// A page about one title says what it is called in its header alone. A screen reader and the window's title need a name
/// for the whole page, so it takes that one.
fn name_page(document: &mut witty_screens::Document) {
    if !document.page.title.trim().is_empty() {
        return;
    }
    let header = document.root.children.iter().find(|node| node.component == "DetailHeader");
    if let Some(title) = header.and_then(|header| header.props.get("title")).and_then(serde_json::Value::as_str) {
        document.page.title = title.to_owned();
    }
}

/// The most entries a games world's menu takes with the app's own Search among them: more don't fit a phone's foot.
const WORLD_WITH_SEARCH: usize = 6;

/// The games world's menu gets a way to the app's search, which looks through everything, where it has none.
fn add_app_search(document: &mut witty_screens::Document) {
    let world = document.layout.as_mut().and_then(|layout| layout.shell.as_mut()).and_then(|shell| shell.world.as_mut());
    let Some(world) = world.filter(|world| world.id == "games") else { return };
    if world.menu.len() >= WORLD_WITH_SEARCH || world.menu.iter().any(|entry| entry.route == "/search") {
        return;
    }
    let own = world.menu.iter().any(|entry| entry.label.eq_ignore_ascii_case("search"));
    world.menu.push(witty_screens::DockEntry {
        id: "app-search".into(),
        label: if own { "Search all" } else { "Search" }.into(),
        icon: "search".into(),
        route: "/search".into(),
        ..Default::default()
    });
}

fn form_for(viewport: &Viewport) -> FormFactor {
    let (width, height) = viewport.size;
    crate::keys_page::small(viewport.tv || width.min(height) < 600.0);
    match () {
        () if viewport.tv => FormFactor::Tv,
        // A phone on its side is still a phone.
        () if width.min(height) < 600.0 => FormFactor::Phone,
        () => FormFactor::Desktop,
    }
}

/// A theme of the server's as its `theme.json`. `None` for one with no colours to draw with.
fn read_theme(json: &str) -> Option<PageTheme> {
    PageTheme::from_json(json).ok().filter(|theme| !theme.colours.is_empty())
}

/// A theme as the part of its `theme.json` the app draws with, to be kept.
fn theme_json(theme: &PageTheme) -> String {
    let colours: serde_json::Map<_, _> = theme
        .colours
        .iter()
        .map(|(token, colour)| {
            let [r, g, b, a] = colour.parts();
            (token.clone(), format!("#{r:02x}{g:02x}{b:02x}{a:02x}").into())
        })
        .collect();
    serde_json::json!({"colors": colours, "shape": theme.shape, "type": {"weights": theme.weights}}).to_string()
}

/// The theme worn last, among what this device keeps for the app.
const THEME: &str = "theme";
/// The device's own choice to keep the music bar folded to a round button.
const BAR_FOLDED: &str = "barCollapsed";
/// How often a shut device is looked at.
const LOOK_AGAIN_SHUT: Duration = Duration::from_secs(2);

/// The whole app.
pub struct Client {
    theme: Theme,
    page_theme: PageTheme,
    /// The typefaces of the theme, which of them the text is set in (a number for each time they changed), and whether it
    /// has yet to be.
    typefaces: Typefaces,
    letters: u64,
    letters_new: bool,
    doing: doing::Doing,
    /// The pages of the places of the menu that aren't open.
    waiting: tabs::Waiting,
    /// The title that is to start paused: the one come back to.
    waits_paused: Option<String>,
    saver: saver::Saver,
    screen: Screen,
    /// The places Back goes through, the oldest first. The last is where this is.
    trail: Vec<Entry>,
    next_id: u64,
    /// A page asked for to open over the one on screen, which stays until it comes.
    opening: Option<u64>,
    /// Pages that came, and aren't laid out yet: that takes the window and its letters.
    arrived: Vec<(u64, Box<Document>)>,
    /// Rows' items, the same: the entry, its epoch and the items.
    items: Vec<(u64, u32, SectionItems)>,
    address: String,
    name: String,
    password: String,
    /// The form for an address was just opened, empty: focus starts where the form says, not where it was last left.
    fresh_form: bool,
    /// What was typed for the second step of signing in.
    code: String,
    api: Option<Api>,
    artwork: Artwork,
    work: Work<Done>,
    player: Option<Box<dyn Engine>>,
    /// Why there's no player, to say when someone wants to play.
    no_player: String,
    muted: bool,
    /// What this device likes while watching, kept beside the sign-in.
    habits: Habits,
    /// `None` until there's a window.
    viewport: Option<Viewport>,
    /// Since when the rings that say something is asked have turned.
    turning: Instant,
    /// Whether this is a television, as the shell last said.
    tv: bool,
    /// A key moved about last, not a finger: what has focus is then brought into sight.
    by_keys: bool,
    /// Where the sign-in is kept, if the system has a place.
    folder: Option<PathBuf>,
    /// The web views of modules' own views, and what the one on screen was opened as.
    modules: crate::modview::Views,
    module_open: Option<crate::modview::Want>,
    /// The photo library a photo was opened from, to go back to.
    gallery_under: Option<Box<crate::gallery::Gallery>>,
    gameworld_under: Option<Box<crate::gameworld::World>>,
    /// The panel of share links, over a photo or a photo library.
    sharing: Option<sharing::Sharing>,
    /// The photo whose video clip plays: the player goes back to it.
    photo_under: Option<Box<crate::photo::Photo>>,
    /// The screen that opened the page of what this device does with the app, which Back returns to.
    own_under: Option<Box<Screen>>,
    /// What a sheet of the player was opened from, which focus goes back to once it has closed.
    sheet_from: Option<NodeId>,
    /// Where the app asked for focus, which the next scene tells it that it got.
    asked_focus: Option<NodeId>,
    /// Where the pointer was when something was last asked about.
    pointing: (f32, f32),
    /// The views a page puts in its slots that couldn't be had, so they aren't asked for on every frame.
    slot_failed: HashSet<String>,
    /// A part of the page on screen that a television doesn't offer was asked for: its title, and the page it is on.
    tv_part: Option<(String, String)>,
    /// The route each view in a slot was opened on, which opening it from the corner goes back to.
    slot_routes: std::collections::HashMap<String, String>,
    /// Where the views in slots are in the window now.
    placed_rects: Vec<(String, Rect)>,
    /// What this device keeps for modules' settings, which the server never gets.
    here: Here,
    /// What this device says about where the app opens and about comfort.
    prefs: Prefs,
    /// The server's live updates, while signed in.
    events: Option<Events>,
    waker: Waker,
    /// The menu and the server's name, as the server last sent them, and the frame made of them.
    menu: Option<Menu>,
    server: ServerName,
    chrome: Option<Chrome>,
    /// The menu, put aside while a page is shown inside the settings.
    chrome_aside: Option<Chrome>,
    /// The settings are opening one of their pages.
    visiting: bool,
    /// The row the highlight is on, and what rows asked for as it came and went.
    highlight: Option<NodeId>,
    highlighted: Vec<Action>,
    /// When what scrolled is taken to have been let go of, and that it now has been.
    settle_due: Option<Instant>,
    settling: bool,
    /// The section being dragged into another place while arranging.
    dragging: std::cell::Cell<Option<arranging::Drag>>,
    /// The frame has to be made again from them.
    frame_new: bool,
    /// They have to be asked for again, and the shape of window they were asked for.
    frame_stale: bool,
    /// Whether it was found out, since the sign-in, if there is a look and theme to ask for.
    newcomer_checked: bool,
    /// What there is to choose from, for somebody new, until Home is on the screen.
    /// The page under the globe is being drawn.
    globing: bool,
    welcome: Option<Box<crate::looks::Appearance>>,
    /// The list of keys is over the screen.
    keys_sheet: bool,
    /// The system asked for light colours when the frame was asked for.
    frame_light: bool,
    frame_form: Option<FormFactor>,
    /// Focus is in the frame, and where what has it is on the screen.
    in_frame: bool,
    focus_rect: Rect,
    /// When the clock the frame shows next changes.
    clock_due: Option<Instant>,
    /// Words over the page for a moment, from what a command said, and when they go.
    toast: Option<(String, bool, Instant)>,
    /// The view that keeps playing in the corner, and what hosts the views.
    corner: Option<CornerView>,
    views: Option<Box<dyn ViewHost>>,
    /// The visualizer module's files, once they came, and whether they were asked for (once per run).
    pack: Option<Arc<Pack>>,
    /// The person's visualizer settings, as the module's settings page had them when the files came.
    visualizer_settings: Settings,
    /// What is kept on the device is shut until its first unlock: when to look again.
    shut_until: Option<Instant>,
    pack_asked: bool,
    /// The server has no visualizer: the app's own Bars, Waves and Drift stand in.
    pack_missing: bool,
    spectrum: Option<Box<crate::spectrum::Spectrum>>,
    show: Option<Show>,
    /// The window can't be seen: the visualizer makes no frames.
    unseen: bool,
    /// The profile this device last signed in as, where "Who's watching?" starts.
    last: Option<keep::Last>,
    /// The account that is signed in is kept on this device, so leaving it takes the parents' PIN: the profiles offer
    /// switching, and no signing out.
    kept_on_device: bool,
    /// A server was used before, so the form offers the list of them.
    /// The servers used before.
    book: Book,
    /// Asking the network for servers: only while the list of them is open.
    browser: Option<Browser>,
    /// Where servers are asked for, which only a test changes.
    discovery: (std::net::SocketAddr, Rules),
    /// What is kept on this device, to play with no server.
    downloads: Downloads,
    /// What connecting keeps: whom to trust, what was just removed, the camera.
    connect: connecting::State,
    /// The log, the connection check and the reports of errors.
    diag: diagnosing::Diag,
    /// Playing on other devices, and theirs here.
    remote: remote::Remote,
    party: party::Party,
    /// What has been said of changes nobody here made.
    spoken: access::Spoken,
    away: away::Away,
    /// The server can't be reached: why, and when to ask again. The app is on what is kept on the device meanwhile.
    offline: Option<Offline>,
    /// The modules' routes, as the server lists them for who is signed in.
    routes: crate::modroutes::Routes,
    /// What plays, in the full player or in the bar over the pages.
    film: Option<Film>,
    aired: Option<airplaying::Aired>,
    /// The title last asked to play, with whether from its kept place; and what was said when it didn't start.
    play_asked: Option<(String, bool)>,
    play_failed: Option<String>,
    /// What a host that shows the app in its own way has asked of it.
    host: outside::Host,
    /// The play queue of this sign-in, as the server last said, and the changes that wait for the one in flight.
    queue: Option<Queue>,
    edits: VecDeque<(Edit, Then)>,
    editing: bool,
    /// Why the last change to the queue didn't happen, or only partly.
    queue_note: Option<String>,
    /// What the profile's other sign-ins play.
    others: Vec<QueueSummary>,
    /// The buttons of the bar over the page, in order, as the last scene had them.
    bar_nodes: Vec<NodeId>,
    /// How much of the foot of the window lies over the page: the safe area, the frame's strip and the bars.
    covered: f32,
    /// What last had focus on a page, to bring it out from under the bar when the page comes back.
    page_focus: Option<NodeId>,
    /// The profiles a code was asked for from, which Back returns to.
    paired_from: Option<(Api, Vec<Profile>, bool)>,
    /// The node where a module's view or a page of the server has focus, and the view's name; and whether focus is on
    /// its way out of it.
    web_focus: Option<(NodeId, String)>,
    web_left: bool,
    /// How this device likes to watch: the picture, the subtitles' look, skipping, the filters.
    viewing: video::viewing::Kept,
    /// The window fills the screen, which a key asked for.
    fullscreen: bool,
    /// The disc that plays, on its own screen or in the corner of a page.
    disc: Option<Box<crate::disc::Deck>>,
    /// The game that is played on the app's own screen.
    game: Option<Box<crate::games::play::Game>>,
    /// Live TV: the channel that is on, the lists and the reminders.
    live: crate::livetv::watch::Tv,
    /// The disc's sound was turned off from another device.
    disc_hushed: bool,
    /// The title of a disc that no filter leaves a part of out, which is about to be opened.
    disc_cleared: Option<String>,
    /// When the content filters were last asked for.
    filters_asked: Option<Instant>,
    /// The queue was asked for another entry while a disc plays, and hasn't answered.
    disc_advancing: bool,
    /// Makes players beside the main one, for a disc's own sounds.
    maker: Option<crate::disc::Maker>,
    /// The title bar the app draws, and the moving picture behind a title.
    frame_bar: titlebar::Bar,
    title_art: title_art::TitleArt,
    /// What a title asked for again is to come back as.
    replaying: Option<viewing::Replay>,
    /// What goes on around what plays: the sleep timer, screen time, starting it again.
    playing: playing::Watch,
    /// What the system is told and says.
    own: system::Own,
    /// The searches in the trail, and the recent ones.
    search: searching::State,
    /// Whether what has focus is a field that is typed in: no key goes elsewhere from there.
    in_field: bool,
    /// What a headset's ray rests on in the player, whose name is then shown.
    over: Option<NodeId>,
    /// What the server's pages keep in the app.
    paging: paging::State,
    /// Where the small player was put, and where the grip that moves it was last held.
    corner_place: Option<[f32; 2]>,
    corner_from: Option<(f32, f32)>,
    /// What plays when it is a module's stream or a clip, not a title.
    streamed: Option<streams::Playing>,
    /// What the theme has beyond its colours.
    finish: crate::finish::Finish,
    /// What is only heard: its engine, words, karaoke, sleep timer and panels.
    listening: listening::State,
    /// What a remote or a controller needs kept: what is over the screen, and where focus was.
    television: television::State,
    /// The settings that a page was opened from, and how deep the trail was.
    under: Option<(usize, Box<Preferences>)>,
    /// The profile's own screen time.
    time: crate::people::over::Watch,
    notes: crate::notes::Watch,
    cards: crate::notes::cards::Cards,
    /// The page a notice asked for, on a server that is being switched to.
    notice_link: Option<String>,
    /// What the server was last told the system allows.
    told_permission: Option<&'static str>,
    shows: crate::notes::Shows,
}

/// The server wasn't there when the app started or came back.
struct Offline {
    problem: String,
    next_try: Instant,
    trying: bool,
    /// How long each wait is: longer each time the server doesn't answer.
    backoff: crate::connect::backoff::Backoff,
}

impl Client {
    /// `folder` is the app's own data folder, where the sign-in is kept between starts.
    pub fn new(waker: &Waker, player: Result<Box<dyn Engine>, String>, folder: Option<PathBuf>) -> Self {
        // For tests and development only: fills the form in, and keeps tests quiet.
        let given = |name: &str| std::env::var(name).unwrap_or_default();
        let here = folder.as_deref().map(Here::load).unwrap_or_default();
        let shows = crate::notes::Shows::load(&here);
        if let Some(folder) = &folder {
            crate::notes::outbox::set_folder(folder);
        }
        // The theme worn last, until the server says which it is. The house theme the first time.
        let page_theme = here
            .get(HERE, THEME)
            .and_then(serde_json::Value::as_str)
            .and_then(read_theme)
            .unwrap_or_else(PageTheme::sample);
        let book = folder.as_deref().map(Book::load).unwrap_or_default();
        let folder_last =
            folder.as_deref().zip(book.latest()).and_then(|(folder, latest)| keep::last(folder, &latest.url));
        let mut client = Self {
            theme: app_theme(&page_theme),
            page_theme,
            screen: Screen::Connect { problem: None, busy: false },
            trail: Vec::new(),
            next_id: 0,
            opening: None,
            arrived: Vec::new(),
            items: Vec::new(),
            address: given("WITTY_ADDRESS"),
            name: given("WITTY_NAME"),
            password: given("WITTY_PASSWORD"),
            fresh_form: false,
            code: String::new(),
            api: None,
            artwork: {
                let mut artwork = Artwork::default();
                if let Some(mark) = crate::artwork::server_mark() {
                    artwork.arrived(crate::artwork::MARK.to_owned(), mark);
                }
                artwork
            },
            work: Work::new(waker),
            no_player: player.as_ref().err().cloned().unwrap_or_default(),
            player: player.map_err(|error| log::warn!("{error}")).ok(),
            muted: std::env::var_os("WITTY_MUTE").is_some(),
            habits: folder.as_deref().map(habits::load).unwrap_or_default(),
            viewing: folder.as_deref().map(video::viewing::load).unwrap_or_default(),
            prefs: {
                let prefs = Prefs::load(&here);
                witty_shell::swap_confirm(prefs.swapped == Some(true));
                crate::words::speak(prefs.language.as_deref());
                screens::fold_legal(prefs.legal_folded == Some(true));
                prefs
            },
            doing: Default::default(),
            waiting: Default::default(),
            waits_paused: None,
            saver: saver::Saver::new(),
            listening: listening::State::new(&here),
            here,
            downloads: Downloads::new(folder.clone(), waker),
            connect: connecting::State::new(folder.as_deref()),
            diag: diagnosing::Diag::new(folder.as_deref()),
            playing: playing::Watch::new(folder.as_deref()),
            own: system::Own::new(waker, folder.as_deref()),
            remote: remote::Remote::default(),
            party: party::Party::default(),
            spoken: access::Spoken::default(),
            away: away::Away::default(),
            offline: None,
            routes: Default::default(),
            viewport: None,
            turning: Instant::now(),
            tv: false,
            by_keys: false,
            modules: crate::modview::Views::new(waker),
            module_open: None,
            gallery_under: None,
            gameworld_under: None,
            sharing: None,
            photo_under: None,
            own_under: None,
            sheet_from: None,
            asked_focus: None,
            pointing: (0.0, 0.0),
            slot_failed: HashSet::new(),
            tv_part: None,
            slot_routes: std::collections::HashMap::new(),
            placed_rects: Vec::new(),
            folder,
            events: None,
            waker: waker.clone(),
            menu: None,
            server: ServerName::default(),
            chrome: None,
            chrome_aside: None,
            visiting: false,
            highlight: None,
            highlighted: Vec::new(),
            settle_due: None,
            settling: false,
            dragging: Default::default(),
            frame_new: false,
            typefaces: Typefaces::default(),
            letters: 0,
            letters_new: false,
            frame_stale: false,
            newcomer_checked: false,
            globing: false,
            welcome: None,
            keys_sheet: false,
            frame_form: None,
            frame_light: false,
            in_frame: false,
            focus_rect: Rect::default(),
            clock_due: None,
            toast: None,
            time: Default::default(),
            notes: Default::default(),
            cards: Default::default(),
            notice_link: None,
            told_permission: None,
            shows,
            under: None,
            corner: None,
            views: None,
            pack: None,
            visualizer_settings: visualizer::defaults(),
            shut_until: None,
            pack_asked: false,
            pack_missing: false,
            spectrum: None,
            show: None,
            unseen: false,
            last: folder_last,
            kept_on_device: false,
            book,
            browser: None,
            discovery: (discover::GROUP, Rules::default()),
            film: None,
            aired: None,
            play_asked: None,
            play_failed: None,
            host: Default::default(),
            queue: None,
            edits: VecDeque::new(),
            editing: false,
            queue_note: None,
            others: Vec::new(),
            bar_nodes: Vec::new(),
            covered: 0.0,
            page_focus: None,
            paired_from: None,
            web_focus: None,
            web_left: false,
            fullscreen: false,
            disc: None,
            game: None,
            live: crate::livetv::watch::Tv::new(),
            disc_hushed: false,
            disc_cleared: None,
            filters_asked: None,
            disc_advancing: false,
            streamed: None,
            corner_place: None,
            corner_from: None,
            maker: None,
            frame_bar: Default::default(),
            title_art: Default::default(),
            replaying: None,
            search: searching::State::default(),
            in_field: false,
            over: None,
            paging: paging::State::default(),
            finish: crate::finish::Finish::default(),
            television: television::State::default(),
        };
        if let Some(player) = &mut client.player {
            // The engine wakes the window for each new picture, and when what it says has changed.
            let waker = waker.clone();
            player.wake_with(Box::new(move || waker.wake()));
        }
        client.settle_pending_removal();
        client.take_up();
        client
    }

    /// Goes on from where the app was left: signs in again, or asks which server.
    fn take_up(&mut self) {
        let latest = self.book.latest().map(|latest| latest.url.clone());
        // Woken before the first unlock after a restart, the sign-in can't be read yet: it is waited for, rather than
        // taking "nothing read" for "signed out".
        if self.password.is_empty()
            && self.folder.as_deref().is_some_and(|folder| keep::shut(folder, latest.as_deref()))
        {
            self.screen = Screen::Loading;
            self.shut_until = Some(Instant::now() + LOOK_AGAIN_SHUT);
            return;
        }
        // What's given wins over what's kept.
        if !self.password.is_empty() {
            self.sign_in();
        } else if let Some(url) = latest {
            // The server used last, signed in to again if it was kept; otherwise the list of servers to choose from.
            match self.folder.as_deref().and_then(|folder| keep::load(folder, &url)) {
                Some(kept) => self.resume(kept),
                None => self.choose_server(),
            }
        } else if self.address.is_empty() && self.name.is_empty() {
            // A new install asks for the language, then starts where servers are found and chosen.
            if self.asks_language() {
                self.screen = Screen::Language(Box::default());
            } else {
                self.choose_server();
            }
        }
    }

    /// Looks whether the device was unlocked, and reads what was shut then.
    fn shut_wake(&mut self, ask: &mut Ask) {
        if self.shut_until.is_none_or(|due| due > Instant::now()) {
            return;
        }
        self.shut_until = None;
        if let Some(folder) = self.folder.clone() {
            self.here = Here::load(&folder);
            self.book = Book::load(&folder);
        }
        self.take_up();
        ask.refresh();
    }

    /// Looks for servers somewhere other than the network, which only a test has a use for.
    #[doc(hidden)]
    pub fn find_servers_at(&mut self, group: std::net::SocketAddr, rules: Rules) {
        self.discovery = (group, rules);
        self.browser = None;
        self.browse();
    }

    /// Shows the form with a name and a password, which a server without a list of profiles leads to. Only a test has a
    /// use for going there at once.
    #[doc(hidden)]
    pub fn show_sign_in_form(&mut self) {
        self.screen = Screen::Connect { problem: None, busy: false };
    }

    /// The network is asked for servers while their list is on the screen, and not at any other time.
    fn browse(&mut self) {
        if !matches!(self.screen, Screen::Servers(_) | Screen::Enter(_)) {
            self.browser = None;
        } else if self.browser.is_none() {
            self.browser = Some(Browser::start(self.discovery.0, self.discovery.1, &self.waker));
        }
    }

    /// The servers heard that aren't in the book already.
    fn found_servers(&self) -> Vec<discover::Found> {
        let heard = self.browser.as_ref().map(Browser::list).unwrap_or_default();
        heard
            .into_iter()
            .filter(|found| !self.book.list().iter().any(|saved| saved.url == found.url || saved.id == found.id))
            .collect()
    }

    /// Where a server used before is now: where it was heard at, if that's elsewhere, or where it was.
    fn address_of(&self, saved: &Saved) -> String {
        let heard = self.browser.as_ref().map(Browser::list).unwrap_or_default();
        // Anyone can say they are a server: one that is known over HTTPS isn't looked for over plain HTTP.
        heard
            .into_iter()
            .find(|found| !saved.id.is_empty() && found.id == saved.id && keep::may_carry(&saved.url, &found.url))
            .map_or_else(|| saved.url.clone(), |found| found.url)
    }

    fn saved_first(&self) -> bool {
        self.here.get(HERE, SAVED_FIRST).and_then(serde_json::Value::as_bool).unwrap_or(true)
    }

    /// How many servers a removal of those not reached for this many days takes.
    fn unreached(&self, days: u64) -> usize {
        self.book.unreached_count(now(), days)
    }

    /// Opens the list of servers.
    fn choose_server(&mut self) {
        self.paired_from = None;
        self.screen = Screen::Servers(Choosing { fresh: true, ..Choosing::default() });
        self.connect.list_opened();
    }

    /// Goes on with a server from the list: back in if its sign-in was kept, otherwise to asking who's watching.
    fn use_server(&mut self, url: String) {
        self.connect.chosen = Some(url.clone());
        self.name.clear();
        self.password.clear();
        self.last = self.folder.as_deref().and_then(|folder| keep::last(folder, &url));
        match self.folder.as_deref().and_then(|folder| keep::load(folder, &url)) {
            Some(kept) => self.resume(kept),
            None => {
                self.address = url;
                self.sign_in();
            }
        }
    }

    /// Lets go of a server used before, and of everything kept for it.
    fn forget_server(&mut self, saved: &Saved) {
        self.book.remove(&saved.url);
        self.away_forget(&saved.url);
        // Forgetting a server lets go of what was kept from it.
        self.downloads.forget_server(&saved.url);
        if let Some(folder) = &self.folder {
            keep::forget_server(folder, &saved.url);
            self.book.save(folder);
        }
        if self.last.as_ref().is_some_and(|last| last.server == saved.url) {
            self.last = None;
        }
    }

    /// The server that is in use now, as far as it is known.
    fn current_server(&self) -> Option<String> {
        match &self.api {
            Some(api) => Some(api.server().to_owned()),
            None => address::normalise(&self.address).ok(),
        }
    }

    /// Goes on with a sign-in kept from before, if the server still takes it.
    fn resume(&mut self, kept: Kept) {
        self.address.clone_from(&kept.server);
        self.name.clone_from(&kept.name);
        self.screen = Screen::Loading;
        // What is kept on this device is there to play before the server has answered, or if it never does.
        self.downloads.set_account(Some(Who { server: kept.server.clone(), name: kept.name.clone() }), None);
        self.ask_if_signed_in(kept);
    }

    /// Asks the server whether a kept sign-in still holds: after it has been asked who it is, so that the token is never
    /// sent to a server that isn't the one it was made for.
    fn ask_if_signed_in(&mut self, kept: Kept) {
        self.verify_server(kept);
    }

    /// The server of a kept sign-in is the one it was made for: asks whether the sign-in still holds.
    fn ask_if_signed_in_now(&mut self, kept: Kept) {
        self.work.start(move || {
            let mut api = Api::resume(kept.server, kept.name, Secret::new(kept.token));
            let result = api.me();
            Done::Resumed(match result {
                Ok(()) => Ok(api),
                Err(problem) => Err((problem, api.ended())),
            })
        });
    }

    /// What draws and runs a module's views, which Close in the corner stops.
    pub fn set_view_host(&mut self, host: Box<dyn ViewHost>) {
        self.views = Some(host);
    }

    /// Shows modules' views with something other than the system's web view: a test's stand-in, where there is no
    /// window.
    pub fn set_web_host(&mut self, host: Box<dyn witty_webview::Host>) {
        self.modules.set_host(host);
    }

    /// A module's view keeps playing in the corner at the end edge, its page left or about to be. Opening it goes to
    /// `to`, and closing it stops the view. Another view in the corner is stopped. `false`: this platform has no
    /// corner (Apple TV).
    pub fn play_in_corner(&mut self, view: CornerView) -> bool {
        if !corner::SUPPORTED {
            return false;
        }
        if self.corner.as_ref().is_some_and(|old| old.view != view.view) {
            self.stop_corner();
        }
        self.corner = Some(view);
        true
    }

    /// The view that plays in the corner.
    pub fn corner(&self) -> Option<&CornerView> {
        self.corner.as_ref()
    }

    /// Stops the view in the corner, if any, and clears the corner.
    fn stop_corner(&mut self) {
        Self::stop_view(&mut self.corner, &mut self.views, &mut self.modules);
    }

    fn stop_view(
        corner: &mut Option<CornerView>,
        views: &mut Option<Box<dyn ViewHost>>,
        modules: &mut crate::modview::Views,
    ) {
        if let Some(corner) = corner.take() {
            modules.stop_view(&corner.view);
            if let Some(host) = views {
                host.stop(&corner.view);
            }
        }
    }

    /// Takes what the frame says happened to the corner: Close stops its view, and Open or its page coming back leaves
    /// it playing, on its page.
    fn corner_ended(&mut self) {
        Self::end_corner(&mut self.chrome, &mut self.corner, (&mut self.views, &mut self.modules));
    }

    fn end_corner(
        chrome: &mut Option<Chrome>,
        corner: &mut Option<CornerView>,
        (views, modules): (&mut Option<Box<dyn ViewHost>>, &mut crate::modview::Views),
    ) {
        let Some((_, end)) = chrome.as_mut().and_then(Chrome::take_corner_end) else { return };
        match end {
            CornerEnd::Closed => Self::stop_view(corner, views, modules),
            CornerEnd::Opened | CornerEnd::Returned => *corner = None,
        }
    }

    /// Signs out: the sign-in is forgotten here, and ended on the server.
    pub fn sign_out(&mut self) {
        self.leave(true, None);
    }

    /// Goes back to signing in. Whoever's there keeps the address and name to start from.
    fn leave(&mut self, tell_server: bool, problem: Option<String>) {
        self.events = None;
        // A problem of the one who leaves isn't the next one's to close.
        self.toast = None;
        if let (Some(folder), Some(server)) = (&self.folder, self.current_server()) {
            keep::forget(folder, &server);
        }
        if let (Some(api), true) = (self.api.take(), tell_server) {
            self.work.start(move || {
                if let Err(error) = api.sign_out() {
                    log::warn!("The server didn't hear about signing out: {error}");
                }
                Done::Saved
            });
        }
        self.reset_session();
        self.away_signed_out();
        self.screen = Screen::Connect { problem, busy: false };
    }

    /// Lets go of everything that belonged to the sign-in that is over.
    fn reset_session(&mut self) {
        self.events = None;
        self.end_disc(false);
        self.end_game();
        self.live_stop();
        self.live = crate::livetv::watch::Tv::new();
        if let (Some(_), Some(player)) = (&self.film, &mut self.player) {
            player.stop();
        }
        self.offline = None;
        if let Some(folder) = &self.folder {
            crate::api::pages::forget(folder);
            crate::modroutes::forget(folder);
        }
        self.routes = Default::default();
        self.under = None;
        self.notes = Default::default();
        self.cards = Default::default();
        self.told_permission = None;
        self.downloads.set_account(None, None);
        self.diag_signed_in(None);
        self.remote_signed_out();
        self.party_signed_out();
        (self.film, self.show, self.queue, self.queue_note) = (None, None, None, None);
        self.hear_ended();
        (self.edits, self.editing, self.others, self.bar_nodes) = (VecDeque::new(), false, Vec::new(), Vec::new());
        self.end_searches();
        self.trail.clear();
        self.waiting.clear();
        self.arrived.clear();
        self.items.clear();
        self.opening = None;
        self.chrome_aside = None;
        (self.menu, self.chrome, self.frame_form, self.clock_due) = (None, None, None, None);
        self.stop_corner();
        self.in_frame = false;
        self.password.clear();
        self.code.clear();
    }

    /// The server accepted this sign-in: keep it, listen for changes, and ask for Home.
    fn signed_in(&mut self, api: Api, keeping: bool) {
        self.paired_from = None;
        // Another server than the one known by this address: what was kept for that one isn't for this one.
        if let (Some(folder), Some((id, _))) = (&self.folder, api.identity())
            && self.known_as(api.server()).is_some_and(|known| known != *id)
        {
            keep::forget(folder, api.server());
        }
        if let (Some(folder), Some(token), true) = (&self.folder, api.token(), keeping) {
            let name = api.name().map_or_else(|| self.name.clone(), str::to_owned);
            let (server, token) = (api.server().to_owned(), token.expose().to_owned());
            let put = keep::save(folder, &Kept { server, name, token, grown_up: api.grown_up() });
            if let Some(words) = put.words() {
                self.toast = Some((words.to_owned(), true, Instant::now() + TOAST));
            }
        }
        self.notes.look();
        self.remember_server(&api);
        if let (Some(folder), Some(name), true) = (&self.folder, api.name(), keeping) {
            let last = keep::Last { server: api.server().to_owned(), name: name.to_owned() };
            keep::remember(folder, &last);
            self.last = Some(last);
        }
        // They have done their job, and needn't stay in memory.
        self.password.clear();
        self.code.clear();
        self.events = Some(Events::start(api.clone(), &self.waker));
        self.after_sign_in(&api);
        self.time = Default::default();
        self.time.look();
        self.api = Some(api);
        self.frame_stale = true;
        (self.newcomer_checked, self.welcome) = (false, None);
        self.trail.clear();
        self.waiting.clear();
        // The modules' routes as they were, until the server says.
        self.routes = match (&self.folder, self.api.as_ref().and_then(|api| Some((api.server(), api.account()?)))) {
            (Some(folder), Some((server, account))) => crate::modroutes::load(folder, server, account),
            _ => Default::default(),
        };
        // Where this device says it opens, when the app can open it.
        let opens = self.prefs.opens_on.clone().filter(|route| router::resolve(&self.routes, route).is_some());
        self.push(opens.as_deref().unwrap_or("/"));
        self.settle();
        self.back_to_place();
        self.pull_queue();
        self.pull_others();
        self.remote_ask();
        self.party_ask();
        self.away_learn();
        self.live_signed_in();
    }

    /// The server is in the list of those used before, first, with what it said it is and when it was reached. What was
    /// kept for a server this one took the place of goes.
    fn remember_server(&mut self, api: &Api) {
        let (id, name) = api.identity().cloned().unwrap_or_default();
        let look = self.connect.looks.get(api.server()).cloned();
        let gone = self.book.remember(Saved { url: api.server().to_owned(), name, id, look, ..Saved::default() }, now());
        if let Some(folder) = &self.folder {
            self.book.save(folder);
            for old in gone.entries {
                keep::forget_server(folder, &old.url);
            }
        }
    }

    /// Something every page may show has changed. The one on screen is asked for again now, the others when they're shown.
    fn changed(&mut self) {
        self.frame_stale = true;
        for entry in &mut self.trail {
            entry.changed = entry.changed.wrapping_add(1);
        }
        self.pull();
        self.pull_frame();
    }

    /// How far this person is in something changed, here or on another device: what a page says of it is out of date. It
    /// comes every few seconds while something plays here, so then the page waits until that ends.
    fn progressed(&mut self) {
        for entry in &mut self.trail {
            entry.changed = entry.changed.wrapping_add(1);
        }
        if self.film.is_none() && matches!(self.screen, Screen::Page) {
            self.pull();
        }
    }

    /// When the page on screen is to be asked for again. One nobody is looking at waits until it is on screen.
    fn page_due(&self) -> Option<Instant> {
        let top = self.trail.last().filter(|top| !top.flying && matches!(self.screen, Screen::Page))?;
        top.again.map(|(due, _)| due)
    }

    fn ask_again(&mut self) {
        if self.page_due().is_some_and(|due| due <= Instant::now())
            && let Some(top) = self.trail.last_mut()
        {
            top.changed = top.changed.wrapping_add(1);
            self.pull();
        }
    }

    /// Adds a place to the trail, and asks for its page.
    fn push(&mut self, route: &str) {
        self.next_id += 1;
        let entry = Entry {
            id: self.next_id,
            route: route.to_owned(),
            page: None,
            changed: 1,
            fresh: 0,
            epoch: 0,
            flying: false,
            form: None,
            problem: None,
            asked: HashSet::new(),
            layer: false,
            by_hand: false,
            world: false,
            again: None,
        };
        // What is on screen stays there until this comes.
        self.opening = self.trail.iter().any(|entry| entry.page.is_some() || entry.is_search()).then_some(entry.id);
        self.trail.push(entry);
        if self.open_search() {
            // There is no page to wait for.
            self.opening = None;
        }
        self.let_go();
        self.pull();
    }

    /// Lets the oldest pages go when there are too many, and the oldest places when there are far too many.
    fn let_go(&mut self) {
        let mut kept = self.trail.iter().filter(|entry| entry.page.is_some()).count();
        for entry in &mut self.trail {
            if kept <= KEPT {
                break;
            }
            if entry.page.take().is_some() {
                kept -= 1;
                entry.asked.clear();
                // Asked for again when it's reached.
                entry.changed = entry.changed.wrapping_add(1);
            }
        }
        let extra = self.trail.len().saturating_sub(TRAIL);
        self.trail.drain(..extra);
    }

    /// Asks for the page on top of the trail, if it's out of date, or isn't the shape the window wants now.
    fn pull(&mut self) {
        let (Some(api), Some(viewport)) = (self.api.clone(), self.viewport) else { return };
        let form = form_for(&viewport);
        if self.trail.last().is_some_and(|top| !top.flying) && self.pull_artwork() {
            return;
        }
        let Some(top) = self.trail.last_mut().filter(|top| !top.flying && !top.is_search()) else { return };
        let asked = (form, form == FormFactor::Phone && viewport.size.0 > viewport.size.1);
        if top.page.is_some() && top.form != Some(asked) {
            top.changed = top.changed.wrapping_add(1);
        }
        if top.changed == top.fresh {
            return;
        }
        let (id, started) = (top.id, top.changed);
        let Some(target) = router::resolve(&self.routes, &top.route) else {
            log::error!("{} isn't a page", top.route);
            top.fresh = started;
            return;
        };
        (top.flying, top.form, top.problem) = (true, Some(asked), None);
        let window = self.window(&viewport);
        let folder = self.folder.clone();
        let can_keep = !viewport.tv && self.downloads.allowed();
        // On a touch screen or in a headset of Apple's; a television has its own games screens.
        let app_search = cfg!(any(target_os = "ios", target_os = "visionos")) && !viewport.tv;
        self.work.start(move || {
            let mut from_here = false;
            let result = api.screen_or_kept(folder.as_deref(), &target, window).and_then(|(page, kept)| {
                from_here = kept;
                witty_page::parse(&page).map_err(|error| {
                    log::warn!("A page that can't be read: {error}");
                    "The server's page can't be read. The server or this app may need an update.".to_owned()
                })
            });
            // An album's page also lists its booklet and extras.
            let result = result.map(|mut document| {
                name_page(&mut document);
                if app_search {
                    add_app_search(&mut document);
                }
                if let Some((_, item)) = target.params.iter().find(|(name, _)| *name == "item").filter(|_| !from_here) {
                    api.add_album_extras(item, &mut document);
                }
                if can_keep && !from_here {
                    downloads::add_download_button(&mut document);
                }
                if !from_here {
                    if let Some(library) = crate::shelves::library(&document).map(str::to_owned) {
                        let here = api.library_here(&library, form == FormFactor::Desktop);
                        crate::shelves::arrange(&mut document, &here, &target.query);
                    }
                    crate::titles::arrange(&mut document, api.may());
                    crate::front::arrange(&mut document, api.admin());
                }
                document
            });
            Done::Page { id, started, result: result.map(Box::new), kept: from_here }
        });
    }

    /// Draws everything in this theme from now on, and starts in it the next time.
    fn wear(&mut self, theme: PageTheme) {
        if self.page_theme != theme {
            self.here.set(self.folder.as_deref(), HERE, THEME, theme_json(&theme).into());
            self.page_theme = theme;
        }
    }

    fn module_routes_came(&mut self, account: Option<String>, said: crate::api::ModuleRoutes) {
        use crate::api::ModuleRoutes;
        let Some(api) = &self.api else { return };
        // Asked for by somebody who isn't here any more.
        if api.account().map(str::to_owned) != account {
            return;
        }
        let routes = match said {
            ModuleRoutes::New(routes) => *routes,
            ModuleRoutes::None => Default::default(),
            ModuleRoutes::Same | ModuleRoutes::Unknown => return,
        };
        if let (Some(folder), Some(account)) = (&self.folder, &account) {
            crate::modroutes::save(folder, api.server(), account, &routes);
        }
        self.routes = routes;
    }

    /// Asks for the menu, the server's name and the theme, for this window.
    fn pull_frame(&mut self) {
        let (Some(api), Some(viewport)) = (self.api.clone(), self.viewport) else { return };
        let form = form_for(&viewport);
        let light = viewport.comfort.light;
        if !self.frame_stale && self.frame_form == Some(form) && self.frame_light == light {
            return;
        }
        (self.frame_stale, self.frame_form, self.frame_light) = (false, Some(form), light);
        let window = Window {
            form,
            size: viewport.size,
            scale: viewport.scale,
            views: !viewport.tv && self.modules.available(),
        };
        // The modules' routes go with the menu: a module turned on or off changes both.
        let (asking, etag) = (api.clone(), self.routes.etag.clone());
        self.work.start(move || {
            let account = asking.account().map(str::to_owned);
            Done::ModuleRoutes(account, asking.module_routes(form, &etag))
        });
        self.work.start(move || {
            let menu = api.menu(window).and_then(|json| {
                parse_menu(&json).map(Box::new).map_err(|error| {
                    log::warn!("A menu that can't be read: {error}");
                    "The server's menu can't be read.".to_owned()
                })
            });
            let theme = api.theme(form, light).and_then(|(id, json)| {
                let theme = read_theme(&json).ok_or_else(|| "It has no colors.".to_owned())?;
                let finish = crate::finish::Finish::read(&json, |name| api.theme_file(&id, name).ok());
                Ok(Box::new((theme, typefaces::of(&json, |name| api.theme_file(&id, name)), finish)))
            });
            let server = api.server_info().map(|info| frame::server_name(&info));
            Done::Frame(form, menu, Box::new(server), theme)
        });
    }

    /// Where Back goes first, when it goes to the menu: from a page, with focus not in the menu already.
    fn to_menu(&self) -> Option<NodeId> {
        let chrome = self.chrome.as_ref().filter(|chrome| chrome.back_to_menu() && !chrome.in_world())?;
        (matches!(self.screen, Screen::Page) && !self.in_frame && self.withheld().is_none())
            .then(|| chrome.enter(self.focus_rect))
            .flatten()
    }

    /// Opens a place in the app that a page or button named, if it's one this app has a page for.
    fn go(&mut self, to: &str) {
        let Some(to) = self.whose_link(to) else { return };
        let to = to.as_str();
        if matches!(to, "native:notifications" | "/notifications" | "/settings/notifications") {
            return self.open_notifications();
        }
        if to == "/settings/security" {
            return self.open_security();
        }
        self.reader_save();
        self.tv_part = None;
        if self.tv_go(to) {
            return;
        }
        if to == "native:profiles" {
            self.switch_profile();
            return;
        }
        if to == "native:arrange-menu" {
            _ = self.arrange_the_menu();
            return;
        }
        if to == "native:customise" {
            _ = self.customise();
            return;
        }
        if to == "native:keys" {
            self.keys_sheet = true;
            return;
        }
        if matches!(to, "native:settings" | "/settings") {
            self.open_preferences();
            return;
        }
        if self.page_route(to)
            || self.playback_route(to)
            || self.disc_route(to)
            || self.live_route(to)
            || self.keeping_route(to)
            || self.connect_route(to)
            || self.diagnostics_route(to)
            || self.doing_route(to)
            || self.remote_route(to)
            || self.party_route(to)
            || self.away_route(to)
            || self.photo_route(to)
            || self.reader_route(to)
            || self.gallery_route(to)
            || self.module_route(to)
            || self.search_route(to)
            || self.menu_route(to)
        {
            return;
        }
        if let Some((module, page)) = settings_route(to) {
            self.open_settings(module, page);
            return;
        }
        if router::resolve(&self.routes, to).is_none() && crate::titles::artwork(to).is_none() {
            if self.server_route(to) {
                return;
            }
            // A module's notice may name a page only the web has: the module's own page here, or the list.
            if to.starts_with("/modules/") {
                return match self.routes.stand_in(to) {
                    Some(page) => self.go(&page),
                    None => self.open_notifications(),
                };
            }
            log::warn!("Nothing opens {} yet", to.split('#').next().unwrap_or_default());
            return;
        }
        // One that's still on its way gives way to this.
        if self.opening.take().is_some() {
            self.trail.pop();
        }
        // A page of the settings, and what it leads to, opens over them and not as a place of the menu.
        let inside = self.visiting || self.in_settings();
        if !self.visiting && (self.trail.last().is_some_and(|top| top.route == to) || !inside && self.to_tab(to)) {
            return;
        }
        self.push(to);
    }

    /// Opens a module's settings page over what is on screen.
    fn open_settings(&mut self, module: &str, page: &str) {
        let Some(api) = self.api.clone() else { return };
        if !matches!(self.screen, Screen::Page | Screen::Settings(_)) {
            return;
        }
        self.screen = Screen::Settings(Box::new(Form::open(module, page, api.admin())));
        let (module, page) = (module.to_owned(), page.to_owned());
        self.work.start(move || {
            let loaded = api.module_settings(&module, &page);
            Done::SettingsPage(module, page, loaded)
        });
    }

    /// Asks for what is in a folder of the server's computer, for the folder being picked.
    fn list_folder(&mut self) {
        let (Screen::Settings(form), Some(api)) = (&self.screen, self.api.clone()) else { return };
        let Some(Pick::Folder(pick)) = &form.pick else { return };
        let path = pick.path.clone();
        self.work.start(move || {
            let listing = api.folders(&path);
            Done::Folders(path, listing)
        });
    }

    /// Keeps a value where its row says: on this device, or with the server.
    fn keep_value(&mut self, change: Change) {
        let Screen::Settings(form) = &mut self.screen else { return };
        if change.scope == "device" {
            self.here.set(self.folder.as_deref(), &form.module, &change.key, change.value);
            return;
        }
        let Some(api) = self.api.clone() else { return };
        let module = form.module.clone();
        self.work.start(move || {
            let kept = api.keep_setting(&module, &change.scope, &change.key, &change.value);
            Done::SettingKept(change.key, kept)
        });
    }

    /// Something on a settings page was pressed. `false` when it isn't from there.
    fn forming(&mut self, name: &str, ask: &mut Ask) -> bool {
        let Screen::Settings(form) = &mut self.screen else { return false };
        let mut change = None;
        match name {
            screens::FORM_DONE => {
                self.settle();
                return true;
            }
            screens::PICK_CANCEL => form.pick = None,
            screens::PICK_USE | screens::HEX => change = form.use_pick(),
            screens::FOLDER_UP => {
                if let Some(Pick::Folder(pick)) = &mut form.pick {
                    let to = pick.parent.clone().unwrap_or_default();
                    pick.go(&to);
                }
                self.list_folder();
            }
            _ => {
                if let Some(at) = screens::numbered_by(name, screens::SWATCH) {
                    if let Some(Pick::Colour(pick)) = &mut form.pick {
                        pick.swatch(at);
                    }
                } else if let Some(at) = screens::numbered_by(name, screens::FOLDER) {
                    if let Some(Pick::Folder(pick)) = &mut form.pick
                        && let Some((_, path)) = pick.folders.get(at).cloned()
                    {
                        pick.go(&path);
                    }
                    self.list_folder();
                } else if let Some(at) = screens::numbered_by(name, screens::FORM_CONTROL) {
                    let Some(control) = form.controls().get(at).cloned() else { return false };
                    if control.does == Do::Type {
                        // Return in a field keeps what was typed.
                        change = form.done_typing(control.row);
                    } else {
                        change = form.press(&control);
                        ask.announce(control.spoken.clone());
                    }
                    if matches!(form.pick, Some(Pick::Folder(_))) && control.does == Do::Open {
                        self.list_folder();
                    }
                } else {
                    return false;
                }
            }
        }
        if let Some(change) = change {
            self.keep_value(change);
        }
        true
    }

    /// Asks again for the page that couldn't be had.
    fn retry(&mut self) {
        // A title that didn't start is asked for again.
        if matches!(&self.screen, Screen::Message(words) if self.play_failed.as_ref() == Some(words)) {
            if let Some((item, resume)) = self.play_asked.clone() {
                self.screen = Screen::Loading;
                self.play(item, resume, None);
            }
            return;
        }
        let Some(top) = self.trail.last_mut() else { return };
        top.problem = None;
        top.changed = top.changed.wrapping_add(1);
        self.screen = Screen::Loading;
        self.pull();
    }

    /// Shows what the trail ends in, as after something over it has closed.
    fn settle(&mut self) {
        if let Some(settings) = self.settings_under() {
            self.screen = settings;
            self.module_menus_again();
            return;
        }
        if self.photo_again() || self.gameworld_again() {
            return;
        }
        self.screen = match self.trail.last() {
            None => Screen::Connect { problem: None, busy: false },
            Some(top) if top.is_search() => Screen::Search,
            Some(top) if top.page.is_some() => Screen::Page,
            Some(top) if top.problem.is_some() => Screen::Failed,
            Some(top) if self.opening == Some(top.id) && self.search_under() => Screen::Search,
            Some(top) if self.opening == Some(top.id) => Screen::Page,
            Some(_) => Screen::Loading,
        };
    }

    /// The page on screen.
    /// The page on top of the trail: what a command is about is the page it is pressed on.
    fn top_page(&self) -> Option<&Page> {
        self.trail.iter().rev().find_map(|entry| entry.page.as_deref())
    }

    /// The page on top as the server was asked for it. What it sends may call itself something else: an album's page is
    /// asked for as `detail`, and is `detail-album`.
    fn top_screen(&self) -> String {
        let top = self.trail.iter().rev().find_map(|entry| Some((entry, entry.page.as_deref()?)));
        top.map_or_else(
            || "home".to_owned(),
            |(entry, page)| {
                let asked = router::resolve(&self.routes, &entry.route);
                asked.map_or_else(|| page.document().page.id.clone(), |target| target.page)
            },
        )
    }

    /// What asks for the page on top once more. The server runs a command of the page it sent last, and that is another
    /// one after somebody came back to this.
    fn top_again(&self) -> Option<(router::Target, Window)> {
        let entry = self.trail.iter().rev().find(|entry| entry.page.is_some())?;
        Some((router::resolve(&self.routes, &entry.route)?, self.window(self.viewport.as_ref()?)))
    }

    /// The window as the server is told of it.
    fn window(&self, viewport: &Viewport) -> Window {
        Window {
            form: form_for(viewport),
            size: viewport.size,
            scale: viewport.scale,
            views: !viewport.tv && self.modules.available(),
        }
    }

    /// A button's command: asked about first when its action says to, then sent to the server, which knows every op.
    fn command(&mut self, (op, item, section): (&str, &str, &str), (params, confirm): (&str, &str)) {
        let screen = self.top_screen();
        let Some(pending) = Pending::of((op, item, section), (params, confirm), &screen) else {
            log::warn!("The params of {op} aren't an object");
            return;
        };
        if self.shown_only() {
            let words = self.tv_note();
            self.toast = Some((words.to_owned(), true, Instant::now() + TOAST));
        } else if pending.confirm.trim().is_empty() {
            self.send(pending, false);
        } else {
            self.screen = Screen::Ask(Box::new(pending));
        }
    }

    /// The question was answered yes.
    fn send_confirmed(&mut self) {
        let Screen::Ask(pending) = std::mem::replace(&mut self.screen, Screen::Loading) else { return };
        self.settle();
        self.send(*pending, true);
    }

    fn send(&mut self, pending: Pending, confirmed: bool) {
        let Some(api) = self.api.clone() else { return };
        let again = self.top_again();
        self.work.start(move || {
            let sent = api.command_on(again.as_ref(), &pending.op, &pending.request(confirmed));
            Done::Command(Box::new(pending), sent)
        });
    }

    /// What a command came to: what the Answer asks for, in order, or what went wrong in words.
    fn commanded(&mut self, pending: Pending, result: Result<Box<Answer>, Refused>, ask: &mut Ask) {
        let taken = result.as_ref().is_ok_and(|answer| answer.errors.is_empty());
        self.page_answered(&pending, taken);
        let answer = match result {
            Ok(answer) => answer,
            // A field that is wrong is said with the control it belongs to.
            Err(Refused { words, status: 422, control: Some(control), .. }) => {
                for (control, words) in self.wrong(vec![(control, words)], ask) {
                    self.screen = Screen::Message(format!("{control}: {words}"));
                }
                return;
            }
            Err(Refused { words, .. }) => {
                self.screen = Screen::Message(words);
                return;
            }
        };
        // It may ask for its sections to be read again faster for a while.
        if let Some(page) = self.page_mut() {
            page.answered(&answer.rereads());
        }
        for step in answer.steps() {
            match step {
                Step::Errors(errors) => {
                    let said: Vec<String> = self
                        .wrong(errors, ask)
                        .into_iter()
                        .map(|(control, words)| format!("{control}: {words}"))
                        .collect();
                    if !said.is_empty() {
                        self.screen = Screen::Message(said.join("\n"));
                    }
                    return;
                }
                Step::Set(values) => self.set_controls(&values),
                Step::Replace(nodes) => self.swap_nodes(nodes),
                Step::Refresh(sections) => self.renew(sections),
                Step::Go(action) => self.run(witty_page::Deed { action: *action, ..Default::default() }, ask),
                Step::Close => drop(self.back()),
                Step::Say(words, tone) => {
                    ask.announce(words.clone());
                    self.toast = Some((words, matches!(tone, Tone::Warning | Tone::Error), Instant::now() + TOAST));
                }
            }
        }
        log::debug!("{} ran", pending.op);
    }

    /// Asks again for the page on top, which shows it as it is now.
    fn page_again(&mut self) {
        if let Some(top) = self.trail.last_mut() {
            top.changed = top.changed.wrapping_add(1);
            self.pull();
        }
    }

    fn page(&self) -> Option<&Page> {
        match self.screen {
            Screen::Page if self.withheld().is_some() => None,
            Screen::Page => self.trail.iter().rev().find_map(|entry| entry.page.as_deref()),
            _ => None,
        }
    }

    fn sign_in(&mut self) {
        if self.away_invited(&self.address.clone()) {
            return;
        }
        if self.name.trim().is_empty() && !self.password.is_empty() {
            let words = "Type the name that goes with the password, or leave both empty to see who's watching.";
            self.screen = Screen::Connect { problem: Some(words.to_owned()), busy: false };
            return;
        }
        match address::normalise(&self.address) {
            Ok(server) => self.reach(server, connecting::Next::SignIn),
            Err(wrong) => self.screen = Screen::Connect { problem: Some(wrong.to_string()), busy: false },
        }
    }

    /// Asks which profiles the server offers, for moving this device to another one.
    fn switch_profile(&mut self) {
        let Some(api) = self.api.clone() else { return };
        if !matches!(self.screen, Screen::Page) {
            return;
        }
        self.work.start(move || {
            let listed = api.profiles();
            // Asked now, so the screen knows whether to offer signing out before anyone tries it.
            let kept = api.kept_on_device();
            Done::Profiles(listed.map(|(shown, profiles)| (api, shown, profiles)), true, kept)
        });
    }

    /// Signs this device out, and forgets it here when the server has let it go.
    fn ask_to_sign_out(&mut self) {
        let Some(api) = self.api.clone() else { return };
        if let Screen::Who { busy, problem, .. } = &mut self.screen {
            (*busy, *problem) = (true, None);
        }
        self.work.start(move || Done::Left(api.sign_out(), leaving::Then::Out));
    }

    /// A word on the list of profiles, which can be used again.
    fn say_on_profiles(&mut self, words: &str) {
        if let Screen::Who { busy, problem, .. } = &mut self.screen {
            (*busy, *problem) = (false, Some(words.to_owned()));
        }
    }

    /// A profile of the list was picked: signed in with a tap, or asked for its password first.
    fn pick_profile(&mut self, at: usize) {
        let Screen::Who { api, profiles, busy: false, switching, .. } = &self.screen else { return };
        let Some(profile) = profiles.get(at) else { return };
        // The one this device is signed in as: nothing to move to, so back to where it was.
        if *switching && api.name() == Some(profile.name.as_str()) {
            _ = self.back();
            return;
        }
        if profile.needs_password {
            self.password.clear();
            let asking = Asking {
                api: api.clone(),
                profiles: profiles.clone(),
                at,
                pin: false,
                password: None,
                problem: None,
                busy: false,
                switching: *switching,
            };
            self.screen = Screen::Secret(Box::new(asking));
            return;
        }
        let picked =
            Picked { profiles: profiles.clone(), at, password: None, pin: None, code: None, switching: *switching };
        self.enter(api.clone(), picked);
    }

    /// The password or PIN that was typed is what the profile is entered with.
    fn enter_secret(&mut self) {
        let Screen::Secret(asking) = &mut self.screen else { return };
        if asking.busy {
            return;
        }
        let typed = std::mem::take(&mut self.password);
        let (password, pin) = if asking.pin { (asking.password.clone(), Some(typed)) } else { (Some(typed), None) };
        let (profiles, switching) = (asking.profiles.clone(), asking.switching);
        let picked = Picked { profiles, at: asking.at, password, pin, code: None, switching };
        asking.busy = true;
        let api = asking.api.clone();
        self.enter(api, picked);
    }

    fn enter(&mut self, api: Api, picked: Picked) {
        if let Screen::Who { busy, .. } = &mut self.screen {
            *busy = true;
        }
        let name = picked.profiles[picked.at].name.clone();
        self.work.start(move || {
            let mut api = api;
            let (password, pin) = (picked.password.as_deref(), picked.pin.as_deref());
            let answer = if picked.switching {
                api.switch(&name, password, pin, picked.code.as_deref()).map(|answer| match answer {
                    Switch::Done => Entered::Done,
                    Switch::CodeNeeded => Entered::Code,
                    Switch::CodeWrong => Entered::CodeWrong,
                    Switch::PinNeeded => Entered::Pin,
                })
            } else {
                api.sign_in(&name, password, picked.code.as_deref()).map(|answer| match answer {
                    SignIn::Done => Entered::Done,
                    SignIn::CodeNeeded => Entered::Code,
                    SignIn::CodeWrong => Entered::CodeWrong,
                })
            };
            Done::Picked(answer.map(|answer| (api, answer)), Box::new(picked))
        });
    }

    /// Signs in again with the code that was typed.
    fn verify(&mut self) {
        let Screen::Code { api, busy, .. } = &mut self.screen else { return };
        let code = self.code.trim().to_owned();
        if *busy || code.is_empty() {
            return;
        }
        *busy = true;
        let mut api = api.clone();
        // A profile that was picked: the same is asked again, with the code.
        if let Some(mut picked) = self.connect.take_picked() {
            picked.code = Some(code);
            return self.enter(api, *picked);
        }
        let (name, password) = (self.name.trim().to_owned(), self.password.clone());
        self.work.start(move || {
            let step = api.sign_in(&name, typed(&password), Some(&code));
            Done::SignedIn(step.map(|step| (api, step)))
        });
    }

    /// Asks the server for a code, for a device that's no good for typing on.
    fn pair(&mut self) {
        self.paired_from = match &self.screen {
            Screen::Who { api, profiles, switching, .. } => Some((api.clone(), profiles.clone(), *switching)),
            _ => None,
        };
        match address::normalise(&self.address) {
            Ok(server) => self.reach(server, connecting::Next::Pair),
            Err(wrong) => self.screen = Screen::Connect { problem: Some(wrong.to_string()), busy: false },
        }
    }

    /// Goes back one step: out of what's over a page, or to the page before. `false` when there's nowhere to go.
    /// Opens or closes the sheet of the page's dock.
    fn options(&mut self, open: bool) {
        if let Some(page) = self.trail.iter_mut().rev().find_map(|entry| entry.page.as_deref_mut()) {
            page.set_options(open);
        }
    }

    fn back(&mut self) -> bool {
        if std::mem::take(&mut self.keys_sheet) {
            return true;
        }
        if self.sure_back() {
            return true;
        }
        if matches!(self.screen, Screen::Language(_)) {
            return self.language_back();
        }
        // Escape, or Back, puts the offer to carry on away, as its Not now does.
        if matches!(self.screen, Screen::Page) && self.bar_nodes.contains(&NodeId::of(BAR_DISMISS)) {
            self.put_offer_away();
            return true;
        }
        if matches!(self.screen, Screen::Module(_)) {
            return self.module_back();
        }
        if matches!(self.screen, Screen::Reader(_)) {
            return self.reader_back();
        }
        if self.share_back() {
            return true;
        }
        if matches!(self.screen, Screen::Gallery(_)) {
            return self.gallery_back();
        }
        if matches!(self.screen, Screen::GameWorld(_)) {
            return self.gameworld_back();
        }
        if self.photo_back() {
            return true;
        }
        if matches!(self.screen, Screen::Player)
            && let Some(film) = &mut self.film
            && std::mem::take(&mut film.options)
        {
            // The buttons may have been due to go meanwhile: the one that opened it is there to go back to.
            film.show_controls();
            return true;
        }
        // From a page that the diagnostics opened, to them again.
        if matches!(self.screen, Screen::Own)
            && let Some(under) = self.own_under.take()
        {
            self.screen = *under;
            return true;
        }
        if self.hear_back() || self.tv_part.take().is_some() {
            return true;
        }
        // From a code that was asked for among the profiles, to the profiles again.
        if matches!(self.screen, Screen::Pair(_) | Screen::Status(_))
            && let Some((api, profiles, switching)) = self.paired_from.take()
        {
            self.screen = Screen::Who { api, profiles, problem: None, busy: false, switching };
            return true;
        }
        if self.connect_back() {
            return true;
        }
        if matches!(self.screen, Screen::Disc) {
            self.disc_back();
            return true;
        }
        if matches!(self.screen, Screen::Game) {
            self.game_back();
            return true;
        }
        if matches!(self.screen, Screen::Live) {
            self.live_back();
            return true;
        }
        // At a world's first page, Back leaves the world.
        if matches!(self.screen, Screen::Page) && self.page().is_some_and(worlds::at_home) {
            self.leave_world();
            return true;
        }
        // A television waiting for its server: Back goes to choose another.
        if self.tv && self.offline.is_some() && matches!(self.screen, Screen::Downloads(_)) && self.trail.is_empty() {
            self.offline = None;
            self.downloads.set_account(None, None);
            self.screen = Screen::Connect { problem: None, busy: false };
            return true;
        }
        // On what is kept, with no server to go back to, Back leaves the app.
        if matches!(self.screen, Screen::Downloads(_)) && self.trail.is_empty() {
            return false;
        }
        let from_a_copy =
            matches!(self.screen, Screen::Player) && self.film.as_ref().is_some_and(|film| film.local.is_some());
        // The dock's sheet closes first.
        if matches!(self.screen, Screen::Page) && self.page().is_some_and(Page::options_open) {
            self.options(false);
            return true;
        }
        // The sheet goes first, and the film goes on.
        if matches!(self.screen, Screen::Player)
            && let Some(film) = &mut self.film
            && film.sheet.take().is_some()
        {
            film.show_controls();
            return true;
        }
        if self.back_in_credits() {
            return true;
        }
        if matches!(self.screen, Screen::Diagnostics(_)) {
            return self.diag_back();
        }
        if matches!(self.screen, Screen::Remote(_)) {
            return self.remote_back();
        }
        if self.leave_party_screen() || self.away_back() {
            return true;
        }
        // A page of the settings goes back to the one it was opened from.
        if let Screen::Preferences(view) = &mut self.screen
            && view.back()
        {
            return true;
        }
        // What is being picked closes first.
        if let Screen::Settings(form) = &mut self.screen
            && form.pick.take().is_some()
        {
            return true;
        }
        // From a password, to the profiles again.
        if let Screen::Secret(asking) = &self.screen {
            let Asking { api, profiles, switching, .. } = &**asking;
            self.screen = Screen::Who {
                api: api.clone(),
                profiles: profiles.clone(),
                problem: None,
                busy: false,
                switching: *switching,
            };
            self.password.clear();
            return true;
        }
        // The sign-in step goes back to the start page, and there is nothing before that until somebody is signed in.
        if matches!(self.screen, Screen::Connect { .. }) {
            self.choose_server();
            return true;
        }
        if matches!(self.screen, Screen::Servers(_)) && self.api.is_none() {
            return false;
        }
        // With a remote, Back over a playing film first takes the controls away.
        if self.tv
            && matches!(self.screen, Screen::Player)
            && let Some(film) = &mut self.film
            && !film.audio_only
            && film.status.state == State::Playing
            && film.controls_until.take().is_some()
        {
            return true;
        }
        match &self.screen {
            // Music goes on in the bar over the page; a film stops.
            Screen::Player if self.film.as_ref().is_some_and(|film| film.audio_only || self.viewing.corner_on_back) => {
                self.save();
                self.show = None;
                if let Some(film) = &mut self.film {
                    film.view.corner = !film.audio_only;
                }
            }
            Screen::Player => self.stop_film(),
            Screen::Message(_)
            | Screen::Ask(_)
            | Screen::Pair(_)
            | Screen::Customise(_)
            | Screen::Settings(_)
            | Screen::Preferences(_)
            | Screen::Who { .. }
            | Screen::Servers(_)
            | Screen::Downloads(_)
            | Screen::Sizes(_)
            | Screen::Photo(_)
            | Screen::Reader(_)
            | Screen::Gallery(_)
            | Screen::GameWorld(_)
            | Screen::Own
            | Screen::Module(_)
            | Screen::Diagnostics(_)
            | Screen::Remote(_)
            | Screen::Party(_)
            | Screen::Away(_) => {}
            // Back to the first step, with what was typed kept.
            Screen::Code { .. } => {
                self.code.clear();
                self.connect.take_picked();
            }
            Screen::Page | Screen::Loading | Screen::Search if self.trail.len() > 1 => drop(self.leave_top()),
            // Home itself couldn't be had: there's only signing in again.
            Screen::Failed if self.trail.len() <= 1 => self.trail.clear(),
            Screen::Failed => drop(self.leave_top()),
            _ => return false,
        }
        // From a copy that was played, back to the list it was played from.
        if from_a_copy {
            self.open_downloads();
            return true;
        }
        self.settle();
        true
    }

    /// Takes the place on top off the trail. A page that was still on its way is no longer wanted.
    fn leave_top(&mut self) -> Option<Entry> {
        let top = self.trail.pop()?;
        if self.opening == Some(top.id) {
            self.opening = None;
        }
        Some(top)
    }

    /// Tells the server the film is over, so it can stop its work on it.
    fn end(&self) {
        let (Some(film), Some(api)) = (&self.film, self.api.clone()) else { return };
        let playback = film.playback.clone();
        // A copy on this device has no playing on the server to end.
        if playback.is_empty() {
            return;
        }
        // A module's stream says where it got to first.
        let last = self.stream_report(None);
        self.work.start(move || {
            if let Some((session, body)) = last
                && let Err(error) = api.play_report(&session, &body)
            {
                log::info!("The server didn't hear how far it is: {error}");
            }
            if let Err(error) = api.stop(&playback) {
                log::warn!("The server didn't hear that the movie is over: {error}");
            }
            Done::Saved
        });
    }

    /// Stops what plays, in the full player or in the bar, and lets it go.
    fn stop_film(&mut self) {
        if self.film.is_none() {
            return;
        }
        self.save();
        if let Some(player) = &mut self.player {
            player.stop();
        }
        self.end();
        self.forget_place();
        self.film = None;
        self.show = None;
        self.hear_ended();
        self.tend_downloads();
        if matches!(self.screen, Screen::Player) {
            self.settle();
        }
        self.pull_others();
    }

    /// Whether what stopped is a stream the server can't make.
    fn cannot_be_played(&self) -> bool {
        let error = self.player.as_ref().and_then(|player| player.snapshot().error);
        error.is_some_and(|words| witty_player::unplayable(&words))
    }

    /// Plays a title. `known` is what it is called, when that is known already.
    fn play(&mut self, item: String, resume: bool, known: Option<Named>) {
        let Some(api) = self.api.clone() else { return };
        if self.over_limit() {
            return;
        }
        let want = Session::request(self.viewing.of(&item), &self.viewing);
        (self.play_asked, self.play_failed) = (Some((item.clone(), resume)), None);
        self.work.start(move || {
            let playback = api.play(&item, resume, want, None).map(|playback| {
                let mut named =
                    known.unwrap_or_else(|| Named { title: api.title(&item).unwrap_or_default(), ..Named::default() });
                if playback.has_video && named.series.is_none() {
                    named.series = api.series(&item);
                }
                // A title started from its page comes with no picture, and the lock screen shows one.
                if named.picture.is_none() {
                    named.picture = api.art(&item);
                }
                (playback, named)
            });
            // Read on the page of a book says play as well, and the server has nothing to play for it.
            if playback.is_err() && api.is_read(&item) {
                return Done::Read(item);
            }
            Done::Playback(item, playback)
        });
    }

    /// Opens what the server answered. `show` puts the full player up for it: music that goes on from another title
    /// stays where it plays.
    fn start(&mut self, item: String, playback: Playback, named: Named, show: bool) {
        // A disc or a game is played by its module, and the server says where instead of sending a film.
        let by_module = |route: &&str| route.starts_with(crate::disc::ROUTE) || route.starts_with(crate::modview::GAME);
        if let Some(route) = playback.route.as_deref().filter(by_module) {
            self.remote_loudness(&item);
            let rules = self.filters_for(false);
            if route.starts_with(crate::disc::ROUTE) && video::filters::hides_any(playback.filters.as_deref(), &rules) {
                let words = "This disc has parts your content filters are for. They do nothing on a disc.";
                self.toast = Some((words.into(), true, Instant::now() + TOAST));
            }
            return self.go(route);
        }
        self.end_disc(false);
        let old =
            self.film.as_ref().map(|film| film.playback.clone()).filter(|old| !old.is_empty() && *old != playback.id);
        self.hear_engine(!playback.has_video);
        self.remote_loudness(&item);
        self.around_starting(&item, !playback.has_video);
        // A copy on this device has no name of the server's.
        let own = playback.id.is_empty();
        let mut view = Session::open(&playback, &self.viewing, &item, false, self.filters_for(own));
        view.chooses = !own && self.api.as_ref().is_some_and(Api::grown_up);
        let opened = match &mut self.player {
            Some(player) => {
                player.set_speed(self.habits.speed.min(fastest(playback.max_speed_percent)));
                let at = self.party.place_of(&item).or_else(|| self.remote.place_of(&item));
                let at = at.unwrap_or(playback.position_ms as f64 / 1000.0);
                let at = view.filterer.allowed(at, false, playback.runtime_ms.map(|all| all as f64 / 1000.0));
                view.muted = view.filterer.at(at, 1.0).mute;
                view.sent(0.0, at, Instant::now());
                player.mute(self.muted || view.muted);
                player.open(playback.url.expose(), at)
            }
            None => Err(self.no_player.clone()),
        };
        self.away_planned();
        let now = Instant::now();
        match opened {
            Ok(()) => {
                // What played before is over, and the server is told.
                if let (Some(old), Some(api)) = (old, self.api.clone()) {
                    self.work.start(move || {
                        if let Err(error) = api.stop(&old) {
                            log::warn!("The server didn't hear that the title is over: {error}");
                        }
                        Done::Saved
                    });
                }
                let audio_only = !playback.has_video;
                let stay = view.stay;
                self.film = Some(Film {
                    item,
                    audio_only,
                    url: playback.url.expose().to_owned(),
                    declined: false,
                    audio: playback.audio_tracks,
                    subtitles: playback.subtitle_tracks,
                    applied: false,
                    speed: self.habits.speed.min(fastest(playback.max_speed_percent)),
                    fastest: fastest(playback.max_speed_percent),
                    sheet: None,
                    playback: playback.id,
                    local: None,
                    duration: playback.runtime_ms.map(|all| all as f64 / 1000.0),
                    status: Status::default(),
                    controls_until: Some(now + stay),
                    saved: now,
                    told_paused: false,
                    next_tick: now + TICK,
                    captions: Vec::new(),
                    title: named.title,
                    series: named.series,
                    subtitle: named.subtitle,
                    picture: named.picture,
                    next: playback.next,
                    up: Up::Waiting,
                    advancing: false,
                    view,
                    view_at: None,
                    hushed: false,
                    taps: Default::default(),
                    options: false,
                });
                let corner = self.resumed();
                // Coming back to where one was: it stands paused there until OK is pressed.
                if self.waits_paused.take().is_some_and(|item| self.film.as_ref().is_some_and(|film| film.item == item))
                    && let (Some(film), Some(player)) = (&mut self.film, &mut self.player)
                {
                    player.pause();
                    film.status = player.status();
                    film.show_controls();
                }
                // Sound alone has no picture for a set.
                self.host.casting &= !audio_only;
                let cast = self.host.casting;
                if !corner && !cast && (show || !audio_only || matches!(self.screen, Screen::Player)) {
                    self.photo_below();
                    self.screen = Screen::Player;
                }
            }
            Err(problem) => {
                (self.film, self.host.casting) = (None, false);
                self.screen = Screen::Message(problem);
            }
        }
        // Music has the visualizer behind it. Its files are asked for once, the first time.
        self.show = None;
        if matches!(self.screen, Screen::Player) && self.film.as_ref().is_some_and(|film| film.audio_only) {
            if !self.pack_asked
                && let Some(api) = self.api.clone()
            {
                self.pack_asked = true;
                self.work.start(move || Done::Visualizer(visualizer::load(&api).map(Box::new)));
            }
            self.show_if_music();
        }
        self.hear_started();
    }

    fn ordered_next(&self, scene: &Scene, from: NodeId, direction: Direction) -> Option<NodeId> {
        if self.tv_over() {
            return None;
        }
        if let Some(to) = self.tv_next(scene, from, direction) {
            return Some(to);
        }
        if matches!(self.screen, Screen::Disc) {
            return self.disc_next(scene, from, direction);
        }
        if matches!(self.screen, Screen::Search) {
            return screens::search::next(scene, from, direction);
        }
        // These cover the page they were opened from: the order of their own stops says where focus goes.
        if matches!(
            self.screen,
            Screen::Photo(_) | Screen::Module(_) | Screen::Reader(_) | Screen::Gallery(_) | Screen::GameWorld(_) | Screen::Live | Screen::Game
                | Screen::Who { .. }
        ) {
            return None;
        }
        if let Some(to) = self.live_next(scene, from, direction) {
            return Some(to);
        }
        let page = self.page()?;
        // What is open over the page holds focus.
        if page.is_asking() {
            return page.next(scene, from, direction);
        }
        let rect = |id: NodeId| scene.node(id).map(|node| scene.on_screen(node).0).unwrap_or_default();
        // Along the buttons of the bar, and up out of it into the page.
        if let Some(at) = self.bar_nodes.iter().position(|id| *id == from) {
            return match direction {
                Direction::Left | Direction::Previous => {
                    at.checked_sub(1).and_then(|before| self.bar_nodes.get(before)).copied().or(Some(from))
                }
                Direction::Right | Direction::Next => self.bar_nodes.get(at + 1).copied().or(Some(from)),
                Direction::Up => page.towards(scene, rect(from), direction).or(Some(from)),
                Direction::Down => Some(from),
            };
        }
        if let Some(to) = from_the_end(scene, from, direction) {
            return Some(to);
        }
        let found = self.found_in_page(scene, from, direction);
        if direction != Direction::Down {
            return found;
        }
        // Down never goes back up. Where the page has nothing lower: the buttons at its end, and then the bar.
        let below = |to: NodeId| to != from && rect(to).y > rect(from).y + 1.0;
        if found.is_some_and(below) {
            return found;
        }
        let at_end = |node: &witty_scene::Node| node.focus.as_ref().is_some_and(|focus| matches!(focus.group.as_deref(), Some("foot" | "page/foot")));
        let lower = scene.nodes.iter().filter(|node| at_end(node) && below(node.id)).map(|node| node.id);
        // Last of all the view in the corner, which nothing else on the page may lead to.
        let in_corner = |node: &witty_scene::Node| {
            node.focus.as_ref().is_some_and(|focus| focus.group.as_deref() == Some("frame.corner"))
        };
        let corner = scene.nodes.iter().filter(|node| in_corner(node));
        let corner = corner.min_by_key(|node| node.focus.as_ref().map(|focus| focus.order));
        lower
            .min_by(|a, b| (rect(*a).y, rect(*a).x).partial_cmp(&(rect(*b).y, rect(*b).x)).unwrap_or(std::cmp::Ordering::Equal))
            .or_else(|| self.bar_nodes.first().copied())
            .or_else(|| corner.map(|node| node.id).filter(|_| !scene.node(from).is_some_and(in_corner)))
            .or(found.map(|_| from))
    }

    /// Where focus goes from a place on the page, by the page and the frame around it.
    fn found_in_page(&self, scene: &Scene, from: NodeId, direction: Direction) -> Option<NodeId> {
        let page = self.page()?;
        let Some(chrome) = self.chrome.as_ref().filter(|chrome| chrome.is_shown()) else {
            return page.next(scene, from, direction);
        };
        let rect = |id: NodeId| scene.node(id).map(|node| scene.on_screen(node).0).unwrap_or_default();
        // Staying where it is says there's nowhere to go, which the shell's own order would otherwise find.
        let stay = || (direction != Direction::Next && direction != Direction::Previous).then_some(from);
        match chrome.stop_of(from) {
            // In a world the page lies between the way back and the menu.
            Some(stop) => chrome
                .leaves(stop, direction)
                .then(|| page.towards(scene, rect(from), direction))
                .flatten()
                .or_else(|| chrome.next(stop, direction))
                .or_else(|| {
                    // Out of the frame, into the page it lies beside.
                    let out = chrome.edge().and_then(against) == Some(direction);
                    out.then(|| self.tv_into(scene, direction).or_else(|| page.towards(scene, rect(from), direction))).flatten()
                })
                .or_else(stay),
            None => page
                .next(scene, from, direction)
                .or_else(|| {
                    chrome.leads(direction).then(|| chrome.enter_towards(rect(from), direction)).flatten()
                })
                .or_else(|| page.stray(scene, from, direction))
                .or_else(stay),
        }
    }

    /// A picture is seen, or soon will be: asks for it when it isn't here.
    fn fetch_picture(&mut self, url: &str, width: u32, height: u32) {
        if !self.artwork.showing(url) || url.starts_with(connecting::LOCAL) || self.reader_picture(url, width, height) {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        let url = url.to_owned();
        // Some pictures are made from another one, whose address follows what is made of it.
        use crate::screens::music::{GLOW, MIRROR, SOFT};
        type Made = fn(&[u8], u32, u32) -> Option<Arc<Pixmap>>;
        let made: [(&str, Made); 3] =
            [(MIRROR, decode_reflection), (SOFT, crate::artwork::decode_soft), (GLOW, crate::artwork::decode_glow)];
        let (of, decode) = made
            .into_iter()
            .find_map(|(prefix, make)| Some((url.strip_prefix(prefix)?, make)))
            .unwrap_or((url.as_str(), decode as Made));
        let asked = logo_for(of, light(self.theme.background));
        self.work.picture(move || {
            let bytes = api.fetch(&asked).map_err(|error| log::warn!("No picture: {error}")).ok();
            let picture = bytes.and_then(|bytes| decode(&bytes, width, height));
            Done::Picture(url, picture)
        });
    }

    /// What the bar over the page is to say, if there is one: what plays, or else what another device plays.
    fn bar(&self) -> Option<BarWords> {
        let picture = |id: &Option<String>| id.as_deref().and_then(|id| self.api.as_ref()?.picture_url(id));
        if let Some(film) = &self.film {
            let steps = self.queue.as_ref().filter(|queue| queue::is_playing(queue, &film.item)).map(queue::steps);
            let steps = steps.or_else(|| self.stream_steps());
            return Some(BarWords {
                device: None,
                title: if film.title.is_empty() { "Playing".to_owned() } else { film.title.clone() },
                subtitle: film.subtitle.clone().filter(|sub| !sub.is_empty()),
                picture: picture(&film.picture),
                paused: film.status.state == State::Paused,
                steps,
                done: film.status.duration.or(film.duration).filter(|all| *all > 0.0)
                    .map(|all| (film.status.position / all).clamp(0.0, 1.0) as f32),
                extras: self.hear_bar_extras(),
            });
        }
        let other = self.offered_elsewhere()?;
        let current = other.current.as_ref()?;
        Some(BarWords {
            device: Some(other.device_name.clone()),
            title: current.title.clone(),
            subtitle: current.subtitle.clone().filter(|sub| !sub.is_empty()),
            picture: picture(&current.picture),
            paused: false,
            steps: None,
            done: None,
            extras: None,
        })
    }

    /// The other sign-in whose title is offered here: none that was put away for this profile.
    fn offered_elsewhere(&self) -> Option<&QueueSummary> {
        let away = self.put_away_offers();
        self.others.iter().find(|other| other.current.as_ref().is_some_and(|now| !away.contains(&offer_name(now))))
    }

    fn put_away_key(&self) -> String {
        format!("offers {}", self.api.as_ref().and_then(Api::account).unwrap_or_default())
    }

    fn put_away_offers(&self) -> Vec<String> {
        let kept = self.here.get("app", &self.put_away_key()).cloned();
        kept.and_then(|kept| serde_json::from_value(kept).ok()).unwrap_or_default()
    }

    /// The offer to carry on with this title isn't made again.
    fn put_offer_away(&mut self) {
        let Some(item) = self.offered_elsewhere().and_then(|other| other.current.as_ref().map(offer_name)) else {
            return;
        };
        let mut away = self.put_away_offers();
        away.push(item);
        // The newest are enough.
        let old = away.len().saturating_sub(50);
        let key = self.put_away_key();
        self.here.set(self.folder.as_deref(), "app", &key, serde_json::json!(away[old..]));
    }

    /// The queue, asked for in full.
    fn pull_queue(&mut self) {
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || Done::Queue(api.queue()));
    }

    /// What the other sign-ins play, to carry on from. Only asked while nothing plays here.
    fn pull_others(&mut self) {
        let Some(api) = self.api.clone().filter(|_| self.film.is_none()) else { return };
        self.work.start(move || Done::Others(api.queues()));
    }

    /// Keeps a queue the server sent, unless a newer one is already kept.
    fn take_queue(&mut self, queue: Queue) {
        if self.queue.as_ref().is_none_or(|have| queue.version >= have.version) {
            self.queue = Some(queue);
        }
    }

    /// Asks for a change to the queue. Changes go one at a time, each at the version the one before made.
    fn edit_queue(&mut self, change: Edit, then: Then) {
        self.queue_note = None;
        self.edits.push_back((change, then));
        self.send_edits();
    }

    fn send_edits(&mut self) {
        if self.editing {
            return;
        }
        let (Some(api), Some((change, then))) = (self.api.clone(), self.edits.pop_front()) else { return };
        let version = self.queue.as_ref().map_or(0, |queue| queue.version);
        self.editing = true;
        self.work.start(move || Done::Queued(api.edit_queue(version, &change), then));
    }

    /// A change to the queue was answered.
    fn queued(&mut self, result: Result<queue::Made, String>, then: Then, ask: &mut Ask) {
        self.editing = false;
        match result {
            Ok(made) => {
                self.take_queue(made.queue);
                if let Some(said) = made.said {
                    self.queue_note = Some(said.to_owned());
                    ask.announce(said);
                } else if let Then::Play { resume } = then
                    && let Some(entry) = self.queue.as_ref().and_then(queue::current)
                {
                    let (item, named) = (entry.item_id.clone(), Named::of(entry));
                    self.play(item, resume, Some(named));
                }
            }
            Err(problem) => {
                ask.announce(problem.clone());
                self.queue_note = Some(problem);
            }
        }
        self.send_edits();
    }

    /// Goes to the next or the previous entry of the queue, which the server works out, and plays it.
    fn advance(&mut self, direction: QueueDirection) {
        let next = matches!(direction, QueueDirection::Next);
        if self.party_takes(PartyCommand::new(if next { "next" } else { "previous" })) {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        let Some(from) = self.queue.as_ref().and_then(|queue| queue.current.clone()) else { return };
        let advancing = match &mut self.film {
            Some(film) => &mut film.advancing,
            None if self.disc.is_some() => &mut self.disc_advancing,
            None => return,
        };
        if std::mem::replace(advancing, true) {
            return;
        }
        self.work.start(move || Done::Advanced(api.advance(direction, &from)));
    }

    /// The queue answered to going to another entry.
    fn advanced(&mut self, result: Result<QueueAdvance, String>, ask: &mut Ask) {
        self.disc_advancing = false;
        let ended = match &mut self.film {
            Some(film) => {
                film.advancing = false;
                film.status.state == State::Ended
            }
            None if self.disc.is_some() => false,
            None => return,
        };
        match result {
            Ok(QueueAdvance { queue, playback: Some(playback), .. }) => {
                self.take_queue(queue);
                let found =
                    self.queue.as_ref().and_then(queue::current).map(|entry| (entry.item_id.clone(), Named::of(entry)));
                match found {
                    Some((item, named)) => self.start(item, playback, named, false),
                    None => self.stop_film(),
                }
            }
            // At the end of the queue, or another device moved on first: this one is done.
            Ok(QueueAdvance { queue, .. }) => {
                self.take_queue(queue);
                if ended {
                    self.stop_film();
                }
            }
            Err(problem) => {
                ask.announce(problem.clone());
                if ended {
                    self.stop_film();
                    self.screen = Screen::Message(problem);
                }
            }
        }
    }

    /// The title is over: on to what comes next, or the end.
    fn finished(&mut self) {
        // The room says what comes next.
        if self.in_party() {
            return;
        }
        // What comes next of a module's is asked for once: it replaces what is over.
        if self.stream_steps().is_some_and(|steps| steps.next) && !self.sleeps_here() {
            if self.film.as_mut().is_some_and(|film| !std::mem::replace(&mut film.advancing, true)) {
                self.save_stream(Some(true));
                self.stream_step(PlayAsk::Next);
            }
            return;
        }
        self.save_stream(Some(true));
        if self.hear_finished() {
            return;
        }
        let Some(film) = &mut self.film else { return };
        if film.advancing || film.view.over.is_some() || self.playing.asking.is_some() {
            return;
        }
        let (item, cancelled, next) = (film.item.clone(), film.up == Up::Cancelled, film.next.clone());
        self.save();
        if self.sleeps_here() || cancelled {
            return if self.stay_over() { () } else { self.stop_film() };
        }
        if self.asks_first(&item) {
            return;
        }
        if self.queue.as_ref().is_some_and(|queue| queue::is_playing(queue, &item)) {
            return self.advance(QueueDirection::Next);
        }
        match next.filter(|next| next.autoplay) {
            Some(next) => self.play_next_up(&next),
            None if self.stay_over() => {}
            None => self.stop_film(),
        }
    }

    /// Plays what the server said comes next, when it isn't an entry of the queue.
    fn play_next_up(&mut self, next: &NextUp) {
        if let Some(film) = &mut self.film {
            film.advancing = true;
        }
        self.play(next.item_id.clone(), false, Some(Named::next(next)));
    }

    /// "Play now" on the card: what plays next, without waiting.
    fn next_now(&mut self) {
        if self.party_takes(PartyCommand::new("next")) {
            return;
        }
        let Some(film) = &self.film else { return };
        let (item, next) = (film.item.clone(), film.next.clone());
        // What was only suggested, when that is what the card offers.
        let suggested = film.view.suggest.as_ref().and_then(|over| over.next.first()).cloned();
        self.save();
        if let Some(one) = suggested {
            return self.play(one.item, true, Some(Named { title: one.title, ..Named::default() }));
        }
        if self.queue.as_ref().is_some_and(|queue| queue::is_playing(queue, &item)) {
            self.advance(QueueDirection::Next);
        } else if let Some(next) = next {
            self.play_next_up(&next);
        }
    }

    /// Previous: within the first seconds back an entry, and after that the title again.
    fn previous(&mut self) {
        let Some(film) = &self.film else { return };
        let position = film.status.position;
        if queue::previous_or_restart(position) == queue::Previous::Entry && self.stream_step(PlayAsk::Previous) {
            return;
        }
        let Some(film) = &self.film else { return };
        let can = self
            .queue
            .as_ref()
            .is_some_and(|queue| queue::is_playing(queue, &film.item) && queue::steps(queue).previous);
        if can && queue::previous_or_restart(position) == queue::Previous::Entry {
            self.advance(QueueDirection::Previous);
        } else {
            self.seek_seconds(0.0);
        }
    }

    /// Next: the queue's next entry, where there is one.
    fn next_entry(&mut self) {
        if self.stream_step(PlayAsk::Next) {
            return;
        }
        let Some(film) = &self.film else { return };
        if self.queue.as_ref().is_some_and(|queue| queue::is_playing(queue, &film.item) && queue::steps(queue).next) {
            self.advance(QueueDirection::Next);
        } else if let Some(next) = film.next.clone().filter(|_| !film.audio_only) {
            self.save();
            self.play_next_up(&next);
        }
    }

    /// A button of an entry in the Up next tab.
    fn entry_pressed(&mut self, button: EntryButton, at: usize, ask: &mut Ask) {
        let Some(entry) = self.queue.as_ref().and_then(|queue| queue.items.get(at)).map(|entry| entry.entry_id.clone())
        else {
            return;
        };
        let Some(queue) = &self.queue else { return };
        match button {
            EntryButton::Play if queue.current.as_deref() != Some(entry.as_str()) => {
                self.edit_queue(Edit::Play { entry }, Then::Play { resume: false });
            }
            EntryButton::Play => {}
            EntryButton::Up | EntryButton::Down => {
                let by = if button == EntryButton::Up { -1 } else { 1 };
                if let Some(index) = queue::moved(queue, &entry, by) {
                    let words = queue.items.get(at).map(queue::line).unwrap_or_default();
                    ask.announce(format!("Moved {words} {}", if by < 0 { "up" } else { "down" }));
                    self.edit_queue(Edit::Move { entry, index }, Then::Nothing);
                }
            }
            EntryButton::Remove => {
                let words = queue.items.get(at).map(queue::line).unwrap_or_default();
                ask.announce(format!("Removed {words}"));
                self.edit_queue(Edit::Remove { entry }, Then::Nothing);
            }
        }
    }

    fn save(&mut self) {
        if let Some(film) = &mut self.film {
            film.saved = Instant::now();
            film.told_paused = film.status.state == State::Paused;
        }
        if self.save_stream(None) {
            return;
        }
        let Some(film) = &mut self.film else { return };
        let (item, position, local) = (film.item.clone(), film.status.position, film.local.clone());
        let paused = film.told_paused;
        // A stream that is no title has no place to keep.
        if position < SAVE_NOT_BEFORE || item.is_empty() {
            return;
        }
        // Where a copy on this device got to is kept at once, and sent when there is a server to tell.
        if let Some(copy) = &local {
            self.downloads.played(copy, position);
        }
        let Some(api) = self.api.clone() else { return };
        let downloads = self.downloads.clone();
        self.work.start(move || {
            match api.progress(&item, position, Some(paused)) {
                Ok(()) => {
                    if let Some(copy) = local {
                        downloads.synced(&copy, position);
                    }
                }
                Err(error) => log::warn!("The place in the movie wasn't saved: {error}"),
            }
            Done::Saved
        });
    }

    /// Reads the player, saves the place now and then, and hides controls nobody is using.
    fn tick(&mut self) {
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        let now = Instant::now();
        if now < film.next_tick {
            return;
        }
        film.status = player.status();
        log::debug!("{:?}", film.status);
        if film.status.state == State::Playing
            && film.sheet.is_none()
            && film.controls_until.is_some_and(|until| until <= now)
        {
            film.controls_until = None;
        }
        // Near the end, what plays next is counted down to, when the server says it goes on by itself.
        if let (Up::Waiting, Some(next), Some(all)) = (film.up, &film.next, film.status.duration.or(film.duration)) {
            let left = (all - film.status.position).max(0.0);
            if next.autoplay
                && next.countdown_sec > 0
                && film.status.state == State::Playing
                && left <= film.offer_before(next)
            {
                film.up = Up::Counting(now + Duration::from_secs_f64(left));
            }
        }
        // The engine knows its tracks once it has loaded the film.
        if !film.applied && film.status.state != State::Loading {
            film.applied = true;
            self.served_apply();
            self.habits_apply();
            self.apply_picture();
            self.apply_equalizer();
        }
        self.viewing_tick(now);
        let on_player = matches!(self.screen, Screen::Player);
        let Some(film) = &mut self.film else { return };
        film.next_tick = film.due(now);
        // Paused in the bar, it asks for nothing until someone presses it.
        if !on_player && film.status.state == State::Paused {
            film.next_tick = now + QUIET;
        }
        let (state, saved) = (film.status.state, film.saved);
        // A pause or a resume, whoever asked for it, is told at once.
        let turned = matches!(state, State::Playing | State::Paused) && (state == State::Paused) != film.told_paused;
        match state {
            _ if turned => self.save(),
            State::Ended => self.finished(),
            // A module's address may have run out.
            State::Failed if self.take_fresh() => {}
            // Asking for it smaller, as music does, is no help for this.
            State::Failed if self.cannot_be_played() => self.troubled(None),
            State::Failed if self.hear_failed() => {}
            State::Failed => self.troubled(None),
            State::Playing if saved.elapsed() >= SAVE_EVERY => {
                self.listening.skipped = 0;
                self.save();
            }
            _ => {}
        }
    }

    /// Puts the sound the server picked to a file played as it is, which the engine starts with its first. What this
    /// device likes comes after it, and wins.
    fn served_apply(&mut self) {
        let Some(picked) = self.film.as_ref().filter(|film| !film.by_server()).and_then(|film| film.view.served.audio)
        else {
            return;
        };
        let audio = self.audio_choices();
        if let Some(choice) = audio.iter().find(|one| one.served == Some(picked) && !one.chosen && !one.asks) {
            self.pick_track(Kind::Audio, Some(choice), true, &mut Ask::default());
        }
    }

    /// Puts what this device likes to the film: the language of its sound and subtitles. Speed went in as it opened.
    fn habits_apply(&mut self) {
        let mut quiet = Ask::default();
        let series = self.film.as_ref().and_then(|film| film.series.clone());
        let (audio, wanted) = self.habits.wanted(series.as_deref());
        let (audio, wanted) = (audio.map(str::to_owned), wanted.clone());
        if let Some(language) = audio {
            let audio = self.audio_choices();
            if let Some(choice) = tracks::speaking(&audio, &language).filter(|choice| !choice.chosen) {
                // What only the server can switch to is asked for once.
                if !choice.asks || self.film.as_ref().is_some_and(|film| film.view.asked.audio.is_none()) {
                    self.pick_track(Kind::Audio, Some(choice), true, &mut quiet);
                }
            }
        }
        match wanted {
            _ if self.playing.said.is_some() => {}
            Subtitles::Server => {}
            Subtitles::Off => {
                if self.subtitle_choices().iter().any(|choice| choice.chosen && !choice.asks) {
                    self.pick_track(Kind::Subtitles, None, true, &mut quiet);
                }
            }
            Subtitles::Language(language) => {
                let subtitles = self.subtitle_choices();
                if let Some(choice) = tracks::speaking(&subtitles, &language).filter(|choice| !choice.chosen)
                    && !choice.asks
                {
                    self.pick_track(Kind::Subtitles, Some(choice), true, &mut quiet);
                }
            }
        }
        self.access_apply();
    }

    fn keep_habits(&self) {
        if let Some(folder) = &self.folder {
            habits::save(folder, &self.habits);
        }
    }

    /// A television that is switched off, or left, may end the app: the film is noted so as to come back to it.
    fn note_place(&mut self) {
        let Some(film) = self.film.as_ref().filter(|film| !film.audio_only && film.local.is_none() && !film.item.is_empty())
        else {
            return;
        };
        if !self.tv {
            return;
        }
        let Some(name) = self.api.as_ref().and_then(|api| api.name()) else { return };
        let left = serde_json::json!({"item": film.item, "who": name, "at": now()});
        self.here.set(self.folder.as_deref(), HERE, "leftAt", left);
    }

    fn forget_place(&mut self) {
        if self.here.get(HERE, "leftAt").is_some_and(|left| !left.is_null()) {
            self.here.set(self.folder.as_deref(), HERE, "leftAt", serde_json::Value::Null);
        }
    }

    /// The app was ended while a film was up: the same person, within half a day, is taken back to it.
    fn back_to_place(&mut self) {
        let Some(left) = self.here.get(HERE, "leftAt").filter(|left| !left.is_null()).cloned() else { return };
        self.forget_place();
        let name = self.api.as_ref().and_then(|api| api.name()).unwrap_or_default();
        let recent = left["at"].as_u64().is_some_and(|at| now().saturating_sub(at) < BACK_TO_IT);
        if let Some(item) = left["item"].as_str().filter(|_| recent && left["who"].as_str() == Some(name)) {
            self.waits_paused = Some(item.to_owned());
            self.play(item.to_owned(), true, None);
        }
    }

    fn play_pause(&mut self) {
        if self.party_play_pause() {
            return;
        }
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        match film.status.state {
            State::Paused => player.play(),
            _ => player.pause(),
        }
        film.show_controls();
        film.next_tick = Instant::now() + Duration::from_millis(100);
        film.status = player.status();
        // Someone who pauses may not come back.
        self.save();
    }

    /// Goes on or back by a number of seconds.
    fn step(&mut self, by: f64) {
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        let before = player.status().position;
        let duration = film.status.duration;
        let to = (before + by).clamp(0.0, duration.unwrap_or(f64::MAX));
        let allowed = film.view.filterer.allowed(to, by < 0.0, duration);
        if allowed == to { player.step(by) } else { player.seek(allowed) }
        film.status.position = allowed;
        film.view.sent(before, allowed, Instant::now());
        film.show_controls();
    }

    /// Goes to a place on the seek bar, as a hundredth of the way.
    fn seek_to(&mut self, part: usize) {
        let (Some(film), Some(_)) = (&self.film, &self.player) else { return };
        let Some(duration) = film.status.duration.or(film.duration) else { return };
        self.seek_seconds(duration * (part as f64 + 0.5) / SEEK_PARTS as f64);
    }

    /// Goes to a second of the film, kept within it.
    fn seek_seconds(&mut self, to: f64) {
        if self.party_takes(PartyCommand { position_sec: Some(to.max(0.0)), ..PartyCommand::new("seek") }) {
            return;
        }
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        let duration = film.status.duration.or(film.duration);
        let to = to.clamp(0.0, duration.unwrap_or(f64::MAX));
        let to = film.view.filterer.allowed(to, to < film.status.position, duration);
        player.seek(to);
        film.view.sent(film.status.position, to, Instant::now());
        film.status.position = to;
        film.show_controls();
    }

    /// Whether nothing is over the picture, and it has tracks of this kind to choose among.
    fn bare_picture_with(&self, tab: Tab) -> bool {
        let Some(film) = &self.film else { return false };
        let tracks = if tab == Tab::Audio { film.audio.len() > 1 } else { !film.subtitles.is_empty() };
        film.controls_until.is_none() && !film.audio_only && tracks
    }

    fn open_sheet(&mut self, tab: Tab) {
        if self.hear_sheet(tab) {
            return;
        }
        let (Some(film), Some(_)) = (&mut self.film, &self.player) else { return };
        film.view.find.clear();
        film.sheet = Some(Sheet { tab, audio: Vec::new(), subtitles: Vec::new(), scrolled: None, fresh: true });
        self.fresh_tracks();
    }

    fn open_tab(&mut self, tab: Tab) {
        if let Some(Film { sheet: Some(sheet), view, .. }) = &mut self.film {
            (sheet.tab, sheet.scrolled, sheet.fresh) = (tab, None, true);
            view.page = video::pages::Page::Menu;
            view.find.clear();
        }
    }

    /// The lines of the sheet's list.
    fn rows(
        film: &Film,
        sheet: &Sheet,
        kept: &video::viewing::Kept,
        player: Option<&dyn Engine>,
        sleep: video::sleep::Sleep,
    ) -> Vec<Row> {
        let row = |choice: &Choice| Row {
            label: choice.label.clone(),
            chosen: choice.chosen,
            works: choice.works(),
            ..Row::default()
        };
        match sheet.tab {
            Tab::Queue => Vec::new(),
            Tab::More => viewing::more_rows(film, kept, player, sleep),
            Tab::Audio => {
                let shown = Self::shown_tracks(film, &sheet.audio);
                Self::find_row(film, &sheet.audio).into_iter().chain(shown.iter().map(|at| row(&sheet.audio[*at]))).collect()
            }
            Tab::Subtitles => {
                let off = Row {
                    label: "Off".into(),
                    chosen: !sheet.subtitles.iter().any(|choice| choice.chosen),
                    works: true,
                    ..Row::default()
                };
                let shown = Self::shown_tracks(film, &sheet.subtitles);
                // How large the words are, at the foot of the sheet where they are chosen.
                let now = kept.of(&film.item).look.size;
                // Picture subtitles are drawn as the disc made them, so for those it says why there is no size.
                let pictures = sheet.subtitles.iter().any(|choice| choice.chosen && choice.pictures());
                let note = pictures.then(|| Row {
                    label: screens::PICTURE_SIZE.into(),
                    look: screens::Look::Text,
                    ..Row::default()
                });
                let none = pictures || sheet.subtitles.is_empty();
                let sizes = video::pages::SIZES.iter().take(if none { 0 } else { 4 });
                let sizes = sizes.map(|size| Row {
                    label: format!("{} text · {}", video::pages::size_words(*size), screens::player_menus::SIZE_WORDS),
                    chosen: *size == now,
                    works: true,
                    ..Row::default()
                });
                std::iter::once(off)
                    .chain(Self::find_row(film, &sheet.subtitles))
                    .chain(shown.iter().map(|at| row(&sheet.subtitles[*at])))
                    .chain(sizes)
                    .chain(note)
                    .collect()
            }
            Tab::Speed => speeds(film.fastest)
                .map(|speed| Row {
                    label: screens::speed_words(speed),
                    chosen: (film.speed - speed).abs() < 0.01,
                    works: true,
                    detail: (speed > witty_player::SOUND_MAX_SPEED).then(|| "May be muted".to_owned()),
                    ..Row::default()
                })
                .collect(),
        }
    }

    /// Something in the sheet's list is chosen, and kept for the next film.
    fn choose(&mut self, at: usize, ask: &mut Ask) {
        if self.film.as_ref().and_then(|film| film.sheet.as_ref()).is_some_and(|sheet| sheet.tab == Tab::More) {
            return self.choose_more(at, ask);
        }
        let Some(film) = &self.film else { return };
        let Some(sheet) = &film.sheet else { return };
        // The field at the head of a long list is a line of it.
        let track = |list: &[Choice], before: usize| {
            let at = at.checked_sub(before + usize::from(Self::find_row(film, list).is_some()))?;
            list.get(*Self::shown_tracks(film, list).get(at)?).cloned()
        };
        match sheet.tab {
            Tab::Queue | Tab::More => {}
            Tab::Audio => {
                if let Some(choice) = track(&sheet.audio, 0) {
                    self.pick_track(Kind::Audio, Some(&choice), false, ask);
                }
            }
            Tab::Subtitles if at == 0 => self.pick_track(Kind::Subtitles, None, false, ask),
            Tab::Subtitles => {
                if let Some(choice) = track(&sheet.subtitles, 1) {
                    self.pick_track(Kind::Subtitles, Some(&choice), false, ask);
                } else {
                    // The sizes come after the tracks.
                    let head = 1 + usize::from(Self::find_row(film, &sheet.subtitles).is_some());
                    let tracks = head + Self::shown_tracks(film, &sheet.subtitles).len();
                    if let Some(size) = at.checked_sub(tracks).and_then(|at| video::pages::SIZES.get(at)) {
                        let words = format!("{} subtitles", video::pages::size_words(*size));
                        self.change_picture(video::viewing::Change::Size(*size), words, ask);
                    }
                }
            }
            Tab::Speed => {
                let chosen = self.film.as_ref().and_then(|film| speeds(film.fastest).nth(at));
                if let Some(speed) = chosen {
                    self.set_speed(speed, ask);
                }
            }
        }
        // What the engine now says is chosen.
        self.fresh_tracks();
        // On a television choosing a track is the end of it: a size is often tried against another, so it stays.
        let sizes_from = self.film.as_ref().and_then(|film| {
            let sheet = film.sheet.as_ref().filter(|sheet| sheet.tab == Tab::Subtitles)?;
            Some(1 + usize::from(Self::find_row(film, &sheet.subtitles).is_some()) + Self::shown_tracks(film, &sheet.subtitles).len())
        });
        if self.tv && sizes_from.is_none_or(|sizes| at < sizes)
            && let Some(film) = &mut self.film
            && film.sheet.as_ref().is_some_and(|sheet| matches!(sheet.tab, Tab::Audio | Tab::Subtitles))
        {
            film.sheet = None;
        }
    }

    /// Words typed into, or erased from, a field of a settings page. `false` when it isn't one.
    fn typed_in_form(&mut self, id: NodeId, words: Option<&str>) -> bool {
        let Screen::Settings(form) = &mut self.screen else { return false };
        if id == NodeId::of(screens::HEX) {
            let Some(Pick::Colour(pick)) = &mut form.pick else { return false };
            match words {
                Some(words) => pick.text.push_str(words),
                None => drop(pick.text.pop()),
            }
            return true;
        }
        let controls = form.controls();
        let found = controls.iter().enumerate().find(|(at, control)| {
            control.does == Do::Type && screens::control_name(*at).is_some_and(|name| NodeId::of(name) == id)
        });
        let Some((_, control)) = found else { return false };
        match words {
            Some(words) => form.type_into(control.row, words),
            None => form.erase_from(control.row),
        }
        true
    }

    fn field(&mut self, id: NodeId) -> Option<&mut String> {
        match id {
            _ if id == NodeId::of(ADDRESS) => Some(&mut self.address),
            _ if id == NodeId::of(NAME) => Some(&mut self.name),
            _ if id == NodeId::of(PASSWORD) => Some(&mut self.password),
            _ if id == NodeId::of(CODE) => Some(&mut self.code),
            _ => None,
        }
    }

    fn finish(&mut self, done: Done, ask: &mut Ask) {
        match done {
            Done::Saved => return,
            Done::Airing(made, at) => return self.airing_ready(made, at, ask),
            Done::Connect(arrived) => return self.connect_finished(*arrived, ask),
            Done::Live(arrived) => return self.live_arrived(*arrived, ask),
            Done::Search(arrived) => return self.search_arrived(*arrived, ask),
            Done::Paged(arrived) => return self.paged(*arrived, ask),
            Done::Streamed(came) => return self.streamed_came(came, ask),
            Done::Listening(arrived) => return self.hear_arrived(*arrived, ask),
            Done::Television(arrived) => return self.tv_arrived(*arrived, ask),
            Done::Time(whose, time) => return self.time_heard(&whose, time, ask),
            Done::Picture(url, picture) => {
                if let Some(picture) = picture {
                    self.artwork.arrived(url, picture);
                    ask.redraw();
                }
                return;
            }
            Done::Pairing(Ok((api, pairing))) => {
                self.show_code(api, pairing);
            }
            Done::Pairing(Err(problem)) => self.screen = Screen::Connect { problem: Some(problem), busy: false },
            Done::Claimed(id, answer) => return self.claimed(&id, answer, ask),
            Done::SignedIn(Ok((api, SignIn::Done))) => {
                log::info!("Signed in");
                self.signed_in(api, true);
            }
            Done::SignedIn(Ok((api, step))) => {
                self.code.clear();
                let problem = self.connect.tried(step == SignIn::CodeWrong);
                self.screen = Screen::Code { api, problem, busy: false };
            }
            Done::Profiles(Ok((api, true, profiles)), switching, kept) if !profiles.is_empty() => {
                self.password.clear();
                self.kept_on_device = kept;
                self.screen = Screen::Who { api, profiles, problem: None, busy: false, switching };
            }
            Done::Profiles(Ok(_), true, _) => {
                self.screen = Screen::Message("This server doesn't offer other profiles here.".into());
            }
            // A television is no good for typing on: it shows its code, and Back leads to the form.
            Done::Profiles(Ok(_), false, _) if self.tv => self.pair(),
            Done::Profiles(Ok(_), false, _) => {
                let words = "Type a name and password to sign in.";
                self.screen = Screen::Connect { problem: Some(words.into()), busy: false };
            }
            // Someone went back while the answer was on its way.
            // Asked from a page, which stays: it says why nothing happened. Otherwise someone went back meanwhile.
            Done::Profiles(Err(problem), true, _) => {
                if !matches!(self.screen, Screen::Page) {
                    return;
                }
                ask.announce(problem.clone());
                self.toast = Some((problem, true, Instant::now() + TOAST));
            }
            Done::Profiles(Err(problem), false, _) => {
                self.screen = Screen::Connect { problem: Some(problem), busy: false };
            }
            Done::Left(answer, then) if matches!(self.screen, Screen::Preferences(_)) => {
                self.left_settings(answer, then, ask);
            }
            Done::Left(Ok(Left::Done), _) => self.leave(false, None),
            Done::Left(Ok(Left::PinNeeded), _) => {
                self.kept_on_device = true;
                self.say_on_profiles("Leaving this profile takes the parents' PIN. Switch to another profile instead.");
            }
            Done::Left(Err(problem), _) => self.say_on_profiles(&problem),
            Done::Picked(Ok((api, Entered::Done)), picked) => {
                log::info!("Signed in as a profile");
                if picked.switching {
                    self.reset_session();
                }
                self.signed_in(api, true);
            }
            Done::Picked(Ok((api, step @ (Entered::Code | Entered::CodeWrong))), picked) => {
                self.wants_code(api, matches!(step, Entered::CodeWrong), picked);
            }
            Done::Picked(Ok((api, Entered::Pin)), picked) => {
                self.password.clear();
                let asking = Asking {
                    api,
                    profiles: picked.profiles,
                    at: picked.at,
                    pin: true,
                    password: picked.password,
                    problem: picked.pin.map(|_| "That PIN isn't right.".to_owned()),
                    busy: false,
                    switching: picked.switching,
                };
                self.screen = Screen::Secret(Box::new(asking));
            }
            Done::Picked(Err(problem), picked) if matches!(self.screen, Screen::Code { .. }) => {
                self.code_failed(problem, picked);
            }
            Done::Picked(Err(problem), picked) => {
                // A password or PIN that was wrong is asked for again; a tap that wasn't taken goes back to the list.
                let Picked { profiles, at, password, pin, switching, .. } = *picked;
                let api = match &self.screen {
                    Screen::Who { api, .. } => Some(api.clone()),
                    Screen::Secret(asking) => Some(asking.api.clone()),
                    _ => None,
                };
                let Some(api) = api else { return };
                self.password.clear();
                self.screen = if password.is_some() || pin.is_some() {
                    Screen::Secret(Box::new(Asking {
                        api,
                        profiles,
                        at,
                        pin: pin.is_some(),
                        password: if pin.is_some() { password } else { None },
                        problem: Some(problem),
                        busy: false,
                        switching,
                    }))
                } else {
                    Screen::Who { api, profiles, problem: Some(problem), busy: false, switching }
                };
            }
            // The server is back while a copy is playing: it waits until that is over.
            Done::Resumed(Ok(_)) if matches!(self.screen, Screen::Player) => {
                if let Some(offline) = &mut self.offline {
                    offline.trying = false;
                    offline.next_try = offline.backoff.next(Instant::now());
                }
                return;
            }
            Done::Resumed(Ok(api)) => {
                log::info!("Still signed in");
                self.signed_in(api, false);
            }
            Done::Resumed(Err((problem, true))) => {
                log::info!("The kept sign-in is over: {problem}");
                self.leave(false, Some("You were signed out. Sign in again.".into()));
            }
            // The server may only be away: the sign-in stays kept.
            Done::Resumed(Err((problem, false))) => self.go_offline(problem),
            Done::SignedIn(Err(problem)) => self.screen = Screen::Connect { problem: Some(problem), busy: false },
            // Signed out while it was on its way.
            Done::Page { .. }
            | Done::Items { .. }
            | Done::Playback(..)
            | Done::Read(_)
            | Done::Replayed(..)
            | Done::Playing(_)
            | Done::Filters(_)
            | Done::DiscMarks(..)
            | Done::Frame(..)
            | Done::ModuleRoutes(..)
            | Done::Queue(_)
            | Done::Queued(..)
            | Done::Others(_)
            | Done::Advanced(_)
            | Done::Newcomer(_)
            | Done::ArtistLookup(..)
                if self.api.is_none() =>
            {
                return;
            }
            // A photo library is the app's own screen, the same on every device.
            Done::Page { id, result: Ok(document), .. } if self.gallery_page(id, &document.page.id) => {}
            Done::Page { id, result: Ok(document), .. } if self.gameworld_page(id, &document.page.id) => {}
            Done::Page { id, started, result, kept } => {
                // Back may have left it while it was on its way.
                let Some(entry) = self.trail.iter_mut().find(|entry| entry.id == id) else { return };
                (entry.flying, entry.fresh) = (false, started);
                match result {
                    Ok(document) => {
                        log::info!("{} is here", entry.route);
                        // What changes by itself is a live section, which the page asks for again.
                        entry.again = None;
                        entry.by_hand = false;
                        if kept {
                            entry.again = Some((Instant::now() + RETRY_PAGE, RETRY_PAGE));
                            let words = "The server doesn't answer. This is the page as it was.".to_owned();
                            self.toast = Some((words, false, Instant::now() + TOAST));
                        }
                        self.ask_artist_lookup(id, &document);
                        if !kept {
                            self.ask_more(id, &document);
                        }
                        self.arrived.push((id, document));
                    }
                    Err(problem) if entry.page.is_none() => {
                        log::warn!("{} couldn't be had: {problem}", entry.route);
                        entry.problem = Some(problem);
                        if self.opening == Some(id) {
                            self.opening = None;
                        }
                        let on_top = self.trail.last().is_some_and(|top| top.id == id);
                        if on_top
                            && matches!(self.screen, Screen::Loading | Screen::Page | Screen::Search | Screen::Failed)
                        {
                            self.screen = Screen::Failed;
                        }
                    }
                    // The page there is is still good: a newer one failing isn't worth taking it away.
                    Err(problem) => {
                        log::warn!("{} wasn't asked for again: {problem}", entry.route);
                        if let Some((due, every)) = &mut entry.again {
                            *due = Instant::now() + (*every).max(RETRY_PAGE);
                        }
                        if std::mem::take(&mut entry.by_hand) {
                            self.say(problem, true, ask);
                            ask.refresh();
                        }
                        return;
                    }
                }
                // It may have changed again while it was on its way.
                self.pull();
            }
            Done::ArtistLookup(id, document) => {
                if let Some(document) = document {
                    self.artist_lookup_off(id, document);
                }
            }
            Done::Items { id, epoch, url, result } => {
                // The page may have gone, or been replaced, while the answer was on its way.
                let Some(entry) = self.trail.iter_mut().find(|entry| entry.id == id && entry.epoch == epoch) else {
                    return;
                };
                match result {
                    Ok(items) => self.items.push((id, epoch, *items)),
                    Err(problem) => {
                        // It's asked for again when the row next comes near.
                        log::warn!("No items at {url}: {problem}");
                        entry.asked.remove(&url);
                        // A part with nothing in it says it couldn't be had, with a button to try again.
                        match entry.page.as_deref().and_then(|page| page.lost(&url)) {
                            Some(lost) => self.items.push((id, epoch, lost)),
                            None => return,
                        }
                    }
                }
            }
            Done::Kept(page, scope, result) => {
                let Screen::Customise(view) = &mut self.screen else { return };
                if view.page != page || view.scope != scope {
                    return;
                }
                view.loading = false;
                match result {
                    Ok((kept, libraries)) => {
                        view.kept(scope, kept);
                        view.libraries(&libraries);
                    }
                    Err(problem) => view.note = Some(problem),
                }
            }
            Done::SettingsPage(module, page, result) => {
                let Screen::Settings(form) = &mut self.screen else { return };
                if form.module != module || form.id != page {
                    return;
                }
                match result {
                    Ok(loaded) => {
                        form.choices = loaded.choices;
                        form.arrived(loaded.page, loaded.values, &self.here);
                    }
                    Err(problem) => (form.loading, form.note) = (false, Some(problem)),
                }
            }
            Done::SettingKept(key, result) => {
                let Screen::Settings(form) = &mut self.screen else { return };
                match result {
                    Ok(()) => form.kept(&key),
                    // Nothing of a change is applied when the server refuses it, and its words go on the row.
                    Err(why) => form.refuse(&key, why),
                }
            }
            Done::Pref(settled) => return self.settled(settled, ask),
            Done::Newcomer(result) => self.newcomer(result),
            Done::Tasks(arrived) => return self.doing_arrived(arrived, ask),
            Done::Notes(whose, came) => self.notes_came(&whose, came),
            Done::Chosen(file, chosen) => return self.chosen_file(file, chosen, ask),
            Done::Restarted(done) => return self.restarted(done, ask),
            Done::Folders(path, result) => {
                let Screen::Settings(form) = &mut self.screen else { return };
                if let Some(Pick::Folder(pick)) = &mut form.pick {
                    pick.listed(&path, result);
                }
            }
            Done::Arranged(result) => {
                let Screen::Customise(view) = &mut self.screen else { return };
                view.busy = false;
                match result {
                    Ok(()) => {
                        self.settle();
                        // The page is asked for again; the server's own word that it changed does the same.
                        self.changed();
                        self.frame_stale = true;
                        self.pull_frame();
                    }
                    Err(problem) => view.note = Some(problem),
                }
            }
            Done::ModuleRoutes(account, said) => self.module_routes_came(account, said),
            Done::Frame(form, menu, server, theme) => {
                // Asked for again if the window has changed shape since.
                if self.frame_form != Some(form) {
                    return;
                }
                match menu {
                    Ok(menu) => {
                        self.menu = Some(*menu);
                        if !self.newcomer_checked {
                            self.look_for_newer();
                        }
                        self.look_for_newcomer();
                    }
                    Err(problem) => log::warn!("No menu: {problem}"),
                }
                match *server {
                    Ok(server) => {
                        // A badge that is a picture has a logo to keep, for the screens that come before the server.
                        if server.mark.is_empty() {
                            self.fetch_logo(server.picture != witty_screens::LOGO);
                        }
                        if let Some(at) = self.api.as_ref().map(|api| api.server().to_owned()) {
                            self.looks_like(&at, &server);
                        }
                        self.server = server;
                    }
                    Err(problem) => log::warn!("No server name: {problem}"),
                }
                match theme {
                    Ok(theme) => {
                        let (theme, typefaces, finish) = *theme;
                        self.finish = finish;
                        self.wear(theme);
                        if self.typefaces != typefaces {
                            (self.typefaces, self.letters_new) = (typefaces, true);
                        }
                    }
                    // What was worn before goes on.
                    Err(problem) => log::warn!("No theme: {problem}"),
                }
                if let Some(shell) = self.menu.as_ref().and_then(|menu| menu.shell.as_ref()) {
                    self.finish.suit(&shell.experience);
                }
                self.frame_new = true;
            }
            Done::Visualizer(Ok(loaded)) => {
                let (pack, settings) = *loaded;
                self.pack = Some(Arc::new(pack));
                self.visualizer_settings = settings;
                self.show_if_music();
            }
            Done::Visualizer(Err(error)) => {
                log::info!("No visualizer: {error}");
                self.pack_missing = true;
                ask.refresh();
            }
            Done::Offer(item, result) => self.offer_arrived(&item, result),
            Done::Gallery(library, brought) => self.gallery_brought(&library, *brought, ask),
            Done::GameWorld(brought) => self.gameworld_brought(*brought),
            Done::PhotoSaid(item, result) => self.photo_said(&item, result, ask),
            Done::PhotoTurned(item, result) => self.photo_turned(&item, result, ask),
            Done::PhotoGone(item, result) => self.photo_gone(&item, result, ask),
            Done::Shared(told) => self.share_said(told, ask),
            Done::Reader(item, arrived) => self.reader_arrived(&item, *arrived, ask),
            Done::HandOver(written) => self.handed_over(written, ask),
            Done::Photo(item, result) => self.photo_arrived(&item, result),
            Done::Remote(turn, arrived) => return self.remote_arrived(turn, *arrived, ask),
            Done::Party(turn, arrived) => return self.party_arrived(turn, *arrived, ask),
            Done::Away(turn, arrived) => return self.away_arrived(turn, *arrived, ask),
            Done::Command(pending, result) => self.command_came(*pending, result, ask),
            Done::Sure(turn, pending, came) => self.sure_came(turn, *pending, *came, ask),
            Done::Playback(item, Ok((playback, named))) => self.start(item, playback, named, true),
            Done::Read(item) => self.go(&format!("/read/{item}")),
            Done::Replayed(item, result) => self.replayed(item, result, ask),
            Done::Playing(got) => self.got_playing(got, ask),
            Done::Filters(Ok(())) => ask.refresh(),
            Done::Filters(Err(problem)) => self.say(problem, true, ask),
            Done::Learned(id) => {
                // Only if the list it was pressed in is still there.
                if matches!(self.screen, Screen::Downloads(_)) {
                    self.play_copy(&id, true);
                }
            }
            Done::DiscMarks(to, item, hides) => self.disc_marks(&to, item, hides),
            Done::Playback(_, Err(problem)) => {
                // If it's the profile's time that is over, that is said with whom to ask.
                self.time.refused();
                // A title that was to follow the one that ended has nothing to follow it with.
                if self.film.as_ref().is_some_and(|film| film.advancing) {
                    self.stop_film();
                }
                self.play_failed = Some(problem.clone());
                self.screen = Screen::Message(problem);
                self.say_refusal();
            }
            Done::Queue(Ok(queue)) => self.take_queue(queue),
            Done::Queue(Err(problem)) => log::warn!("No queue: {problem}"),
            Done::Queued(result, then) => self.queued(result, then, ask),
            Done::Others(Ok(others)) => self.others = others,
            Done::Others(Err(problem)) => log::info!("No other queues: {problem}"),
            Done::Advanced(result) => self.advanced(result, ask),
        }
        ask.refresh();
    }
}

impl App for Client {
    fn television(&self) -> bool {
        // Vega is only ever on a television, with nothing to choose.
        cfg!(vega) || self.tv_mode()
    }

    fn attach(&mut self, window: RawWindowHandle) {
        self.modules.attach(window);
        self.own.attach(window);
    }

    fn pictures(&mut self) -> &mut Pictures {
        &mut self.artwork.pictures
    }

    fn sources(&mut self) -> (&mut Pictures, Option<Video<'_>>) {
        if matches!(self.screen, Screen::Game) {
            return (&mut self.artwork.pictures, self.game.as_deref().and_then(Self::game_video));
        }
        // The picture goes where the scene has its video: the player, a disc, or the corner of a page.
        let page = matches!(self.screen, Screen::Page);
        let small = self.disc_in_corner() || self.film.as_ref().is_some_and(|film| film.view.corner);
        let shown = matches!(self.screen, Screen::Player | Screen::Disc)
            || page && small
            || self.party_beside()
            || self.live_seen()
            || self.host.casting;
        let hidden = self.picture_hidden();
        if let Some(clip) = self.listening.clip().filter(|_| shown) {
            return (&mut self.artwork.pictures, clip.frame());
        }
        if page && !shown && self.title_art.playing {
            return (&mut self.artwork.pictures, self.title_art.frame());
        }
        let shown = shown && !hidden;
        let video = self.player.as_mut().filter(|_| shown).and_then(|player| player.frame());
        (&mut self.artwork.pictures, video)
    }

    fn views(&mut self, gpu: Option<&Handles>, views: &mut Views) {
        if let (Some(show), Some(viewport)) = (&mut self.show, &self.viewport) {
            show.views(gpu, views, viewport.size, viewport.scale);
        }
    }

    fn showing(&mut self, url: &str, width: u32, height: u32) {
        self.fetch_picture(url, width, height);
    }

    fn long_list(&self, id: NodeId) -> bool {
        self.in_long_list(id)
    }

    fn held_left(&mut self, from: NodeId, ask: &mut Ask) -> bool {
        self.left_held(from, ask)
    }

    fn keeps(&self, scene: &Scene, from: NodeId, direction: Direction) -> bool {
        if self.reader_bare() {
            return true;
        }
        self.corner_keeps()
            || self.steps_keep(direction)
            || self.page_keeps(from, direction)
            || self.arrange_keeps(from, direction)
            || self.web_keeps(from)
            || matches!(self.screen, Screen::Disc) && self.disc.as_ref().is_some_and(|deck| deck.keeps(scene, from, direction))
            || self.live_keeps(scene, from, direction)
    }

    fn pointed(&mut self, id: NodeId, x: f32, y: f32, ask: &mut Ask) -> bool {
        self.reader_pointed(id, (x, y), ask) || self.search_pointed(id, ask) || self.picture_tapped(id, (x, y), ask) || matches!(self.screen, Screen::Disc) && self.disc_pointed(id, (x, y), ask)
    }

    fn grabs(&self, scene: &Scene, id: NodeId) -> bool {
        self.arrange_grabs(scene, id)
            || self.remote_grabs(scene, id)
            || self.holds(id)
            || self.covers_hold(id)
            || self.frame_grabs(id)
            || Self::corner_grabs(id)
    }

    fn title_bar(&self) -> f32 {
        self.frame_height()
    }

    fn grabbed(&mut self, id: NodeId, x: f32, y: f32, done: bool, ask: &mut Ask) {
        if self.frame_held(id, done, ask) || self.corner_held(id, x, y, done, ask) {
            return;
        }
        if !self.arrange_dragged(id, y, done, ask) && !self.remote_grabbed(x, y, done, ask) && !self.covers_pulled(id, x, done, ask) {
            self.held(id, x, y, done, ask);
        }
    }

    fn pressed_with(&mut self, pointer: witty_shell::Pointer) {
        self.by_keys = false;
        self.someone_there();
        self.live_touched();
        self.listening.pulled = None;
        self.pointed(pointer);
    }

    fn stirred(&mut self, ask: &mut Ask) {
        if matches!(self.screen, Screen::Disc) {
            self.disc_stirred(ask);
        }
        self.mouse_moved(ask);
    }

    fn bare(&self) -> bool {
        // A game has an iPhone's and an iPad's whole screen; elsewhere the pointer stays for it.
        self.only_picture() || cfg!(target_os = "ios") && matches!(self.screen, Screen::Game)
    }

    fn plain_typing(&self, field: NodeId) -> bool {
        field == NodeId::of(crate::screens::search::FIELD)
    }

    fn types_into(&self, focused: Option<NodeId>, words: &str) -> Option<NodeId> {
        self.tv_types_into().or_else(|| self.search_types(focused, words))
    }

    fn offers(&self, id: NodeId) -> bool {
        self.tv_offers(id) || self.hit_offers(id) || self.live_offers(id)
    }

    fn in_hand(&mut self, hand: witty_shell::Hand) -> bool {
        // A page names its keys as they are printed on what is in hand.
        self.tv_hand(hand) || matches!(self.screen, Screen::Page)
    }

    fn uses_button(&self, button: witty_shell::Button) -> bool {
        button.page_key().is_some_and(|key| self.page_says(key).is_some())
    }

    fn dress(&mut self, scene: Scene, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let viewport = Viewport { comfort: self.prefs.comfort(viewport.comfort), ..*viewport };
        if let Some(saver) = self.saver_scene(&viewport) {
            return saver;
        }
        if self.keys_sheet {
            let mut scene = self.keys_scene(&viewport, before, text);
            self.draw_frame(&mut scene, &viewport);
            return scene;
        }
        let mut scene = self.reached(scene, &viewport, before, text);
        self.stand_behind(&mut scene, &viewport);
        self.draw_title_art(&mut scene);
        self.draw_covers(&mut scene, &viewport);
        self.polish(&mut scene, &viewport);
        self.ease(&mut scene, &viewport, text);
        self.draw_frame(&mut scene, &viewport);
        self.draw_bell(&mut scene, &viewport);
        self.draw_notice(&mut scene, &viewport, text);
        readable(&mut scene, &viewport, text);
        scene
    }

    fn may_close(&mut self, ask: &mut Ask) -> bool {
        self.closes(ask)
    }

    fn closing(&mut self, geometry: &witty_shell::Geometry) {
        self.end_disc(true);
        self.reader_closing();
        self.end_game();
        self.live_closing();
        self.save();
        self.own.closing(geometry, self.folder.as_deref());
    }

    fn plays(&self) -> bool {
        self.game_plays()
    }

    fn game_pads(&self) -> Option<witty_shell::GamePads> {
        self.game_wants_pads()
    }

    fn played(&mut self, input: witty_shell::Input, ask: &mut Ask) -> bool {
        self.game_hand(input, ask)
    }

    fn next(&self, scene: &Scene, from: NodeId, direction: Direction) -> Option<NodeId> {
        if let Some(to) = from_card(scene, from, direction) {
            return to;
        }
        let next = into_card(scene, direction, from, self.ordered_next(scene, from, direction));
        next.or_else(|| titlebar::stays_above(scene, from, direction))
    }

    fn scrolled(&mut self, scene: &Scene) -> bool {
        if matches!(self.screen, Screen::Reader(_)) {
            return self.reader_scrolled(scene);
        }
        if matches!(self.screen, Screen::Gallery(_)) {
            return self.gallery_scrolled(scene);
        }
        if matches!(self.screen, Screen::GameWorld(_)) {
            return self.gameworld_scrolled(scene);
        }
        let moved = scene.scrollers.first().is_some_and(|page| page.offset > 0.0);
        if matches!(self.screen, Screen::Page) {
            self.settle_due = Some(Instant::now() + SETTLE);
        }
        matches!(self.screen, Screen::Page) && self.chrome.as_mut().is_some_and(|chrome| chrome.scroll(moved))
    }

    fn placed(&mut self, views: &[witty_shell::Placed]) {
        self.modules_placed(views);
    }

    fn dragged(&mut self, dx: f32, dy: f32, ask: &mut Ask) -> bool {
        let used = self.hear_pulled(dx, dy, ask)
            || self.photo_drag(dx, dy)
            || self.reader_drag(dx, dy)
            || self.live_drag(dx, dy)
            || self.page_pulled(dx, dy, ask);
        if used {
            ask.refresh();
        }
        used
    }

    fn pinched(&mut self, by: f32, x: f32, y: f32, ask: &mut Ask) -> bool {
        let used = self.reader_pinched(by, (x, y)) || self.photo_pinched(by, (x, y));
        if used {
            ask.refresh();
        }
        used
    }

    fn wheeled(&mut self, dx: f32, dy: f32, ask: &mut Ask) -> bool {
        let used = self.reader_wheeled(dx, dy, ask) || self.photo_wheeled(dy) || self.live_wheeled(dy);
        if used {
            ask.refresh();
        }
        used
    }

    fn pans(&self) -> bool {
        self.reader_pans()
    }

    fn pointing(&mut self, x: f32, y: f32) {
        self.pointing = (x, y);
    }

    fn hovered(&mut self, scene: &Scene, id: Option<NodeId>) -> bool {
        if let (Screen::Disc, Some(deck)) = (&self.screen, &mut self.disc) {
            deck.hovered(id);
            return false;
        }
        let _ = scene;
        let aim = id.filter(|_| matches!(self.screen, Screen::Player)).and_then(screens::seek_part);
        let aimed = std::mem::replace(&mut self.playing.aim, aim) != aim;
        // The player's buttons are pictures: in a headset the one pointed at says its name.
        let named = crate::host::in_headset() && matches!(self.screen, Screen::Player);
        let renamed = named && std::mem::replace(&mut self.over, id) != id;
        let over = id.is_some_and(|id| self.chrome.as_ref().is_some_and(|chrome| chrome.stop_of(id).is_some()));
        self.chrome.as_mut().is_some_and(|chrome| chrome.hover(over)) || aimed || renamed
    }

    fn focused(&mut self, scene: &Scene, id: NodeId) -> bool {
        if matches!(self.screen, Screen::Disc) {
            return self.disc_focused(id);
        }
        self.remote.focus = Some(id);
        if let Screen::Preferences(view) = &mut self.screen {
            view.focused = Some(id);
        }
        let highlighted = self.highlighting(id);
        let role = scene.node(id).and_then(|node| node.access.as_ref()).map(|access| access.role);
        self.in_field = matches!(role, Some(witty_scene::Role::TextField | witty_scene::Role::SearchField));
        self.live_focus_on(id);
        self.hear_focused(id);
        // Moving about the controls is using them.
        if matches!(self.screen, Screen::Player)
            && let Some(film) = &mut self.film
            && film.sheet.is_none()
            && film.controls_until.is_some()
        {
            film.show_controls();
        }
        let stop = self.chrome.as_ref().and_then(|chrome| chrome.stop_of(id));
        self.in_frame = stop.is_some();
        self.tv_focused(scene, id);
        self.reach_focused(id);
        self.paging.focused = Some(id);
        if let Some(node) = scene.node(id) {
            self.focus_rect = scene.on_screen(node).0;
            self.modules_focused(id, self.focus_rect);
        }
        if matches!(self.screen, Screen::Page) {
            self.page_focus = Some(id);
            // A shelf that shows what has focus under itself is drawn again.
            let shown = stop.is_none()
                && self.trail.iter_mut().rev().find_map(|entry| entry.page.as_deref_mut()).is_some_and(|page| page.focused(scene, id));
            // The keyboard of a phone takes half its window: the bar makes way for it.
            let field = scene.node(id).and_then(|node| node.access.as_ref()).map(|access| access.role);
            let typing = matches!(field, Some(witty_scene::Role::TextField | witty_scene::Role::SearchField))
                && self.viewport.as_ref().is_some_and(|viewport| form_for(viewport) == FormFactor::Phone);
            return self.chrome.as_mut().is_some_and(|chrome| chrome.make_way(typing) | chrome.focus_in(stop)) || highlighted || shown;
        }
        highlighted
    }

    fn reveal(&self, scene: &mut Scene, id: NodeId) {
        // Under a finger a screen that has just opened stays at its top, though what a key would start at is lower.
        if cfg!(any(target_os = "android", target_os = "ios")) && !self.tv && !self.by_keys && opens_at_top(scene, id) {
            return;
        }
        match self.page() {
            Some(page) => page.reveal(scene, id),
            None => scene.reveal(id),
        }
        if matches!(self.screen, Screen::Page) {
            uncover(scene, id, self.covered);
        }
    }

    fn scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        if let Some(scene) = self.globed(viewport, before, text) {
            return scene;
        }
        // What this device says about comfort wins over what the system does.
        let adjusted = Viewport { comfort: self.prefs.comfort(viewport.comfort), ..*viewport };
        let viewport = &adjusted;
        self.tv = viewport.tv;
        self.viewport = Some(*viewport);
        screens::drawn_for(viewport);
        self.browse();
        if std::mem::take(&mut self.letters_new) {
            match self.prefs.letters {
                Some(set) => text.wear(&crate::typefaces::chosen(set)),
                None => text.wear(&self.typefaces),
            }
            self.letters += 1;
        }
        let mut shown = self.page_theme.clone();
        let before_theme = std::mem::replace(&mut self.theme, app_theme(&shown));
        // A page's buttons are pills in a headset, as on the other screens that are seen from across a room.
        if crate::host::in_headset() {
            shown.shape.insert("button".to_owned(), 999.0);
        }
        if self.theme != before_theme {
            if light(self.theme.background) != light(before_theme.background) {
                self.artwork.forget_logos();
            }
            self.modules_restyle();
        }
        // Where each page is scrolled is only in the scene that's on the screen, so it's taken before anything changes.
        if let Some(before) = before.filter(|before| before.id != NodeId::of(KEYS_TITLE)) {
            for page in self.trail.iter_mut().filter_map(|entry| entry.page.as_deref_mut()) {
                page.leave(before);
            }
            self.search_left(before);
        }
        self.pull();
        self.pull_frame();
        // A television's strip of keys stands over the foot: the app's own screens end above it.
        let mut roomy = *viewport;
        let others = matches!(self.screen, Screen::Page | Screen::Player | Screen::Disc | Screen::Photo(_) | Screen::Module(_));
        if self.tv && !others {
            let room = screens::television::legend_room(viewport, self.television.hand);
            roomy.insets.bottom = roomy.insets.bottom.max(room);
        }
        let viewport = &roomy;
        // Casting's strip has the place of the bar over the page.
        let cast_here = self.cast_offered();
        let bar = matches!(self.screen, Screen::Page) && !self.disc_in_corner() && !self.live_in_corner();
        let bar = if bar && !cast_here { self.bar() } else { None };
        let folded = self.here.get("app", BAR_FOLDED).and_then(serde_json::Value::as_bool) == Some(true);
        let frame_space = space(viewport, self.letters);
        if std::mem::take(&mut self.frame_new) {
            let kept = self.chrome.take();
            let open = self.prefs.menu_open == Some(true);
            let menu = self.menu.clone().map(|menu| noting::belled(paging::held_open(menu, open)));
            let mut server = self.server.clone();
            // It didn't say what it is called: the name it is kept by gives its logo a badge to be in.
            if server.name.is_empty()
                && let Some(at) = self.api.as_ref().map(Api::server)
                && let Some(saved) = self.book.list().iter().find(|saved| saved.url == at)
            {
                server = ServerName::plain(saved.shown());
            }
            self.chrome = menu.and_then(|menu| match kept {
                Some(old) => old.renewed(menu, server, text),
                None => Chrome::new(menu, server, &frame_space, &shown, text),
            });
        } else if let Some(chrome) = &mut self.chrome {
            chrome.set_look(&frame_space, &shown, text);
        }
        // A page inside the settings has no main menu around it.
        if self.in_settings() {
            self.chrome_aside = self.chrome.take().or_else(|| self.chrome_aside.take());
        } else if self.chrome.is_none() {
            self.chrome = self.chrome_aside.take();
        }
        for (id, mut document) in std::mem::take(&mut self.arrived) {
            if viewport.tv {
                let route = self.trail.iter().find(|entry| entry.id == id).map_or("", |entry| entry.route.as_str());
                television::only_shown(&mut document, route);
                television::margins(&mut document, viewport);
            }
            // In a headset a ray needs room between two buttons: 16 mm, a good 11 points of its panel.
            if crate::host::in_headset()
                && let Some(layout) = &mut document.layout
                && let Some(step) = layout.spacing.get_mut("s")
            {
                *step = (*step).max(12);
            }
            if crate::host::in_headset() {
                headset::fit(&mut document);
            }
            let Some(at) = self.trail.iter().position(|entry| entry.id == id) else { continue };
            if let Some(tools) = livetv::guide_tools(&mut document) {
                self.live.tools = tools;
            }
            let entry = &mut self.trail[at];
            entry.world = document.layout.as_ref().and_then(|layout| layout.shell.as_ref()).is_some_and(|shell| shell.world.is_some());
            if let Some(chrome) = &mut self.chrome {
                chrome.set_world(&document, text);
            }
            (entry.epoch, entry.problem) = (entry.epoch.wrapping_add(1), None);
            entry.asked.clear();
            match &mut entry.page {
                // The page keeps where it was scrolled.
                Some(page) => page.replace(*document, text),
                page => {
                    let space = match &self.chrome {
                        Some(chrome) => chrome.page_space(&document),
                        None => space(viewport, self.letters),
                    };
                    *page = Some(Box::new(Page::new(*document, space, &shown, text)));
                }
            }
            if self.opening == Some(id) {
                self.opening = None;
            }
            let on_top = at + 1 == self.trail.len();
            if on_top && matches!(self.screen, Screen::Loading | Screen::Page | Screen::Search | Screen::Failed) {
                self.screen = Screen::Page;
            }
            self.let_go();
        }
        for (id, epoch, items) in std::mem::take(&mut self.items) {
            let page = self.trail.iter_mut().find(|entry| entry.id == id && entry.epoch == epoch);
            if let Some(page) = page.and_then(|entry| entry.page.as_deref_mut()) {
                page.fill(items, text);
            }
        }
        self.add_more();
        self.live_before(text);
        self.tv_prepare(viewport);
        if let Some(card) = self.withheld_scene(viewport, before, text) {
            return card;
        }
        if let Some(whole) = self.party_banner(viewport, before, text) {
            return whole;
        }
        if let Some(over) = self.over_scene(viewport, before, text) {
            return over;
        }
        let signing = self.signing();
        let at = signing
            .as_ref()
            .map(|(face, print, reach)| At { face, fingerprint: print.as_deref(), reach: *reach });
        let logs = self.folder.is_some() && crate::diagnostics::outside::get().can_show_folder();
        let mut drawn = match &mut self.screen {
            Screen::Connect { problem, busy } => {
                let fields = [
                    Field { key: ADDRESS, label: "Server address", value: &self.address, secrecy: Secrecy::Open },
                    Field { key: NAME, label: "Name", value: &self.name, secrecy: Secrecy::Open },
                    Field { key: PASSWORD, label: "Password", value: &self.password, secrecy: self.connect.secrecy() },
                ];
                let mut scene = screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                    screens::connect(viewport, theme, text, &fields, problem.as_deref(), *busy, at, logs)
                });
                if std::mem::take(&mut self.fresh_form) {
                    scene.claim = scene.default_focus;
                }
                screens::reaching::fits(viewport, before, scene)
            }
            Screen::Who { api, profiles, problem, busy, switching } => {
                let signed_in_as = api.name().filter(|_| *switching);
                let last = keep_last(&self.last, api.server());
                let tiles: Vec<screens::Who<'_>> = profiles
                    .iter()
                    .map(|profile| screens::Who {
                        name: profile.display_name.as_deref().unwrap_or(&profile.name),
                        avatar: crate::people::avatar::Avatar::new(
                            profile.display_name.as_deref().unwrap_or(&profile.name),
                            profile.picture.as_ref(),
                        ),
                        signs_in_as: profile.display_name.as_ref().filter(|shown| **shown != profile.name).map(|_| &*profile.name),
                        kind: match profile.role {
                            witty_client_api::types::Role::Kids => Some("Kids"),
                            witty_client_api::types::Role::Guest => Some("Guest"),
                            _ => None,
                        },
                        password: profile.needs_password,
                        current: signed_in_as == Some(profile.name.as_str()),
                        last: last == Some(profile.name.as_str()),
                    })
                    .collect();
                let page = screens::WhoPage {
                    problem: problem.as_deref(),
                    busy: *busy,
                    server: at,
                    switching: *switching,
                    sign_out: !self.kept_on_device,
                    view: self.here.get(HERE, "whoView").and_then(serde_json::Value::as_str).and_then(screens::WhoView::of).unwrap_or_default(),
                };
                screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                    screens::who(viewport, theme, text, &tiles, &page)
                })
            }
            Screen::Secret(asking) => {
                let profile = &asking.profiles[asking.at];
                let name = profile.display_name.as_deref().unwrap_or(&profile.name);
                screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                    let ask = screens::Secret {
                        name,
                        pin: asking.pin,
                        value: &self.password,
                        secrecy: self.connect.secrecy(),
                        problem: asking.problem.as_deref(),
                        busy: asking.busy,
                        server: at,
                    };
                    screens::secret(viewport, theme, text, &ask)
                })
            }
            Screen::Language(_) => self.language_scene(viewport, before, text),
            Screen::Pair(_) => self.pair_scene(viewport, before, text),
            Screen::Code { .. } => self.code_scene(viewport, before, text),
            Screen::Servers(choosing) => {
                let undo = self.connect.undo_words();
                // Where the list was scrolled to is only in the scene on the screen, and found servers come and go.
                if let Some(before) = before
                    && !std::mem::take(&mut choosing.fresh)
                    && before.id == NodeId::of("Servers")
                {
                    choosing.scrolled = before.scrollers.first().map(|list| list.offset);
                }
                let scrolled = choosing.scrolled;
                let typed = choosing.typed.clone();
                let now = now();
                let turn = if viewport.comfort.reduce_motion { 0 } else { screens::reaching::turn(self.turning) };
                let in_use = self.api.as_ref().map(Api::server);
                let heard = self.browser.as_ref().map(Browser::list).unwrap_or_default();
                let card = |saved: &Saved| {
                    let logo = connecting::logo_peek(&self.artwork, &saved.url);
                    let used = in_use == Some(saved.url.as_str());
                    let tags = [
                        (used, screens::Tag::InUse),
                        (!used && self.book.used_last(saved), screens::Tag::LastUsed),
                        (Book::stale(saved, now), screens::Tag::Stale),
                    ];
                    screens::Card {
                        face: Face::new(saved.shown(), saved.look.as_ref(), logo, &self.page_theme),
                        own: (!saved.called.trim().is_empty() && !saved.name.trim().is_empty()).then(|| {
                            Face::new(saved.name.trim().to_owned(), saved.look.as_ref(), None, &self.page_theme)
                        }),
                        help: self.connect.fault(&saved.url).map(|trouble| trouble.words(&saved.url).1),
                        address: host_of(&saved.url),
                        who: self.folder.as_deref().and_then(|folder| {
                            let kept = keep::kept_name(folder, &saved.url).map(|name| format!("Signed in as {name}"));
                            kept.or_else(|| keep::last(folder, &saved.url).map(|last| format!("Last: {}", last.name)))
                        }),
                        line: self.connect.stays(&saved.url).unwrap_or_else(|| Book::reached(saved, now)),
                        tags: tags.into_iter().filter_map(|(there, tag)| there.then_some(tag)).collect(),
                        asked: self.connect.is_asked(&saved.url).then_some(turn),
                        reach: self.reach_now(&saved.url),
                    }
                };
                let used: Vec<screens::Card> = self.book.list().iter().map(card).collect();
                let found: Vec<screens::Card> = heard
                    .iter()
                    .filter(|found| {
                        !self.book.list().iter().any(|saved| saved.url == found.url || saved.id == found.id)
                    })
                    .map(|found| screens::Card {
                        // Anyone can announce a name: it is said plainly, with where it is.
                        face: Face::new(found.name.clone(), None, None, &self.page_theme),
                        own: None,
                        help: None,
                        address: String::new(),
                        who: None,
                        line: format!("Found on your network · {}", host_of(&found.url)),
                        tags: Vec::new(),
                        asked: None,
                        reach: screens::Reach::AtHome,
                    })
                    .collect();
                let page = screens::Servers {
                    saved: &used,
                    found: &found,
                    saved_first: self.here.get(HERE, SAVED_FIRST).and_then(serde_json::Value::as_bool).unwrap_or(true),
                    scrolled,
                    undo: undo.as_deref(),
                    search: self.connect.search(),
                    chosen: self.book.list().iter().position(|saved| self.connect.chosen.as_ref() == Some(&saved.url)),
                    back: self.api.is_some(),
                    typed: &typed,
                    finger: self.playing.finger,
                };
                let mut scene = screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                    screens::servers(viewport, theme, text, &page)
                });
                if let Some((words, bad, _)) = &self.toast {
                    screens::toast(&mut scene, viewport, &self.theme, words, *bad);
                }
                scene
            }
            Screen::Customise(view) => {
                // Where the list was scrolled to is only in the scene on the screen.
                if let Some(before) = before
                    && !std::mem::take(&mut view.fresh)
                    && before.id == NodeId::of("Customize")
                {
                    view.scrolled = before.scrollers.first().map(|list| list.offset);
                }
                screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                    screens::customise(viewport, theme, text, view)
                })
            }
            Screen::Settings(form) => {
                let id = match &form.pick {
                    None => "Settings",
                    Some(Pick::Colour(_)) => "PickColour",
                    Some(Pick::Folder(_)) => "PickFolder",
                };
                // Where the list was scrolled to is only in the scene on the screen.
                if let Some(before) = before
                    && before.id == NodeId::of(id)
                {
                    let offset = before.scrollers.first().map(|list| list.offset);
                    match &mut form.pick {
                        None if !std::mem::take(&mut form.fresh) => form.scrolled = offset,
                        Some(Pick::Folder(pick)) => {
                            if !std::mem::take(&mut pick.fresh) {
                                pick.scrolled = offset;
                            }
                        }
                        _ => {}
                    }
                }
                let note = form.note.clone();
                screens::own(&viewport.comfort, &self.theme, text, |theme, text| match &form.pick {
                    None => screens::module_settings(viewport, theme, text, form),
                    Some(Pick::Colour(pick)) => screens::pick_colour(viewport, theme, text, pick, note.as_deref()),
                    Some(Pick::Folder(pick)) => screens::pick_folder(viewport, theme, text, pick),
                })
            }
            Screen::Preferences(_) => self.preferences_scene(viewport, before, text),
            Screen::Downloads(_) | Screen::Sizes(_) => self.keeping_scene(viewport, before, text),
            Screen::Own => self.own_scene(viewport, before),
            Screen::Credits(_) => self.credits_scene(viewport, before, text),
            Screen::Module(_) => self.modules_scene(viewport, text),
            Screen::Photo(_) => self.photo_scene(viewport, before, text),
            Screen::Gallery(_) => self.gallery_scene(viewport, before, text),
            Screen::GameWorld(_) => self.gameworld_scene(viewport),
            Screen::Reader(_) => self.reader_scene(viewport, before, text),
            Screen::Status(_) | Screen::Trust(_) | Screen::Enter(_) | Screen::Approve(_) | Screen::Scan(_) => {
                self.connect_scene(viewport, before, text)
            }
            Screen::Diagnostics(_) => self.diagnostics_scene(viewport, before, text),
            Screen::Search => self.search_scene(viewport, text),
            Screen::Remote(_) => self.remote_scene(viewport, before, text),
            Screen::Party(_) => self.party_scene(viewport, before, text),
            Screen::Away(_) => self.away_scene(viewport, before, text),
            Screen::Loading => screens::own(&viewport.comfort, &self.theme, text, |theme, _| {
                screens::skeleton(viewport, theme)
            }),
            Screen::Message(words) => screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                let again = self.play_failed.as_ref() == Some(words);
                screens::message(viewport, theme, text, words, true, again)
            }),
            Screen::Sure(_) => self.sure_scene(viewport, text),
            Screen::Ask(pending) => screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                screens::question(viewport, theme, text, &pending.confirm)
            }),
            Screen::Failed => {
                let words = self.trail.last().and_then(|entry| entry.problem.as_deref()).unwrap_or_default();
                let title = self.trail.last().is_some_and(|entry| playing::is_title(&entry.route));
                screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                    if title {
                        return screens::playing::no_title(viewport, theme, text, words);
                    }
                    screens::trouble::failed(viewport, theme, text, words, self.trail.len() > 1)
                })
            }
            Screen::Page => {
                let away = self.away_status();
                let closed = self.time_closed();
                let above = away.is_some() || closed.is_some();
                let want = self.corner_want();
                // Touch devices have no key or button that goes back where the eye is.
                let touched = cfg!(any(target_os = "ios", target_os = "android")) || self.playing.finger;
                // A page inside the settings has no menu to leave it by, so it has the button too.
                let inside = self.in_settings();
                let goes_back = (touched || inside) && !viewport.tv && self.trail.len() > 1;
                let Some(Entry { id, epoch, page: Some(page), asked, .. }) =
                    self.trail.iter_mut().rev().find(|entry| entry.page.is_some())
                else {
                    return screens::own(&viewport.comfort, &self.theme, text, |theme, _| {
                        screens::skeleton(viewport, theme)
                    });
                };
                page.set_theme(&shown, text);
                if let Some(chrome) = &mut self.chrome {
                    chrome.set_world(page.document(), text);
                }
                if let Some(held) = self.television.held_keys() {
                    page.set_held(held);
                }
                let mut here = match &self.chrome {
                    Some(chrome) => chrome.page_space(page.document()),
                    None => space(viewport, self.letters),
                };
                self.television.top = here.insets.top;
                here.insets.top += self.television.lift;
                // The round Back has a row of its own, except over a picture that fills the top of the page.
                // A header is a picture only where its title has one; without, its words start where Back stands.
                let pictured = page.document().root.children.first().is_some_and(|node| match node.component.as_str() {
                    "Hero" => true,
                    "DetailHeader" => node.props.get("images").is_some_and(|images| images.get("backdrop").is_some()),
                    _ => false,
                });
                if goes_back && !pictured {
                    here.insets.top += 44.0 * viewport.comfort.text_scale.max(1.0) + 8.0;
                }
                if crate::host::in_headset() {
                    here.insets.top += headset::under_menu(page.document());
                }
                // In a headset the tab bar has its own place: the page ends where the bar begins, so nothing of it shows
                // under or beside it.
                let mut cut = 0.0;
                if crate::host::in_headset() && self.chrome.is_some() {
                    cut = here.insets.bottom;
                    here.size.1 -= cut;
                    here.insets.bottom = 0.0;
                }
                // The words about an away connection, and those about a child's hours, have a row of their own above the page.
                let strip = here.insets.top;
                if above {
                    here.insets.top += screens::bar_height(viewport) * 0.25;
                }
                // The bar over the foot of the page stands above the frame's own bar, and the page ends above it.
                let lift = here.insets.bottom + cut;
                let corner = self.film.as_ref().is_some_and(|film| film.view.corner && !film.audio_only);
                if bar.is_some() && !corner {
                    let carries_on = bar.as_ref().is_some_and(|bar| bar.device.is_some());
                    if carries_on {
                        // An offer nobody asked for never lies over the page: the page ends where it begins.
                        let room = screens::bar_room(viewport, true, false) + here.insets.bottom;
                        here.size.1 -= room;
                        here.insets.bottom = 0.0;
                        // Given back to the scene below, as the headset's is.
                        cut += room;
                    } else {
                        here.insets.bottom +=
                            if folded { screens::folded_room(viewport) } else {
                                let music = bar.as_ref().is_some_and(|bar| bar.extras.is_some());
                                screens::bar_room(viewport, false, music)
                            };
                    }
                }
                if cast_here {
                    // With the line for what is on it, while something is.
                    here.insets.bottom += screens::cast::HIGH + if self.host.casting { 40.0 } else { 12.0 };
                }
                let mut foot_buttons = Self::foot_of(page.document());
                if inside {
                    foot_buttons.retain(|(_, key)| *key != CUSTOMISE);
                }
                page.set_foot(foot_buttons);
                // A page with no app bar over it would scroll under the status bar.
                let bare = !viewport.tv && strip <= viewport.insets.top + 1.0;
                let mut scene = page.scene(&here, before, text);
                if bare && !above {
                    clip_under_status(&mut scene, viewport.insets.top);
                }
                if std::mem::take(&mut self.settling) {
                    page.settle(&mut scene);
                }
                scene.size.1 += cut;
                if !viewport.tv {
                    slim_notice(page, &mut scene, &self.theme, text, viewport.comfort.text_scale);
                }
                paging::stations(page, &mut scene);
                let found = cast::of_page(&page.document().page.kind, &scene);
                // On a phone the page fades out under the tab bar, so no cover shows through it.
                let narrow = !viewport.tv && viewport.size.0 < 600.0;
                if narrow && self.chrome.is_some() && lift > 0.0 && cut == 0.0 {
                    let (width, height) = viewport.size;
                    let ground = scene.background;
                    let fill = Fill::Vertical(ground.with_opacity(0.0), ground);
                    let paint = Paint::Box { fill, radius: 0.0, border: None };
                    scene.push("page/fade", Rect::new(0.0, height - lift, width, lift), None, paint);
                }
                // The page's own bar, where it has one, stands over the foot as well.
                let foot = here.insets.bottom + cut;
                let dock = page.dock_height();
                self.covered = foot + dock;
                // Back from another screen: what has focus may be where the bar now stands.
                if before.is_none_or(|before| before.id != scene.id)
                    && let Some(id) = self.page_focus
                {
                    uncover(&mut scene, id, self.covered);
                }
                if let Some(words) = away {
                    away::status_strip(&mut scene, viewport, &self.theme, words, strip);
                }
                if let Some(words) = closed {
                    timing::strip(&mut scene, viewport, &self.theme, words, strip);
                }
                if let Some(chrome) = &mut self.chrome {
                    chrome.set_corner(want);
                    chrome.show(page.document(), scene.scrollers.first().is_some_and(|page| page.offset > 0.0));
                    chrome.set_dock(page.dock_height());
                    // A dock that is a column at the side goes where the frame leaves room for it.
                    if let Some((width, height)) = page.side_dock()
                        && let Some(at) = chrome.dock_at(page.document(), width, height)
                    {
                        page.place_side_dock(&mut scene, at);
                    }
                    self.clock_due = None;
                    if let Some((time, due)) = frame::clock().filter(|_| chrome.wants_clock()) {
                        let full = frame::battery().filter(|_| worlds::games_world(page));
                        chrome.set_clock(&frame::with_battery(time, full));
                        self.clock_due = Some(due);
                    } else {
                        chrome.set_clock("");
                    }
                }
                if let Some((words, bad, _)) = &self.toast {
                    // Above the menu's own bar at the foot.
                    let mut above = viewport.clone();
                    above.size.1 -= here.insets.bottom;
                    screens::toast(&mut scene, &above, &self.theme, words, *bad);
                }
                let mut corner_at = None;
                if let Some(chrome) = &mut self.chrome {
                    let server = self.api.as_ref().map(Api::server);
                    chrome.set_logo(Some(connecting::badge_picture(&self.artwork, server)));
                    chrome.paint(&mut scene, before, text);
                    if self.paging.waits {
                        paging::dot_on_you(&mut scene, chrome, self.theme.danger);
                    }
                    corner_at = chrome.corner_view();
                    if let Some(view) = corner_at {
                        corner_placeholder(&mut scene, view, &self.theme);
                        Self::corner_grip(&mut scene, view, &self.theme);
                    }
                }
                // Its page came on screen: the view plays there again.
                Self::end_corner(&mut self.chrome, &mut self.corner, (&mut self.views, &mut self.modules));
                // An open menu is over everything at the foot: no bar is drawn across it.
                let menu_open = self.chrome.as_ref().is_some_and(|chrome| chrome.list_open());
                self.bar_nodes = match &bar {
                    _ if menu_open => Vec::new(),
                    Some(_) if corner => match (&self.film, &self.player) {
                        (Some(film), Some(_)) => {
                            let (_, nodes) =
                                screens::mini(&mut scene, viewport, &self.theme, &viewing::corner_card(film), lift);
                            nodes
                        }
                        _ => Vec::new(),
                    },
                    Some(bar) => {
                        let shown = screens::Bar {
                            kind: match &bar.device {
                                Some(device) => screens::BarKind::Continue { device },
                                None => {
                                    screens::BarKind::Now { paused: bar.paused, steps: bar.steps, collapsed: folded }
                                }
                            },
                            title: &bar.title,
                            subtitle: bar.subtitle.as_deref(),
                            picture: bar.picture.as_deref(),
                            volume: bar.device.is_none(),
                            done: bar.done,
                            rtl: space(viewport, 0).right_to_left,
                            extras: bar.extras.clone(),
                        };
                        screens::bar(&mut scene, viewport, &self.theme, &shown, lift)
                    }
                    None => Vec::new(),
                };
                for url in page.wanted() {
                    if let (Some(api), true) = (self.api.clone(), asked.insert(url.to_owned())) {
                        let (url, id, epoch) = (url.to_owned(), *id, *epoch);
                        self.work.start(move || {
                            let items = api.fetch(&url).and_then(|json| witty_page::parse_items(&json));
                            Done::Items { id, epoch, url, result: items.map(Box::new) }
                        });
                    }
                }
                if self.disc_in_corner() {
                    self.disc_mini(&mut scene, viewport, lift);
                }
                self.live_on_page(&mut scene, viewport, lift);
                let strip = cast_here.then(|| {
                    self.host.found = found;
                    self.cast_strip()
                });
                // A page with a way back of its own keeps that one only.
                if goes_back && !menu_open && !scene.nodes.iter().any(|node| matches!(node.action, Some(Action::Back))) {
                    let side = 44.0 * viewport.comfort.text_scale.max(1.0);
                    let rtl = space(viewport, 0).right_to_left;
                    let x = if rtl { viewport.size.0 - here.insets.right - side - 8.0 } else { here.insets.left + 8.0 };
                    screens::page_back(&mut scene, &self.theme, (x, self.television.top + 8.0), side, rtl);
                    ringed(&mut scene, NodeId::of(screens::PAGE_BACK), &self.theme, viewport.tv);
                }
                self.page_foot(&mut scene, viewport, before, (foot - cut, dock), text);
                self.doing_button(&mut scene, viewport, foot + dock);
                if let Some(strip) = &strip {
                    self.bar_nodes = screens::cast::strip(&mut scene, viewport, &self.theme, strip, lift);
                }
                let added = self.bar_nodes.iter().copied().chain(["foot/legal", "foot/credits"].map(NodeId::of));
                for id in added.collect::<Vec<_>>() {
                    ringed(&mut scene, id, &self.theme, viewport.tv);
                }
                self.modules_corner(corner_at);
                // What is open over the page is over the frame, too.
                if let Some(page) = self.trail.iter_mut().rev().find_map(|entry| entry.page.as_deref_mut()) {
                    page.overlay(&mut scene, before, &space(viewport, self.letters), text);
                }
                scene
            }
            Screen::Game => self.game_scene(viewport, before, text),
            Screen::Live => self.live_scene(viewport, before),
            Screen::Disc => {
                let mut scene = self.disc_scene(viewport, before);
                if let Some((words, bad, _)) = &self.toast {
                    screens::toast_over_picture(&mut scene, viewport, &self.theme, words, *bad);
                }
                scene
            }
            Screen::Player if self.film.as_ref().is_some_and(|film| film.audio_only) => {
                let mut scene = self.hear_scene(viewport, before, text);
                if let Some((words, bad, _)) = &self.toast {
                    screens::toast(&mut scene, viewport, &self.theme, words, *bad);
                }
                scene
            }
            Screen::Player => {
                // For the phone's Options sheet; asked before the film is borrowed to be changed.
                let (mut heard, mut read) = (None, None);
                if self.film.as_ref().is_some_and(|film| film.options) && self.player.is_some() {
                    heard = self.audio_choices().into_iter().find(|one| one.chosen).map(|one| one.label);
                    let subtitles = self.subtitle_choices().into_iter().find(|one| one.chosen);
                    read = Some(subtitles.map_or_else(|| "Off".to_owned(), |one| one.label));
                }
                let queue = self.queue.as_ref();
                // Asked before the film is borrowed to be drawn.
                let stream_steps = self.stream_steps();
                let together = self.in_party();
                let tv = self.cast_offered();
                let Some(film) = &mut self.film else {
                    return screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                        screens::message(viewport, theme, text, "Loading…", false, false)
                    });
                };
                let state = film.status.state;
                // Where the list was scrolled to is only in the scene on the screen.
                if let (Some(sheet), Some(before)) = (&mut film.sheet, before)
                    && !std::mem::take(&mut sheet.fresh)
                    && before.id == NodeId::of("Player")
                {
                    sheet.scrolled = before.scrollers.first().map(|list| list.offset);
                }
                let features = self.player.as_ref().map(|player| player.features()).unwrap_or_default();
                let rows = film
                    .sheet
                    .as_ref()
                    .map(|sheet| Self::rows(film, sheet, &self.viewing, self.player.as_deref(), self.playing.sleep))
                    .map(|mut rows| {
                        for row in &mut rows {
                            row.picture =
                                row.picture.take().and_then(|id| self.api.as_ref().and_then(|api| api.picture_url(&id)));
                        }
                        rows
                    })
                    .unwrap_or_default();
                // The queue's buttons are there while the title is the queue's current entry.
                let queue = queue.filter(|queue| queue::is_playing(queue, &film.item));
                let entries: Vec<screens::Place> = match (&film.sheet, queue) {
                    (Some(sheet), Some(queue)) if sheet.tab == Tab::Queue => {
                        let at = queue::current_index(queue);
                        queue
                            .items
                            .iter()
                            .enumerate()
                            .map(|(place, entry)| screens::Place {
                                title: entry.title.clone(),
                                subtitle: entry.subtitle.clone().filter(|sub| !sub.is_empty()),
                                line: queue::line(entry),
                                standing: match at {
                                    Some(now) if place == now => screens::Standing::Now,
                                    Some(now) if place < now => screens::Standing::Played,
                                    _ => screens::Standing::Coming,
                                },
                            })
                            .collect()
                    }
                    _ => Vec::new(),
                };
                let tabs: &[Tab] = if queue.is_some() { &Tab::ALL } else { &Tab::ALL[1..] };
                let all = film.status.duration.or(film.duration).unwrap_or(0.0);
                let mine = self.viewing.of(&film.item);
                let scene_name =
                    film.view.scene_words(film.status.position).filter(|_| !film.view.served.scenes.is_empty());
                let aim_at = film
                    .view
                    .held
                    .filter(|_| all > 0.0)
                    .map(|at| (at / all) as f32)
                    .or(self.playing.aim.filter(|_| all > 0.0));
                let aimed_at = aim_at.map(|at| all * f64::from(at));
                let aim_name = aimed_at
                    .filter(|_| film.view.served.scenes.len() > 1)
                    .and_then(|at| film.view.scene_words(at));
                let aim_picture = aimed_at
                    .and_then(|at| film.view.served.scene_at(at))
                    .and_then(|at| film.view.served.scenes.get(at))
                    .filter(|scene| !film.view.filterer.hidden(scene.start))
                    .and_then(|scene| scene.picture.as_deref())
                    .and_then(|id| self.api.as_ref().and_then(|api| api.picture_url(id)));
                let unplayable = self.api.as_ref().and_then(Api::unplayable_words);
                let may_hear_again = !film.audio_only && !film.subtitles.is_empty() && !together;
                let view = screens::View {
                    aim: aim_at.map(|at| screens::Aim {
                        at,
                        chapter: aim_name.as_deref(),
                        picture: aim_picture.as_deref(),
                    }),
                    rtl: space(viewport, 0).right_to_left,
                    prompt: film.view.prompt.as_ref().map(|prompt| prompt.words.as_str()),
                    undo: film.view.skipper.undoing().map(|undo| undo.words.as_str()),
                    note: film.view.noted(),
                    ticks: if mine.marks { film.view.marks(all) } else { Vec::new() },
                    spans: if mine.marks { film.view.spans(all) } else { Vec::new() },
                    scene: scene_name.as_deref(),
                    remote: film.view.remote && features.disc_menu,
                    party: self.party.on_button(),
                    elsewhere: self.remote.offered(),
                    elsewhere_low: self.prefs.play_on_bar == Some(true),
                    can_remote: !film.audio_only,
                    pad: (film.view.remote && !features.disc_menu)
                        .then_some(video::viewing::Pad { strip: mine.strip, ..self.viewing.pad }),
                    turns: self.own.turns(),
                    pip: film.view.pip,
                    airplay: film.view.airplay,
                    scenes: !film.view.served.scenes.is_empty(),
                    served: film.local.is_none(),
                    stopped: film.view.trouble.as_ref().map(|trouble| screens::Stopped {
                        why: match (trouble.cause, &unplayable) {
                            (video::mend::Cause::Unplayable, Some(words)) => words,
                            _ => trouble.cause.words(),
                        },
                        detail: trouble.detail.as_deref(),
                        trying: trouble.trying,
                        never: !film.audio_only && !film.view.blank.seen,
                        quality: film.local.is_none()
                            && !film.item.is_empty()
                            && !film.audio_only
                            && trouble.cause != video::mend::Cause::Refused,
                    }),
                    over: film.view.over.as_ref(),
                    asking: self.playing.asking.is_some(),
                    said: may_hear_again,
                    waiting: film.view.waiting.map(|since| since.elapsed()),
                    preparing: film.view.preparing,
                    buffered: (all > 0.0)
                        .then(|| self.player.as_ref().and_then(|player| player.snapshot().buffered))
                        .flatten()
                        .filter(|_| film.visible())
                        .map(|to| (to / all) as f32),
                    hushed: film.hushed,
                    full: self.fullscreen,
                    can_full: !viewport.tv && !crate::host::in_headset(),
                    no_queue: queue.is_none(),
                    method: match film.view.served.method {
                        _ if film.local.is_some() => None,
                        video::Method::Direct => Some("Direct play"),
                        video::Method::Remux => Some("Rewrapped"),
                        video::Method::Transcode => Some("Transcoding"),
                        video::Method::Other => None,
                    },
                    quality: film.view.guard.asking().words().split(" · ").next().unwrap_or("Auto"),
                    speed: film.speed,
                    audio: !film.audio.is_empty()
                        || self.player.as_ref().is_some_and(|player| !player.tracks(Kind::Audio).is_empty()),
                    subtitles: !film.subtitles.is_empty()
                        || self.player.as_ref().is_some_and(|player| !player.tracks(Kind::Subtitles).is_empty()),
                    volume: self.player.as_ref().map_or(1.0, |player| player.volume() as f32),
                    no_bar: !mine.seek_bar,
                    // With no queue, what the server offers next is the show's next episode.
                    next_episode: queue.map_or(film.next.is_some(), queue::next_is_episode),
                    ladder: film.view.served.ladder.clone(),
                    source_kbps: film.view.served.source.as_ref()
                        .and_then(|source| source.bitrate_kbps)
                        .and_then(|kbps| u32::try_from(kbps).ok()),
                };
                let options = film.options.then(|| {
                    let list = NodeId::of("options/list");
                    before.and_then(|before| before.scrollers.iter().find(|one| one.id == list)).map(|one| one.offset)
                });
                let playing = Playing {
                    tv,
                    options,
                    heard,
                    read,
                    status: if state == State::Loading { "Loading…" } else { "" },
                    paused: state == State::Paused,
                    position: film.view.held.unwrap_or(film.status.position),
                    duration: film.duration,
                    controls: film.visible() && !self.own.small,
                    back: self.habits.back,
                    forward: self.habits.forward,
                    sheet: film.sheet.as_ref().map(|sheet| screens::Sheet {
                        grid: matches!(sheet.tab, Tab::Audio | Tab::Subtitles | Tab::Speed)
                            || sheet.tab == Tab::More && film.view.page == video::pages::Page::Scenes,
                        tab: sheet.tab,
                        tabs,
                        rows: &rows,
                        coming: queue.filter(|_| sheet.tab == Tab::Queue).map(|queue| screens::Coming {
                            shuffle: queue.shuffle,
                            repeat: queue::repeat_words(queue.repeat),
                            entries: &entries,
                            last: queue::current_index(queue).is_some_and(|at| at + 1 == queue.items.len()),
                            more: entries.len().saturating_sub(screens::MOST_ENTRIES),
                            note: self.queue_note.as_deref(),
                        }),
                        scrolled: sheet.scrolled,
                        equalizer: (sheet.tab == Tab::More && film.view.page == video::pages::Page::Equalizer)
                            .then(|| self.viewing.equalizer.view()),
                    }),
                    title: if film.title.is_empty() { "Playing" } else { &film.title },
                    subtitle: film.subtitle.as_deref().filter(|sub| !sub.is_empty()),
                    music: film.audio_only,
                    view,
                    captions: screens::Captions { words: &film.captions, look: self.viewing.of(&film.item).look },
                    skip: film.taps.mark(Instant::now()),
                    steps: queue.map(queue::steps).or(stream_steps).or_else(|| {
                        film.next.as_ref().filter(|_| !film.audio_only)?;
                        Some(queue::Steps { previous: true, next: true })
                    }),
                    // "End of this one": nothing is offered to follow it.
                    next: match (film.up, &film.next) {
                        _ if self.playing.sleep == video::sleep::Sleep::End => None,
                        (Up::Counting(until), Some(next)) => Some(screens::NextCard {
                            because: None,
                            title: &next.title,
                            subtitle: next.subtitle.as_deref().filter(|sub| !sub.is_empty()),
                            // Offered from where the credits begin, and counted once it is close.
                            seconds: Some(until.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u32)
                                .filter(|seconds| *seconds <= next.countdown_sec.max(0) as u32),
                        }),
                        _ => film.view.suggest.as_ref().and_then(|over| {
                            let one = over.next.first()?;
                            Some(screens::NextCard {
                                because: Some(if over.because.is_empty() {
                                    "You might also like"
                                } else {
                                    over.because.as_str()
                                }),
                                title: &one.title,
                                subtitle: one.line.as_deref(),
                                seconds: None,
                            })
                        }),
                    },
                };
                {
                    let theme = screens::comfortable(&viewport.comfort, &self.theme);
                    let mut scene = screens::player(viewport, &theme, &playing);
                    if crate::host::in_headset() {
                        screens::player_sheet::name_shown(&mut scene, viewport, &theme, self.over);
                    }
                    screens::heavy(&viewport.comfort, &mut scene);
                    self.playing.window = viewport.size;
                    self.playing.track = scene.node(NodeId::of("track")).map(|node| node.rect).unwrap_or_default();
                    let track = self.playing.track;
                    self.playing.flipped = scene
                        .node(NodeId::of(&format!("{SEEK}0")))
                        .is_some_and(|node| node.rect.x > track.x + track.w / 2.0);
                    scene
                }
            }
        };
        self.live_card(&mut drawn, viewport);
        if matches!(
            self.screen,
            Screen::Connect { .. } | Screen::Code { .. } | Screen::Pair(_) | Screen::Who { .. } | Screen::Secret(_)
        ) {
            // Where it was scrolled to is only in the scene on the screen.
            let at = before.filter(|before| before.id == drawn.id).and_then(|before| before.scrollers.first());
            let at = at.map(|page| page.offset);
            screens::scrolls(&mut drawn, viewport, at);
        }
        self.cover_picture(&mut drawn);
        drawn
    }

    fn act(&mut self, action: Action, ask: &mut Ask) {
        if self.saver_stir() {
            return ask.refresh();
        }
        self.someone_there();
        // Over the list of keys, only its way back and the title bar are pressed.
        if self.keys_sheet && !matches!(action, Action::App(name) if name.starts_with("titlebar/")) {
            if matches!(action, Action::Back) || matches!(action, Action::App(name) if name == crate::settings_screens::BACK) {
                self.keys_sheet = false;
                ask.refresh();
            }
            return;
        }
        // A programme that is on now is watched when it is pressed.
        if !(matches!(action, Action::Navigate(_)) && self.live_press_plays()) {
            self.acted(action, ask);
        }
        self.speak_new(ask);
    }

    fn event(&mut self, event: Event, ask: &mut Ask) -> bool {
        self.by_keys |= matches!(event, Event::Key { .. });
        let event = back_of(event);
        self.remote.stir();
        if !matches!(event, Event::Hidden | Event::Shown) {
            // The first press only puts the saver away.
            if self.saver_stir() {
                ask.refresh();
                return true;
            }
            self.someone_there();
            if self.still_event(&event, ask) {
                return true;
            }
        }
        if matches!(event, Event::Hidden | Event::Shown) {
            self.visual_seen(event == Event::Shown);
            self.remote_away(event == Event::Hidden);
            self.out_of_sight(event == Event::Hidden);
            self.away_shown(event == Event::Shown);
            // Before anything below takes the event: live TV stops its picture and says it was its own.
            if event == Event::Hidden {
                self.save();
                self.note_place();
            }
            if event == Event::Shown {
                self.recheck_server();
                self.party_shown();
                crate::notes::system::look_again();
                self.notes.look();
            }
        }
        if self.keys_event(&event, ask) {
            return true;
        }
        if self.corner_event(&event, ask) || self.party_banner_key(&event, ask) {
            return true;
        }
        if self.sure_typed(&event, ask) {
            return true;
        }
        let over = self.tv_over();
        // A programme of a guide has its own page of everything that can be done; the page's menu would come first.
        if !over && !self.page_asks() && matches!(event, Event::Context(_)) && self.live_event(&event, ask) {
            return true;
        }
        if !over && (self.page_event(&event, ask) || self.arrange_event(&event, ask)) {
            return true;
        }
        if self.game_event(&event, ask) {
            return true;
        }
        if self.tv_event(&event, ask) || !over && self.web_event(&event) {
            return true;
        }
        if self.live_event(&event, ask) || self.disc.is_some() && self.disc_event(&event, ask) || self.search_event(&event, ask) {
            return true;
        }
        // What an on-screen keyboard types is for what is under it.
        if over && (self.page_event(&event, ask) || self.arrange_event(&event, ask)) {
            return true;
        }
        if self.hear_event(&event, ask) {
            return true;
        }
        let playing = matches!(self.screen, Screen::Player);
        let sheet = playing && self.film.as_ref().is_some_and(|film| film.sheet.is_some());
        let connecting = matches!(self.screen, Screen::Connect { busy: false, .. } | Screen::Code { busy: false, .. })
            || matches!(&self.screen, Screen::Secret(asking) if !asking.busy);
        match event {
            Event::Back if self.notice_back() => {}
            Event::Back if self.frame_back(ask) => {}
            Event::Back if self.page_back(ask) => {}
            // A menu that folds and was opened closes before the page is left.
            Event::Back
                if matches!(self.screen, Screen::Page)
                    && self.prefs.menu_open != Some(true)
                    && self.chrome.as_mut().is_some_and(Chrome::close_rail) => {}
            // A keyboard's Escape shrinks a film to the corner; the Back button of the player closes it.
            Event::Back if playing && !sheet && self.escapes_to_corner() => self.keep_in_corner(),
            Event::Back => {
                if !self.back() && !self.back_out_of_tv() {
                    return false;
                }
            }
            // The media key works for what is in the bar, too.
            Event::PlayPause if self.film.is_some() => self.play_pause(),
            // On a television the same key plays the title that has focus.
            Event::PlayPause if self.play_card(ask) => {}
            Event::Key { ref key, ctrl: false, .. } if !playing && self.bar_key(key, ask) => {}
            Event::Up | Event::Down | Event::Left | Event::Right
                if playing
                    && !sheet
                    && self.film.as_ref().is_some_and(|film| film.view.remote)
                    && self.player.as_ref().is_some_and(|player| player.features().disc_menu) =>
            {
                if let (Some(key), Some(player)) = (viewing::disc_key_of(&event), &mut self.player) {
                    player.disc_key(key);
                }
            }
            Event::Left | Event::Right | Event::SetValue(..)
                if playing && !sheet && self.volume_bar(&event, ask) => {}
            Event::Left if playing && !sheet => self.key_step(false),
            Event::Right if playing && !sheet => self.key_step(true),
            Event::Key { ref key, ctrl: false, .. } if self.notice_key(key, ask) => {}
            // A screen reader set the seek bar to a second.
            Event::SetValue(node, to) if playing && !sheet && node == NodeId::of("seek") => self.seek_seconds(to),
            Event::Left | Event::Right | Event::SetValue(..) if self.remote_bar(&event) => {}
            // A television's remote reaches the words and the sound in one press while the picture plays: Down the
            // subtitles, Up the sound (Menu too, where a remote has it). OK still brings the controls.
            Event::Up if playing && !sheet && self.tv && self.bare_picture_with(Tab::Audio) => {
                self.open_sheet(Tab::Audio);
            }
            Event::Down if playing && !sheet && self.tv && self.bare_picture_with(Tab::Subtitles) => {
                self.open_sheet(Tab::Subtitles);
            }
            Event::Key { key: witty_shell::Key::Named(witty_shell::NamedKey::ContextMenu), .. }
                if playing && !sheet && self.tv && self.bare_picture_with(Tab::Audio) =>
            {
                self.open_sheet(Tab::Audio);
            }
            // A television's remote has its own volume keys: these bring the controls, to go along them.
            Event::Up | Event::Down if playing && !sheet && self.tv => {
                if let Some(film) = &mut self.film {
                    film.show_controls();
                }
            }
            Event::Up | Event::Down if playing && !sheet => {
                let command = if event == Event::Up { Command::VolumeUp } else { Command::VolumeDown };
                self.player_command(command, ask);
            }
            Event::Type(field, words) if self.typed_in_credits(field, Some(&words)) => {}
            Event::Erase(field) if self.typed_in_credits(field, None) => {}
            Event::Type(field, words) if self.typed_in_find(field, Some(&words)) => {}
            Event::Erase(field) if self.typed_in_find(field, None) => {}
            Event::Type(field, words) if self.language_typing(field, Some(&words)) => {}
            Event::Erase(field) if self.language_typing(field, None) => {}
            Event::Type(field, words) if self.connect_typing(field, Some(&words)) => {}
            Event::Erase(field) if self.connect_typing(field, None) => {}
            Event::Type(field, words) if self.party_typed(field, Some(&words)) => {}
            Event::Erase(field) if self.party_typed(field, None) => {}
            Event::Type(field, words) if self.remote_typed(field, Some(&words)) => {}
            Event::Erase(field) if self.remote_typed(field, None) => {}
            Event::Type(field, words) if self.away_typed(field, Some(&words)) => {}
            Event::Erase(field) if self.away_typed(field, None) => {}
            Event::Type(field, words) if matches!(self.screen, Screen::Preferences(_)) => {
                if !self.typed_in_preferences(field, Some(&words)) {
                    return false;
                }
            }
            Event::Erase(field) if matches!(self.screen, Screen::Preferences(_)) => {
                if !self.typed_in_preferences(field, None) {
                    return false;
                }
            }
            Event::Context(node) if self.server_context(node) => {}
            Event::Context(node) if self.hit_menu(node) => {}
            Event::Remove(node) if self.server_delete(node, ask) => {}
            Event::Swiped(node) if self.server_swiped(node, ask) => {}
            _ if matches!(self.screen, Screen::Gallery(_)) && self.gallery_event(&event) => {}
            _ if matches!(self.screen, Screen::Reader(_)) && self.reader_event(&event, ask) => {}
            _ if matches!(self.screen, Screen::Photo(_)) && self.photo_event(&event, ask) => {}
            Event::Key { key, ctrl, .. } if playing && self.player_key(&key, ctrl, ask) => {}
            Event::Key { key, ctrl, .. } if self.window_key(&key, ctrl, ask) => {}
            Event::Key { key: witty_shell::Key::Char('z'), ctrl: true, alt: false, .. } if self.undo_key(ask) => {}
            Event::Key { ref key, ctrl, alt: false, .. } if self.go_key(key, ctrl, ask) => {}
            Event::FilesOver(_) => {}
            Event::FilesDropped(paths) | Event::FilesOpened(paths) => self.open_files(paths, ask),
            Event::Button(button) if button.page_key().is_some_and(|key| self.page_key(key, ask)) => {}
            Event::Key { key: witty_shell::Key::Char(letter), ctrl: false, alt: false, .. }
                if !self.in_field && self.code_letter(letter, ask) => {}
            Event::Key { key: witty_shell::Key::Char(letter), ctrl: false, alt: false, .. }
                if !self.in_field && self.letter_key(letter, ask) => {}
            Event::Button(button) if self.button(button, ask) => {}
            Event::Key { key, ctrl: false, .. } if self.tab_key(&key, ask) => {}
            Event::Key { key, ctrl, .. } if self.settings_key(&key, ctrl) => {}
            Event::Type(field, words) if matches!(self.screen, Screen::Settings(_)) => {
                if !self.typed_in_form(field, Some(&words)) {
                    return false;
                }
            }
            Event::Erase(field) if matches!(self.screen, Screen::Settings(_)) => {
                if !self.typed_in_form(field, None) {
                    return false;
                }
            }
            Event::Type(field, words) if connecting => match self.field(field) {
                Some(field) => field.push_str(&words),
                None => return false,
            },
            Event::Erase(field) if connecting => drop(self.field(field).and_then(String::pop)),
            Event::Customise if matches!(self.screen, Screen::Page) => {
                if !self.customise() {
                    ask.announce("This page can't be arranged.");
                }
            }
            Event::Hidden => return false,
            _ => return false,
        }
        self.browse();
        ask.refresh();
        true
    }

    fn goes_back(&self) -> bool {
        if self.keys_sheet || self.tv_goes_back() || self.cards.showing() {
            return true;
        }
        // Over a first page, where Menu would otherwise leave an Apple TV: the screen saver, and a part of the page that
        // is only shown.
        if self.saver_up() || self.tv_part.is_some() {
            return true;
        }
        match self.screen {
            Screen::Player
            | Screen::Disc
            | Screen::Game
            | Screen::Live
            | Screen::Message(_)
            | Screen::Ask(_)
            | Screen::Pair(_)
            | Screen::Failed
            | Screen::Code { .. } => true,
            Screen::Who { .. } | Screen::Secret(_) | Screen::Sure(_) | Screen::Connect { .. } => true,
            Screen::Servers(_) => self.api.is_some() || self.connect.is_over(),
            Screen::Language(ref choosing) => choosing.goes_back(),
            Screen::Status(_) | Screen::Trust(_) | Screen::Enter(_) | Screen::Approve(_) | Screen::Scan(_) => true,
            Screen::Customise(_)
            | Screen::Settings(_)
            | Screen::Preferences(_)
            | Screen::Sizes(_)
            | Screen::Credits(_)
            | Screen::Photo(_)
            | Screen::Reader(_)
            | Screen::Gallery(_)
            | Screen::GameWorld(_)
            | Screen::Own
            | Screen::Module(_)
            | Screen::Diagnostics(_)
            | Screen::Remote(_)
            | Screen::Party(_)
            | Screen::Away(_) => true,
            Screen::Downloads(_) => !self.trail.is_empty(),
            Screen::Page => {
                self.trail.len() > 1
                    || self.to_menu().is_some()
                    || self.page().is_some_and(Page::options_open)
                    || self.page_asks()
            }
            Screen::Loading | Screen::Search => self.trail.len() > 1,
        }
    }

    fn wake(&mut self, ask: &mut Ask) {
        self.saver_wake(ask);
        while let Some(done) = self.work.finished() {
            self.finish(done, ask);
        }
        self.world_wake(ask);
        self.airing_wake(ask);
        self.welcome_newcomer(ask);
        self.title_art_wake(ask);
        // A server that was heard, or let go of, changes the list.
        if matches!(self.screen, Screen::Servers(_)) {
            ask.refresh();
        }
        self.reader_wake(Instant::now());
        if self.photo_wake(Instant::now()) {
            ask.refresh();
        }
        self.browse();
        while let Some(heard) = self.events.as_ref().and_then(Events::heard) {
            match heard {
                Heard::Changed => self.changed(),
                Heard::Progress => self.progressed(),
                Heard::Rules => {
                    self.changed();
                    self.time.look();
                    self.notes.look();
                    self.remote_ask();
                    self.party_ask();
                    self.live_rules();
                    self.look_filters();
                }
                // Another screen of this sign-in changed the queue, when its version is newer than the one kept.
                Heard::Queue(version) => {
                    if version.is_none_or(|version| self.queue.as_ref().is_none_or(|queue| version > queue.version)) {
                        self.pull_queue();
                    }
                    self.pull_others();
                }
                Heard::Party => self.party_ask(),
                Heard::Notices => self.notes.look(),
                Heard::Offline => self.downloads.offline_changed(),
                Heard::Lost => {
                    self.say_contact("Lost contact with the server. Trying again.", true, ask);
                    self.away_lost();
                }
                Heard::Found => {
                    self.say_contact("The server answers again.", false, ask);
                    self.mend_now();
                    self.look_filters();
                    self.changed();
                    self.notes.look();
                }
                Heard::Module(module) => {
                    if let Some(api) = &self.api {
                        self.modules.module_changed(&module, false, api);
                    }
                    self.changed();
                    self.module_menus_again();
                }
                Heard::ModuleSettings(module) => {
                    if let Some(api) = &self.api {
                        self.modules.module_changed(&module, true, api);
                    }
                }
                Heard::SignedOut => self.leave(false, Some(self.signed_out_words().into())),
            }
            ask.refresh();
        }
        if self.api.as_ref().is_some_and(Api::ended) {
            self.leave(false, Some(self.signed_out_words().into()));
            ask.refresh();
        }
        if self.toast.as_ref().is_some_and(|(.., until)| *until <= Instant::now()) && !self.toast_stays() {
            self.toast = None;
            ask.refresh();
        }
        self.ask_again();
        // The frame's clock shows the new minute.
        if self.clock_due.is_some_and(|due| due <= Instant::now()) {
            self.clock_due = None;
            ask.refresh();
        }
        self.code_wake(ask);
        self.disc_wake(ask);
        self.game_wake(ask);
        self.keeping_wake(ask);
        self.modules_wake(ask);
        self.connect_wake(ask);
        self.diag_wake(ask);
        self.search_wake(ask);
        self.page_wake(ask);
        self.hear_wake(ask);
        self.tv_wake(ask);
        self.time_wake();
        self.notes_wake(ask);
        self.remote_wake(ask);
        self.party_wake(ask);
        self.away_wake(ask);
        self.live_wake(ask);
        self.playing_wake(ask);
        self.system_wake(ask);
        self.doing_wake();
        self.tabs_wake();
        if !matches!(self.screen, Screen::Player) {
            self.show = None;
        }
        self.visual_wake(ask);
        self.spectrum_wake(ask);
        self.shut_wake(ask);
        // Only when the engine says there's a new picture: a film that's paused, or isn't there, draws nothing. The
        // subtitles are looked at with each picture, and the scene is made again when their words change.
        if let Some(player) = self.player.as_ref().filter(|player| player.waiting()) {
            ask.redraw();
            if self.film.is_some() {
                let words: Vec<String> = player
                    .cues()
                    .into_iter()
                    .filter_map(|cue| match cue {
                        crate::engine::Cue::Words(words) => Some(words),
                        crate::engine::Cue::Picture { .. } => None,
                    })
                    .collect();
                let mut words = self.words_now(words);
                if self.picture_hidden() {
                    words.clear();
                }
                if let Some(film) = self.film.as_mut().filter(|film| film.captions != words) {
                    film.captions = words;
                    ask.refresh();
                }
            }
        }
        self.filter_wake(Instant::now(), ask);
        if let Some(film) = &self.film {
            let (before, shown, card) = (film.next_tick, film.visible(), film.card());
            self.tick();
            self.streams_tick();
            // With the controls away, or under the sheet, there's nothing that changes, so nothing is drawn. The bar
            // over a page shows nothing that moves.
            let on_player = matches!(self.screen, Screen::Player);
            let changed = match &self.film {
                Some(film) => on_player && film.next_tick != before && (shown || film.visible() || card || film.card()),
                None => true,
            };
            if changed {
                ask.refresh();
            }
        }
        self.speak_new(ask);
    }

    fn alarm(&self) -> Option<Instant> {
        let saver = self.saver_alarm();
        let screen = match &self.screen {
            Screen::Pair(code) => code.alarm(),
            _ => None,
        };
        let screen = screen.into_iter().chain(self.film.as_ref().map(|film| film.next_tick)).min();
        screen
            .into_iter()
            .chain(self.world_alarm())
            .chain(self.airing_alarm())
            .chain(self.keeping_alarm())
            .chain(self.connect_alarm())
            .chain(self.remote_alarm())
            .chain(self.party_alarm())
            .chain(self.away_alarm())
            .chain(self.playing_alarm())
            .chain(self.streams_alarm())
            .chain(self.system_alarm())
            .chain(self.doing_alarm())
            .chain(self.clock_due)
            .chain(self.notes_alarm())
            .chain(self.page_due())
            .chain(self.disc.as_ref().and_then(|deck| deck.alarm()))
            .chain(self.game.as_ref().and_then(|game| game.alarm()))
            .chain(self.modules_alarm())
            .chain(self.photo_alarm())
            .chain(self.reader_alarm())
            .chain(self.live_alarm())
            .chain(self.search_alarm())
            .chain(self.page_alarm())
            .chain(self.hear_alarm())
            .chain(self.tv_alarm())
            .chain(saver)
            .chain(self.time_alarm())
            .chain(self.toast.as_ref().filter(|_| !self.toast_stays()).map(|(.., until)| *until))
            .chain(self.show.as_ref().and_then(Show::alarm))
            .chain(self.spectrum_alarm())
            .chain(self.shut_until)
            .min()
    }
}

impl Client {
    /// A problem stays until its cross is pressed; other words go by themselves, and so does everything said over a
    /// picture that plays.
    fn toast_stays(&self) -> bool {
        let picture = match &self.screen {
            Screen::Player => !self.film.as_ref().is_some_and(|film| film.audio_only),
            Screen::Disc | Screen::Game | Screen::Live => true,
            _ => false,
        };
        !picture && self.toast.as_ref().is_some_and(|(_, bad, _)| *bad)
    }

    /// What a press does.
    fn acted(&mut self, action: Action, ask: &mut Ask) {
        self.remote.stir();
        if matches!(&action, Action::App(name) if *name == screens::CLOSE_TOAST) {
            self.toast = None;
            return ask.refresh();
        }
        // Any line of the phone's Options sheet, or its Close, puts it away.
        if let Action::App(name) = &action
            && ![screens::player_sheet::OPTIONS, screens::player_sheet::OPTIONS_CARD].contains(name)
            && let Some(film) = &mut self.film
        {
            film.options = false;
        }
        // A button of an entry of the queue.
        if let Action::App(name) = &action
            && let Some((button, at)) = screens::entry_button(name)
        {
            self.entry_pressed(button, at, ask);
            ask.refresh();
            return;
        }
        if let Action::App(name) = &action
            && self.notice_act(name, ask)
        {
            return ask.refresh();
        }
        if self.search_act(&action, ask) || self.tv_act(&action, ask) || self.hear_act(&action, ask) {
            return;
        }
        match action {
            Action::Play { item, resume, queue, .. } if queue.is_empty() => {
                // "Play" plays in the window: casting is what the other button is for.
                self.host.casting = false;
                return self.play(item, resume, None);
            }
            // A place in a list or an album: the list is the queue, and this one plays, from where the page says.
            Action::Play { item, queue, start, .. } => {
                let start = start.or_else(|| queue.iter().position(|each| *each == item)).unwrap_or(0);
                self.edit_queue(Edit::Start { items: queue, start, shuffle: false }, Then::Play { resume: false });
            }
            Action::Back => drop(self.back()),
            Action::App(witty_page::LEAVE_WORLD) => self.leave_world(),
            Action::Control { node, part } if node == crate::readers::NODE => {
                _ = self.share_act(&part, ask) || self.reader_act(&part, ask) || self.gallery_act(&part, ask) || self.gameworld_act(&part, ask) || self.photo_part(&part);
            }
            Action::Control { node, part } => self.control(&node, &part, ask),
            Action::App(paging::MENU) => self.open_page_menu(ask),
            Action::Frame(stop) => {
                let picked = self.chrome.as_mut().and_then(|chrome| chrome.pick(stop));
                self.corner_ended();
                if let Some(action) = picked {
                    // From the settings, the top menu leads on as from the page under them.
                    if matches!(self.screen, Screen::Preferences(_))
                        && matches!(&action, Action::Navigate(to) if to != "/settings")
                    {
                        self.settle();
                    }
                    // Only a page is gone into. A screen of the app's own has the focus, and Back its way back to here.
                    self.television.enter = self.tv
                        && matches!(&action, Action::Navigate(to) if to == "/more" || router::resolve(&self.routes, to).is_some());
                    return self.act(action, ask);
                }
            }
            Action::Navigate(to) => self.go(&to),
            Action::Command { op, .. } if op == CUSTOMISE_OP => _ = self.customise(),
            // The app's own, from a button of a page: never the server's to do.
            Action::Command { op, item, confirm, .. } if op.starts_with("app.") => {
                let action = witty_screens::Action { confirm, ..witty_screens::Action::command(op, item) };
                self.run(witty_page::Deed { action, ..Default::default() }, ask);
            }
            Action::Command { op, item, .. } if op == witty_page::OVERVIEW || op == witty_page::PAUSE => {
                if let Some(page) = self.page_mut() {
                    if op == witty_page::PAUSE { page.toggle_pause(&item) } else { page.toggle_overview(&item) }
                }
            }
            Action::Command { op, item, section, params, confirm } => {
                if self.section_retry(&op, &params) {
                    return ask.refresh();
                }
                if self.live_unpicked(&op, &item, ask) {
                    return;
                }
                self.live_commanded(&op, &item);
                self.command((&op, &item, &section), (&params, &confirm));
            }
            Action::App(name) if self.sure_act(name, ask) => {}
            Action::App(timing::CLOSED) => {
                self.time_over();
                ask.refresh();
            }
            Action::App(name) if self.disc_act(name, ask) => {}
            Action::App(name) if self.game_act(name, ask) => {}
            Action::App(name) if self.live_act(name, ask) => {}
            Action::App(name)
                if self.credits_pressed(name, ask)
                    || self.keeping(name, ask)
                    || self.connecting(name, ask)
                    || self.diagnosing(name, ask)
                    || self.remote_act(name, ask)
                    || self.party_act(name, ask)
                    || self.away_act(name, ask)
                    || self.photo_act(name)
                    || self.module_act(name, ask) => {}
            Action::App(name) if self.own_act(name, ask) || self.playing_act(name, ask) => {}
            Action::App(name) if self.frame_act(name, ask) => {}
            Action::App(name) if self.video_action(name, ask) => {}
            Action::App(name) if self.arranging(name, ask) || self.forming(name, ask) || self.preferring(name, ask) => {
            }
            Action::App(witty_page::OPTIONS) => {
                let open = self.page().is_some_and(Page::options_open);
                self.options(!open);
            }
            Action::App(witty_page::OPTIONS_SHEET) => {}
            Action::App(CUSTOMISE) => _ = self.customise(),
            Action::App(VERIFY | CODE) => self.verify(),
            Action::App(RETRY) => self.retry(),
            Action::App(screens::COMMAND_YES) => self.send_confirmed(),
            Action::App(CONNECT) => self.sign_in(),
            Action::App(PAIR) => self.pair(),
            // The card stands over a tab's first page too, with nothing under it: its Back goes Home then.
            Action::App(screens::television::BACK) => {
                if !self.back() {
                    self.go("/");
                }
            }
            Action::App(screens::television::LEAVE) => self.leave_tv(ask),
            Action::App(CANCEL) => drop(self.back()),
            Action::App(PLAY_PAUSE) => self.play_pause(),
            Action::App(REWIND) => self.step(-self.habits.back),
            Action::App(FORWARD) => self.step(self.habits.forward),
            Action::App(SETTINGS) => self.open_sheet(Tab::Audio),
            Action::App(name) if name.starts_with(screens::equalizer::PREFIX) => self.equalizer_action(name, ask),
            Action::App(screens::player_sheet::OPTIONS) => {
                if let Some(film) = &mut self.film {
                    film.options = true;
                }
            }
            Action::App(screens::player_sheet::OPTIONS_CLOSE | screens::player_sheet::OPTIONS_CARD) => {}
            Action::App(UP_NEXT) => self.open_sheet(Tab::Queue),
            Action::App(PREVIOUS | BAR_PREVIOUS) => self.previous(),
            Action::App(NEXT | BAR_NEXT) => self.next_entry(),
            Action::App(BAR_PLAY_PAUSE) => self.play_pause(),
            Action::App(BAR_OPEN) => {
                self.screen = Screen::Player;
                if let Some(film) = &mut self.film {
                    film.view.corner = false;
                }
                self.show_if_music();
            }
            Action::App(name @ (BAR_COLLAPSE | BAR_EXPAND)) => {
                let fold = name == BAR_COLLAPSE;
                self.here.set(self.folder.as_deref(), "app", BAR_FOLDED, fold.into());
                ask.focus(NodeId::of(if fold { BAR_EXPAND } else { BAR_COLLAPSE }));
                ask.refresh();
            }
            Action::App(covers::PLAY_COVER) => self.covers_play(),
            Action::App(BAR_STOP) => {
                self.host.casting = false;
                self.stop_film();
            }
            Action::App(name) if name.starts_with("cast/") => self.cast_action(name, ask),
            Action::App(BAR_CONTINUE) => {
                if let Some(other) = self.offered_elsewhere() {
                    let from = other.session_id.clone();
                    self.edit_queue(Edit::Take { from }, Then::Play { resume: true });
                }
            }
            Action::App(BAR_DISMISS) => self.put_offer_away(),
            Action::App(NEXT_NOW) => self.next_now(),
            Action::App(NEXT_CANCEL) => {
                if let Some(film) = &mut self.film
                    && film.view.suggest.take().is_none()
                {
                    film.up = Up::Cancelled;
                }
            }
            Action::App(SHUFFLE) => {
                if let Some(on) = self.queue.as_ref().map(|queue| !queue.shuffle) {
                    self.edit_queue(Edit::Shuffle(on), Then::Nothing);
                }
            }
            Action::App(REPEAT) => {
                if let Some(mode) = self.queue.as_ref().map(|queue| queue::next_repeat(queue.repeat)) {
                    ask.announce(format!("Repeat: {}", queue::repeat_words(mode)));
                    self.edit_queue(Edit::Repeat(mode), Then::Nothing);
                }
            }
            Action::App(CLOSE) => drop(self.back()),
            Action::App(name) if name.starts_with("language/") => self.language_pressed(name, ask),
            Action::App(SHEET) => {}
            Action::App(name) if name.starts_with(SEEK) => self.seek_to(screens::numbered_by(name, SEEK).unwrap_or(0)),
            Action::App(name) if name.starts_with(CHOOSE) => {
                self.choose(screens::numbered_by(name, CHOOSE).unwrap_or(usize::MAX), ask);
            }
            Action::App(name)
                if [Tab::Audio, Tab::Subtitles, Tab::Speed, Tab::More].iter().any(|tab| tab.key() == name) =>
            {
                if let Some(tab) = Tab::ALL.into_iter().find(|tab| tab.key() == name) {
                    self.open_tab(tab);
                }
            }
            Action::App("controls") => {
                if let Some(film) = &mut self.film {
                    let show = film.controls_until.is_none();
                    film.controls_until = show.then(|| Instant::now() + film.view.stay);
                }
            }
            // Return in a field goes on to the next thing, and signs in after the last.
            Action::App(ADDRESS) => ask.focus(NodeId::of(NAME)),
            Action::App(NAME) => ask.focus(NodeId::of(PASSWORD)),
            Action::App(PASSWORD) if matches!(self.screen, Screen::Secret(_)) => self.enter_secret(),
            Action::App(PASSWORD) => self.sign_in(),
            Action::App(ENTER) => self.enter_secret(),
            Action::App(CHANGE_SERVER) => self.choose_server(),
            Action::App(SIGN_OUT) => self.ask_to_sign_out(),
            Action::App(SAVED_FIRST) => {
                let first = !self.saved_first();
                self.here.set(self.folder.as_deref(), HERE, SAVED_FIRST, serde_json::Value::Bool(first));
            }
            Action::App(name) if name.starts_with(REMOVE_OLD) => {
                let at = screens::numbered_by(name, REMOVE_OLD).unwrap_or(usize::MAX);
                if let Some(days) = servers::PERIODS.into_iter().filter(|days| self.unreached(*days) > 0).nth(at) {
                    self.ask_to_remove_old(days);
                }
            }
            Action::App(name) if name.starts_with(MORE_OF) => _ = self.server_context(NodeId::of(name)),
            Action::App(name) if name.starts_with(SAVED) => {
                let at = screens::numbered_by(name, SAVED).unwrap_or(usize::MAX);
                if let Some(saved) = self.book.list().get(at).cloned() {
                    self.use_server(self.address_of(&saved));
                }
            }
            Action::App(name) if name.starts_with(FOUND) => {
                let at = screens::numbered_by(name, FOUND).unwrap_or(usize::MAX);
                if let Some(found) = self.found_servers().get(at) {
                    self.use_server(found.url.clone());
                }
            }
            Action::App(name) if screens::WhoView::of(name).is_some() => {
                let word = screens::WhoView::of(name).unwrap_or_default().word();
                self.here.set(self.folder.as_deref(), HERE, "whoView", word.into());
            }
            Action::App(OTHER) => {
                self.name.clear();
                self.screen = Screen::Connect { problem: None, busy: false };
            }
            Action::App(name) if name.starts_with(PROFILE) => {
                self.pick_profile(screens::numbered_by(name, PROFILE).unwrap_or(usize::MAX));
            }
            Action::App(other) => log::error!("Nothing does {other}"),
        }
        self.browse();
        ask.refresh();
    }
}

/// Milliseconds since 1970.
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| u64::try_from(time.as_millis()).unwrap_or(0))
}

/// Whether a page of this colour is a light one.
fn light(colour: witty_scene::Rgba) -> bool {
    let [red, green, blue, _] = colour.0;
    u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114 > 128_000
}

/// The address a logo is asked for at: the server's dark one on a light page, its white one otherwise.
fn logo_for(url: &str, on_light: bool) -> String {
    let logo = url.contains("/logos/") && url.split('?').next().is_some_and(|path| path.ends_with("/image"));
    if !logo || !on_light || url.contains("variant=") {
        return url.to_owned();
    }
    let join = if url.contains('?') { '&' } else { '?' };
    format!("{url}{join}variant=dark")
}

/// From what stands at the end of a page. The legal words are ones the page knows nothing of: along them, and up to
/// its own buttons. From those, up is to the nearest thing above.
fn from_the_end(scene: &Scene, from: NodeId, direction: Direction) -> Option<NodeId> {
    let legal = ["foot/legal", "foot/credits"].map(NodeId::of);
    let group = |node: &witty_scene::Node| node.focus.as_ref().and_then(|focus| focus.group.clone());
    let start = scene.node(from)?;
    let at = legal.iter().position(|id| *id == from);
    let mine = scene.on_screen(start).0;
    match (at, direction) {
        (Some(at), Direction::Left) => Some(legal[at.saturating_sub(1)]),
        (Some(at), Direction::Right) => {
            Some(legal.get(at + 1).copied().filter(|id| scene.node(*id).is_some()).unwrap_or(from))
        }
        (at, Direction::Up) if at.is_some() || group(start).as_deref() == Some("page/foot") => {
            // From the legal words, the page's buttons; from those, the last of what the page itself shows.
            let wanted = |node: &&witty_scene::Node| match at {
                Some(_) => group(node).as_deref() == Some("page/foot"),
                None => !matches!(group(node).as_deref(), Some("page/foot" | "foot")),
            };
            let above = scene.nodes.iter().filter(|node| node.focus.is_some() && node.scroller.is_some());
            let above = above.filter(wanted).map(|node| (node.id, scene.on_screen(node).0));
            let apart = |rect: Rect| (rect.x + rect.w / 2.0 - mine.x - mine.w / 2.0).abs();
            above
                .filter(|(_, rect)| rect.y < mine.y - 1.0)
                .max_by(|(_, a), (_, b)| {
                    a.y.total_cmp(&b.y).then_with(|| apart(*b).total_cmp(&apart(*a)))
                })
                .map(|(id, _)| id)
        }
        _ => None,
    }
}

/// Home's notice of what there is to do is one line under the billboard.
fn slim_notice(page: &Page, scene: &mut Scene, theme: &Theme, text: &mut Text, scale: f32) {
    use witty_screens::PropsExt as _;
    let Some(notice) = page.document().find(screens::todo_line::NOTICE) else { return };
    let words = screens::todo_line::Words {
        title: notice.props.text("title"),
        text: notice.props.text("text"),
        button: notice.props.text("buttonLabel"),
    };
    screens::todo_line::slim(scene, theme, text, scale, &words);
}

/// The buttons of the cards that lie over a page: a notice, a reminder. They are in no page's order.
fn cards() -> [Vec<NodeId>; 2] {
    let reminder = [screens::livetv::REMINDER_WATCH, screens::livetv::REMINDER_DISMISS];
    [screens::notices::BUTTONS.iter().map(|one| NodeId::of(one)).collect(), reminder.map(NodeId::of).to_vec()]
}

/// From a card's button: left and right go along the card, up and down leave it for what lies that way.
fn from_card(scene: &Scene, from: NodeId, direction: Direction) -> Option<Option<NodeId>> {
    let card = cards().into_iter().find(|card| card.contains(&from))?;
    let at = card.iter().position(|id| *id == from)?;
    let there = |id: &NodeId| scene.node(*id).is_some();
    match direction {
        Direction::Left => Some(at.checked_sub(1).map(|at| card[at]).or(Some(from))),
        Direction::Right => Some(card.get(at + 1).copied().filter(there).or(Some(from))),
        Direction::Up | Direction::Down => Some(None),
        _ => None,
    }
}

/// With nowhere else to go up or right, a remote reaches a card that shows.
fn into_card(scene: &Scene, direction: Direction, from: NodeId, to: Option<NodeId>) -> Option<NodeId> {
    if to != Some(from) || !matches!(direction, Direction::Up | Direction::Right) {
        return to;
    }
    let first = cards().into_iter().filter_map(|card| card.first().copied()).find(|id| scene.node(*id).is_some());
    first.or(to)
}

/// A ring round what the app adds over a page, which shows when it has focus: a page draws rings for its own only.
fn ringed(scene: &mut Scene, id: NodeId, theme: &Theme, far: bool) {
    let Some(node) = scene.node(id) else { return };
    let Paint::Box { radius, .. } = node.paint else { return };
    let (rect, scroller) = (node.rect, node.scroller);
    // On a television it is the ring of the page's own stops: wider, further out and in the colour of the words.
    let (out, line, ink) = if far { (8.0, 4.0, theme.text) } else { (4.0, 3.0, theme.focus) };
    let around = Rect::new(rect.x - out, rect.y - out, rect.w + out * 2.0, rect.h + out * 2.0);
    let clear = Fill::Solid(witty_scene::Rgba([0; 4]));
    let paint = Paint::Box { fill: clear, radius: radius + out, border: Some((line, ink)) };
    scene.push(&format!("ring/{}", id.0), around, scroller, paint).when = witty_scene::When::Focused(id);
}

/// Whether this is where an unscrolled screen starts focus: bringing it into sight would only hide the screen's top.
fn opens_at_top(scene: &Scene, id: NodeId) -> bool {
    let list = scene.node(id).and_then(|node| node.scroller).and_then(|at| scene.scrollers.get(at));
    scene.default_focus == Some(id)
        && list.is_some_and(|list| list.axis == witty_scene::Axis::Vertical && list.offset == 0.0)
}

/// Scrolls a page on, where what has focus would be under what covers the foot of the window.
fn uncover(scene: &mut Scene, id: NodeId, covered: f32) {
    let Some(node) = scene.node(id).filter(|node| node.scroller.is_some()) else { return };
    let (at, height) = (scene.on_screen(node).0, scene.size.1);
    // Room for the ring round it.
    let under = at.bottom() + 12.0 - (height - covered);
    let Some(page) = scene.scrollers.first_mut().filter(|page| page.axis == witty_scene::Axis::Vertical) else {
        return;
    };
    if under > 0.0 {
        let most = (page.content - page.viewport.h).max(0.0);
        page.offset = (page.offset + under.min(at.y.max(0.0))).min(most);
    }
}

#[cfg(test)]
mod opened {
    use witty_scene::{Axis, NodeId, Rect, Scene, Scroller};

    #[test]
    fn a_screen_just_opened_stays_at_its_top_and_a_scrolled_one_follows_focus() {
        let mut scene = Scene::new("About", (360.0, 640.0), &witty_scene::Theme::default());
        let list = Rect::new(0.0, 0.0, 360.0, 640.0);
        scene.scrollers.push(Scroller {
            id: NodeId::of("list"),
            parent: None,
            viewport: list,
            axis: Axis::Vertical,
            content: 1200.0,
            offset: 0.0,
            margin: 8.0,
            reversed: false,
            covers: witty_scene::EVERYTHING,
        });
        scene.push("credits", Rect::new(0.0, 900.0, 360.0, 40.0), Some(0), witty_scene::Paint::None);
        let id = NodeId::of("credits");
        assert!(!super::opens_at_top(&scene, id));
        scene.default_focus = Some(id);
        assert!(super::opens_at_top(&scene, id));
        scene.scrollers[0].offset = 10.0;
        assert!(!super::opens_at_top(&scene, id));
    }
}

#[cfg(test)]
mod logos {
    #[test]
    fn a_light_page_asks_for_the_dark_logo_and_other_pictures_are_left_alone() {
        let logo = "/api/v2/logos/7/image";
        assert_eq!(super::logo_for(logo, true), "/api/v2/logos/7/image?variant=dark");
        assert_eq!(super::logo_for(logo, false), logo);
        assert_eq!(super::logo_for("/api/v2/items/7/image", true), "/api/v2/items/7/image");
        assert!(super::light(witty_scene::Rgba([245, 245, 245, 255])) && !super::light(witty_scene::Rgba([20, 20, 24, 255])));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film(now: Instant) -> Film {
        Film {
            series: None,
            item: String::new(),
            url: String::new(),
            declined: false,
            audio_only: false,
            audio: Vec::new(),
            subtitles: Vec::new(),
            applied: true,
            speed: 1.0,
            fastest: 4.0,
            sheet: None,
            local: None,
            playback: String::new(),
            duration: Some(7200.0),
            status: Status { position: 60.0, duration: Some(7200.0), state: State::Playing },
            controls_until: None,
            saved: now,
            told_paused: false,
            next_tick: now,
            captions: Vec::new(),
            title: String::new(),
            subtitle: None,
            picture: None,
            next: None,
            up: Up::Waiting,
            advancing: false,
            view: Session::plain(),
            view_at: None,
            hushed: false,
            taps: Default::default(),
            options: false,
        }
    }

    /// A film playing with nothing over it is looked at when its place is next due, and not on a clock: what the
    /// answer is depends on the instants given, never on how fast the machine is.
    #[test]
    fn a_page_about_one_title_is_named_after_it_and_a_named_page_keeps_its_name() {
        let page = |title: &str| {
            let json = serde_json::json!({
                "version": 1, "page": {"id": "detail-album", "kind": "detail", "title": title},
                "root": {"type": "Page", "id": "page", "children": [
                    {"type": "DetailHeader", "id": "header", "props": {"title": "Quiet Tones"}},
                ]},
            });
            let mut page = serde_json::from_value::<Document>(json).unwrap();
            name_page(&mut page);
            page.page.title
        };
        assert_eq!(page(""), "Quiet Tones");
        assert_eq!(page("An album"), "An album");
    }

    #[test]
    fn a_film_with_nothing_over_it_is_not_looked_at_until_its_place_is_due() {
        let now = Instant::now();
        let film = film(now);
        assert_eq!(film.due(now), now + SAVE_EVERY);
        // Late by a while: the save is due then, but never sooner than a quarter second from now.
        let late = now + SAVE_EVERY * 3;
        assert_eq!(film.due(late), late + Duration::from_millis(250));
    }

    #[test]
    fn controls_going_away_are_their_own_moment_and_a_film_that_is_not_playing_is_watched_each_second() {
        let now = Instant::now();
        let mut film = film(now);
        film.controls_until = Some(now + Duration::from_millis(400));
        assert_eq!(film.due(now), now + Duration::from_millis(400));
        film.status.state = State::Paused;
        assert_eq!(film.due(now), now + TICK);
    }
}
