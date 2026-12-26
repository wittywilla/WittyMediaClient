//! The whole app against a made-up server, with no window and nothing that makes a sound.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use witty_client::engine::{Engine, Kind, State, Status, Track};
use witty_client::{Client, CornerView, ViewHost};
use witty_mock_server::{ADULT, CODE, GUEST, KIDS, Mock, NAME, PASSWORD, PIN, RECOVERY, TWO_FACTOR};
use witty_paint::{Pixels, Placement, Text, Video};
use witty_scene::{
    Access, Action, Checked, Direction, Family, Fill, Insets, NodeId, Paint, Rgba, Role, Scene, TextMeasure, TextStyle,
};
use witty_shell::{App, Ask, Event, Key, Viewport, Waker};
use witty_webview::{Backend, Bounds, Host, Open};

/// Draws the screen, and fails on anything on it that a screen reader would have no words for, so that every screen
/// these tests come to is held to that.
fn read(app: &mut Client, view: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
    let scene = app.scene(view, before, text);
    let spoken = app.dress(scene.clone(), view, before, text);
    named(&spoken);
    scene
}

/// Everything that can be used has words for a screen reader.
fn named(spoken: &Scene) {
    let nameless: Vec<_> = witty_shell::unnamed(spoken)
        .into_iter()
        .filter_map(|id| spoken.node(id).map(|node| (node.rect, node.action.clone())))
        .collect();
    assert!(nameless.is_empty(), "{} has things with no words for a screen reader: {nameless:?}", spoken.title);
}

/// The real server the journeys run against, when `WITTY_SERVER` says so: the end-to-end harness starts one, with these
/// accounts. Without it every journey runs against the made-up server.
struct Real {
    /// `http://127.0.0.1:<port>`, without a slash at the end.
    address: String,
    /// Where this run keeps what the apps save: an empty folder of its own.
    data: PathBuf,
    admin: (String, String),
    adult: (String, String),
    /// A kids profile that signs in with a tap: no password.
    kids: (String, String),
    /// The scanned films, one title each. Empty: the server can't scan yet.
    films: Vec<String>,
}

impl Real {
    /// The name and password of an account of the made-up server, as the real one has it.
    fn account<'a>(&'a self, name: &str) -> (&'a str, &'a str) {
        let account = match name {
            NAME => &self.admin,
            ADULT => &self.adult,
            KIDS => &self.kids,
            other => panic!("the real server has no account like {other}'s"),
        };
        (&account.0, &account.1)
    }
}

fn real() -> Option<&'static Real> {
    static REAL: std::sync::OnceLock<Option<Real>> = std::sync::OnceLock::new();
    REAL.get_or_init(|| {
        let address = std::env::var("WITTY_SERVER").ok().filter(|address| !address.is_empty())?;
        let need =
            |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("WITTY_SERVER is set, so {name} must be"));
        let reachable = address.trim_start_matches("http://").trim_end_matches('/').to_owned();
        let found = std::net::ToSocketAddrs::to_socket_addrs(&reachable).ok().and_then(|mut found| {
            found.find_map(|at| std::net::TcpStream::connect_timeout(&at, Duration::from_secs(3)).ok())
        });
        assert!(
            found.is_some(),
            "WITTY_SERVER is {address}, and nothing answers there: start the server, or unset it to use the made-up one"
        );
        let films = std::env::var("WITTY_E2E_FILMS").unwrap_or_default();
        Some(Real {
            address: address.trim_end_matches('/').to_owned(),
            data: PathBuf::from(need("WITTY_DATA")),
            admin: (need("WITTY_E2E_ADMIN"), need("WITTY_E2E_ADMIN_PASSWORD")),
            adult: (need("WITTY_E2E_ADULT"), need("WITTY_E2E_ADULT_PASSWORD")),
            kids: (need("WITTY_E2E_KIDS"), String::new()),
            films: films.lines().map(str::trim).filter(|title| !title.is_empty()).map(str::to_owned).collect(),
        })
    })
    .as_ref()
}

/// Ends a journey that needs the made-up server's control (its look, its events, what it was asked, its made-up films), when
/// the journeys run against a real one.
macro_rules! mock_only {
    () => {
        if real().is_some() {
            eprintln!("skipped: this journey needs the made-up server");
            return;
        }
    };
}

/// The title of a film the journeys use, as its card says: the made-up server's, or the first the real one scanned.
fn film() -> String {
    real().and_then(|real| real.films.first().cloned()).unwrap_or_else(|| "Movie 5, 1995".to_owned())
}

/// What the silent player was told, and what it says it has.
#[derive(Default)]
struct Told {
    status: Status,
    done: Vec<String>,
    /// The ids chosen, for sound and for subtitles.
    audio: i64,
    subtitles: Option<i64>,
    speed: f64,
}

/// Plays nothing, and says it does. It has two sounds and two subtitles, as the made-up server's film does.
#[derive(Clone, Default)]
struct Silent(Arc<Mutex<Told>>);

impl Silent {
    fn note(&mut self, what: String, state: State) {
        let mut held = self.0.lock().unwrap();
        held.status.state = state;
        held.done.push(what);
    }

    fn told(&self) -> Vec<String> {
        self.0.lock().unwrap().done.clone()
    }
}

impl Engine for Silent {
    fn open(&mut self, url: &str, start: f64) -> Result<(), String> {
        self.note(format!("open {url}"), State::Playing);
        let mut held = self.0.lock().unwrap();
        held.status = Status { position: start + 8.0, duration: Some(20.0), state: State::Playing };
        (held.audio, held.subtitles) = (10, None);
        Ok(())
    }

    fn play(&mut self) {
        self.note("play".into(), State::Playing);
    }

    fn pause(&mut self) {
        self.note("pause".into(), State::Paused);
    }

    fn seek(&mut self, seconds: f64) {
        self.0.lock().unwrap().status.position = seconds;
    }

    fn mute(&mut self, muted: bool) {
        let state = self.0.lock().unwrap().status.state;
        self.note(format!("mute {muted}"), state);
    }

    fn tracks(&self, kind: Kind) -> Vec<Track> {
        let held = self.0.lock().unwrap();
        let made = |id: i64, language: &str, selected: bool| Track {
            id,
            language: Some(language.into()),
            title: None,
            selected,
        };
        match kind {
            Kind::Audio => vec![made(10, "eng", held.audio == 10), made(11, "fra", held.audio == 11)],
            Kind::Subtitles => {
                vec![made(20, "eng", held.subtitles == Some(20)), made(21, "deu", held.subtitles == Some(21))]
            }
        }
    }

    fn select(&mut self, kind: Kind, track: Option<i64>) {
        let state = self.0.lock().unwrap().status.state;
        self.note(format!("select {kind:?} {track:?}"), state);
        let mut held = self.0.lock().unwrap();
        match kind {
            Kind::Audio => held.audio = track.unwrap_or(10),
            Kind::Subtitles => held.subtitles = track,
        }
    }

    fn set_speed(&mut self, speed: f64) {
        let state = self.0.lock().unwrap().status.state;
        self.note(format!("speed {speed}"), state);
        self.0.lock().unwrap().speed = speed;
    }

    fn speed(&self) -> f64 {
        self.0.lock().unwrap().speed
    }

    fn stop(&mut self) {
        self.note("stop".into(), State::Loading);
    }

    fn frame(&mut self) -> Option<Video<'_>> {
        Some(Video {
            width: 1,
            height: 1,
            pixels: Pixels::Rgba(&[0, 0, 0, 255]),
            matrix: witty_paint::Matrix::Bt709,
            hdr: None,
            full_range: false,
            serial: 1,
            placement: Placement::default(),
            subtitles: &[],
        })
    }

    fn status(&self) -> Status {
        self.0.lock().unwrap().status
    }
}

struct Person {
    app: Client,
    /// The made-up server. `None` when the journeys run against a real one (`WITTY_SERVER`).
    mock: Option<Mock>,
    player: Silent,
    woken: Receiver<()>,
    text: Text,
    scene: Scene,
    /// The window it's in.
    view: Viewport,
    /// Where this person's app keeps things: never the real one.
    folder: PathBuf,
}

impl Drop for Person {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

const VIEW: Viewport = Viewport {
    size: (393.0, 852.0),
    scale: 1.0,
    insets: Insets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
    tv: false,
    comfort: witty_shell::Comfort::USUAL,
};

/// Every journey has a server, an app and their connections, and as many journeys run at once as the machine has
/// cores: more open files than the 1024 a Linux process starts with.
fn room_for_every_journey() {
    #[cfg(unix)]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
            // SAFETY: both calls only read or write the struct they are given.
            unsafe {
                if libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut limit) == 0 {
                    limit.rlim_cur = limit.rlim_max.min(65536);
                    libc::setrlimit(libc::RLIMIT_NOFILE, &raw const limit);
                }
            }
        });
    }
}

impl Person {
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        room_for_every_journey();
        let folder = real().map_or_else(std::env::temp_dir, |real| real.data.clone()).join(format!(
            "witty-journey-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let mock = real().is_none().then(|| Mock::start("127.0.0.1:0", None).unwrap());
        // A device that has used this server before already trusts it: only journeys about trust start without that.
        if let Some(mock) = &mock {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("trusted.json"), mock.trusted_file()).unwrap();
        }
        let (app, woken, player) = Self::open(&folder);
        let mut text = Text::default();
        let mut app = app;
        let scene = read(&mut app, &VIEW, None, &mut text);
        let mut sam = Self { app, mock, player, woken, text, scene, view: VIEW, folder };
        // A new install opens the start page: journeys that are about it go back there.
        sam.at_the_form();
        sam
    }

    /// The made-up server. Journeys that use it start with `mock_only!()`.
    fn server(&self) -> &Mock {
        self.mock.as_ref().expect("this journey needs the made-up server: it should start with mock_only!()")
    }

    /// Where the server this person signs in to is.
    fn address(&self) -> String {
        real().map_or_else(|| self.server().url(), |real| real.address.clone())
    }

    fn open(folder: &Path) -> (Client, Receiver<()>, Silent) {
        let (wake, woken) = channel();
        let player = Silent::default();
        let waker = Waker::new(move || {
            let _ = wake.send(());
        });
        let mut client = Client::new(&waker, Ok(Box::new(player.clone())), Some(folder.to_path_buf()));
        // Nothing here asks the real network for servers: what is asked goes where nothing listens.
        client
            .find_servers_at(([127, 0, 0, 1], 9).into(), witty_client::FindRules { quiet: true, ..Default::default() });
        // A new install asks for the language first; `language.rs` is about that.
        client.keep_language();
        (client, woken, player)
    }

    /// Closes the app and opens it again, with the same folder.
    fn restart(&mut self) {
        (self.app, self.woken, self.player) = Self::open(&self.folder);
        self.scene = read(&mut self.app, &self.view, None, &mut self.text);
    }

    /// How many times Home was asked for.
    fn homes(&self) -> usize {
        self.server().seen().iter().filter(|seen| *seen == "POST /api/v2/screens/home").count()
    }

    /// Waits until nothing is due soon. What the app asks now and then, such as what the server is busy with, is due
    /// much later than anything that moves on the screen.
    fn goes_quiet(&mut self, what: &str) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            self.app.wake(&mut Ask::default());
            self.look();
            if self.app.alarm().is_none_or(|due| due > Instant::now() + Duration::from_secs(2)) {
                return;
            }
            assert!(Instant::now() < end, "{what}");
            let _ = self.woken.recv_timeout(Duration::from_millis(50));
        }
    }

    /// Waits for what's asked of the server, and for no more than that.
    fn waits_for(&mut self, what: &str, there: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !there(self) {
            assert!(Instant::now() < end, "never {what}: {:?}", self.server().seen());
            let _ = self.woken.recv_timeout(Duration::from_millis(20));
            self.app.wake(&mut Ask::default());
        }
    }

    fn signs_in(&mut self) {
        self.signs_in_as(NAME);
        self.until("Home", home);
    }

    /// Fills in the form and presses Sign in, and waits for nothing.
    fn signs_in_as(&mut self, name: &str) {
        let address = self.address();
        let tap = matches!(name, KIDS | GUEST);
        let (name, password) = real().map_or((name, if tap { "" } else { PASSWORD }), |real| real.account(name));
        self.at_the_form();
        self.type_in("Server address", &address);
        self.type_in("Name", name);
        // A profile with no password signs in with a tap: nothing is typed for it.
        if !password.is_empty() {
            self.type_in("Password", password);
        }
        self.press("Sign in");
    }

    fn look(&mut self) {
        // Made and dressed once, as a window does: dressing gives away what is only given once, such as a claim on focus.
        let scene = self.app.scene(&self.view, Some(&self.scene), &mut self.text);
        self.scene = self.app.dress(scene, &self.view, Some(&self.scene), &mut self.text);
        named(&self.scene);
    }

    /// Waits for something to be on the screen, as a person would.
    fn until(&mut self, what: &str, there: impl Fn(&Scene) -> bool) {
        let mut end = Instant::now() + Duration::from_secs(20);
        let mut waits = 0;
        loop {
            self.look();
            if there(&self.scene) {
                return;
            }
            // A real server's test accounts are new to it, and most journeys aren't about that.
            if real().is_some() && words(&self.scene).contains(&"Follow the server") {
                self.press("Follow the server");
            }
            // Each journey's device is new to a real server, and is asked about it once. The made-up one is trusted
            // from the start, but for the journeys about that question.
            if real().is_some() && words(&self.scene).contains(&"Is this your server?") {
                self.press("Trust this server");
                continue;
            }
            // So many journeys from one address use up what a real server answers in a minute: wait, as it says, but
            // not for ever.
            if real().is_some() && words(&self.scene).contains(&"Too many asks. Wait a minute.") && waits < 6 {
                waits += 1;
                std::thread::sleep(Duration::from_secs(20));
                self.app.wake(&mut Ask::default());
                self.look();
                if words(&self.scene).contains(&"Try again") {
                    self.press("Try again");
                }
                end = Instant::now() + Duration::from_secs(8);
                continue;
            }
            assert!(Instant::now() < end, "never saw {what}, only {:?}", words(&self.scene));
            let _ = self.woken.recv_timeout(Duration::from_millis(100));
            self.app.wake(&mut Ask::default());
        }
    }

    /// Finds something by what a screen reader says, and uses it.
    fn press(&mut self, label: &str) {
        let said = |access: &Access| access.role != Role::Text && access.label.starts_with(label);
        let node = self.scene.nodes.iter().find(|node| node.action.is_some() && node.access.as_ref().is_some_and(said));
        let action = node.and_then(|node| node.action.clone());
        let action = action.unwrap_or_else(|| panic!("no {label} among {:?}", words(&self.scene)));
        self.app.act(action, &mut Ask::default());
        self.look();
    }

    fn type_in(&mut self, label: &str, words: &str) {
        let field = self.scene.nodes.iter().find(|node| {
            node.access.as_ref().is_some_and(|access| access.role == Role::TextField && access.label == label)
        });
        let field: NodeId = field.unwrap().id;
        assert!(self.app.event(Event::Type(field, words.into()), &mut Ask::default()));
    }

    /// Moves focus to something, and scrolls to it, as the window would.
    fn focus(&mut self, label: &str) -> NodeId {
        let said = |access: &Access| access.role != Role::Text && access.label.starts_with(label);
        let node = self.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(said));
        let id = node.unwrap_or_else(|| panic!("no {label} among {:?}", words(&self.scene))).id;
        self.app.focused(&self.scene, id);
        self.app.reveal(&mut self.scene, id);
        id
    }

    fn back(&mut self) {
        assert!(self.app.event(Event::Back, &mut Ask::default()));
        self.look();
    }

    /// How many times the server was asked for something that starts like this.
    fn asked(&self, start: &str) -> usize {
        self.server().seen().iter().filter(|seen| seen.starts_with(start)).count()
    }

    /// How many times a page was asked for about something: the page, what it's about and which.
    fn asked_about(&self, page: &str, name: &str, value: &str) -> usize {
        self.server().bodies().iter().filter(|(asked, body)| asked == page && body["params"][name] == value).count()
    }

    fn saw(&self, request: &str) -> bool {
        self.server().seen().iter().any(|seen| seen == request)
    }
}

fn words(scene: &Scene) -> Vec<&str> {
    scene.nodes.iter().filter_map(|node| Some(node.access.as_ref()?.label.as_str())).collect()
}

fn home(scene: &Scene) -> bool {
    // The made-up server's Home has its libraries row; a real one may have nothing to show yet.
    match real() {
        Some(_) => on(scene, "home", "/"),
        None => words(scene).contains(&"Your libraries"),
    }
}

#[test]
fn someone_signs_in_and_plays_a_film() {
    mock_only!();
    let mut sam = Person::new();
    let address = sam.server().url();
    sam.type_in("Server address", &address);
    sam.type_in("Name", NAME);
    sam.type_in("Password", "not-it");
    sam.press("Sign in");
    sam.until("why it failed", |scene| words(scene).contains(&"That name or password isn't right."));

    for _ in 0.."not-it".len() {
        sam.app.event(Event::Erase(NodeId::of("password")), &mut Ask::default());
    }
    sam.type_in("Password", PASSWORD);
    sam.press("Sign in");
    sam.until("Home", home);

    sam.press("Play");
    sam.until("the player", |scene| scene.nodes.iter().any(|node| node.paint == Paint::Video));
    let done = sam.player.told();
    assert!(done.iter().any(|told| told.starts_with(&format!("open {address}/api/media/film.mp4"))), "{done:?}");

    sam.press("Pause");
    sam.until("that it's paused", |scene| words(scene).contains(&"Play"));
    assert!(sam.app.event(Event::Back, &mut Ask::default()));
    sam.until("Home again", home);
    let end = Instant::now() + Duration::from_secs(10);
    while !(sam.saw("DELETE /api/v2/playbacks/made-up-playback") && sam.saw("PUT /api/v2/items/101/progress")) {
        assert!(Instant::now() < end, "the server wasn't told: {:?}", sam.server().seen());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_code_signs_in_without_a_password() {
    mock_only!();
    let mut tv = Person::new();
    let address = tv.server().url();
    tv.type_in("Server address", &address);
    tv.press("Use a code instead");
    tv.until("the code", |scene| words(scene).contains(&"K 7 M P 2 Q"));
    tv.until("Home", home);
    assert!(!tv.saw("POST /api/v2/sessions"));
}

#[test]
fn a_wrong_address_says_so() {
    let mut sam = Person::new();
    // A port nothing listens on any more.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let address = format!("http://127.0.0.1:{port}");
    sam.type_in("Server address", &address);
    sam.press("Sign in");
    sam.until("what's wrong", |scene| words(scene).iter().any(|said| said.contains("Check the address")));
}

fn asks_to_sign_in(scene: &Scene) -> bool {
    words(scene).contains(&"Server address") || scene.title == "Servers"
}

#[test]
fn the_sign_in_is_kept_between_starts() {
    let mut sam = Person::new();
    sam.signs_in();
    assert!(sam.kept());

    // The same folder: no typing, no password.
    sam.restart();
    sam.until("Home without typing", home);
    // Kept means it signed in once, and asked who it was after.
    if sam.mock.is_some() {
        assert!(sam.saw("GET /api/v2/me"));
        assert_eq!(sam.server().seen().iter().filter(|seen| *seen == "POST /api/v2/sessions").count(), 1);
    }

    sam.app.sign_out();
    sam.look();
    assert!(asks_to_sign_in(&sam.scene), "{:?}", words(&sam.scene));
    if sam.mock.is_some() {
        sam.waits_for("told", |sam| sam.saw("DELETE /api/v2/sessions/current"));
    }
    assert!(!sam.kept());
    sam.restart();
    assert!(asks_to_sign_in(&sam.scene));
}

#[test]
fn a_kept_sign_in_the_server_ended_is_forgotten() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.server().revoke();
    sam.restart();
    sam.until("the sign-in screen", |scene| words(scene).contains(&"You were signed out. Sign in again."));
    assert!(!sam.kept());
}

#[test]
fn live_events_ask_for_home_again() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    assert_eq!(sam.homes(), 1);
    sam.waits_for("connected", |sam| sam.server().resumed().len() == 1);

    // Nothing is done about these yet.
    sam.server().send("tasks");
    sam.server().send("accounts");
    std::thread::sleep(Duration::from_millis(300));
    sam.app.wake(&mut Ask::default());
    assert_eq!(sam.homes(), 1);

    sam.server().send("libraries");
    sam.waits_for("asked again", |sam| sam.homes() == 2);
    sam.until("Home again", home);

    // The network drops: the app comes back, from the last event it saw.
    sam.server().cut();
    sam.waits_for("reconnected", |sam| sam.server().resumed().len() == 2);
    assert_eq!(sam.server().resumed()[1].as_deref(), Some("3"));
    sam.server().send("me");
    sam.waits_for("asked again", |sam| sam.homes() == 3);
    sam.until("Home again", home);

    // The session ends.
    sam.server().revoke();
    sam.until("the sign-in screen", |scene| words(scene).contains(&"You were signed out. Sign in again."));
}

/// Whether the frame's menu is drawn.
/// Where an arrow takes focus, as the window does it: where the app says, and else the next thing that way.
fn towards(app: &Client, scene: &Scene, from: NodeId, direction: Direction) -> Option<NodeId> {
    let mut shown = scene.clone();
    app.reveal(&mut shown, from);
    app.next(&shown, from, direction).or_else(|| witty_scene::step(&shown, Some(from), direction))
}

fn has_frame(scene: &Scene) -> bool {
    scene.nodes.iter().any(|node| {
        node.focus.as_ref().is_some_and(|focus| focus.group.as_deref().is_some_and(|group| group.starts_with("frame.")))
    })
}

/// Whether a page is on the screen: its ID and route.
fn on(scene: &Scene, page: &str, route: &str) -> bool {
    scene.id == NodeId::of(&format!("page/{page}/{route}"))
}

/// Whether some text on the screen has these words in it.
fn drawn(scene: &Scene, words: &str) -> bool {
    scene.nodes.iter().any(|node| matches!(&node.paint, Paint::Text { text, .. } if text.contains(words)))
}

