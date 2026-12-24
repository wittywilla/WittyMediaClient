//! Watch parties in the whole app, against a made-up server, with no window and nothing that makes a sound.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use witty_client::Client;
use witty_client::engine::{Engine, Kind, State, Status, Track};
use witty_mock_server::{Mock, NAME, PASSWORD};
use witty_paint::Text;
use witty_scene::{Action, Insets, Role, Scene};
use witty_shell::{App, Ask, Event, NamedKey, Viewport, Waker};

struct Told {
    status: Status,
    opened: Vec<f64>,
    picked: [Option<i64>; 2],
    volume: f64,
    muted: bool,
    speed: f64,
}

/// Plays nothing, and says it does. It has the two sounds and two subtitles the made-up films say they have.
#[derive(Clone)]
struct Silent(Arc<Mutex<Told>>);

impl Default for Silent {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Told {
            status: Status::default(),
            opened: Vec::new(),
            picked: [Some(1), None],
            volume: 1.0,
            muted: false,
            speed: 1.0,
        })))
    }
}

impl Engine for Silent {
    fn open(&mut self, _: &str, start: f64) -> Result<(), String> {
        let mut told = self.0.lock().unwrap();
        told.opened.push(start);
        told.status = Status { position: start, duration: Some(3600.0), state: State::Playing };
        Ok(())
    }

    fn play(&mut self) {
        self.0.lock().unwrap().status.state = State::Playing;
    }

    fn pause(&mut self) {
        self.0.lock().unwrap().status.state = State::Paused;
    }

    fn seek(&mut self, seconds: f64) {
        self.0.lock().unwrap().status.position = seconds;
    }

    fn mute(&mut self, muted: bool) {
        self.0.lock().unwrap().muted = muted;
    }

    fn tracks(&self, kind: Kind) -> Vec<Track> {
        let told = self.0.lock().unwrap();
        let (picked, languages) =
            if kind == Kind::Audio { (told.picked[0], ["en", "fr"]) } else { (told.picked[1], ["en", "de"]) };
        let track = |(at, language): (usize, &str)| {
            let id = at as i64 + 1;
            Track { id, language: Some(language.into()), title: None, selected: picked == Some(id) }
        };
        languages.into_iter().enumerate().map(track).collect()
    }

    fn select(&mut self, kind: Kind, track: Option<i64>) {
        self.0.lock().unwrap().picked[usize::from(kind == Kind::Subtitles)] = track;
    }

    fn speed(&self) -> f64 {
        self.0.lock().unwrap().speed
    }

    fn set_speed(&mut self, speed: f64) {
        self.0.lock().unwrap().speed = speed;
    }

    fn volume(&self) -> f64 {
        self.0.lock().unwrap().volume
    }

    fn set_volume(&mut self, volume: f64) {
        self.0.lock().unwrap().volume = volume;
    }

    fn stop(&mut self) {
        self.0.lock().unwrap().status = Status::default();
    }

    fn status(&self) -> Status {
        self.0.lock().unwrap().status
    }
}

struct Person {
    app: Client,
    mock: Mock,
    player: Silent,
    woken: Receiver<()>,
    text: Text,
    scene: Scene,
    folder: PathBuf,
    pressed: Vec<NamedKey>,
}

impl Drop for Person {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

const VIEW: Viewport = Viewport {
    size: (1280.0, 720.0),
    scale: 1.0,
    insets: Insets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
    tv: false,
    comfort: witty_shell::Comfort::USUAL,
};

impl Person {
    /// Signed in and on Home.
    fn new() -> Self {
        let mut sam = Self::before();
        sam.sign_in();
        sam
    }

    fn before() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("witty-party-{}-{count}", std::process::id()));
        let mock = Mock::start("127.0.0.1:0", Some(vec![0; 64])).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("trusted.json"), mock.trusted_file()).unwrap();
        let (wake, woken) = channel();
        let player = Silent::default();
        let waker = Waker::new(move || {
            let _ = wake.send(());
        });
        let mut app = Client::new(&waker, Ok(Box::new(player.clone())), Some(folder.clone()));
        app.find_servers_at(([127, 0, 0, 1], 9).into(), witty_client::FindRules { quiet: true, ..Default::default() });
        let mut text = Text::default();
        // A new install opens the start page: the sign-in form is one press from it.
        app.act(Action::App("enter-address"), &mut Ask::default());
        let scene = app.scene(&VIEW, None, &mut text);
        Self { app, mock, player, woken, text, scene, folder, pressed: Vec::new() }
    }

    fn sign_in(&mut self) {
        let address = self.mock.url();
        for (label, typed) in [("Server address", address.as_str()), ("Name", NAME), ("Password", PASSWORD)] {
            let field = |access: &witty_scene::Access| access.role == Role::TextField && access.label == label;
            let node = self.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(field)).unwrap().id;
            assert!(self.app.event(Event::Type(node, typed.into()), &mut Ask::default()));
        }
        self.press("Sign in");
        self.until("Home", |sam| sam.shows("Your libraries"));
    }

    fn does<T>(&mut self, work: impl FnOnce(&mut Client, &mut Ask) -> T) -> T {
        let mut ask = Ask::default();
        let out = work(&mut self.app, &mut ask);
        self.pressed.extend(ask.pressing());
        self.scene = self.app.scene(&VIEW, Some(&self.scene), &mut self.text);
        out
    }

    fn until(&mut self, what: &str, there: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            self.does(|app, ask| app.wake(ask));
            if there(self) {
                return;
            }
            assert!(Instant::now() < end, "never {what}: {:?}", self.words());
            let _ = self.woken.recv_timeout(Duration::from_millis(20));
        }
    }

    fn words(&self) -> Vec<&str> {
        self.scene.nodes.iter().filter_map(|node| Some(node.access.as_ref()?.label.as_str())).collect()
    }

    fn shows(&self, words: &str) -> bool {
        self.words().iter().any(|said| said.starts_with(words))
    }

    fn press(&mut self, label: &str) {
        let said = |access: &witty_scene::Access| access.role != Role::Text && access.label.starts_with(label);
        let node = self.scene.nodes.iter().find(|node| node.action.is_some() && node.access.as_ref().is_some_and(said));
        let action = node.and_then(|node| node.action.clone());
        let action = action.unwrap_or_else(|| panic!("no {label} among {:?}", self.words()));
        self.does(|app, ask| app.act(action, ask));
    }

    fn goes(&mut self, route: &str) {
        self.does(|app, ask| app.act(Action::Navigate(route.into()), ask));
    }
}

impl Person {
    /// Types a code on the watch party screen and joins with it.
    fn joins(&mut self) {
        self.goes("/party");
        self.until("the line for a code", |sam| sam.shows("Code or link"));
        let field = |access: &witty_scene::Access| access.role == Role::TextField && access.label == "Code or link";
        let node = self.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(field)).unwrap().id;
        self.does(|app, ask| app.event(Event::Type(node, "ABC234".into()), ask));
        self.press("Join the party");
        self.until("the room", |sam| sam.shows("Leave the party"));
    }

    fn seats(&self, room: &str) -> usize {
        self.mock.party_seen(room)["members"].as_array().map_or(0, Vec::len)
    }
}

#[test]
fn a_code_joins_and_leaving_gives_the_seat_back() {
    let mut sam = Person::new();
    let room = sam.mock.party_room("Ana", "Evening", &["1"], None);
    sam.joins();
    assert_eq!(sam.seats(&room), 2);
    sam.press("Leave the party");
    sam.until("out of it", |sam| sam.seats(&room) == 1);
}

#[test]
fn a_link_joins_by_its_code_or_by_its_secret() {
    for link in ["/party/ABC234", "/party/ABC234#invite=made-up-party-secret"] {
        let mut sam = Person::new();
        let room = sam.mock.party_room("Ana", "Evening", &["1"], None);
        sam.goes(link);
        sam.until("the room", |sam| sam.shows("Leave the party"));
        assert_eq!(sam.seats(&room), 2);
    }
}

#[test]
fn the_host_leaving_hands_the_party_over() {
    let mut sam = Person::new();
    let room = sam.mock.party_room("Ana", "Evening", &["1"], None);
    sam.joins();
    assert!(!sam.shows("End party for everyone"));
    sam.mock.party_leaves(&room, "host");
    sam.until("the host", |sam| sam.shows("End party for everyone"));
    sam.mock.party_joins(&room, "Kim");
    sam.until("the newcomer", |sam| sam.shows("Kim"));
    sam.press("Kim");
    sam.press("Make Kim the host");
    sam.until("handed over", |sam| sam.mock.party_seen(&room)["hostId"] == "Kim");
    sam.until("a guest again", |sam| !sam.shows("End party for everyone"));
}

#[test]
fn a_host_who_ends_it_takes_it_from_everyone() {
    let mut sam = Person::new();
    let room = sam.mock.party_room("Ana", "Evening", &["1"], None);
    sam.joins();
    sam.mock.party_leaves(&room, "host");
    sam.until("the host", |sam| sam.shows("End party for everyone"));
    sam.press("End party for everyone");
    sam.press("End party");
    sam.until("gone", |sam| sam.mock.party_seen(&room).is_null());
}