#[test]
fn a_film_kept_in_the_corner_still_shows_its_picture() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    assert!(sam.app.sources().1.is_none(), "nothing plays");
    sam.press("Play");
    sam.until("the player", |scene| scene.nodes.iter().any(|node| node.paint == Paint::Video));
    assert!(sam.app.sources().1.is_some());
    let small = Event::Key { key: Key::Char('u'), ctrl: false, shift: false, alt: false };
    assert!(sam.app.event(small, &mut Ask::default()));
    sam.until("Home with the film in its corner", |scene| {
        home(scene) && scene.nodes.iter().any(|node| node.paint == Paint::Video)
    });
    assert!(sam.app.sources().1.is_some(), "the corner has a picture to show");
}

#[test]
fn the_app_wears_the_theme_the_server_has_and_another_look_and_theme_can_be_chosen() {
    mock_only!();
    let dawn = Rgba([0xfd, 0xf6, 0xee, 0xff]);
    let mut sam = Person::framed_as_served(DESKTOP, "classic").unwrap();
    assert_ne!(sam.scene.background, dawn);
    go(&mut sam, "native:settings");
    sam.until("Settings", |scene| words(scene).iter().any(|said| said.starts_with("Layout")));
    sam.press("Layout");
    sam.until("the themes", |scene| words(scene).contains(&"Dawn, light"));
    // The look the server drew with is the one chosen, and the theme its own.
    let chosen = |scene: &Scene| -> Vec<String> {
        let nodes = scene.nodes.iter().filter_map(|node| node.access.as_ref());
        nodes.filter(|access| access.checked == Some(Checked::Yes)).map(|access| access.label.clone()).collect()
    };
    assert!(chosen(&sam.scene).iter().any(|said| said.starts_with("classic.")), "{:?}", chosen(&sam.scene));
    assert!(chosen(&sam.scene).iter().any(|said| said == "The look's own"));

    // Trying one on shows Home in it, and chooses nothing.
    let choices = |sam: &Person| sam.server().sent().iter().filter(|sent| sent.contains("/looks/current")).count();
    sam.until("the themes", |scene| !words(scene).contains(&"Working…"));
    sam.press("Dawn, light");
    sam.until("Home in the new theme", |scene| {
        words(scene).contains(&"Home in classic, with made-up titles")
            && scene
                .nodes
                .iter()
                .any(|node| node.paint == Paint::Box { fill: Fill::Solid(dawn), radius: 0.0, border: None })
    });
    assert_ne!(sam.scene.background, dawn);
    assert!(drawn(&sam.scene, "Movies"), "its menu is there");
    sam.press("Leave it as it was");
    sam.until("no preview", |scene| !words(scene).contains(&"Use this"));
    assert_eq!(choices(&sam), 0);

    sam.until("the themes", |scene| !words(scene).contains(&"Working…"));
    sam.press("Dawn, light");
    sam.until("the preview", |scene| words(scene).iter().any(|said| said.starts_with("Home in classic")));
    sam.press("Use this");
    sam.until("everything in the new theme", |scene| {
        scene.background == dawn && chosen(scene).iter().any(|said| said == "Dawn, light")
    });
    let sent = sam.server().sent();
    let choice = sent.iter().rev().find(|sent| sent.contains("/api/v2/looks/current")).expect("a choice was sent");
    assert!(choice.contains(r#""look":"classic""#) && choice.contains(r#""formFactor":"desktop""#), "{choice}");

    // Another look goes on in a theme of its own, and the menu changes with it.
    sam.press("rail. ");
    sam.until("the preview", |scene| words(scene).iter().any(|said| said.starts_with("Home in rail")));
    sam.press("Use this");
    sam.until("the look's own theme", |scene| {
        scene.background != dawn && chosen(scene).iter().any(|said| said.starts_with("rail."))
    });
    sam.until("the themes", |scene| !words(scene).contains(&"Working…"));
    sam.press("Dawn, light");
    sam.until("the preview", |scene| words(scene).iter().any(|said| said.starts_with("Home in rail")));
    sam.press("Use this");
    sam.until("the theme again", |scene| scene.background == dawn);

    // The next start is in it from the first picture, before the server says anything.
    sam.restart();
    assert_eq!(sam.scene.background, dawn);

    // And the server's own choice comes back when asked for.
    sam.until("Home", home);
    go(&mut sam, "native:settings");
    sam.until("Settings", |scene| words(scene).iter().any(|said| said.starts_with("Layout")));
    sam.press("Layout");
    sam.until("the button", |scene| words(scene).contains(&"Use the server's choice"));
    sam.until("the themes", |scene| !words(scene).contains(&"Working…"));
    sam.press("Use the server's choice");
    sam.until("the house theme", |scene| {
        scene.background != dawn && !words(scene).contains(&"Use the server's choice")
    });
}

#[test]
fn somebody_new_picks_a_look_and_a_theme_from_drawings_of_them_once() {
    mock_only!();
    let dawn = Rgba([0xfd, 0xf6, 0xee, 0xff]);
    let chosen = |scene: &Scene| -> Vec<String> {
        let nodes = scene.nodes.iter().filter_map(|node| node.access.as_ref());
        nodes.filter(|access| access.checked == Some(Checked::Yes)).map(|access| access.label.clone()).collect()
    };
    let mut sam = Person::new();
    sam.view = DESKTOP;
    sam.server().newcomer(true);
    sam.server().look("classic");
    sam.signs_in_as(NAME);
    sam.until("the looks", |scene| words(scene).contains(&"Choose a layout"));
    assert!(chosen(&sam.scene)[0].starts_with("classic."), "{:?}", chosen(&sam.scene));
    // Every look is drawn: its Home has the same made-up titles in it.
    let pictures = |scene: &Scene| {
        scene.nodes.iter().filter(|node| matches!(&node.paint, Paint::Text { text, .. } if text == "Movies")).count()
    };
    sam.until("a drawing of each look", |scene| pictures(scene) >= 4);
    sam.press("rail. ");
    assert!(chosen(&sam.scene)[0].starts_with("rail."));
    sam.press("Choose colors");
    sam.until("the themes", |scene| chosen(scene) == ["House. Dark"]);
    sam.until("the look in the light theme", |scene| {
        scene.nodes.iter().any(|node| node.paint == Paint::Box { fill: Fill::Solid(dawn), radius: 0.0, border: None })
    });
    // Back is the looks again, with the same one picked.
    sam.back();
    assert!(chosen(&sam.scene)[0].starts_with("rail."));
    sam.press("Choose colors");
    sam.press("Dawn. Light");
    sam.press("Use this");
    sam.until("Home in both", |scene| home(scene) && scene.background == dawn);
    let sent = sam.server().sent();
    let choice = sent.iter().rev().find(|sent| sent.contains("/api/v2/looks/current")).expect("a choice was sent");
    assert!(choice.contains(r#""look":"rail""#) && choice.contains(r#""theme":"dawn""#), "{choice}");

    // Somebody who leaves it to the server isn't asked again on this device either.
    let mut robin = Person::new();
    robin.server().newcomer(true);
    robin.server().look("classic");
    robin.signs_in_as(NAME);
    robin.until("the looks", |scene| words(scene).contains(&"Choose a layout"));
    robin.press("Follow the server");
    robin.until("Home", home);
    robin.settles();
    robin.restart();
    robin.until("Home", home);
    robin.settles();
    assert!(!words(&robin.scene).contains(&"Choose a layout"));
}

#[test]
fn a_theme_with_typefaces_of_its_own_sets_the_text_in_them() {
    mock_only!();
    let mut sam = Person::framed_as_served(DESKTOP, "classic").unwrap();
    let wide = |text: &mut Text, family| {
        let style = TextStyle { family, ..TextStyle::new(16.0, Rgba([0, 0, 0, 0xff])) };
        text.measure("Illuminating", &style, 1000.0).width
    };
    let [house, serif] = [Family::Body, Family::Serif].map(|family| wide(&mut sam.text, family));
    assert_ne!(house, serif);
    go(&mut sam, "native:settings");
    sam.until("Settings", |scene| words(scene).iter().any(|said| said.starts_with("Layout")));
    sam.press("Layout");
    sam.until("the themes", |scene| words(scene).contains(&"Forest, dark"));
    sam.until("the themes", |scene| !words(scene).contains(&"Working…"));
    sam.press("Forest, dark");
    sam.until("the preview", |scene| words(scene).iter().any(|said| said.starts_with("Home in classic")));
    sam.press("Use this");
    sam.until("the theme", |scene| scene.background == Rgba([0x0c, 0x1a, 0x12, 0xff]));
    // Its own letters are the made-up server's serif ones, sent as WOFF2.
    assert!(sam.server().seen().iter().any(|path| path.contains("/themes/forest/file")));
    assert_eq!(wide(&mut sam.text, Family::Body), serif);
    assert_eq!(wide(&mut sam.text, Family::Display), serif);
}

/// Where Home is scrolled.
fn scrolled(scene: &Scene) -> f32 {
    scene.scrollers[0].offset
}

fn go(sam: &mut Person, route: &str) {
    sam.app.act(Action::Navigate(route.into()), &mut Ask::default());
    sam.look();
}

#[test]
fn back_comes_to_the_page_as_it_was_left() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    let card = sam.focus(&film());
    let (home, offset, place) = (sam.scene.id, scrolled(&sam.scene), sam.scene.node(card).unwrap().rect);
    assert!(offset > 0.0, "Home wasn't scrolled");

    sam.press(&film());
    // The page stays up until the next one is there.
    assert_eq!(sam.scene.id, home);
    sam.until("the title's page", |scene| on(scene, "detail", "/item/105"));
    assert!(drawn(&sam.scene, "small crew sets out to find movie 5"), "the synopsis isn't there");
    assert!(drawn(&sam.scene, "Made up for tests."), "the tagline isn't there");
    sam.back();
    assert_eq!(sam.scene.id, home);
    assert_eq!(scrolled(&sam.scene), offset);
    assert_eq!(sam.scene.node(card).unwrap().rect, place);
    // The same page, not another one asked for.
    assert_eq!(sam.homes(), 1);
    assert_eq!(sam.asked_about("detail", "item", "105"), 1);
    // Home is as far back as it goes.
    assert!(!sam.app.event(Event::Back, &mut Ask::default()));
}

#[test]
fn see_all_opens_a_library_and_back_goes_through_each_page() {
    mock_only!();
    let mut sam = Person::new();
    // Only the desktop's Home has a row with a See all.
    sam.view = DESKTOP;
    sam.signs_in();
    // The row is far down the page.
    sam.scene.scroll_at(700.0, 450.0, 0.0, 4000.0);
    sam.look();
    sam.press("See all, Recently added in Movies");
    sam.until("the library", |scene| on(scene, "library", "/library/1"));
    sam.press("Movie 2,");
    sam.until("the title's page", |scene| on(scene, "detail", "/item/102"));
    sam.back();
    assert!(on(&sam.scene, "library", "/library/1"));
    sam.back();
    // Home comes back where it was scrolled to.
    sam.until("Home", |scene| scene.id == NodeId::of("page/home//") || words(scene).contains(&"Unwatched in 4K"));
    assert_eq!(sam.homes(), 1);
    assert_eq!(sam.asked_about("library", "library", "1"), 1);
}

#[test]
fn live_events_ask_again_for_the_page_on_screen_and_the_others_when_they_come_back() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.waits_for("connected", |sam| sam.server().resumed().len() == 1);
    go(&mut sam, "/item/104");
    sam.until("the title's page", |scene| on(scene, "detail", "/item/104"));

    sam.server().send("libraries");
    sam.waits_for("asked again", |sam| sam.asked_about("detail", "item", "104") == 2);
    sam.until("the title's page again", |scene| on(scene, "detail", "/item/104"));
    // Home waits until it's shown.
    std::thread::sleep(Duration::from_millis(200));
    sam.app.wake(&mut Ask::default());
    assert_eq!(sam.homes(), 1);
    sam.back();
    sam.waits_for("Home asked for again", |sam| sam.homes() == 2);
    sam.until("Home", home);
}

#[test]
fn a_long_overview_opens_and_stays_open_when_the_page_comes_again() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    go(&mut sam, &format!("/item/{}", witty_mock_server::CHANGING));
    sam.until("a cut overview", |scene| words(scene).contains(&"Read more"));
    sam.press("Read more");
    sam.until("all of it", |scene| words(scene).contains(&"Show less"));
    let asked = |sam: &Person| sam.asked_about("detail", "item", witty_mock_server::CHANGING);
    let before = asked(&sam);
    sam.server().send("libraries");
    sam.waits_for("the page again", |sam| asked(sam) > before);
    sam.look();
    assert!(words(&sam.scene).contains(&"Show less"), "{:?}", words(&sam.scene));
    sam.press("Show less");
    sam.until("its first lines", |scene| words(scene).contains(&"Read more"));
    // A short one has no button.
    go(&mut sam, "/item/104");
    sam.until("the other title", |scene| on(scene, "detail", "/item/104"));
    assert!(!words(&sam.scene).contains(&"Read more"));
}

#[test]
fn a_page_that_fails_says_why_and_can_be_tried_again() {
    let mut sam = Person::new();
    sam.signs_in();
    go(&mut sam, "/item/missing");
    assert!(home(&sam.scene), "Home should stay until the answer comes");
    // Whatever the words, the page says it failed, and can be asked for again.
    sam.until("what's wrong", |scene| words(scene).contains(&"Retry"));
    sam.press("Retry");
    sam.until("what's wrong again", |scene| words(scene).contains(&"Retry"));
    sam.back();
    sam.until("Home", home);
}

#[test]
fn a_page_that_fails_says_the_servers_words_and_asks_again_once_a_time() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    go(&mut sam, "/item/missing");
    sam.until("what's wrong", |scene| words(scene).iter().any(|said| said.ends_with("That isn't here. Go back and try something else.")));
    sam.press("Retry");
    sam.waits_for("asked again", |sam| sam.asked_about("detail", "item", "missing") == 2);
    sam.until("what's wrong again", |scene| words(scene).contains(&"Retry"));
    sam.back();
    sam.until("Home", home);
    assert_eq!(sam.homes(), 1);
}

#[test]
fn playing_from_a_title_works_as_from_home() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    go(&mut sam, "/item/104");
    sam.until("the title's page", |scene| on(scene, "detail", "/item/104"));
    sam.press("Play");
    sam.until("the player", |scene| scene.nodes.iter().any(|node| node.paint == Paint::Video));
    let done = sam.player.told();
    assert!(done.iter().any(|told| told.starts_with("open ")), "{done:?}");
    sam.back();
    assert!(on(&sam.scene, "detail", "/item/104"), "Back from the film should come to the page");
    assert_eq!(sam.asked("POST /api/v2/screens/detail"), 1);
    sam.back();
    sam.until("Home", home);
}

#[test]
fn places_this_app_has_no_page_for_do_nothing() {
    let mut sam = Person::new();
    sam.signs_in();
    let before = sam.mock.is_some().then(|| sam.asked("POST /api/v2/screens"));
    for route in ["/sample/nowhere", "/nowhere", "https://example.com/"] {
        go(&mut sam, route);
    }
    sam.look();
    assert!(home(&sam.scene));
    if let Some(before) = before {
        assert_eq!(sam.asked("POST /api/v2/screens"), before);
    }
    assert!(!sam.app.goes_back());
}

#[test]
fn only_a_few_pages_are_kept_and_the_others_are_asked_for_again() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    for item in 101..=110 {
        go(&mut sam, &format!("/item/{item}"));
        sam.until("the title's page", |scene| on(scene, "detail", &format!("/item/{item}")));
    }
    assert_eq!(sam.asked("POST /api/v2/screens/detail"), 10);
    // Home and the first two titles went when there were more than eight.
    for item in (101..110).rev() {
        sam.back();
        sam.until("the page before", |scene| on(scene, "detail", &format!("/item/{item}")));
    }
    assert_eq!(sam.asked("POST /api/v2/screens/detail"), 12);
    sam.back();
    sam.until("Home", home);
    assert_eq!(sam.homes(), 2);
    assert!(!sam.app.event(Event::Back, &mut Ask::default()));
}

/// What a screen reader says a node's value is, for the node that says this.
fn value_of(scene: &Scene, label: &str) -> Option<String> {
    let said =
        scene.nodes.iter().filter_map(|node| node.access.as_ref()).find(|access| access.label.starts_with(label));
    said.and_then(|access| access.value.clone())
}

/// Whether a screen reader is told that the one of several choices that says this is the one chosen. `None` for what
/// isn't one of several.
fn chosen_of(scene: &Scene, label: &str) -> Option<Checked> {
    let said =
        scene.nodes.iter().filter_map(|node| node.access.as_ref()).find(|access| access.label.starts_with(label));
    said.and_then(|access| access.checked)
}

/// As [`all_reachable`], for a sheet that is longer than the screen: each stop is on it once focus has come there.
fn all_reachable_by_scrolling(scene: &Scene) {
    for node in scene.nodes.iter().filter(|node| node.focus.is_some()) {
        let mut shown = scene.clone();
        shown.reveal(node.id);
        let (rect, clip) = shown.on_screen(shown.node(node.id).unwrap());
        assert!(!rect.intersect(&clip).is_empty(), "{:?} can't be seen", node.access);
        assert!(rect.x >= 0.0 && rect.right() <= VIEW.size.0 + 0.5, "{:?} is outside the width: {rect:?}", node.access);
        assert!(rect.y >= 0.0 && rect.bottom() <= VIEW.size.1 + 0.5, "{:?} is outside the height: {rect:?}", node.access);
    }
}

/// Everything that can be reached is on the screen, and not cut off or outside it.
fn all_reachable(scene: &Scene) {
    for node in scene.nodes.iter().filter(|node| node.focus.is_some()) {
        let (rect, clip) = scene.on_screen(node);
        let shown = rect.intersect(&clip);
        assert!(!shown.is_empty(), "{:?} can't be seen", node.access);
        assert!(rect.x >= 0.0 && rect.right() <= VIEW.size.0 + 0.5, "{:?} is outside the width: {rect:?}", node.access);
        assert!(
            rect.y >= 0.0 && rect.bottom() <= VIEW.size.1 + 0.5,
            "{:?} is outside the height: {rect:?}",
            node.access
        );
    }
}

fn has_controls(scene: &Scene) -> bool {
    words(scene).contains(&"Pause")
}

#[test]
fn the_settings_sheet_chooses_sound_subtitles_and_speed_and_remembers() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.press("Play");
    sam.until("the player", |scene| scene.nodes.iter().any(|node| node.paint == Paint::Video));
    assert!(has_controls(&sam.scene));
    all_reachable_by_scrolling(&sam.scene);

    // The seek bar takes a press anywhere along it, and the buttons step by 10 seconds back and 30 on.
    let part = sam.scene.node(NodeId::of("seek/50")).and_then(|node| node.action.clone()).expect("a seek bar");
    sam.app.act(part, &mut Ask::default());
    assert!((sam.player.status().position - 10.1).abs() < 0.01);
    sam.look();
    assert_eq!(value_of(&sam.scene, "Seek").as_deref(), Some("0:10 of 0:20"));
    // A screen reader steps the seek bar as the keys do, and sets it to a second of the film.
    assert!(sam.app.event(Event::Left, &mut Ask::default()));
    assert!((sam.player.status().position - 0.1).abs() < 0.01);
    assert!(sam.app.event(Event::Right, &mut Ask::default()));
    assert_eq!(sam.player.status().position, 20.0);
    assert!(sam.app.event(Event::SetValue(NodeId::of("seek"), 5.0), &mut Ask::default()));
    assert!((sam.player.status().position - 5.0).abs() < 0.01);
    sam.press("Back 10 seconds");
    assert!(sam.player.status().position < 0.2);
    // Forward goes further than back, and stops at the end.
    sam.press("Forward 30 seconds");
    assert_eq!(sam.player.status().position, 20.0);
    sam.press("Back 10 seconds");
    assert_eq!(sam.player.status().position, 10.0);

    // The sheet opens on the sound, with the film's own choice marked, named in words.
    sam.press("Options: audio");
    sam.press("All playback settings");
    assert!(!has_controls(&sam.scene), "the controls step aside for the sheet");
    all_reachable_by_scrolling(&sam.scene);
    assert_eq!(chosen_of(&sam.scene, "English · 5.1"), Some(Checked::Yes));
    assert_eq!(chosen_of(&sam.scene, "French · Stereo"), Some(Checked::No));
    sam.press("French");
    assert!(sam.player.told().contains(&"select Audio Some(11)".to_owned()), "{:?}", sam.player.told());
    assert_eq!(chosen_of(&sam.scene, "French · Stereo"), Some(Checked::Yes));

    sam.press("Subtitles");
    assert!(words(&sam.scene).contains(&"Off"));
    assert_eq!(chosen_of(&sam.scene, "Off"), Some(Checked::Yes));
    sam.press("German");
    assert!(sam.player.told().contains(&"select Subtitles Some(21)".to_owned()));
    sam.press("Off");
    assert!(sam.player.told().contains(&"select Subtitles None".to_owned()));
    sam.press("German");

    sam.press("Speed");
    assert_eq!(chosen_of(&sam.scene, "Normal"), Some(Checked::Yes));
    sam.press("1.5×");
    assert_eq!(sam.player.speed(), 1.5);

    // Back puts the sheet away, and the film goes on.
    assert!(sam.app.event(Event::Back, &mut Ask::default()));
    sam.look();
    assert!(has_controls(&sam.scene), "the controls come back with the film");
    assert!(sam.player.told().iter().all(|told| told != "stop"));

    // They're kept in a file of their own, next to the sign-in.
    let kept = std::fs::read_to_string(sam.folder.join("playing.json")).unwrap();
    assert!(
        kept.contains(r#""audio":"fr""#) && kept.contains(r#""language":"de""#) && kept.contains(r#""speed":1.5"#),
        "{kept}"
    );
    assert!(sam.kept());

    // Untouched, the controls go away by themselves, and nothing wakes the app for a few seconds after that.
    let before = Instant::now();
    sam.until("the controls to go", |scene| !has_controls(scene));
    // The app asks to be woken for the film's place and its end, not on a clock (how often is the unit test's, on given
    // instants: this one only holds on any machine, however slow).
    let asleep = sam.app.alarm().expect("the film's place is still saved now and then");
    assert!(asleep >= before + Duration::from_millis(250), "woken again at once");
    // A tap brings them back.
    sam.app.act(Action::App("controls"), &mut Ask::default());
    sam.look();
    assert!(has_controls(&sam.scene));
    sam.back();
    sam.until("Home", home);

    // The next film starts as they like it: the speed as it opens, and the languages once the engine knows its tracks.
    sam.restart();
    sam.until("Home without typing", home);
    sam.press("Play");
    sam.until("the player", |scene| scene.nodes.iter().any(|node| node.paint == Paint::Video));
    let told = sam.player.told();
    assert!(told.iter().position(|told| told == "speed 1.5") < told.iter().position(|told| told.starts_with("open ")));
    sam.waits_for("their languages", |sam| sam.player.told().contains(&"select Subtitles Some(21)".to_owned()));
    assert!(sam.player.told().contains(&"select Audio Some(11)".to_owned()));
}

const CODE_WORDS: &str = "Enter the six digits from your authenticator app.";
const WRONG_WORDS: &str = "That code was wrong, or it had already been used. Try again.";

#[test]
fn a_sign_in_that_wants_a_code_asks_for_it_and_lets_them_try_again() {
    mock_only!();
    let mut robin = Person::new();
    robin.signs_in_as(TWO_FACTOR);
    robin.until("the code step", |scene| words(scene).contains(&CODE_WORDS));
    assert!(!home(&robin.scene));

    robin.type_in("Code", "000000");
    robin.until("what's wrong", |scene| words(scene).contains(&WRONG_WORDS));
    // The same step, with the field empty to try again in.
    assert!(words(&robin.scene).contains(&CODE_WORDS));
    robin.type_in("Code", CODE);
    robin.until("Home", |scene| !asks_to_sign_in(scene) && home(scene));
    assert_eq!(robin.asked("POST /api/v2/sessions"), 3);

    // The kept sign-in works afterwards, with no code.
    robin.restart();
    robin.until("Home without typing", home);
    assert_eq!(robin.asked("POST /api/v2/sessions"), 3);
}

#[test]
fn a_recovery_code_works_once_and_cancel_goes_back_to_the_form() {
    mock_only!();
    let mut robin = Person::new();
    robin.signs_in_as(TWO_FACTOR);
    robin.until("the code step", |scene| words(scene).contains(&CODE_WORDS));
    robin.press("Cancel");
    assert!(asks_to_sign_in(&robin.scene));
    robin.press("Sign in");
    robin.until("the code step again", |scene| words(scene).contains(&CODE_WORDS));
    robin.press("Use a recovery code");
    robin.type_in("Recovery code", RECOVERY);
    robin.press("Sign in");
    robin.until("Home", |scene| !asks_to_sign_in(scene) && home(scene));

    robin.app.sign_out();
    robin.look();
    // The address and name are still there to start from.
    robin.type_in("Password", PASSWORD);
    robin.press("Sign in");
    robin.until("the code step", |scene| words(scene).contains(&CODE_WORDS));
    robin.press("Use a recovery code");
    robin.type_in("Recovery code", RECOVERY);
    robin.press("Sign in");
    robin.until("what's wrong", |scene| words(scene).contains(&WRONG_WORDS));
}

#[test]
fn a_page_is_asked_for_with_what_it_is_about_in_the_body_and_not_in_the_address() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    go(&mut sam, "/item/104");
    sam.until("the title's page", |scene| on(scene, "detail", "/item/104"));
    go(&mut sam, "/library/1");
    sam.until("the library", |scene| on(scene, "library", "/library/1"));
    go(&mut sam, "/album/3?album=Made%20Up&artist=Nobody");
    // The server notes what was asked before it has read the body, so wait for the bodies themselves.
    sam.waits_for("asked", |sam| sam.server().bodies().iter().filter(|(page, _)| page != "menu").count() >= 4);

    let bodies: Vec<_> = sam.server().bodies().into_iter().filter(|(page, _)| page != "menu").collect();
    let params = |at: usize| bodies[at].1["params"].clone();
    assert_eq!((bodies[0].0.as_str(), bodies[0].1["params"].is_null()), ("home", true), "{bodies:?}");
    assert_eq!(params(1), serde_json::json!({"item": "104"}));
    assert_eq!(params(2), serde_json::json!({"library": "1"}));
    assert_eq!(params(3), serde_json::json!({"album": "Made Up", "artist": "Nobody", "library": "3"}));
    assert_eq!(bodies[1].1["formFactor"], "phone");
    assert!(sam.server().seen().iter().all(|seen| !seen.starts_with("POST /api/v2/screens/") || !seen.contains('?')));
}

/// Whether the arranging screen is what is shown.
fn arranging(scene: &Scene) -> bool {
    scene.id == NodeId::of("Customize")
}

/// The sections as the arranging screen lists them, with what's said about each.
fn sections(scene: &Scene) -> Vec<String> {
    (0..64)
        .map_while(|at| {
            let node = scene.node(NodeId::of(&format!("customise/row/{at}/title")))?;
            Some(node.access.as_ref()?.label.clone())
        })
        .collect()
}

/// The name of the first section the page draws. A section with nothing in it now isn't drawn, so hiding it would change
/// nothing a person can see.
fn drawn_section(said: &[String]) -> Option<String> {
    said.iter()
        .find(|said| !said.contains("nothing in it now"))
        .map(|said| said.split(", ").next().unwrap_or_default().to_owned())
}

/// Whether the arranging screen says the section is hidden, whatever else it says about it.
fn hidden(scene: &Scene, name: &str) -> bool {
    sections(scene).iter().any(|said| said.starts_with(&format!("{name}, hidden")))
}

fn selected(scene: &Scene, label: &str) -> bool {
    chosen_of(scene, label) == Some(Checked::Yes)
}

/// Whether the arranging screen can be used: what the server keeps has come.
fn ready(scene: &Scene) -> bool {
    arranging(scene)
        && scene
            .nodes
            .iter()
            .any(|node| node.access.as_ref().is_some_and(|access| access.label == "Done") && node.action.is_some())
}

/// Opens the arranging of the page with the key for it, and waits until it can be used.
fn customising(sam: &mut Person) {
    sam.until("Home", |scene| !asks_to_sign_in(scene) && home(scene));
    assert!(sam.app.event(Event::Customise, &mut Ask::default()), "C should open it");
    sam.until("the arranging screen", ready);
}

fn back_on_the_page(sam: &mut Person) {
    sam.until("the page again", |scene| !arranging(scene) && home(scene));
}

#[test]
fn a_page_is_arranged_for_me_and_the_arrangement_comes_back() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    customising(&mut sam);
    let first = sections(&sam.scene);
    assert_eq!(&first[..3], ["Featured", "Your libraries", "Jump back in"], "{first:?}");
    assert!(selected(&sam.scene, "Density Comfortable"));
    // The Hero has no cards to size.
    assert!(!words(&sam.scene).contains(&"Card size Large for Featured"));
    assert!(words(&sam.scene).contains(&"For everyone"), "an administrator may arrange for everyone");

    sam.press("Move Featured down");
    sam.press("Hide Jump back in");
    sam.press("Pin Recommended for you to top");
    sam.press("Card size Large for Your libraries");
    sam.press("Density Spacious");
    let now = sections(&sam.scene);
    assert_eq!(&now[..3], ["Recommended for you, pinned", "Your libraries", "Featured"], "{now:?}");
    assert!(now.iter().any(|said| said == "Jump back in, hidden"));
    assert!(selected(&sam.scene, "Card size Large for Your libraries"));

    // Undo takes the last change back, and nothing is sent until Done.
    sam.press("Undo");
    assert!(selected(&sam.scene, "Density Comfortable"));
    sam.press("Density Spacious");
    assert_eq!(sam.server().arranged(NAME, "home"), None);
    sam.press("Done");
    sam.waits_for("kept", |sam| sam.server().arranged(NAME, "home").is_some());
    let kept = sam.server().arranged(NAME, "home").unwrap();
    assert_eq!(kept.pinned, ["foryou"]);
    assert_eq!(kept.hidden, ["jump"]);
    assert_eq!(kept.density, "spacious");
    assert_eq!(kept.order[..3], ["foryou", "libraries", "hero"]);
    assert_eq!(kept.card_size.get("libraries").map(String::as_str), Some("l"));
    assert_eq!(kept.card_size.len(), 1, "only what was changed");
    assert_eq!(sam.server().arranged("", "home"), None);

    // The page is asked for again, and has it.
    back_on_the_page(&mut sam);
    sam.waits_for("asked again", |sam| sam.homes() >= 2);
    sam.until("the new order", |scene| {
        let at = |title: &str| words(scene).iter().position(|said| *said == title);
        at("Recommended for you").zip(at("Your libraries")).is_some_and(|(first, second)| first < second)
            && !words(scene).contains(&"Jump back in")
    });

    // And customising it again starts from there.
    customising(&mut sam);
    let again = sections(&sam.scene);
    assert_eq!(again[0], "Recommended for you, pinned", "{again:?}");
    assert!(again.iter().any(|said| said == "Jump back in, hidden"));
    assert!(selected(&sam.scene, "Density Spacious"));
    assert!(selected(&sam.scene, "Card size Large for Your libraries"));

    // Reset puts it back.
    sam.press("Reset");
    sam.waits_for("put back", |sam| sam.server().arranged(NAME, "home").is_none());
    back_on_the_page(&mut sam);
    sam.waits_for("asked again", |sam| sam.homes() >= 3);
    sam.until("the first order", |scene| words(scene).contains(&"Jump back in"));
    customising(&mut sam);
    assert_eq!(sections(&sam.scene), first);
    assert!(selected(&sam.scene, "Density Comfortable"));
    assert!(sam.saw("DELETE /api/v2/screens/home/personal?for=me"));
}

#[test]
fn back_leaves_the_arranging_without_keeping_it_and_a_phone_has_a_button_for_it() {
    let mut sam = Person::new();
    sam.signs_in();
    // The phone's own way in: a button on the page.
    sam.press("Customize");
    sam.until("the arranging screen", ready);
    let first = sections(&sam.scene);
    let Some(top) = drawn_section(&first) else {
        eprintln!("skipped: the page has no section with anything in it to arrange");
        return;
    };
    sam.press(&format!("Hide {top}"));
    sam.back();
    assert!(!arranging(&sam.scene));
    assert!(home(&sam.scene));
    if sam.mock.is_some() {
        assert_eq!(sam.server().arranged(NAME, "home"), None);
    }
    // Nothing was kept: the section is still there, and arranging again starts from how it was.
    customising(&mut sam);
    assert_eq!(sections(&sam.scene), first);
    // Done with nothing changed keeps nothing too.
    sam.press("Done");
    assert!(!arranging(&sam.scene));
    if sam.mock.is_some() {
        assert!(!sam.server().seen().iter().any(|seen| seen.starts_with("PUT ")));
    }
    // A page's own action opens it as well.
    sam.app.act(Action::command("customise", ""), &mut Ask::default());
    sam.look();
    assert!(arranging(&sam.scene));
}

#[test]
fn everything_in_the_arranging_screen_can_be_reached_and_is_named() {
    let mut sam = Person::new();
    sam.signs_in();
    customising(&mut sam);
    for node in sam.scene.nodes.iter().filter(|node| node.action.is_some()) {
        assert!(node.focus.is_some(), "{:?} can't be reached with keys or a remote", node.access);
        assert!(node.access.as_ref().is_some_and(|access| !access.label.is_empty()), "{node:?} has no name");
    }
    // Focus starts on the first thing to do.
    assert!(sam.scene.default_focus.is_some());
}

#[test]
fn the_arranging_screens_first_stops_are_the_first_sections_buttons() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    customising(&mut sam);
    // Moving focus by key reaches the buttons of a section.
    let first = sam.scene.default_focus.unwrap();
    let named = |scene: &Scene, id: NodeId| {
        scene.node(id).and_then(|node| node.access.as_ref()).map(|access| access.label.clone())
    };
    assert_eq!(named(&sam.scene, first).as_deref(), Some("Pick Featured up and move it with the arrows"));
    let right = |from| witty_scene::step(&sam.scene, Some(from), witty_scene::Direction::Right).unwrap();
    let up = right(first);
    assert_eq!(named(&sam.scene, up).as_deref(), Some("Move Featured up"));
    let down = right(up);
    assert_eq!(named(&sam.scene, down).as_deref(), Some("Move Featured down"));
    assert_eq!(named(&sam.scene, right(down)).as_deref(), Some("Hide Featured"));
}

#[test]
fn an_administrator_arranges_a_page_for_everyone_and_puts_it_back() {
    let mut sam = Person::new();
    sam.signs_in();
    customising(&mut sam);
    sam.press("For everyone");
    assert!(selected(&sam.scene, "For everyone"));
    sam.until("everyone's arrangement", ready);
    let first = sections(&sam.scene);
    let Some(top) = drawn_section(&first) else {
        eprintln!("skipped: the page has no section with anything in it to arrange");
        return;
    };
    sam.press(&format!("Hide {top}"));
    sam.press("Done");
    if sam.mock.is_some() {
        sam.waits_for("kept", |sam| sam.server().arranged("", "home").is_some());
        assert_eq!(sam.server().arranged(NAME, "home"), None);
    }
    // Everyone's is what a person with none of their own sees.
    back_on_the_page(&mut sam);
    sam.until("the section gone", |scene| home(scene) && !words(scene).contains(&top.as_str()));
    // Put back, so the server is as it was.
    customising(&mut sam);
    sam.press("For everyone");
    sam.until("everyone's arrangement", ready);
    sam.press("Reset");
    back_on_the_page(&mut sam);
    sam.until("the section back", |scene| words(scene).contains(&top.as_str()));
}

/// What the server answers to a call made without the app: the status and the problem's code.
fn call(server: &str, method: &str, path: &str, token: Option<&str>, body: Option<serde_json::Value>) -> (u16, String) {
    // A call that gets no answer fails in seconds, with the call in the message, and never waits for ever.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let url = format!("{server}{path}");
    let mut request = ureq::http::Request::builder().method(method).uri(url);
    if let Some(token) = token {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    let answer = match body {
        // A body is JSON and says so: a server refuses a body of no stated type (415).
        Some(body) => agent.run(request.header("Content-Type", "application/json").body(body.to_string()).unwrap()),
        None => agent.run(request.body(String::new()).unwrap()),
    };
    let mut answer = answer.unwrap_or_else(|error| panic!("{method} {path} got no answer in 15 seconds: {error}"));
    let text = answer.body_mut().read_to_string().unwrap_or_default();
    (answer.status().as_u16(), text)
}

#[test]
fn someone_who_is_not_an_administrator_is_not_offered_everyone_and_is_refused_it() {
    let mut kim = Person::new();
    kim.signs_in_as(ADULT);
    customising(&mut kim);
    assert!(words(&kim.scene).contains(&"Density Comfortable"));
    assert!(!words(&kim.scene).contains(&"For everyone"), "{:?}", words(&kim.scene));
    assert!(!words(&kim.scene).contains(&"For me"));

    // Asked for anyway, the server refuses.
    let server = kim.address();
    let (name, password) = real().map_or((ADULT, PASSWORD), |real| real.account(ADULT));
    let (status, signed) = call(
        &server,
        "POST",
        "/api/v2/sessions",
        None,
        Some(serde_json::json!({"name": name, "password": password, "device": "a test"})),
    );
    assert_eq!(status, 201, "{signed}");
    let token = serde_json::from_str::<serde_json::Value>(&signed).unwrap()["token"].as_str().unwrap().to_owned();
    let path = "/api/v2/screens/home/personal?for=everyone";
    let (status, said) =
        call(&server, "PUT", path, Some(&token), Some(serde_json::json!({"personal": {"density": "compact"}})));
    assert_eq!(status, 403, "{said}");
    assert_eq!(call(&server, "DELETE", path, Some(&token), None).0, 403);
    assert_eq!(call(&server, "GET", path, Some(&token), None).0, 403);
    if kim.mock.is_some() {
        assert_eq!(kim.server().arranged("", "home"), None);
    }
}

#[test]
fn an_arrangement_that_cant_be_kept_says_why_and_is_kept_when_tried_again() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.server().arranging_fails(true);
    customising(&mut sam);
    const PLAIN: &str = "The server is busy. Try again in a moment.";
    sam.until("it said so", |scene| words(scene).contains(&PLAIN));
    // Nothing else is taken away: the sections can still be arranged here.
    sam.press("Hide Your libraries");
    assert!(sections(&sam.scene).iter().any(|said| said == "Your libraries, hidden"));
    sam.press("Done");
    sam.until("it said so again", |scene| arranging(scene) && words(scene).contains(&PLAIN));
    assert_eq!(sam.server().arranged(NAME, "home"), None);
    sam.press("Reset");
    sam.until("and for Reset", |scene| arranging(scene) && words(scene).contains(&PLAIN));

    // Once it can, the same arrangement is kept.
    sam.server().arranging_fails(false);
    sam.press("Done");
    sam.waits_for("kept", |sam| sam.server().arranged(NAME, "home").is_some());
    assert_eq!(sam.server().arranged(NAME, "home").unwrap().hidden, ["libraries"]);
}

// The frame around a page.

const DESKTOP: Viewport = Viewport { size: (1440.0, 900.0), scale: 1.0, ..VIEW };
const TV: Viewport = Viewport { size: (1920.0, 1080.0), tv: true, ..VIEW };

impl Person {
    /// Signs in a window of this shape, to a server whose look is one of the made-up ones, and waits for the menu.
    fn framed(view: Viewport, look: &str) -> Self {
        let mut sam = Self::new();
        sam.server().look(look);
        sam.view = view;
        sam.signs_in_as(NAME);
        // The menu is asked for after the page is shown, and a page can say "Movies" itself: wait for the menu's own
        // stops, or the walk can begin before there is a menu to walk into.
        sam.until("the menu", |scene| has_frame(scene) && words(scene).contains(&"Movies"));
        sam.settles();
        sam
    }

    /// Signs in a window of this shape, to the look the server serves (the made-up one's is `look`), and waits for the
    /// menu. The server always draws one.
    fn framed_as_served(view: Viewport, look: &str) -> Option<Self> {
        Self::framed_after(view, look, |_| {})
    }

    /// The same, with the app and the server set up before anyone signs in.
    fn framed_after(view: Viewport, look: &str, set_up: impl FnOnce(&mut Self)) -> Option<Self> {
        let mut sam = Self::new();
        set_up(&mut sam);
        if let Some(mock) = &sam.mock {
            mock.look(look);
        }
        sam.view = view;
        sam.signs_in_as(NAME);
        sam.until("Home", |scene| on(scene, "home", "/"));
        // The menu comes after the page.
        let end = Instant::now() + Duration::from_secs(8);
        while !has_frame(&sam.scene) && Instant::now() < end {
            let _ = sam.woken.recv_timeout(Duration::from_millis(50));
            sam.app.wake(&mut Ask::default());
            sam.look();
        }
        assert!(has_frame(&sam.scene), "the server drew no menu");
        sam.settles();
        Some(sam)
    }

    /// Waits until what the page asks for after it is shown (its rows) has come, and the screen no longer changes by
    /// itself: the same words twice, a moment apart, with nothing more asked.
    fn settles(&mut self) {
        let end = Instant::now() + Duration::from_secs(20);
        let mut before = None;
        loop {
            self.look();
            let now: Vec<String> = words(&self.scene).into_iter().map(str::to_owned).collect();
            let asked = self.mock.as_ref().map_or(0, |mock| mock.seen().len());
            if before.as_ref() == Some(&(now.clone(), asked)) {
                return;
            }
            before = Some((now, asked));
            assert!(Instant::now() < end, "the screen never settled: {:?}", words(&self.scene));
            let _ = self.woken.recv_timeout(Duration::from_millis(150));
            self.app.wake(&mut Ask::default());
        }
    }

    fn at(&self) -> NodeId {
        self.scene.default_focus.unwrap()
    }

    /// Whether a node is a stop of the frame.
    fn in_frame(&self, id: NodeId) -> bool {
        let group = self.scene.node(id).and_then(|node| node.focus.as_ref()?.group.clone());
        group.is_some_and(|group| group.starts_with("frame."))
    }

    /// Moves focus one way, as the window would: where the app says, with the screen made again when it changes.
    fn go_to(&mut self, from: NodeId, direction: Direction) -> NodeId {
        let Some(to) = self.app.next(&self.scene, from, direction) else { return from };
        if self.app.focused(&self.scene, to) {
            self.look();
        }
        self.app.reveal(&mut self.scene, to);
        to
    }

    fn label(&self, id: NodeId) -> String {
        self.scene.node(id).and_then(|node| node.access.as_ref()).map(|access| access.label.clone()).unwrap_or_default()
    }
}

fn opposite(direction: Direction) -> Direction {
    match direction {
        Direction::Up => Direction::Down,
        Direction::Down => Direction::Up,
        Direction::Left => Direction::Right,
        _ => Direction::Left,
    }
}

#[test]
fn focus_walks_from_the_page_into_the_menu_and_back_for_every_style() {
    mock_only!();
    let styles = [
        ("top", DESKTOP, "lumen", Direction::Up),
        ("side", DESKTOP, "classic", Direction::Left),
        ("rail", DESKTOP, "compact", Direction::Left),
        ("bottom", VIEW, "lumen", Direction::Down),
        ("tv", TV, "lumen", Direction::Up),
        ("tv side", TV, "compact", Direction::Left),
    ];
    for (name, view, look, edge) in styles {
        let mut sam = Person::framed(view, look);
        let start = sam.at();
        assert!(!sam.in_frame(start), "{name}: focus starts in the page");
        // Out of the page, one way, until it's in the menu.
        let mut at = start;
        for _ in 0..80 {
            at = sam.go_to(at, edge);
            if sam.in_frame(at) {
                break;
            }
        }
        assert!(sam.in_frame(at), "{name}: never reached the menu");
        // It lands on the entry the page is under.
        assert_eq!(sam.label(at), "Home", "{name}");
        // And leaves the same way it came.
        for _ in 0..4 {
            at = sam.go_to(at, opposite(edge));
            if !sam.in_frame(at) {
                break;
            }
        }
        assert!(!sam.in_frame(at), "{name}: never got back to the page");
    }
}

#[test]
fn back_on_a_television_goes_to_the_menu_before_it_leaves() {
    let Some(mut tv) = Person::framed_as_served(TV, "lumen") else { return };
    let page = tv.scene.id;
    let at = tv.at();
    tv.app.focused(&tv.scene, at);
    assert!(tv.app.goes_back());
    let mut ask = Ask::default();
    assert!(tv.app.event(Event::Back, &mut ask));
    let to = ask.focusing().expect("Back asks for focus in the menu");
    tv.scene = read(&mut tv.app, &tv.view, Some(&tv.scene), &mut tv.text);
    assert!(tv.in_frame(to));
    // Still on the same page.
    assert_eq!(tv.scene.id, page);
}

#[test]
fn a_library_in_the_menu_opens_its_page() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "classic");
    sam.press("Movies");
    sam.until("the library", |scene| on(scene, "library", "/library/1"));
    // It's the entry now.
    let current = sam.scene.nodes.iter().find_map(|node| node.access.as_ref().filter(|access| access.selected));
    assert_eq!(current.map(|access| access.label.as_str()), Some("Movies"));
    assert!(sam.asked_about("library", "library", "1") > 0);
}

#[test]
fn the_names_colours_reach_the_painted_scene() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    let colour = |sam: &Person, text: &str| {
        sam.scene.nodes.iter().find_map(|node| match &node.paint {
            Paint::Text { text: said, style, .. } if said == text => Some(style.color),
            _ => None,
        })
    };
    let own = Rgba::parse(witty_mock_server::NAME_COLOUR).unwrap();
    assert_eq!(colour(&sam, "se"), Some(own));
    // The gradient is drawn a letter at a time, from its first colour towards its last.
    let [from, to] = witty_mock_server::NAME_GRADIENT.map(|hex| Rgba::parse(hex).unwrap());
    let (first, last) = (colour(&sam, "v"), colour(&sam, "r"));
    assert_eq!(first, Some(from));
    assert!(last.is_some_and(|last| last != from && last != own));
    assert_ne!(to, from);
    // The text colour part is the frame's own.
    assert!(colour(&sam, "Test ").is_some());
    sam.look();
}

#[test]
fn a_change_of_look_redraws_the_frame() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    let place = |sam: &Person| {
        let node =
            sam.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(|access| access.label == "Movies"));
        sam.scene.on_screen(node.unwrap()).0
    };
    // Along the top: Films is high up.
    let top = place(&sam);
    assert!(top.y < 100.0 && top.x > 100.0);
    sam.server().look("classic");
    sam.server().send("me");
    sam.waits_for("asked again", |sam| sam.asked("POST /api/v2/menu") >= 2);
    // Films is at the left in both looks, so what tells the sidebar is that Films has gone down.
    sam.until("a sidebar", |scene| {
        scene.nodes.iter().any(|node| {
            node.access.as_ref().is_some_and(|access| access.label == "Movies") && scene.on_screen(node).0.y > top.y
        }) && scene.scrollers[0].viewport.w > 0.0
    });
    let side = place(&sam);
    assert!(side.y > top.y && side.x < top.x, "{top:?} then {side:?}: a sidebar lists them down the side");
}

#[test]
fn the_server_says_when_its_name_changes() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    let before = sam.asked("GET /api/v2/server");
    sam.server().send("server");
    sam.waits_for("asked for the name again", |sam| sam.asked("GET /api/v2/server") > before);
}

#[test]
fn a_television_shows_the_time_and_asks_for_a_new_minute() {
    mock_only!();
    let mut tv = Person::framed(TV, "lumen");
    tv.look();
    let clock = tv.scene.nodes.iter().find_map(|node| node.access.as_ref().filter(|access| access.role == Role::Timer));
    let time = clock.map(|access| access.label.clone()).unwrap_or_default();
    // As the region of the machine writes it: in twenty-four hours, or in twelves with their half of the day.
    let digits = time.trim_end_matches(" AM").trim_end_matches(" PM");
    let (hour, minute) = digits.split_once(':').unwrap_or_default();
    assert!(hour.parse::<u8>().is_ok_and(|hour| hour < 24) && minute.len() == 2, "{time:?}");
    // One timer, on the minute, and nothing else wakes the app for it.
    assert!(tv.app.alarm().is_some());
    // A desktop's look has no clock.
    let mut pc = Person::framed(DESKTOP, "lumen");
    pc.look();
    assert!(pc.scene.nodes.iter().all(|node| node.access.as_ref().is_none_or(|access| access.role != Role::Timer)));
    pc.goes_quiet("a desktop with no clock has nothing due");
}

// A module's view in the corner.

/// A host that draws nothing, and notes which views it was told to stop.
#[derive(Clone, Default)]
struct Views(Arc<Mutex<Vec<String>>>);

impl Views {
    fn stopped(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl ViewHost for Views {
    fn stop(&mut self, view: &str) {
        self.0.lock().unwrap().push(view.to_owned());
    }
}

const CHANNEL: &str = "madeup.channel";
const LABEL: &str = "Made-up channel";

fn playing(to: &str) -> CornerView {
    CornerView { view: CHANNEL.into(), label: LABEL.into(), to: to.into() }
}

impl Person {
    /// A person in a window of this shape, whose Home has a view that keeps playing in the corner once it's left.
    fn with_corner(view: Viewport, look: &str) -> Option<(Self, Views)> {
        let mut sam = Self::framed_as_served(view, look)?;
        let home_id = sam.scene.id;
        let host = Views::default();
        sam.app.set_view_host(Box::new(host.clone()));
        assert!(sam.app.play_in_corner(playing("/")));
        go(&mut sam, "/library/1");
        // Another page, or what says why it can't be had: the page the view plays on is left.
        sam.until("another page", |scene| scene.id != home_id);
        sam.settles();
        Some((sam, host))
    }

    /// Where the corner's view is, if it is.
    fn corner_view(&self) -> Option<witty_scene::Rect> {
        let node = self.scene.nodes.iter().find(|node| node.id == NodeId::of("frame/corner/view"))?;
        Some(self.scene.on_screen(node).0)
    }
}

#[test]
fn a_view_stays_in_the_corner_after_its_page_is_left_and_is_drawn_above_the_frame() {
    for (view, look) in [(DESKTOP, "lumen"), (DESKTOP, "classic"), (VIEW, "lumen"), (TV, "lumen")] {
        let Some((sam, host)) = Person::with_corner(view, look) else { continue };
        let at = sam.corner_view().unwrap_or_else(|| panic!("{look}: no corner among {:?}", words(&sam.scene)));
        // At the end edge of the screen, in 16:9, and inside it.
        assert!(
            at.right() <= view.size.0 && at.bottom() <= view.size.1 && at.x + at.w / 2.0 > view.size.0 / 2.0,
            "{look}: {at:?}"
        );
        assert!((at.w / at.h - 16.0 / 9.0).abs() < 0.05, "{look}: {at:?}");
        assert!(drawn(&sam.scene, LABEL), "{look}: its name is under it");
        // After everything of the frame, so over it.
        // Only the corner's own controls and their rings come after it.
        let view_at = sam.scene.nodes.iter().position(|node| node.id == NodeId::of("frame/corner/view")).unwrap();
        for access in sam.scene.nodes[view_at + 1..].iter().filter_map(|node| node.access.as_ref()) {
            let its_own = access.label.contains(LABEL) || access.label.contains("small player");
            assert!(its_own, "{look}: {:?} is drawn after the corner and isn't part of it", access.label);
        }
        assert!(host.stopped().is_empty(), "{look}");
        assert_eq!(sam.app.corner(), Some(&playing("/")));
    }
}

#[test]
fn the_corner_stays_through_more_pages_and_a_new_frame() {
    mock_only!();
    let (mut sam, host) = Person::with_corner(DESKTOP, "lumen").unwrap();
    go(&mut sam, "/detail/101");
    sam.look();
    assert!(sam.corner_view().is_some());
    // A new look makes the frame again, and the corner is in it.
    sam.server().look("classic");
    sam.server().send("me");
    sam.waits_for("asked again", |sam| sam.asked("POST /api/v2/menu") >= 2);
    sam.until("the corner in the sidebar's look", |scene| drawn(scene, LABEL));
    assert!(sam.corner_view().is_some());
    assert!(host.stopped().is_empty());
}

#[test]
fn close_stops_the_view_and_clears_the_corner() {
    let Some((mut sam, host)) = Person::with_corner(DESKTOP, "lumen") else { return };
    sam.press(&format!("Close {LABEL}"));
    assert_eq!(host.stopped(), [CHANNEL]);
    assert_eq!(sam.app.corner(), None);
    assert!(sam.corner_view().is_none());
    assert!(!drawn(&sam.scene, LABEL));
    // Nothing is left to stop, whatever happens next.
    go(&mut sam, "/");
    sam.until("Home", |scene| on(scene, "home", "/"));
    assert_eq!(host.stopped(), [CHANNEL]);
}

#[test]
fn open_goes_to_the_views_page_and_the_view_plays_there_without_stopping() {
    let Some((mut sam, host)) = Person::with_corner(DESKTOP, "lumen") else { return };
    sam.press(&format!("Open {LABEL}"));
    sam.until("its page", |scene| on(scene, "home", "/"));
    assert_eq!(sam.app.corner(), None);
    assert!(sam.corner_view().is_none());
    assert!(host.stopped().is_empty());
}

#[test]
fn the_view_leaves_the_corner_when_its_page_comes_back_by_other_ways() {
    let Some((mut sam, host)) = Person::with_corner(DESKTOP, "lumen") else { return };
    // Back, then the page it plays on is on screen.
    sam.back();
    sam.until("Home", |scene| on(scene, "home", "/"));
    assert_eq!(sam.app.corner(), None);
    assert!(sam.corner_view().is_none());
    assert!(host.stopped().is_empty());
}

#[test]
fn another_view_takes_the_corner_and_the_first_is_stopped_and_signing_out_stops_it_too() {
    let Some((mut sam, host)) = Person::with_corner(DESKTOP, "lumen") else { return };
    let other = CornerView { view: "madeup.call".into(), label: "Made-up call".into(), to: "/library/2".into() };
    assert!(sam.app.play_in_corner(other.clone()));
    assert_eq!(host.stopped(), [CHANNEL]);
    sam.look();
    assert!(drawn(&sam.scene, "Made-up call") && !drawn(&sam.scene, LABEL));
    // Playing the same view again keeps it going.
    assert!(sam.app.play_in_corner(other));
    assert_eq!(host.stopped(), [CHANNEL]);
    sam.app.sign_out();
    assert_eq!(host.stopped(), [CHANNEL, "madeup.call"]);
    assert_eq!(sam.app.corner(), None);
}

#[test]
fn the_corner_can_be_reached_with_the_keys_and_both_its_buttons_are_named() {
    for (view, look) in [(DESKTOP, "lumen"), (DESKTOP, "classic"), (VIEW, "lumen"), (TV, "lumen"), (TV, "compact")] {
        let Some((mut sam, _)) = Person::with_corner(view, look) else { continue };
        let (open, close) = (sam.focus(&format!("Open {LABEL}")), sam.focus(&format!("Close {LABEL}")));
        for id in [open, close] {
            assert!(sam.in_frame(id), "{look}");
        }
        // Walk every way from where focus starts: the buttons are among what it comes to.
        let mut seen = std::collections::HashSet::new();
        let mut todo = vec![sam.at()];
        while let Some(from) = todo.pop() {
            if !seen.insert(from) || seen.len() > 600 {
                continue;
            }
            for direction in [Direction::Up, Direction::Down, Direction::Left, Direction::Right] {
                todo.extend(towards(&sam.app, &sam.scene, from, direction));
            }
        }
        assert!(seen.contains(&open) && seen.contains(&close), "{look}: the keys can't reach the corner's buttons");
    }
}

#[test]
fn the_corner_stands_above_the_pages_dock() {
    mock_only!();
    let corner_over = |dock: bool| {
        let mut sam = Person::new();
        sam.server().dock(dock);
        sam.server().look("lumen");
        sam.view = DESKTOP;
        sam.signs_in_as(NAME);
        sam.until("the menu", |scene| words(scene).contains(&"Movies"));
        assert!(sam.app.play_in_corner(playing("/")));
        go(&mut sam, "/library/1");
        sam.until("the library", |scene| on(scene, "library", "/library/1"));
        let view = sam.corner_view().expect("a corner");
        let look = sam.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(|a| a.label == "Look"));
        (view, look.map(|node| sam.scene.on_screen(node).0))
    };
    let (bare, none) = corner_over(false);
    assert!(none.is_none());
    let (high, bar) = corner_over(true);
    let bar = bar.expect("the dock's bar");
    assert!(bar.y > 800.0, "the bar is at the foot: {bar:?}");
    assert!(high.bottom() < bar.y, "the corner {high:?} is over the bar {bar:?}");
    assert!(high.y < bare.y, "the dock lifts the corner: {high:?} against {bare:?}");
}

// A dock at the side.

impl Person {
    /// Where a node is on the screen, by what a screen reader says.
    fn rect_of(&self, label: &str) -> Option<witty_scene::Rect> {
        let node = self.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(|a| a.label == label))?;
        Some(self.scene.on_screen(node).0)
    }

    /// Every stop that moving about with the keys comes to, from where focus starts.
    fn reachable(&self) -> std::collections::HashSet<NodeId> {
        self.reachable_from(self.at())
    }

    /// Every stop that moving about with the keys comes to, from this one.
    fn reachable_from(&self, start: NodeId) -> std::collections::HashSet<NodeId> {
        let mut seen = std::collections::HashSet::new();
        let mut todo = vec![start];
        while let Some(from) = todo.pop() {
            if !seen.insert(from) || seen.len() > 600 {
                continue;
            }
            for direction in [Direction::Up, Direction::Down, Direction::Left, Direction::Right] {
                todo.extend(towards(&self.app, &self.scene, from, direction));
            }
        }
        seen
    }
}

#[test]
fn a_dock_at_the_side_is_a_column_at_the_end_edge_the_page_leaves_room_for() {
    mock_only!();
    // Every form: a phone has no room for a column, and its dock is the sheet an Options button opens.
    let forms = [
        ("desktop", DESKTOP, "lumen"),
        ("desktop", DESKTOP, "classic"),
        ("desktop", DESKTOP, "rail"),
        ("television", TV, "lumen"),
        ("television", TV, "compact"),
        ("phone", VIEW, "lumen"),
    ];
    for (form, view, look) in forms {
        let look = &format!("{form} {look}");
        let mut sam = Person::new();
        sam.server().dock(true);
        sam.server().dock_at_side(true);
        sam.server().look(look.split(' ').nth(1).unwrap());
        sam.view = view;
        sam.signs_in_as(NAME);
        sam.until("the menu", |scene| words(scene).contains(&"Movies"));
        sam.settles();
        if form == "phone" {
            assert!(sam.rect_of("Options").is_some(), "{look}: the dock is behind an Options button");
            assert!(sam.rect_of("Look").is_none(), "{look}: and not a column");
            continue;
        }
        // The menu has a Settings of its own, an icon in a bar: the dock's is a wide button.
        let first = sam
            .scene
            .nodes
            .iter()
            .filter(|node| node.access.as_ref().is_some_and(|a| a.label == "Settings"))
            .map(|node| sam.scene.on_screen(node).0)
            .find(|at| at.w > 100.0);
        let (Some(first), Some(second)) = (first, sam.rect_of("Look")) else {
            panic!("{look}: no dock among {:?}", words(&sam.scene));
        };
        // A column: one under the other, as wide as each other, with its right edge at the screen's.
        assert!(second.y > first.y && (second.x - first.x).abs() < 1.0, "{look}: {first:?} then {second:?}");
        // (A television keeps its safe margin, so its column ends a little in.)
        let margin = if form == "television" { 130.0 } else { 40.0 };
        assert!(
            first.right() > view.size.0 - margin && first.right() <= view.size.0,
            "{look}: at the end edge: {first:?}"
        );
        assert!(first.w > 60.0, "{look}: room for words: {first:?}");
        // The page leaves it room: no stop of the page that stays in place is under the column (a row of cards runs to
        // the screen's edge and scrolls).
        let column = witty_scene::Rect::new(first.x, 0.0, view.size.0 - first.x, view.size.1);
        for node in sam.scene.nodes.iter().filter(|node| node.focus.is_some()) {
            let (rect, clip) = sam.scene.on_screen(node);
            let at = rect.intersect(&clip);
            let page = node.focus.as_ref().is_some_and(|f| f.group.as_deref().is_none_or(|g| !g.starts_with("frame.")));
            let dock = node.access.as_ref().is_some_and(|a| a.label == "Settings" || a.label == "Look");
            if page && !dock && node.scroller.is_none() && !at.is_empty() {
                assert!(at.right() <= column.x + 0.5, "{look}: {:?} at {at:?} is under the dock", node.access);
            }
        }
        // Keys reach both buttons, and a screen reader names them.
        let reached = sam.reachable();
        let look_button =
            sam.scene.nodes.iter().find(|n| n.access.as_ref().is_some_and(|a| a.label == "Look")).unwrap();
        assert_eq!(look_button.access.as_ref().unwrap().role, Role::Button, "{look}");
        assert!(reached.contains(&look_button.id), "{look}: the keys can't reach the dock");
    }
}

#[test]
fn a_corner_keeps_clear_of_a_dock_at_the_side() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().dock(true);
    sam.server().dock_at_side(true);
    sam.server().look("lumen");
    sam.view = DESKTOP;
    sam.signs_in_as(NAME);
    sam.until("the menu", |scene| words(scene).contains(&"Movies"));
    sam.settles();
    assert!(sam.app.play_in_corner(playing("/")));
    go(&mut sam, "/library/1");
    sam.until("the library", |scene| on(scene, "library", "/library/1"));
    let corner = sam.corner_view().expect("a corner");
    let column = sam.rect_of("Look").expect("the dock");
    assert!(corner.right() <= column.x + 0.5, "the corner {corner:?} is beside the column {column:?}, not under it");
}

// Presets in the page editor, and a module's settings page.

fn on_settings(scene: &Scene, id: &str) -> bool {
    scene.id == NodeId::of(id)
}

/// Opens the made-up module's settings page, the way a page's navigate action does, and waits for its rows.
fn opens_settings(person: &mut Person) {
    person.until("Home", |scene| !asks_to_sign_in(scene) && home(scene));
    person.app.act(Action::Navigate("/settings/guide/main".into()), &mut Ask::default());
    person
        .until("the settings page", |scene| on_settings(scene, "Settings") && words(scene).contains(&"Show the clock"));
}

fn erase_all(person: &mut Person, label: &str) {
    let field = person
        .scene
        .nodes
        .iter()
        .find(|node| node.access.as_ref().is_some_and(|access| access.role == Role::TextField && access.label == label))
        .unwrap()
        .id;
    for _ in 0..16 {
        assert!(person.app.event(Event::Erase(field), &mut Ask::default()));
    }
    person.look();
}

#[test]
fn a_page_preset_that_suits_the_page_is_offered_and_applied_like_a_hand_arrangement() {
    mock_only!();
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    customising(&mut sam);
    let offered = words(&sam.scene);
    // Presets for Home are there, and the one made for another kind of page is not.
    assert!(offered.iter().any(|said| said.starts_with("Arrange like Minimal Home")), "{offered:?}");
    assert!(!offered.iter().any(|said| said.contains("Photo frame")), "{offered:?}");

    sam.press("Arrange like Minimal Home");
    let now = sections(&sam.scene);
    assert_eq!(&now[..2], ["Jump back in", "Your libraries"], "{now:?}");
    assert!(now.iter().any(|said| said == "Featured, hidden"), "{now:?}");
    // The preset has a section this page doesn't have, which can't be added by arranging, and it says so.
    assert!(words(&sam.scene).iter().any(|said| said.contains("1 section this page doesn't have")));
    // Undo is the same as for any other change, and nothing is sent until Done.
    sam.press("Undo");
    assert_eq!(sections(&sam.scene)[0], "Featured");
    sam.press("Arrange like Minimal Home");
    assert_eq!(sam.server().arranged(NAME, "home"), None);
    sam.press("Done");
    sam.waits_for("kept", |sam| sam.server().arranged(NAME, "home").is_some());
    let kept = sam.server().arranged(NAME, "home").unwrap();
    assert_eq!(kept.order[..2], ["jump", "libraries"]);
    assert!(kept.hidden.contains(&"hero".to_owned()) && !kept.hidden.contains(&"jump".to_owned()));
    assert!(kept.pinned.is_empty());
}

#[test]
fn a_colour_row_is_picked_from_swatches_or_typed_and_kept_by_the_server() {
    mock_only!();
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    opens_settings(&mut sam);
    assert!(words(&sam.scene).contains(&"Tint: #336699"));
    sam.press("Change Tint");
    assert!(on_settings(&sam.scene, "PickColour"));
    for node in sam.scene.nodes.iter().filter(|node| node.action.is_some()) {
        assert!(node.focus.is_some(), "{:?} can't be reached with keys or a remote", node.access);
    }
    sam.press("Blue, #1e88e5");
    assert!(selected(&sam.scene, "Blue"));
    sam.press("Use this color");
    sam.waits_for("kept", |sam| sam.server().setting(NAME, "tint").is_some());
    assert_eq!(sam.server().setting(NAME, "tint"), Some(serde_json::json!("#1e88e5")));
    assert!(words(&sam.scene).contains(&"Tint: #1e88e5"));

    // A code is typed too, and what isn't a colour is refused without asking the server.
    sam.press("Change Tint");
    erase_all(&mut sam, "Color code");
    sam.type_in("Color code", "12");
    sam.press("Use this color");
    assert!(on_settings(&sam.scene, "PickColour"));
    assert!(words(&sam.scene).iter().any(|said| said.contains("six letters or numbers")));
    erase_all(&mut sam, "Color code");
    sam.type_in("Color code", "FF00ff");
    sam.press("Use this color");
    sam.waits_for("kept again", |sam| sam.server().setting(NAME, "tint") == Some(serde_json::json!("#ff00ff")));

    // It comes back from the server, for this account only.
    sam.back();
    sam.until("the page", home);
    sam.app.act(Action::Navigate("/settings/guide/main".into()), &mut Ask::default());
    sam.until("the colour again", |scene| words(scene).contains(&"Tint: #ff00ff"));
    assert_eq!(sam.server().setting(ADULT, "tint"), None);
}

#[test]
fn a_folder_row_is_only_for_an_administrator_and_is_picked_in_the_servers_folders() {
    mock_only!();
    mock_only!();
    let mut kim = Person::new();
    kim.signs_in_as(ADULT);
    opens_settings(&mut kim);
    assert!(words(&kim.scene).contains(&"Tint: #336699"));
    assert!(!words(&kim.scene).iter().any(|said| said.contains("Keep recordings in")), "{:?}", words(&kim.scene));
    assert!(!kim.server().seen().iter().any(|seen| seen.contains("/fs")));
    // The server's settings aren't asked for, or shown, for someone who isn't an administrator.
    assert!(!words(&kim.scene).iter().any(|said| said.contains("Guide key")), "{:?}", words(&kim.scene));
    assert!(!kim.server().seen().iter().any(|seen| seen.contains("scope=server")));
    assert_eq!(kim.server().setting("", "apiKey"), None);

    let mut sam = Person::new();
    sam.signs_in();
    opens_settings(&mut sam);
    assert!(words(&sam.scene).contains(&"Keep recordings in: No folder chosen"), "{:?}", words(&sam.scene));
    sam.press("Choose Keep recordings in");
    assert!(on_settings(&sam.scene, "PickFolder"));
    sam.until("the server's places", |scene| words(scene).contains(&"Open Media"));
    sam.press("Open Media");
    sam.until("what is in it", |scene| words(scene).contains(&"Open Recordings"));
    // Files aren't offered, only folders.
    assert!(!words(&sam.scene).iter().any(|said| said.contains("notes.txt")));
    sam.press("Open Recordings");
    sam.until("the folder, listed", |scene| {
        scene.nodes.iter().any(|node| {
            node.action.is_some()
                && node.access.as_ref().is_some_and(|access| access.label == "Use /srv/media/recordings")
        })
    });
    sam.press("Use /srv/media/recordings");
    sam.waits_for("kept", |sam| sam.server().setting("", "recordings").is_some());
    assert_eq!(sam.server().setting("", "recordings"), Some(serde_json::json!("/srv/media/recordings")));
    assert!(words(&sam.scene).contains(&"Keep recordings in: /srv/media/recordings"));
    // The server refuses the folder browser to someone who isn't an administrator, too.
    let server = sam.server().url();
    let (_, signed) = call(
        &server,
        "POST",
        "/api/v2/sessions",
        None,
        Some(serde_json::json!({"name": ADULT, "password": PASSWORD, "device": "a test"})),
    );
    let token = serde_json::from_str::<serde_json::Value>(&signed).unwrap()["token"].as_str().unwrap().to_owned();
    assert_eq!(call(&server, "GET", "/api/v2/fs?path=", Some(&token), None).0, 403);
}

#[test]
fn a_secret_is_only_said_to_be_set_and_only_sent_when_a_new_one_is_typed() {
    mock_only!();
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    opens_settings(&mut sam);
    assert!(words(&sam.scene).contains(&"Guide key: Not set"));
    sam.type_in("Guide key", "made-up-secret");
    assert!(!words(&sam.scene).iter().any(|said| said.contains("made-up-secret")));
    sam.look();
    sam.press("Guide key");
    sam.waits_for("kept", |sam| sam.server().setting("", "apiKey").is_some());
    sam.until("set", |scene| words(scene).contains(&"Guide key: Set"));
    // Typing nothing and pressing Return sends nothing more.
    let before = sam.server().sent().len();
    sam.press("Guide key");
    assert_eq!(sam.server().sent().len(), before);
    assert!(!words(&sam.scene).iter().any(|said| said.contains("made-up-secret")));
}

#[test]
fn a_device_setting_is_kept_in_the_app_folder_and_never_sent() {
    mock_only!();
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    opens_settings(&mut sam);
    assert!(words(&sam.scene).contains(&"Rows on this screen: 6"));
    sam.press("Rows on this screen up");
    assert!(words(&sam.scene).contains(&"Rows on this screen: 7"));
    sam.press("Change This screen's tint");
    sam.press("Pink, #d81b60");
    sam.press("Use this color");
    assert!(words(&sam.scene).contains(&"This screen's tint: #d81b60"));

    let file = sam.folder.join("device.json");
    let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let guide = serde_json::json!({"rows": 7, "screenTint": "#d81b60"});
    assert_eq!(kept, serde_json::json!({"guide": guide, "witty-client": {"languageAsked": true}}));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o077, 0, "others can read it");
    }
    // Nothing of it went to the server, in an address or in a body, and the server has no value for it.
    let everything = format!("{:?} {:?} {:?}", sam.server().seen(), sam.server().sent(), sam.server().bodies());
    // Home asks for any title with "browse", which has "rows" in it.
    let everything = everything.replace("/api/v2/browse?", "");
    for word in ["screenTint", "d81b60", "rows", "\"rows\""] {
        assert!(!everything.contains(word), "{word} reached the server: {everything}");
    }
    assert_eq!(sam.server().setting(NAME, "rows"), None);
    assert_eq!(sam.server().setting(NAME, "screenTint"), None);

    // It is still there after the app is closed and opened again, and the server isn't asked for it.
    sam.restart();
    opens_settings(&mut sam);
    assert!(words(&sam.scene).contains(&"Rows on this screen: 7"));
    assert!(words(&sam.scene).contains(&"This screen's tint: #d81b60"));
}

#[test]
fn the_folder_picker_says_what_the_server_says_when_it_cannot_list_a_folder_and_when_a_list_is_cut_off() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    opens_settings(&mut sam);
    sam.press("Choose Keep recordings in");
    sam.until("the places", |scene| words(scene).contains(&"Open Media"));
    // Places are the starting list, in the server's order.
    let places: Vec<_> = words(&sam.scene).into_iter().filter(|said| said.starts_with("Open ")).collect();
    assert_eq!(places, ["Open Media", "Open Home", "Open Disk"]);
    assert!(!words(&sam.scene).contains(&"Up one folder"));
    sam.press("Open Media");
    sam.until("what is in it", |scene| words(scene).contains(&"Open Locked"));
    // Folders first, by name, and no files.
    let folders: Vec<_> = words(&sam.scene).into_iter().filter(|said| said.starts_with("Open ")).collect();
    assert_eq!(folders, ["Open Home movies", "Open Gone", "Open Huge", "Open Locked", "Open Recordings"]);

    sam.press("Open Locked");
    sam.until("the server's words", |scene| words(scene).contains(&"The server isn't allowed to open this folder."));
    // Back up from where nothing could be listed.
    sam.press("Cancel");
    sam.press("Choose Keep recordings in");
    sam.until("the places", |scene| words(scene).contains(&"Open Media"));
    sam.press("Open Media");
    sam.until("what is in it", |scene| words(scene).contains(&"Open Gone"));
    sam.press("Open Gone");
    sam.until("the server's words", |scene| words(scene).contains(&"That folder can't be found."));
    sam.press("Up one folder");
    sam.until("the folder above", |scene| {
        let said = words(scene);
        said.contains(&"Looking in /srv/media")
            && said.contains(&"Open Huge")
            && !said.iter().any(|word| word.starts_with("Loading"))
    });
    sam.press("Open Huge");
    sam.until("a cut off list", |scene| {
        words(scene).contains(&"This folder has more than the list holds, so some of it isn't shown.")
    });

    // The server says what is wrong with a path that isn't a whole path or isn't a folder.
    let server = sam.server().url();
    let (_, signed) = call(
        &server,
        "POST",
        "/api/v2/sessions",
        None,
        Some(serde_json::json!({"name": NAME, "password": PASSWORD, "device": "a test"})),
    );
    let token = serde_json::from_str::<serde_json::Value>(&signed).unwrap()["token"].as_str().unwrap().to_owned();
    for (path, status) in [("media", 400), ("/srv/media/notes.txt", 400), ("/nowhere", 404), ("/srv/media/locked", 403)]
    {
        assert_eq!(call(&server, "GET", &format!("/api/v2/fs?path={path}"), Some(&token), None).0, status, "{path}");
    }
}

#[test]
fn music_shows_the_visualizer_and_nothing_ticks_after_it_stops() {
    // A real server shows the visualizer once it serves module views (core's RS5f); until then this needs the made-up one.
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    let visualizer = |scene: &Scene| scene.nodes.iter().any(|node| matches!(node.paint, Paint::View { .. }));

    // A made-up song: no picture in it, so the visualizer is behind the controls. Its files come from the server.
    sam.app.act(
        Action::Play { item: "song-1".into(), resume: false, queue: Vec::new(), start: None },
        &mut Ask::default(),
    );
    sam.until("the note about flashing", |scene| words(scene).contains(&"Before you turn this on"));
    sam.waits_for("the module's files", |sam| sam.saw("GET /api/v2/modules/wittyvisualizer/files/effects.json"));
    assert!(visualizer(&sam.scene));

    // Once the note is read there is still nothing to draw until the flash guard has proved itself on the window's
    // graphics card, and with none there is no picture at all: a card says why.
    sam.press("Show it");
    sam.app.views(None, &mut witty_paint::Views::default());
    sam.app.wake(&mut Ask::default());
    sam.until("why it can't be shown", |scene| words(scene).contains(&"The visualizer can't be shown here"));
    sam.press("Close");
    sam.until("the player without it", |scene| !visualizer(scene));

    // Back leaves the player for the page, and the music goes on in the bar over it: there the show isn't drawn.
    assert!(sam.app.event(Event::Back, &mut Ask::default()));
    sam.until("Home again", home);
    let bar = |scene: &Scene| words(scene).iter().any(|words| words.starts_with("Open Now playing"));
    sam.until("the bar", bar);
    assert!(!visualizer(&sam.scene));
    // And when it is stopped, which a narrow window has under More, nothing is left running.
    sam.app.act(Action::App("bar/more"), &mut Ask::default());
    sam.look();
    sam.press("Stop and close the player");
    sam.until("no bar", |scene| home(scene) && !bar(scene));
    sam.app.wake(&mut Ask::default());
    sam.goes_quiet("something still ticks after the music stopped");
    assert!(!visualizer(&sam.scene));
}

// The journeys that run against both servers: the made-up one and a real one (`WITTY_SERVER`).

#[test]
fn each_account_signs_in_and_sees_its_home() {
    for name in [NAME, ADULT] {
        let mut person = Person::new();
        person.signs_in_as(name);
        person.until("Home", home);
        assert!(!asks_to_sign_in(&person.scene), "{name}");
        assert!(person.kept(), "{name}: the sign-in is kept");
        // Only the administrator is offered arranging a page for everyone.
        customising(&mut person);
        assert_eq!(words(&person.scene).contains(&"For everyone"), name == NAME, "{name}");
    }
}

#[test]
fn a_wrong_password_says_so_and_keeps_nothing() {
    let mut sam = Person::new();
    let address = sam.address();
    sam.type_in("Server address", &address);
    sam.type_in("Name", real().map_or(NAME, |real| real.account(NAME).0));
    sam.type_in("Password", "not-the-password");
    let before = words(&sam.scene).len();
    sam.press("Sign in");
    // A problem is said, in the server's words, and the form is there to try again.
    sam.until("what's wrong", |scene| words(scene).len() > before && asks_to_sign_in(scene));
    assert!(!home(&sam.scene));
    assert!(!sam.kept());
}

#[test]
fn a_password_without_a_name_is_not_sent() {
    mock_only!();
    let mut sam = Person::new();
    let address = sam.address();
    sam.type_in("Server address", &address);
    sam.type_in("Password", "made-up");
    sam.press("Sign in");
    assert!(words(&sam.scene).iter().any(|words| words.starts_with("Type the name")), "{:?}", words(&sam.scene));
    assert!(!sam.saw("POST /api/v2/sessions"));
}

#[test]
fn a_menu_entry_opens_its_page_and_back_comes_to_home_as_it_was_left() {
    let Some(mut sam) = Person::framed_as_served(DESKTOP, "classic") else { return };
    let (home_id, offset) = (sam.scene.id, scrolled(&sam.scene));
    // The entries of the menu, but the one it is on.
    let entries: Vec<String> = sam
        .scene
        .nodes
        .iter()
        .filter(|node| {
            node.focus
                .as_ref()
                .is_some_and(|focus| focus.group.as_deref().is_some_and(|group| group.starts_with("frame.nav")))
        })
        .filter_map(|node| node.access.as_ref().filter(|access| !access.selected).map(|access| access.label.clone()))
        .collect();
    let mut opened = None;
    for label in entries {
        sam.press(&label);
        let end = Instant::now() + Duration::from_secs(3);
        while sam.scene.id == home_id && Instant::now() < end {
            let _ = sam.woken.recv_timeout(Duration::from_millis(50));
            sam.app.wake(&mut Ask::default());
            sam.look();
        }
        if sam.scene.id != home_id {
            opened = Some(label);
            break;
        }
    }
    let Some(label) = opened else {
        eprintln!("skipped: no entry of the menu opens a page this app has");
        return;
    };
    // The page is in its place, and Home is where it was left.
    sam.settles();
    assert!(has_frame(&sam.scene), "{label}: the frame goes on: {:?}", words(&sam.scene));
    sam.back();
    sam.until("Home", |scene| scene.id == home_id);
    assert_eq!(scrolled(&sam.scene), offset);
}

#[test]
fn focus_walks_between_the_page_and_the_menu_for_every_shape_of_window() {
    for (name, view) in [("desktop", DESKTOP), ("phone", VIEW), ("television", TV)] {
        let Some(sam) = Person::framed_as_served(view, "lumen") else { return };
        let start = sam.at();
        assert!(!sam.in_frame(start), "{name}: focus starts in the page");
        // From the page, the keys come to the menu; from the menu, back to the page.
        let from_page = sam.reachable_from(start);
        let menu: Vec<NodeId> = from_page.iter().copied().filter(|id| sam.in_frame(*id)).collect();
        assert!(!menu.is_empty(), "{name}: the keys never reach the menu");
        let from_menu = sam.reachable_from(menu[0]);
        assert!(from_menu.iter().any(|id| !sam.in_frame(*id)), "{name}: the keys never leave the menu");
    }
}

#[test]
fn a_page_is_arranged_for_me_kept_and_put_back() {
    let mut sam = Person::new();
    sam.signs_in();
    customising(&mut sam);
    let first = sections(&sam.scene);
    let Some(top) = drawn_section(&first) else {
        eprintln!("skipped: the page has no section with anything in it to arrange");
        return;
    };
    sam.press(&format!("Hide {top}"));
    assert!(hidden(&sam.scene, &top), "{:?}", sections(&sam.scene));
    // Nothing is kept until Done.
    sam.press("Done");
    back_on_the_page(&mut sam);
    sam.until("the section gone", |scene| !words(scene).contains(&top.as_str()));

    // Customising it again starts from there, and Reset puts it back.
    customising(&mut sam);
    assert!(hidden(&sam.scene, &top));
    sam.press("Reset");
    back_on_the_page(&mut sam);
    sam.until("the first arrangement", |scene| words(scene).contains(&top.as_str()));
    customising(&mut sam);
    assert_eq!(sections(&sam.scene), first);
}

#[path = "journey/connect_journeys.rs"]
mod connect_journeys;
#[path = "journey/settings_journeys.rs"]
mod settings_journeys;

#[path = "journey/credits_journeys.rs"]
mod credits_journeys;

// Who's watching, and signing in with a tap.

const WHO: &str = "Who's watching?";

/// How a profile is called on a real server, or on the made-up one.
fn called(name: &str) -> String {
    real().map_or(name, |real| real.account(name).0).to_owned()
}

impl Person {
    /// Gives only the address, and waits for the profiles to be listed. `false` when this server lists none here.
    fn asks_who(&mut self) -> bool {
        let address = self.address();
        self.at_the_form();
        self.type_in("Server address", &address);
        self.press("Sign in");
        self.until("the profiles, or a word about them", |scene| {
            words(scene).contains(&WHO) || words(scene).contains(&"Type a name and password to sign in.")
        });
        words(&self.scene).contains(&WHO)
    }

    /// Picks a profile of the list.
    fn picks(&mut self, name: &str) {
        let name = called(name);
        self.press(&name);
    }

    /// Waits for the frame's menu, which comes after the page. `false` when this server draws none.
    fn waits_for_the_menu(&mut self) -> bool {
        let end = Instant::now() + Duration::from_secs(8);
        while !has_frame(&self.scene) && Instant::now() < end {
            let _ = self.woken.recv_timeout(Duration::from_millis(50));
            self.app.wake(&mut Ask::default());
            self.look();
        }
        has_frame(&self.scene) && {
            self.settles();
            true
        }
    }

    /// A device that has used a server before starts at the list of servers: the form is one press away.
    fn at_the_form(&mut self) {
        // The start page, whatever it says at its head.
        if self.scene.title == "Servers" {
            self.app.show_sign_in_form();
            self.look();
        }
    }

    /// The sign-ins kept, each in the folder of its own server.
    fn kept_files(&self) -> Vec<PathBuf> {
        let Ok(servers) = std::fs::read_dir(self.folder.join("servers")) else { return Vec::new() };
        servers
            .filter_map(Result::ok)
            .map(|server| server.path().join("sign-in.json"))
            .filter(|file| file.exists())
            .collect()
    }

    /// Whether a sign-in is kept.
    fn kept(&self) -> bool {
        !self.kept_files().is_empty()
    }

    fn kept_name(&self) -> String {
        let kept = self.kept_files().first().map(std::fs::read_to_string).and_then(Result::ok).unwrap_or_default();
        serde_json::from_str::<serde_json::Value>(&kept)
            .ok()
            .and_then(|kept| kept["name"].as_str().map(str::to_owned))
            .unwrap_or_default()
    }
}

#[test]
fn a_profile_with_no_password_signs_in_with_a_tap_and_stays_signed_in() {
    let mut kit = Person::new();
    kit.signs_in_as(KIDS);
    kit.until("Home", home);
    assert_eq!(kit.kept_name(), called(KIDS));
    kit.restart();
    kit.until("Home without typing", home);
}

#[test]
fn a_profile_with_a_password_is_not_signed_in_with_a_tap() {
    let mut sam = Person::new();
    let address = sam.address();
    sam.type_in("Server address", &address);
    sam.type_in("Name", &called(ADULT));
    sam.press("Sign in");
    sam.until("what's wrong", |scene| asks_to_sign_in(scene) && words(scene).len() > 6);
    assert!(!home(&sam.scene));
    assert!(!sam.kept());
}

#[test]
fn whos_watching_lists_the_profiles_and_a_tap_or_a_password_signs_in() {
    let mut sam = Person::new();
    if !sam.asks_who() {
        eprintln!("skipped: this server lists no profiles here");
        return;
    }
    // Each profile is a tile a screen reader names, and a profile with no password says so.
    assert!(words(&sam.scene).iter().any(|said| said.starts_with(&called(KIDS)) && said.contains("no password")));
    assert!(words(&sam.scene).contains(&"Use another account") && words(&sam.scene).contains(&"Use a code instead"));
    sam.picks(KIDS);
    sam.until("Home", home);
    assert_eq!(sam.kept_name(), called(KIDS));
    sam.app.sign_out();

    // One with a password asks for it, and goes back to the list from there.
    sam.restart();
    assert!(sam.asks_who());
    sam.picks(ADULT);
    sam.until("the password", |scene| words(scene).contains(&"Type the password to sign in"));
    sam.back();
    sam.until("the list", |scene| words(scene).contains(&WHO));
    sam.picks(ADULT);
    sam.until("the password", |scene| words(scene).contains(&"Type the password to sign in"));
    sam.type_in("Password", "not-the-password");
    sam.press("Continue");
    sam.until("what's wrong", |scene| words(scene).len() > 5 && words(scene).contains(&"Continue") && !words(scene).contains(&WHO) && !home(scene));
    assert!(words(&sam.scene).contains(&"Type the password to sign in"), "asked again: {:?}", words(&sam.scene));
    let right = real().map_or(PASSWORD, |real| real.account(ADULT).1).to_owned();
    sam.type_in("Password", &right);
    sam.press("Continue");
    sam.until("Home", home);
    assert_eq!(sam.kept_name(), called(ADULT));
}

#[test]
fn using_another_account_goes_to_the_name_and_password_form() {
    let mut sam = Person::new();
    if !sam.asks_who() {
        eprintln!("skipped: this server lists no profiles here");
        return;
    }
    sam.press("Use another account");
    assert!(asks_to_sign_in(&sam.scene));
    assert!(sam.scene.nodes.iter().any(|node| node.access.as_ref().is_some_and(|a| a.label == "Name")));
}

#[test]
fn the_profile_button_of_the_frame_moves_this_device_to_another_profile() {
    let Some(mut sam) = Person::framed_as_served(DESKTOP, "classic") else { return };
    // Who is it that signed in? Not the kids profile.
    sam.app.sign_out();
    sam.restart();
    sam.signs_in_as(ADULT);
    sam.until("Home", home);
    sam.waits_for_the_menu();
    if !sam.scene.nodes.iter().any(|node| node.access.as_ref().is_some_and(|a| a.label.starts_with("Profiles"))) {
        eprintln!("skipped: the server's menu has no profile button");
        return;
    }
    sam.press("Profiles");
    sam.until("the profiles", |scene| {
        words(scene).contains(&WHO) || words(scene).iter().any(|s| s.contains("other profiles"))
    });
    if !words(&sam.scene).contains(&WHO) {
        eprintln!("skipped: this server offers no other profiles here");
        return;
    }
    // Signed in already, there's moving to another and nothing else.
    assert!(!words(&sam.scene).contains(&"Use another account"));
    sam.picks(KIDS);
    sam.until("Home as the other profile", |scene| !words(scene).contains(&WHO) && home(scene));
    assert_eq!(sam.kept_name(), called(KIDS));
    // Cancel goes back to where it was left, from the list. The profile that's signed in is marked, and using its tile
    // is no move at all.
    sam.waits_for_the_menu();
    sam.press("Profiles");
    sam.until("the profiles", |scene| words(scene).contains(&WHO));
    assert!(drawn(&sam.scene, "Watching now"), "{:?}", words(&sam.scene));
    assert!(words(&sam.scene).iter().any(|said| said.starts_with(&format!("{}, watching now", called(KIDS)))));
    sam.press(&format!("{}, watching now", called(KIDS)));
    sam.until("the page again", |scene| !words(scene).contains(&WHO) && home(scene));
    sam.press("Profiles");
    sam.until("the profiles", |scene| words(scene).contains(&WHO));
    sam.press("Cancel");
    sam.until("the page again", |scene| !words(scene).contains(&WHO) && home(scene));
    assert_eq!(sam.kept_name(), called(KIDS));
}

#[test]
fn leaving_a_profile_that_takes_the_parents_pin_asks_for_it_and_a_wrong_one_asks_again() {
    mock_only!();
    let mut kit = Person::framed(DESKTOP, "classic");
    kit.app.sign_out();
    kit.restart();
    kit.server().kids_pin(true);
    kit.signs_in_as(KIDS);
    kit.until("Home", home);
    assert!(kit.waits_for_the_menu(), "the made-up menu is drawn");
    kit.press("Profiles");
    kit.until("the profiles", |scene| words(scene).contains(&WHO));
    kit.picks(GUEST);
    kit.until("the PIN", |scene| words(scene).contains(&"Leaving this profile takes a parent's PIN"));
    kit.type_in("Parents' PIN", "0000");
    kit.press("Continue");
    kit.until("it's wrong", |scene| words(scene).contains(&"That PIN isn't right."));
    kit.type_in("Parents' PIN", PIN);
    kit.press("Continue");
    kit.until("Home as the guest", |scene| !words(scene).contains(&WHO) && home(scene));
    assert_eq!(kit.kept_name(), GUEST);
    // Going to a profile with a password of its own needs no PIN: the password proves it.
    assert!(kit.asked("POST /api/v2/sessions/switch") >= 2);
}

/// Signs in as an account and opens the profiles from the frame's button.
fn opens_the_profiles(name: &str) -> Person {
    let mut person = Person::framed(DESKTOP, "classic");
    person.app.sign_out();
    person.restart();
    person.server().kids_pin(name == KIDS);
    person.signs_in_as(name);
    person.until("Home", home);
    assert!(person.waits_for_the_menu(), "the made-up menu is drawn");
    person.press("Profiles");
    person.until("the profiles", |scene| words(scene).contains(&WHO));
    person
}

#[test]
fn a_profile_kept_on_its_device_offers_switching_and_no_signing_out() {
    mock_only!();
    let mut kit = opens_the_profiles(KIDS);
    assert!(kit.saw("GET /api/v2/me/limits"), "asked up front, not when a switch failed");
    assert!(!words(&kit.scene).contains(&"Sign out"), "{:?}", words(&kit.scene));
    // Switching is what it offers, with the parents' PIN; a wrong one asks again.
    kit.picks(GUEST);
    kit.until("the PIN", |scene| words(scene).contains(&"Leaving this profile takes a parent's PIN"));
    kit.type_in("Parents' PIN", "0000");
    kit.press("Continue");
    kit.until("it's wrong", |scene| words(scene).contains(&"That PIN isn't right."));
    assert!(kit.kept(), "still signed in as the kids profile");
    // Only the sign-out that set the test up.
    assert_eq!(kit.asked("DELETE /api/v2/sessions/current"), 1);
}

#[test]
fn a_profile_that_is_not_kept_on_its_device_can_sign_out_from_the_profiles() {
    mock_only!();
    let mut sam = opens_the_profiles(NAME);
    let before = sam.asked("DELETE /api/v2/sessions/current");
    sam.press("Sign out");
    sam.until("the sign-in screen", asks_to_sign_in);
    assert!(!sam.kept());
    assert_eq!(sam.asked("DELETE /api/v2/sessions/current"), before + 1);
}

#[test]
fn the_server_refusing_a_sign_out_that_the_limits_allowed_is_told_as_switching() {
    mock_only!();
    let mut kit = Person::framed(DESKTOP, "classic");
    kit.app.sign_out();
    kit.restart();
    kit.server().kids_pin(true);
    // The limits are out of date: they don't say the profile is kept on its device.
    kit.server().limits_stale(true);
    kit.signs_in_as(KIDS);
    kit.until("Home", home);
    assert!(kit.waits_for_the_menu());
    kit.press("Profiles");
    kit.until("the profiles", |scene| words(scene).contains(&WHO));
    kit.press("Sign out");
    kit.until("the word on it", |scene| {
        words(scene).iter().any(|said| said.starts_with("Leaving this profile takes the parents' PIN"))
    });
    assert!(!words(&kit.scene).contains(&"Sign out"), "not offered again");
    assert!(kit.kept(), "still signed in");
}

#[test]
fn a_server_that_lists_no_profiles_says_to_type_a_name() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().profiles(false);
    assert!(!sam.asks_who());
    assert!(asks_to_sign_in(&sam.scene));
}

#[test]
fn every_profile_tile_can_be_reached_with_the_keys_and_is_named() {
    let mut sam = Person::new();
    if !sam.asks_who() {
        eprintln!("skipped: this server lists no profiles here");
        return;
    }
    let tiles: Vec<_> = sam
        .scene
        .nodes
        .iter()
        .filter(|node| node.action.is_some() && node.id != NodeId::of("cancel"))
        .map(|node| (node.id, node.focus.is_some(), node.access.as_ref().map(|a| a.label.clone())))
        .collect();
    assert!(tiles.len() >= 3, "{tiles:?}");
    // The shell's own order moves between the app's own screens' stops.
    let mut reached = std::collections::HashSet::new();
    let mut todo: Vec<NodeId> = sam.scene.default_focus.into_iter().collect();
    while let Some(id) = todo.pop() {
        if reached.insert(id) {
            for direction in [Direction::Up, Direction::Down, Direction::Left, Direction::Right] {
                todo.extend(witty_scene::step(&sam.scene, Some(id), direction));
            }
        }
    }
    for (id, focusable, label) in tiles {
        assert!(
            focusable && label.is_some_and(|label| !label.is_empty()),
            "{id:?} can't be used with keys or a screen reader"
        );
        assert!(reached.contains(&id), "keys never reach {id:?}");
    }
}

#[test]
fn the_profile_this_device_last_used_has_focus_first_and_a_password_has_a_padlock() {
    let mut sam = Person::new();
    if !sam.asks_who() {
        eprintln!("skipped: this server lists no profiles here");
        return;
    }
    // Without a last one, focus starts on the first. Someone with a password shows a padlock and says so.
    let locked: Vec<String> = sam
        .scene
        .nodes
        .iter()
        .filter_map(|node| match node.action {
            Some(Action::App(name)) if name.starts_with("profile/") => Some(name.to_owned()),
            _ => None,
        })
        .filter(|key| {
            let tile = sam.scene.node(NodeId::of(key)).unwrap();
            tile.access.as_ref().is_some_and(|a| a.label.ends_with("asks for a password"))
        })
        .collect();
    assert!(!locked.is_empty());
    for key in &locked {
        assert!(sam.scene.node(NodeId::of(&format!("{key}/lock/body"))).is_some(), "{key} has no padlock");
    }
    sam.picks(KIDS);
    sam.until("Home", home);
    sam.app.sign_out();
    sam.restart();
    assert!(sam.asks_who());
    let at = sam.scene.default_focus.and_then(|id| sam.scene.node(id)).and_then(|node| node.access.clone());
    assert!(at.is_some_and(|at| at.label.starts_with(&called(KIDS))), "focus starts on the last profile");
}

fn field_value(person: &Person, label: &str) -> String {
    person
        .scene
        .nodes
        .iter()
        .find_map(|node| {
            node.access.as_ref().filter(|a| a.role == Role::TextField && a.label == label).map(|a| a.value.clone())
        })
        .flatten()
        .unwrap_or_default()
}

/// Uses the thing a scene has under this name, as a tap on it would.
fn use_key(person: &mut Person, key: &str) {
    let node =
        person.scene.node(NodeId::of(key)).unwrap_or_else(|| panic!("no {key} among {:?}", words(&person.scene)));
    let action = node.action.clone().unwrap_or_else(|| panic!("{key} does nothing"));
    person.app.act(action, &mut Ask::default());
    person.look();
}

#[test]
fn change_server_opens_the_list_and_an_address_can_be_typed_there() {
    let mut sam = Person::new();
    sam.signs_in_as(KIDS);
    sam.until("Home", home);
    sam.app.sign_out();
    sam.look();
    // The way back from the form is the start page, with the servers used before.
    assert!(asks_to_sign_in(&sam.scene));
    sam.press("Back");
    assert!(words(&sam.scene).contains(&"Find your server"), "{:?}", words(&sam.scene));
    assert!(words(&sam.scene).contains(&"Used before"));
    // Nothing is before it: Back leaves the app.
    assert!(!sam.app.event(Event::Back, &mut Ask::default()));
    sam.at_the_form();
    assert_eq!(field_value(&sam, "Server address"), "");

    // From the profiles, too.
    sam.restart();
    if !sam.asks_who() {
        eprintln!("skipped: this server lists no profiles here");
        return;
    }
    sam.press("Change server");
    assert!(words(&sam.scene).contains(&"Find your server"));
}

#[test]
fn a_server_used_before_is_listed_and_chosen_again() {
    let mut sam = Person::new();
    sam.signs_in_as(KIDS);
    sam.until("Home", home);
    sam.app.sign_out();
    // The next start is at the list, with the server in it, and its sign-in apart in a folder of its own.
    sam.restart();
    assert!(words(&sam.scene).contains(&"Find your server"), "{:?}", words(&sam.scene));
    let card = sam.scene.node(NodeId::of("server/0")).and_then(|node| node.access.clone());
    assert!(card.is_some_and(|card| card.label.ends_with("Last used today")), "{:?}", words(&sam.scene));
    use_key(&mut sam, "server/0");
    // No sign-in was kept, so it's who's watching, on that server.
    sam.until("the profiles, or a word about them", |scene| {
        words(scene).contains(&WHO) || words(scene).contains(&"Type a name and password to sign in.")
    });
    if words(&sam.scene).contains(&WHO) {
        sam.picks(KIDS);
        sam.until("Home", home);
    }
}

#[test]
fn removing_a_server_forgets_what_was_kept_for_it() {
    let mut sam = Person::new();
    sam.signs_in_as(KIDS);
    sam.until("Home", home);
    assert_eq!(sam.kept_files().len(), 1, "one server, one folder");
    sam.app.sign_out();
    sam.restart();
    assert!(words(&sam.scene).contains(&"Find your server"));
    sam.press("More for Test server");
    sam.press("Remove");
    // It asks first.
    sam.press("Remove");
    assert!(!words(&sam.scene).contains(&"Used before"), "{:?}", words(&sam.scene));
    // What was kept goes when the way back has closed; a start of the app that comes first settles it.
    sam.restart();
    assert!(!sam.folder.join("servers").read_dir().is_ok_and(|mut left| left.next().is_some()));
    // Nothing is left but the start page, with typing an address on it.
    assert!(words(&sam.scene).contains(&"Welcome") && words(&sam.scene).contains(&"Add a server"));
}

#[test]
fn saved_servers_can_go_below_the_found_ones_and_that_is_kept_on_the_device() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in_as(KIDS);
    sam.until("Home", home);
    sam.app.sign_out();
    sam.restart();
    sam.look();
    sam.press("Show those on your network first");
    assert!(words(&sam.scene).contains(&"Show those used before first"));
    let kept = std::fs::read_to_string(sam.folder.join("device.json")).unwrap();
    assert!(kept.contains("saved-first"), "{kept}");
    sam.restart();
    assert!(words(&sam.scene).contains(&"Show those used before first"));
}

/// Answers the question for servers the way a server on the network does, with one made-up server. Where it listens
/// stands in for the network's own group, so no test touches the real network. Returns where it listens and how many
/// questions it has had.
#[cfg(not(target_vendor = "apple"))]
fn announcer(url: String, name: &'static str) -> (std::net::SocketAddr, std::sync::Arc<AtomicU32>) {
    use std::net::UdpSocket;
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let at = socket.local_addr().unwrap();
    let port: u16 = url.rsplit(':').next().unwrap().parse().unwrap();
    let text = [format!("id={}", "ab".repeat(16)), format!("name={name}"), "tls=0".to_owned()];
    let asked = std::sync::Arc::new(AtomicU32::new(0));
    let count = asked.clone();
    std::thread::spawn(move || {
        let mut packet = [0_u8; 1500];
        socket.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
        while let Ok((length, from)) = socket.recv_from(&mut packet) {
            // A question from the app, not an empty one that wakes it.
            if length > 12 {
                count.fetch_add(1, Ordering::Relaxed);
                let text: Vec<&str> = text.iter().map(String::as_str).collect();
                let answer = witty_client::announcement(
                    &format!("{name} (abab)"),
                    &text,
                    port,
                    "wms-abababab.local",
                    [127, 0, 0, 1],
                );
                let _ = socket.send_to(&answer, from);
            }
        }
    });
    (at, asked)
}

// Apple systems find servers through the system's own DNS-SD, which a test can't stand in for.
#[cfg(not(target_vendor = "apple"))]
#[test]
fn a_server_announced_on_the_network_is_found_listed_and_chosen() {
    mock_only!();
    let mut sam = Person::new();
    let (group, asked) = announcer(sam.server().url(), "Den");
    sam.app.find_servers_at(group, witty_client::FindRules { loopback: true, quiet: false });
    // Nothing asks the network until the list of servers is open.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(asked.load(Ordering::Relaxed), 0);
    // The start page is where a new start comes to.
    sam.restart();
    sam.app.find_servers_at(group, witty_client::FindRules { loopback: true, quiet: false });
    sam.until("the server that announced itself", |scene| scene.node(NodeId::of("found/0")).is_some());
    assert!(
        sam.scene
            .node(NodeId::of("found/0"))
            .and_then(|node| node.access.clone())
            .is_some_and(|a| a.label.starts_with("Den"))
    );
    assert!(asked.load(Ordering::Relaxed) >= 1);
    // Leaving the list stops the asking.
    sam.at_the_form();
    std::thread::sleep(Duration::from_millis(200));
    let then = asked.load(Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(asked.load(Ordering::Relaxed), then);
    // And choosing it signs in there: it's who's watching.
    // The start page is where a new start comes to.
    sam.restart();
    sam.app.find_servers_at(group, witty_client::FindRules { loopback: true, quiet: false });
    sam.until("the server again", |scene| scene.node(NodeId::of("found/0")).is_some());
    use_key(&mut sam, "found/0");
    sam.until("the profiles", |scene| words(scene).contains(&WHO));
    // Which server it is stands over them, in its own colours and with the fingerprint to compare.
    assert!(sam.scene.node(NodeId::of("server/name/run/0")).is_some());
    assert!(sam.scene.node(NodeId::of("server/print")).is_some());
    sam.picks(KIDS);
    sam.until("Home", home);
    // It is now one used before.
    sam.app.sign_out();
    sam.restart();
    assert!(sam.scene.node(NodeId::of("server/0")).is_some());
}

// A button's command goes to the server, which knows every op: the app has no table of them.

/// Presses a command as a page's button would, in a section of the page, and says what the server was sent.
fn command(sam: &mut Person, op: &str, (item, section): (&str, &str), (params, confirm): (&str, &str)) {
    let action = Action::Command {
        op: op.into(),
        item: item.into(),
        section: section.into(),
        params: params.into(),
        confirm: confirm.into(),
    };
    sam.app.act(action, &mut Ask::default());
    sam.look();
}

fn sent_to(sam: &Person, op: &str) -> Vec<serde_json::Value> {
    let start = format!("POST /api/v2/commands/{} ", op.replace(':', "%3A"));
    sam.server()
        .sent()
        .iter()
        .filter_map(|sent| sent.strip_prefix(&start))
        .map(|body| serde_json::from_str(body).unwrap())
        .collect()
}

#[test]
fn a_command_that_answers_nothing_is_sent_with_where_it_was_pressed_and_changes_nothing() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.until("Home", home);
    command(&mut sam, "quiet", ("104", "featured"), (r#"{"shuffle":true}"#, ""));
    sam.waits_for("the command", |sam| !sent_to(sam, "quiet").is_empty());
    let sent = &sent_to(&sam, "quiet")[0];
    assert_eq!(
        (&sent["screen"], &sent["section"], &sent["item"], &sent["params"]["shuffle"]),
        (&"home".into(), &"featured".into(), &"104".into(), &true.into())
    );
    sam.waits_for("the answer", |sam| sam.saw("POST /api/v2/commands/quiet"));
    sam.look();
    assert!(home(&sam.scene) && !words(&sam.scene).iter().any(|said| said.contains("can't")));
}

#[test]
fn an_answer_that_refreshes_asks_for_the_page_again_and_says_its_words() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.until("Home", home);
    let before = sam.asked("POST /api/v2/screens");
    command(&mut sam, "refresh", ("", ""), ("", ""));
    sam.until("what it said", |scene| words(scene).contains(&"Done."));
    sam.waits_for("the page asked for again", |sam| sam.asked("POST /api/v2/screens") > before);
    sam.until("Home again", home);
}

#[test]
fn field_errors_name_the_control_and_stop_everything_else_whether_they_come_as_an_answer_or_a_422() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.until("Home", home);
    for op in ["fields", "refuse"] {
        command(&mut sam, op, ("", ""), ("", ""));
        sam.until("the control's words", |scene| words(scene).contains(&"name: Give it a name."));
        sam.press("Back");
        sam.until("Home", home);
    }
}

#[test]
fn a_module_command_goes_by_its_own_name_and_a_server_that_cannot_yet_or_does_not_know_it_says_so() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.until("Home", home);
    command(&mut sam, "guide:greet", ("", ""), ("", ""));
    sam.until("the module's words", |scene| words(scene).contains(&"Hello from the guide module."));
    assert_eq!(sent_to(&sam, "guide:greet").len(), 1);
    for (op, said) in [
        ("later", "This server can't run that yet. It may need an update."),
        ("nothing-like-it", "This server doesn't know that command."),
    ] {
        command(&mut sam, op, ("", ""), ("", ""));
        sam.until("why", |scene| words(scene).contains(&said));
        sam.press("Back");
        sam.until("Home", home);
    }
}

#[test]
fn a_command_that_asks_first_sends_nothing_until_yes_and_says_that_it_was_asked() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.until("Home", home);
    command(&mut sam, "ask", ("", ""), ("", "Really do it?"));
    sam.until("the question", |scene| words(scene).contains(&"Really do it?"));
    sam.press("No");
    sam.until("Home", home);
    assert!(sent_to(&sam, "ask").is_empty());
    command(&mut sam, "ask", ("", ""), ("", "Really do it?"));
    sam.until("the question", |scene| words(scene).contains(&"Really do it?"));
    sam.press("Yes");
    sam.until("what it said", |scene| words(scene).contains(&"Asked and done."));
    assert_eq!(sent_to(&sam, "ask")[0]["params"]["confirm"], true);
}

#[test]
fn a_command_the_person_may_not_run_says_what_the_server_said() {
    mock_only!();
    let mut kim = Person::new();
    kim.signs_in_as(ADULT);
    kim.until("Home", home);
    command(&mut kim, "admin", ("", ""), ("", ""));
    kim.until("why", |scene| words(scene).contains(&"Only an administrator can do that."));
}

// The play queue, against the made-up server's.

/// How many titles the silent player was asked to open.
fn opened(sam: &Person) -> usize {
    sam.player.told().iter().filter(|told| told.starts_with("open ")).count()
}

/// The titles of the made-up server's queue for Sam, in order, and the one that plays.
fn kept(sam: &Person) -> (Vec<String>, Option<String>) {
    let queue = sam.server().queue(NAME);
    let items = queue["items"].as_array().unwrap();
    let title = |entry: &serde_json::Value| entry["title"].as_str().unwrap().to_owned();
    let current = queue["current"].as_str().and_then(|id| items.iter().find(|entry| entry["entryId"] == id));
    (items.iter().map(title).collect(), current.map(title))
}

/// The title that ended: the player says it has played to the end.
fn ends(sam: &mut Person) {
    sam.player.0.lock().unwrap().status.state = State::Ended;
}

fn at(sam: &mut Person, seconds: f64) {
    sam.player.0.lock().unwrap().status.position = seconds;
}

/// Plays a made-up list of songs, from the one at `start`.
fn plays_songs(sam: &mut Person, start: usize) {
    let queue: Vec<String> = ["song-1-1", "song-1-2", "song-1-3"].iter().map(|id| (*id).to_owned()).collect();
    // The page says where it starts (`params.start`), and the item is only what is pressed.
    let item = queue[start].clone();
    sam.app.act(Action::Play { item, resume: false, queue, start: Some(start) }, &mut Ask::default());
    // The first music asks about flashing, before the player on some machines and over it on others; the show isn't
    // wanted here.
    let note = "Not now";
    sam.until("the note", |scene| words(scene).contains(&note));
    sam.press(note);
    sam.until("the controls", |scene| words(scene).contains(&"Queue") && !words(scene).contains(&note));
}

/// Waits until the queue is on the server and the bar or the player shows it.
fn queue_is(sam: &mut Person, what: &str, items: &[&str], current: &str) {
    let (items, current) = (items.to_vec(), current.to_owned());
    sam.waits_for(what, |sam| {
        let (found, now) = kept(sam);
        found == items && now.as_deref() == Some(current.as_str())
    });
}

#[test]
fn playing_from_a_list_makes_it_the_queue_and_the_title_ends_into_the_next() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    plays_songs(&mut sam, 1);
    queue_is(&mut sam, "the list as the queue", &["Song 1-1", "Song 1-2", "Song 1-3"], "Song 1-2");
    assert_eq!(opened(&sam), 1);
    // Music: the title is centred with what it is from under it, and the player has the queue's buttons.
    assert!(words(&sam.scene).contains(&"Song 1-2") && words(&sam.scene).contains(&"Made-up Band"), "{:?}", words(&sam.scene));
    assert!(words(&sam.scene).contains(&"Previous") && words(&sam.scene).contains(&"Next"));
    all_reachable(&sam.scene);

    // The title ends, and the server's next entry plays, with the entry it came from named.
    ends(&mut sam);
    sam.waits_for("the next title", |sam| opened(sam) == 2);
    queue_is(&mut sam, "the next entry current", &["Song 1-1", "Song 1-2", "Song 1-3"], "Song 1-3");
    assert!(
        sam.server().seen().iter().any(|seen| seen.starts_with("POST /api/v2/queue/advance")),
        "{:?}",
        sam.server().seen()
    );

    // At the end of the queue, nothing plays after it: the player stops.
    ends(&mut sam);
    sam.until("the end", |scene| !words(scene).contains(&"Previous") || scene.nodes.is_empty());
    sam.waits_for("nothing more opened", |sam| opened(sam) == 2);
    assert_eq!(kept(&sam).1.as_deref(), Some("Song 1-3"));
}

#[test]
fn the_up_next_tab_lists_every_entry_and_reorders_removes_and_jumps() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    plays_songs(&mut sam, 1);
    queue_is(&mut sam, "the queue", &["Song 1-1", "Song 1-2", "Song 1-3"], "Song 1-2");
    sam.press("Queue");
    // The current row is marked, and what else can be done with a row is behind its own button.
    assert!(!words(&sam.scene).contains(&"Nothing plays after this."));
    let said = |scene: &Scene, label: &str| {
        scene.nodes.iter().filter_map(|node| node.access.as_ref()).find(|access| access.label == label).cloned()
    };
    assert!(said(&sam.scene, "Song 1-2, Made-up Band").is_some_and(|row| row.selected));
    assert!(said(&sam.scene, "Song 1-1, Made-up Band").is_some_and(|row| !row.selected));
    all_reachable(&sam.scene);
    // The ends have only the way that there is.
    sam.press("More for Song 1-3");
    assert!(said(&sam.scene, "Move up").is_some() && said(&sam.scene, "Move down").is_none());
    all_reachable(&sam.scene);
    sam.press("Back");

    // Moving down, then removing, then the repeat words.
    sam.press("More for Song 1-1");
    assert!(said(&sam.scene, "Move up").is_none());
    sam.press("Move down");
    queue_is(&mut sam, "moved", &["Song 1-2", "Song 1-1", "Song 1-3"], "Song 1-2");
    sam.press("More for Song 1-3");
    sam.press("Remove from the queue");
    queue_is(&mut sam, "removed", &["Song 1-2", "Song 1-1"], "Song 1-2");
    // Which is among the player's own buttons, under the list.
    sam.press("Close");
    sam.press("Repeat: off");
    sam.waits_for("repeat all", |sam| sam.server().queue(NAME)["repeat"] == "all");
    sam.until("the words", |scene| said(scene, "Repeat: all").is_some());
    sam.press("Repeat: all");
    sam.waits_for("repeat one", |sam| sam.server().queue(NAME)["repeat"] == "one");
    // Pressing a row jumps to it, and plays it.
    sam.press("Queue");
    sam.press("Song 1-1, Made-up Band");
    queue_is(&mut sam, "jumped", &["Song 1-2", "Song 1-1"], "Song 1-1");
    sam.waits_for("it plays", |sam| opened(sam) == 2);
}

#[test]
fn play_next_and_add_to_the_queue_put_a_title_after_this_one_or_last() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    plays_songs(&mut sam, 0);
    queue_is(&mut sam, "the queue", &["Song 1-1", "Song 1-2", "Song 1-3"], "Song 1-1");
    command(&mut sam, "queue.next", ("song-2-1", ""), ("", ""));
    queue_is(&mut sam, "played next", &["Song 1-1", "Song 2-1", "Song 1-2", "Song 1-3"], "Song 1-1");
    command(&mut sam, "queue.add", ("song-2-2", ""), ("", ""));
    queue_is(&mut sam, "added", &["Song 1-1", "Song 2-1", "Song 1-2", "Song 1-3", "Song 2-2"], "Song 1-1");
    // Two commands in a row each add: the server puts them in the queue, so the app has no version to get wrong.
    command(&mut sam, "queue.add", ("song-2-3", ""), ("", ""));
    command(&mut sam, "queue.add", ("song-3-1", ""), ("", ""));
    sam.waits_for("both added", |sam| kept(sam).0.len() == 7);
    assert!(!sam.server().seen().iter().any(|seen| seen.contains("412")));
}

#[test]
fn previous_goes_back_an_entry_in_the_first_seconds_and_restarts_after_that() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    plays_songs(&mut sam, 1);
    queue_is(&mut sam, "the queue", &["Song 1-1", "Song 1-2", "Song 1-3"], "Song 1-2");
    // Well into the title: it starts again, and the queue stays.
    // The player is read once a second.
    std::thread::sleep(Duration::from_millis(1100));
    at(&mut sam, 10.0);
    std::thread::sleep(Duration::from_millis(1100));
    sam.app.wake(&mut Ask::default());
    sam.look();
    sam.press("Previous");
    assert_eq!(sam.player.status().position, 0.0);
    assert_eq!(kept(&sam).1.as_deref(), Some("Song 1-2"));
    // In the first three seconds: back an entry.
    at(&mut sam, 1.5);
    sam.press("Previous");
    queue_is(&mut sam, "back an entry", &["Song 1-1", "Song 1-2", "Song 1-3"], "Song 1-1");
    sam.waits_for("it plays", |sam| opened(sam) == 2);
}

#[test]
fn two_players_of_one_sign_in_at_the_end_of_a_title_move_the_queue_on_once() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    plays_songs(&mut sam, 0);
    queue_is(&mut sam, "the queue", &["Song 1-1", "Song 1-2", "Song 1-3"], "Song 1-1");
    // The other player gets there first.
    sam.server().advance_from_elsewhere(NAME);
    queue_is(&mut sam, "moved by the other", &["Song 1-1", "Song 1-2", "Song 1-3"], "Song 1-2");
    // This one's title ends, and it says which entry it came from: the queue isn't moved a second time.
    ends(&mut sam);
    sam.until("it stops", |scene| !words(scene).contains(&"Previous"));
    assert_eq!(kept(&sam).1.as_deref(), Some("Song 1-2"));
    assert_eq!(opened(&sam), 1);
}

#[test]
fn a_stale_queue_is_redrawn_and_the_edit_goes_again_when_it_still_applies() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    plays_songs(&mut sam, 0);
    queue_is(&mut sam, "the queue", &["Song 1-1", "Song 1-2", "Song 1-3"], "Song 1-1");
    sam.press("Queue");
    // Another screen of this sign-in changed the queue; its event hasn't been heard yet when this one edits.
    sam.waits_for("connected", |sam| !sam.server().resumed().is_empty());
    sam.press("More for Song 1-3");
    sam.server().add_from_elsewhere(NAME, "song-4-1", false);
    sam.press("Remove from the queue");
    queue_is(&mut sam, "removed on the fresh queue", &["Song 1-1", "Song 1-2", "Song 4-1"], "Song 1-1");
    // The redrawn list has the other screen's title too.
    sam.until("the new title", |scene| {
        scene.nodes.iter().filter_map(|node| node.access.as_ref()).any(|a| a.label == "Song 4-1, Made-up Band")
    });
}

#[test]
fn an_edit_of_an_entry_that_is_gone_says_so() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    plays_songs(&mut sam, 0);
    queue_is(&mut sam, "the queue", &["Song 1-1", "Song 1-2", "Song 1-3"], "Song 1-1");
    sam.press("Queue");
    sam.press("More for Song 1-3");
    // The other screen removes the entry this one is about to move.
    let queue = sam.server().queue(NAME);
    let gone = queue["items"][2]["entryId"].as_str().unwrap().to_owned();
    sam.server().remove_from_elsewhere(NAME, &gone);
    sam.press("Move up");
    sam.until("the note", |scene| words(scene).iter().any(|text| text.contains("changed")));
    assert_eq!(kept(&sam).0, ["Song 1-1", "Song 1-2"]);
}

#[test]
fn a_film_with_a_next_episode_counts_down_and_cancel_stops_it_going_on() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.app
        .act(Action::Play { item: "ep-1".into(), resume: false, queue: Vec::new(), start: None }, &mut Ask::default());
    sam.until("the player", |scene| scene.nodes.iter().any(|node| node.paint == Paint::Video));
    // Near the end: the card names what comes next, with the seconds, and can be held or taken at once.
    at(&mut sam, 14.0);
    sam.until("the card", |scene| words(scene).iter().any(|text| text.starts_with("Up next: Episode 2")));
    sam.press("Cancel");
    sam.until("no card", |scene| !words(scene).iter().any(|text| text.starts_with("Cancel")));
    ends(&mut sam);
    sam.until("it stopped", |scene| words(scene).contains(&"Watch again"));
    assert_eq!(opened(&sam), 1);

    // Again, and this time it is played now.
    sam.app
        .act(Action::Play { item: "ep-1".into(), resume: false, queue: Vec::new(), start: None }, &mut Ask::default());
    sam.until("the player", |scene| scene.nodes.iter().any(|node| node.paint == Paint::Video));
    at(&mut sam, 14.0);
    sam.until("the card", |scene| words(scene).contains(&"Play now"));
    sam.press("Play now");
    sam.waits_for("the next episode", |sam| opened(sam) == 3);
}

#[test]
fn another_device_with_a_queue_is_offered_and_taken_over() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().other_device(NAME, "Made-up Kitchen Speaker", &["song-5-1", "song-5-2"], 1);
    sam.signs_in();
    sam.until("the offer", |scene| {
        words(scene).iter().any(|text| text.starts_with("Continue from Made-up Kitchen Speaker"))
    });
    assert!(words(&sam.scene).iter().any(|text| text.starts_with("Song 5-2")), "{:?}", words(&sam.scene));
    let there: Vec<_> = sam
        .scene
        .nodes
        .iter()
        .filter_map(|node| node.access.as_ref())
        .filter(|access| access.label.contains("Continue"))
        .map(|access| (access.role, access.label.clone()))
        .collect();
    assert!(there.iter().any(|(role, _)| *role == Role::Button), "{there:?}");
    let action = Action::App("bar/continue");
    assert!(sam.scene.nodes.iter().any(|node| node.action.as_ref() == Some(&action)), "{there:?}");
    assert!(sam.scene.nodes.iter().any(|node| node.action == Some(Action::App("bar/dismiss"))), "{there:?}");
    sam.app.act(action, &mut Ask::default());
    sam.until("the player", |scene| words(scene).contains(&"Queue"));
    assert_eq!(kept(&sam).0, ["Song 5-1", "Song 5-2"]);
    assert_eq!(kept(&sam).1.as_deref(), Some("Song 5-2"));
    assert_eq!(opened(&sam), 1);
}

#[test]
fn an_offer_to_carry_on_that_was_put_away_stays_away() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().other_device(NAME, "Made-up Kitchen Speaker", &["song-5-1"], 0);
    sam.signs_in();
    let offered = |scene: &Scene| words(scene).iter().any(|text| text.starts_with("Continue from"));
    sam.until("the offer", offered);
    sam.app.act(Action::App("bar/dismiss"), &mut Ask::default());
    sam.until("no offer", move |scene| !offered(scene));
}

#[test]
fn escape_puts_the_offer_to_carry_on_away() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().other_device(NAME, "Made-up Kitchen Speaker", &["song-5-1"], 0);
    sam.signs_in();
    let offered = |scene: &Scene| words(scene).iter().any(|text| text.starts_with("Continue from"));
    sam.until("the offer", offered);
    sam.app.event(Event::Back, &mut Ask::default());
    sam.until("no offer", move |scene| !offered(scene));
}

#[test]
fn a_queue_event_for_a_newer_version_asks_for_the_queue_and_an_old_one_doesnt() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    plays_songs(&mut sam, 0);
    queue_is(&mut sam, "the queue", &["Song 1-1", "Song 1-2", "Song 1-3"], "Song 1-1");
    sam.waits_for("connected", |sam| !sam.server().resumed().is_empty());
    let gets = |sam: &Person| sam.asked("GET /api/v2/queue");
    sam.server().add_from_elsewhere(NAME, "song-4-1", false);
    sam.waits_for("asked", |sam| kept(sam).0.len() == 4 && gets(sam) >= 2);
    let before = gets(&sam);
    // An event for a version already known asks for nothing.
    sam.server().send_queue_event("1");
    std::thread::sleep(Duration::from_millis(300));
    sam.app.wake(&mut Ask::default());
    assert_eq!(gets(&sam), before);
}

#[test]
fn a_module_view_says_so_on_a_television() {
    let Some(mut sam) = Person::framed_as_served(TV, "classic") else { return };
    sam.app.act(Action::Navigate("/views/madeup/shelf?library=1".into()), &mut Ask::default());
    sam.until("the message", |scene| drawn(scene, "This can only be opened on a phone, tablet or computer"));
    // Back leaves the message, to the page it came from.
    sam.app.act(Action::Back, &mut Ask::default());
    sam.until("Home", |scene| on(scene, "home", "/"));
}

#[test]
fn a_web_page_is_a_code_for_a_phone_where_no_web_view_can_be_had() {
    // A window with no web view behind it, as these journeys have: a television has only the code to scan, and a
    // desktop has the button for its browser as well.
    let Some(mut tv) = Person::framed_as_served(TV, "classic") else { return };
    tv.app.act(Action::Navigate("/web/made-up-game".into()), &mut Ask::default());
    tv.until("the code", |scene| drawn(scene, "Scan the code with your phone"));
    let code = tv.scene.nodes.iter().find_map(|node| match &node.paint {
        Paint::Code { text } => Some(text.clone()),
        _ => None,
    });
    assert!(code.is_some_and(|code| code.ends_with("/made-up-game") && code.starts_with("http")));
    assert!(!tv.scene.nodes.iter().any(|node| node.access.as_ref().is_some_and(|a| a.label == "Open in browser")));
    // Back leaves it.
    tv.back();
    tv.until("Home", |scene| on(scene, "home", "/"));

    let Some(mut desk) = Person::framed_as_served(DESKTOP, "classic") else { return };
    desk.app.act(Action::Navigate("/web/made-up-game".into()), &mut Ask::default());
    desk.until("the code", |scene| drawn(scene, "Open it in your browser"));
    assert!(desk.scene.nodes.iter().any(|node| node.access.as_ref().is_some_and(|a| a.label == "Open in browser")));
}

#[test]
fn a_game_is_played_by_the_app_on_a_television_and_what_is_missing_is_said() {
    mock_only!();
    let Some(mut tv) = Person::framed_as_served(TV, "classic") else { return };
    tv.app.act(Action::Navigate("/game/7?resume=1".into()), &mut Ask::default());
    tv.until("what is missing", |scene| drawn(scene, "Made-up games need a BIOS file"));
    assert!(tv.saw("POST /api/v2/modules/madeup/games/7/play"));
    tv.press("Back");
    tv.until("the page it came from", |scene| scene.id != NodeId::of("Game"));
}

#[test]
fn a_profile_that_may_not_play_games_starts_none() {
    mock_only!();
    let Some(mut tv) = Person::framed_as_served(TV, "classic") else { return };
    tv.server().games_off(true);
    tv.app.act(Action::Navigate("/game/7".into()), &mut Ask::default());
    tv.until("that games are off", |scene| drawn(scene, "Games are off"));
    // Nothing was asked of the module that plays, and there is nothing to try again with.
    assert!(!tv.saw("POST /api/v2/modules/madeup/games/7/play"));
    assert!(!tv.saw("POST /api/v2/modules/madeup/games/7/prepare"));
    assert!(!drawn(&tv.scene, "Try again"));
}

#[test]
fn a_desktop_without_a_web_view_says_so_for_a_module_view() {
    let Some(mut sam) = Person::framed_as_served(DESKTOP, "classic") else { return };
    sam.app.act(Action::Navigate("/views/madeup/shelf".into()), &mut Ask::default());
    sam.until("the message", |scene| drawn(scene, "This can only be opened on a phone, tablet or computer"));
}

// The photo viewer.

fn photo_scene(scene: &Scene) -> bool {
    scene.id == NodeId::of("Photo")
}

fn showing(scene: &Scene, id: &str) -> bool {
    scene
        .nodes
        .iter()
        .any(|node| matches!(&node.paint, Paint::Image { url, .. } if url.contains(&format!("photo-{id}-picture"))))
}

#[test]
fn a_photo_opens_full_screen_and_the_arrows_go_to_its_neighbours() {
    mock_only!();
    let Some(mut sam) = Person::framed_as_served(DESKTOP, "classic") else { return };
    go(&mut sam, "/photo/photo-2");
    sam.until("the photo", |scene| photo_scene(scene) && showing(scene, "2"));
    // Asked of the server at the size of the screen, and nothing else.
    assert!(sam.saw("GET /api/v2/items/photo-2/neighbours?in=library"));
    assert!(drawn(&sam.scene, "Made-up photo 2"));
    assert!(sam.app.event(Event::Right, &mut Ask::default()));
    sam.until("the next", |scene| showing(scene, "3"));
    assert!(sam.app.event(Event::Left, &mut Ask::default()));
    assert!(sam.app.event(Event::Left, &mut Ask::default()));
    sam.until("the first", |scene| showing(scene, "1"));
    // There is none before the first: it says so, and stays.
    let mut ask = Ask::default();
    assert!(sam.app.event(Event::Left, &mut ask));
    sam.look();
    assert!(showing(&sam.scene, "1"));
    // Back leaves it for the page it was opened from.
    sam.back();
    sam.until("Home", |scene| on(scene, "home", "/"));
}

#[test]
fn an_album_has_its_own_neighbours() {
    mock_only!();
    let Some(mut sam) = Person::framed_as_served(DESKTOP, "classic") else { return };
    go(&mut sam, "/photo/photo-2?in=album");
    sam.until("the photo", |scene| showing(scene, "2"));
    assert!(sam.saw("GET /api/v2/items/photo-2/neighbours?in=album"));
    // The album starts at the second: there is no photo before it, and no "Previous photo" button.
    assert!(!sam.scene.nodes.iter().any(|node| node.access.as_ref().is_some_and(|a| a.label == "Previous photo")));
    assert!(sam.scene.nodes.iter().any(|node| node.access.as_ref().is_some_and(|a| a.label == "Next photo")));
}

#[test]
fn a_photo_zooms_pans_and_fits_and_asks_for_a_sharper_picture_once_zoomed() {
    mock_only!();
    let Some(mut sam) = Person::framed_as_served(DESKTOP, "classic") else { return };
    go(&mut sam, "/photo/photo-2");
    sam.until("the photo", |scene| showing(scene, "2"));
    let picture =
        |sam: &Person| sam.scene.nodes.iter().find(|node| node.id == NodeId::of("photo/picture")).unwrap().rect;
    let fitted = picture(&sam);
    // The picture is asked of the server by its size.
    let asked = |sam: &Person| {
        sam.scene.nodes.iter().find_map(|node| match &node.paint {
            Paint::Image { url, .. } if url.contains("photo-2-picture?") => Some(url.clone()),
            _ => None,
        })
    };
    let small = asked(&sam).expect("a picture asked for by its size");
    assert!(small.contains("w=1440") && small.contains("h=900"), "{small}");
    assert!(fitted.x >= 0.0 && fitted.right() <= DESKTOP.size.0 + 0.5);
    sam.press("Zoom in");
    sam.press("Zoom in");
    let zoomed = picture(&sam);
    assert!(zoomed.w > fitted.w * 2.0);
    // Left and Right pan a picture that is zoomed in, and don't change photo.
    assert!(sam.app.event(Event::Right, &mut Ask::default()));
    sam.look();
    assert!(picture(&sam).x < zoomed.x);
    assert!(showing(&sam.scene, "2"));
    // Zoomed in, a sharper one is asked for.
    let large = asked(&sam).expect("a picture asked for by its size");
    assert!(large.contains("w=2880") && large.contains("h=1800"), "{large}");
    sam.press("Fit");
    assert_eq!(picture(&sam), fitted);
}

#[test]
fn the_info_panel_says_what_the_server_knows_and_a_slideshow_goes_on_by_itself_to_the_last() {
    mock_only!();
    let Some(mut sam) = Person::framed_as_served(DESKTOP, "classic") else { return };
    go(&mut sam, "/photo/photo-3");
    sam.until("the photo", |scene| showing(scene, "3"));
    sam.press("Info");
    assert!(drawn(&sam.scene, "A made-up picture of nothing."));
    sam.press("Hide info");
    assert!(!drawn(&sam.scene, "A made-up picture of nothing."));
    // Only what was due anyway is due while there is no slideshow.
    sam.goes_quiet("nothing moves without a slideshow");
    let idle = sam.app.alarm();
    sam.press("Slideshow");
    assert!(sam.app.alarm().is_some_and(|due| idle.is_none_or(|idle| due < idle)));
    sam.press("Stop slideshow");
    assert_eq!(sam.app.alarm(), idle);
}

#[test]
fn a_photo_can_be_reached_with_the_keys_and_every_button_is_named() {
    mock_only!();
    for view in [DESKTOP, VIEW, TV] {
        let Some(mut sam) = Person::framed_as_served(view, "classic") else { continue };
        go(&mut sam, "/photo/photo-2");
        sam.until("the photo", |scene| showing(scene, "2"));
        sam.settles();
        for node in sam.scene.nodes.iter().filter(|node| node.focus.is_some()) {
            assert!(node.access.as_ref().is_some_and(|access| !access.label.is_empty()), "{:?}", node.id);
        }
        // Left and right from the picture are the neighbours: nothing else takes them.
        assert_eq!(sam.at(), NodeId::of("photo/picture"));
        assert_eq!(sam.app.next(&sam.scene, sam.at(), Direction::Right), None);
        assert_eq!(sam.app.next(&sam.scene, sam.at(), Direction::Left), None);
        // Up from the picture goes to the bar, in the order of the screen's own stops, as the window walks them.
        let up = sam.app.next(&sam.scene, sam.at(), Direction::Up);
        let up = up.or_else(|| witty_scene::step(&sam.scene, Some(sam.at()), Direction::Up));
        // Which of the bar's buttons is nearest is the layout's business.
        assert!(up.is_some(), "up goes to the bar");
    }
}

#[test]
fn a_swipe_over_a_picture_that_scrolls_nowhere_is_left_and_right() {
    mock_only!();
    let Some(mut sam) = Person::framed_as_served(DESKTOP, "classic") else { return };
    go(&mut sam, "/photo/photo-2");
    sam.until("the photo", |scene| showing(scene, "2"));
    // Zoomed in, the drag pans the picture; fitted, it isn't taken.
    assert!(!sam.app.dragged(-30.0, 0.0, &mut Ask::default()));
    sam.press("Zoom in");
    assert!(sam.app.dragged(-30.0, 0.0, &mut Ask::default()));
}

fn key(c: char) -> Event {
    Event::Key { key: Key::Char(c), ctrl: false, shift: false, alt: false }
}

#[test]
fn the_video_controls_skip_mark_scenes_ask_for_another_size_and_play_in_the_corner() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().marked(true);
    sam.signs_in();
    sam.press("Play");
    sam.until("the player", |scene| scene.nodes.iter().any(|node| node.paint == Paint::Video));
    let player = sam.player.clone();
    let mut ask = Ask::default();

    // The film opens at eight seconds, in the second of its three scenes, which the seek bar says.
    sam.until("the scene", |scene| value_of(scene, "Seek").as_deref() == Some("0:08 of 0:20, The long road"));
    all_reachable(&sam.scene);

    // A part marked with a button: the button, and then the undo.
    assert!(sam.app.event(Event::SetValue(NodeId::of("seek"), 2.0), &mut ask));
    sam.until("the skip button", |scene| words(scene).contains(&"Skip intro"));
    sam.press("Skip intro");
    assert_eq!(player.status().position, 4.0);
    sam.until("the undo", |scene| {
        words(scene).contains(&"Skipped intro · Undo") || words(scene).contains(&"Skipped intro. Undo")
    });
    sam.press("Skipped intro");
    assert_eq!(player.status().position, 2.0);

    // A part the title says to skip by itself: it is skipped, and says so.
    assert!(sam.app.event(Event::SetValue(NodeId::of("seek"), 9.5), &mut ask));
    sam.until("the recap skipped", |_| player.status().position >= 12.0);
    sam.until("the undo", |scene| words(scene).iter().any(|words| words.starts_with("Skipped recap")));
    assert_eq!(player.status().position, 12.0);

    // Credits have a button, and it goes to the end of them.
    assert!(sam.app.event(Event::SetValue(NodeId::of("seek"), 15.2), &mut ask));
    sam.until("the credits button", |scene| words(scene).contains(&"Skip credits"));
    sam.press("Skip credits");
    assert_eq!(player.status().position, 20.0);

    // The scenes are a list that goes to them.
    sam.press("Options: audio, subtitles, quality and more");
    sam.press("All playback settings");
    sam.press("More");
    sam.press("Scenes");
    for scene in ["Opening", "The long road", "Ending"] {
        assert!(words(&sam.scene).iter().any(|words| words.starts_with(scene)), "{scene} in {:?}", words(&sam.scene));
    }
    sam.press("Ending");
    assert_eq!(player.status().position, 13.0);

    // Another size is asked of the server for the place the film has got to, and the film opens there again.
    sam.press("‹ More");
    sam.press("Quality");
    let opened = player.told().iter().filter(|told| told.starts_with("open")).count();
    sam.press("720p");
    sam.until("the film again", |_| player.told().iter().filter(|told| told.starts_with("open")).count() > opened);
    let asked = sam.server().sent().into_iter().rev().find(|line| line.contains("/playback")).unwrap();
    assert!(asked.contains(r#""quality":"h720-b4000""#) && asked.contains(r#""positionMs":13"#), "{asked}");
    assert!(kept_viewing(&sam).contains("p720"), "{}", kept_viewing(&sam));

    // How it is playing, and the keys, by the keys.
    assert!(sam.app.event(key('i'), &mut ask));
    sam.look();
    assert!(
        words(&sam.scene).iter().any(|words| words.starts_with("How: Converted by the server")),
        "{:?}",
        words(&sam.scene)
    );
    assert!(
        words(&sam.scene).iter().any(|words| words.contains("made-up route at h720-b4000")),
        "{:?}",
        words(&sam.scene)
    );
    assert!(sam.app.event(key('?'), &mut ask));
    sam.look();
    assert!(words(&sam.scene).iter().any(|words| words.starts_with("Play or pause")), "{:?}", words(&sam.scene));
    assert!(sam.app.event(Event::Back, &mut ask));

    // The picture's fit goes round by a key, and is kept for the device.
    assert!(sam.app.event(key('z'), &mut ask));
    assert!(kept_viewing(&sam).contains(r#""fit":"fill""#), "{}", kept_viewing(&sam));

    // The corner: the film goes on over the page, with buttons of its own, and Open brings it back.
    assert!(sam.app.event(key('u'), &mut ask));
    sam.look();
    assert!(sam.scene.nodes.iter().any(|node| node.paint == Paint::Video), "the picture is in the corner");
    assert!(words(&sam.scene).iter().any(|words| words.starts_with("Playing in the corner")));
    for label in ["Pause", "Open the player", "Stop"] {
        let node = sam.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(|a| a.label == label));
        let rect = sam.scene.on_screen(node.unwrap_or_else(|| panic!("no {label}"))).0;
        assert!(rect.x >= 0.0 && rect.right() <= VIEW.size.0 && rect.bottom() <= VIEW.size.1, "{label}: {rect:?}");
    }
    sam.press("Open the player");
    assert!(has_controls(&sam.scene) || sam.scene.nodes.iter().any(|node| node.paint == Paint::Video));
    assert!(player.told().iter().all(|told| told != "stop"));
}

fn kept_viewing(sam: &Person) -> String {
    std::fs::read_to_string(sam.folder.join("viewing.json")).unwrap_or_default()
}

// Module views in a page's own section, and in the corner.

/// Stands in for the system's web view: what was opened, where it was put, and what was closed.
#[derive(Clone, Default)]
struct Web(Arc<Mutex<Webs>>);

#[derive(Default)]
struct Webs {
    opened: Vec<(String, String, String)>,
    params: Vec<witty_webview::Params>,
    placed: HashMap<String, Option<Bounds>>,
    focused: HashMap<String, bool>,
    closed: Vec<String>,
    events: Vec<(String, witty_webview::Event)>,
}

impl Host for Web {
    fn attach(&mut self, _: witty_webview::RawWindowHandle) {}

    fn available(&self) -> bool {
        true
    }

    fn open(&mut self, key: &str, open: Open, _: Arc<dyn Backend>) -> Result<(), String> {
        let mut web = self.0.lock().unwrap();
        let library = open.params.get("library").map(ToString::to_string).unwrap_or_default();
        web.opened.push((key.to_owned(), format!("{}.{}", open.module, open.view), library));
        web.params.push(open.params);
        web.events.push((key.to_owned(), witty_webview::Event::Ready));
        Ok(())
    }

    fn open_page(
        &mut self,
        _: &str,
        _: &str,
        _: &str,
        _: &str,
        _: (u8, u8, u8, u8),
        _: Option<PathBuf>,
    ) -> Result<(), String> {
        Err("No pages here.".into())
    }

    fn place(&mut self, key: &str, at: Option<Bounds>) {
        self.0.lock().unwrap().placed.insert(key.to_owned(), at);
    }

    fn focus(&mut self, key: &str, into: bool) {
        self.0.lock().unwrap().focused.insert(key.to_owned(), into);
    }

    fn pump(&mut self, _: Instant) -> Vec<(String, witty_webview::Event)> {
        std::mem::take(&mut self.0.lock().unwrap().events)
    }

    fn due(&self, _: Instant) -> Option<Instant> {
        None
    }

    fn ask_back(&mut self, _: &str, _: Instant) {}

    fn restyle(&mut self, _: &witty_webview::Theme) {}

    fn settings_changed(&mut self, _: &str, _: serde_json::Map<String, serde_json::Value>) {}

    fn answer(&mut self, _: &str, _: u64, _: Result<witty_webview::Reply, witty_webview::Problem>) {}

    fn close(&mut self, key: &str) {
        self.0.lock().unwrap().closed.push(key.to_owned());
    }
}

impl Person {
    /// Signs in on a desktop whose Home is a module's view.
    fn with_view_in_home(view: &str) -> (Self, Web) {
        let web = Web::default();
        let host = web.clone();
        let sam = Self::framed_after(DESKTOP, "classic", move |sam| {
            sam.server().view_in_page(Some(view));
            sam.app.set_web_host(Box::new(host));
        });
        (sam.expect("the made-up server's look"), web)
    }

    /// One frame as the window draws it: the scene, and then where the scene's slots are.
    fn frame(&mut self) {
        self.look();
        let placed: Vec<witty_shell::Placed> = self
            .scene
            .nodes
            .iter()
            .filter_map(|node| match &node.paint {
                Paint::View { slot } if slot.starts_with(witty_scene::NATIVE) => {
                    let (rect, clip) = self.scene.on_screen(node);
                    Some(witty_shell::Placed { slot: slot.clone(), rect, clip })
                }
                _ => None,
            })
            .collect();
        self.app.placed(&placed);
    }

    /// Frames until something is so.
    fn frames_until(&mut self, what: &str, so: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            self.frame();
            if so(self) {
                return;
            }
            assert!(Instant::now() < end, "never saw {what}, only {:?}", words(&self.scene));
            let _ = self.woken.recv_timeout(Duration::from_millis(100));
            self.app.wake(&mut Ask::default());
        }
    }

    /// Where the page's slot for a view is.
    fn slot(&self) -> Option<(String, witty_scene::Rect, witty_scene::Rect)> {
        self.scene.nodes.iter().find_map(|node| match &node.paint {
            Paint::View { slot } => {
                let (rect, clip) = self.scene.on_screen(node);
                Some((slot.clone(), rect, clip))
            }
            _ => None,
        })
    }
}

#[test]
fn a_dialog_view_opens_over_the_page_with_what_the_route_gives_it_and_close_goes_back() {
    mock_only!();
    let web = Web::default();
    let host = web.clone();
    let mut sam =
        Person::framed_after(DESKTOP, "classic", move |sam| sam.app.set_web_host(Box::new(host))).expect("a frame");
    let id = sam.scene.id;
    let pictures = |scene: &Scene| scene.nodes.iter().filter(|node| matches!(node.paint, Paint::Image { .. })).count();
    let before = pictures(&sam.scene);
    assert!(before > 0);
    go(&mut sam, "/views/madeup/options?item=7");
    let placed = |web: &Web| web.0.lock().unwrap().placed.get("page").copied().flatten();
    sam.frames_until("the dialog", |sam| drawn(&sam.scene, "Options") && placed(&web).is_some());
    assert_eq!(web.0.lock().unwrap().params[0]["item"], 7);
    // It is a card over the page, which is still seen and can't be reached.
    let at = placed(&web).unwrap();
    assert!(at.x > 20.0 && at.y > 20.0 && at.width < DESKTOP.size.0 - 40.0, "{at:?}");
    assert_eq!(pictures(&sam.scene), before);
    let reached = sam.scene.nodes.iter().filter(|node| node.focus.is_some() || node.action.is_some()).count();
    assert_eq!(reached, 1, "only Close");
    assert!(said_close(&sam.scene));

    // A phone has no room for a card: the dialog fills it.
    let desktop = std::mem::replace(&mut sam.view, VIEW);
    sam.frames_until("the whole phone", |_| placed(&web).is_some_and(|at| at.x == 0.0 && at.width == VIEW.size.0));
    sam.view = desktop;
    sam.frames_until("the card again", |_| placed(&web).is_some_and(|at| at.x > 20.0));

    // The view is asked before it goes, and one with nothing to say goes.
    sam.press("Close");
    web.0.lock().unwrap().events.push(("page".into(), witty_webview::Event::Back(false)));
    sam.frames_until("the page", |sam| sam.scene.id == id);
    assert!(web.0.lock().unwrap().closed.contains(&"page".to_owned()));
}

#[test]
fn a_game_opens_in_the_view_that_plays_games_and_leaving_it_goes_back() {
    mock_only!();
    let web = Web::default();
    let host = web.clone();
    let mut sam =
        Person::framed_after(DESKTOP, "classic", move |sam| sam.app.set_web_host(Box::new(host))).expect("a frame");
    let id = sam.scene.id;
    go(&mut sam, "/game/7?slot=3");
    let placed = |web: &Web| web.0.lock().unwrap().placed.get("page").copied().flatten();
    sam.frames_until("the game", |_| placed(&web).is_some());
    {
        let web = web.0.lock().unwrap();
        // The server's list says which module plays games, and the view is told which game and from where.
        assert_eq!(web.opened[0].1, "madeup.player");
        assert_eq!((&web.params[0]["item"], &web.params[0]["slot"]), (&7.into(), &3.into()));
    }
    // The game may open another view of its module.
    let effect = witty_webview::Effect::Navigate {
        view: Some("shelf".into()),
        page: None,
        params: witty_webview::Params::new(),
    };
    web.0.lock().unwrap().events.push(("page".into(), witty_webview::Event::Do(effect)));
    sam.frames_until("the shelf", |_| web.0.lock().unwrap().opened.len() == 2);
    assert_eq!(web.0.lock().unwrap().opened[1].1, "madeup.shelf");
    sam.frames_until("the shelf in place", |_| placed(&web).is_some());
    web.0.lock().unwrap().events.push(("page".into(), witty_webview::Event::Back(false)));
    sam.frames_until("the page it came from", |sam| sam.scene.id == id);
}

fn said_close(scene: &Scene) -> bool {
    scene.nodes.iter().any(|node| node.access.as_ref().is_some_and(|access| access.label == "Close"))
}

#[test]
fn a_view_a_page_names_fills_its_section_takes_the_keys_and_goes_with_the_page() {
    mock_only!();
    let (mut sam, web) = Person::with_view_in_home("madeup.shelf");
    sam.frames_until("the view", |_| !web.0.lock().unwrap().opened.is_empty());
    let (slot, rect, clip) = sam.slot().expect("a slot in the page");
    assert_eq!(web.0.lock().unwrap().opened, [(slot.clone(), "madeup.shelf".to_owned(), "1".to_owned())]);
    // As tall as the window leaves it, and put only where it can be seen.
    assert!(rect.h >= 240.0, "{rect:?}");
    sam.frame();
    let shown = rect.intersect(&clip);
    let at = web.0.lock().unwrap().placed[&slot];
    match at {
        Some(at) => assert_eq!((at.x, at.y, at.width, at.height), (shown.x, shown.y, shown.w, shown.h)),
        None => assert!(shown.is_empty(), "hidden though {shown:?} of it shows"),
    }
    // Focus on the section goes into the view; focus anywhere else comes back to the app.
    let stop = |sam: &Person, in_slot: bool| {
        let nodes = sam.scene.nodes.iter().filter(|node| node.focus.is_some());
        let mut found = nodes.filter(|node| (sam.scene.on_screen(node).0 == rect) == in_slot);
        found.next().map(|node| node.id).expect("something to focus")
    };
    let inside = stop(&sam, true);
    sam.app.focused(&sam.scene, inside);
    assert_eq!(web.0.lock().unwrap().focused.get(&slot), Some(&true));
    let outside = stop(&sam, false);
    sam.app.focused(&sam.scene, outside);
    assert_eq!(web.0.lock().unwrap().focused.get(&slot), Some(&false));
    // Another page: a view that doesn't keep playing is closed.
    go(&mut sam, "/library/1");
    sam.frames_until("the view closed", |_| web.0.lock().unwrap().closed.contains(&slot));
    assert_eq!(sam.app.corner(), None);
    assert_eq!(web.0.lock().unwrap().opened.len(), 1);
}

#[test]
fn a_view_that_keeps_playing_goes_to_the_corner_and_back_to_its_page_or_stops() {
    mock_only!();
    let (mut sam, web) = Person::with_view_in_home("madeup.player");
    sam.frames_until("the view", |_| !web.0.lock().unwrap().opened.is_empty());
    let (slot, ..) = sam.slot().expect("a slot in the page");
    // A frame after it is ready.
    sam.app.wake(&mut Ask::default());
    go(&mut sam, "/library/1");
    sam.frames_until("the corner", |sam| sam.corner_view().is_some());
    let corner = CornerView { view: "madeup.player".into(), label: "Player".into(), to: "/".into() };
    assert_eq!(sam.app.corner(), Some(&corner));
    // The view is in the card the frame draws, and was not closed on the way.
    sam.frame();
    let card = sam.corner_view().expect("a corner");
    let at = web.0.lock().unwrap().placed[&slot].expect("shown");
    assert_eq!((at.x, at.y, at.width, at.height), (card.x, card.y, card.w, card.h));
    assert!(web.0.lock().unwrap().closed.is_empty());

    // Opening it goes to its page, where it plays on without being opened again.
    sam.press("Open Player");
    sam.frames_until("its page", |sam| on(&sam.scene, "home", "/") && sam.slot().is_some());
    sam.frame();
    assert_eq!(sam.app.corner(), None);
    assert_eq!(web.0.lock().unwrap().opened.len(), 1);
    assert!(web.0.lock().unwrap().closed.is_empty());

    // Left again, and closed from the corner: it stops.
    go(&mut sam, "/library/1");
    sam.frames_until("the corner again", |sam| sam.corner_view().is_some());
    sam.press("Close Player");
    sam.frame();
    assert_eq!(sam.app.corner(), None);
    assert!(web.0.lock().unwrap().closed.contains(&slot));
}

#[path = "journey/search_journeys.rs"]
mod search_journeys;
#[path = "journey/filter_journeys.rs"]
mod filter_journeys;
#[path = "journey/page_journeys.rs"]
mod page_journeys;
#[path = "journey/tv_journeys.rs"]
mod tv_journeys;

/// Plays the made-up film, going on from where it was left or from the start, and waits for the picture.
fn plays_the_film(sam: &mut Person, resume: bool) {
    let before = opened(sam);
    sam.app.act(Action::Play { item: "101".into(), resume, queue: Vec::new(), start: None }, &mut Ask::default());
    sam.until("the player", |scene| scene.nodes.iter().any(|node| node.paint == Paint::Video));
    sam.waits_for("the film to open", |sam| opened(sam) > before);
}

#[test]
fn a_film_goes_on_from_where_it_was_left_or_starts_over() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().left_at(5_000);
    sam.signs_in();
    plays_the_film(&mut sam, true);
    // The made-up player says it is eight seconds past where it was opened.
    assert_eq!(sam.player.status().position, 13.0);
    assert!(sam.app.event(Event::Back, &mut Ask::default()));
    sam.until("Home again", home);
    plays_the_film(&mut sam, false);
    assert_eq!(sam.player.status().position, 8.0);
}

#[test]
fn the_sound_the_server_picks_is_the_one_chosen_and_the_end_is_saved() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().picks_sound(1);
    sam.signs_in();
    plays_the_film(&mut sam, false);
    sam.waits_for("the server's sound", |sam| sam.player.told().iter().any(|told| told == "select Audio Some(11)"));
    at(&mut sam, 20.0);
    ends(&mut sam);
    sam.waits_for("the end to be saved", |sam| {
        sam.server().sent().iter().any(|line| line.contains("/items/101/progress") && line.contains("20000"))
    });
}

#[test]
fn one_eye_of_a_3d_film_is_asked_of_the_server() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().marked(true);
    sam.signs_in();
    plays_the_film(&mut sam, false);
    // The 3D key goes through the ways of showing it: the fourth is one eye, made by the server.
    for _ in 0..4 {
        assert!(sam.app.event(key('v'), &mut Ask::default()));
        sam.look();
    }
    sam.waits_for("the server to be asked", |sam| {
        sam.server().sent().iter().any(|line| line.contains(r#""flatten3d":true"#))
    });
}
#[path = "journey/remote_walk.rs"]
mod remote_walk;

#[test]
fn a_page_opened_from_the_settings_stays_inside_them() {
    mock_only!();
    let mut sam = Person::framed_as_served(DESKTOP, "classic").unwrap();
    go(&mut sam, "native:settings");
    sam.until("Settings", |scene| words(scene).iter().any(|said| said.starts_with("Layout")));
    sam.settles();
    sam.press("Metadata and artwork");
    sam.until("the page, with no menu", |scene| words(scene).contains(&"Back to home") && !has_frame(scene));
    // What it leads to is inside too, even a place of the menu's that can be arranged.
    go(&mut sam, "/");
    sam.until("the sub-page", |scene| on(scene, "home", "/"));
    sam.settles();
    assert!(!has_frame(&sam.scene));
    assert!(sam.scene.node(NodeId::of("page/back")).is_some());
    assert!(!words(&sam.scene).iter().any(|said| said.starts_with("Customize")));
    sam.app.event(Event::Customise, &mut Ask::default());
    sam.look();
    assert_ne!(sam.scene.id, NodeId::of("Customize"));
    sam.back();
    sam.back();
    sam.until("the settings again", |scene| words(scene).iter().any(|said| said.starts_with("Layout")));
    // Out of the settings, the menu is there again.
    sam.back();
    sam.until("Home with its menu", |scene| on(scene, "home", "/") && has_frame(scene));
}
