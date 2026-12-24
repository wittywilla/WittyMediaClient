//! Playing on other devices in the whole app, against a made-up server, with no window and nothing that makes a sound.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use witty_client::Client;
use witty_client::engine::{Engine, Kind, State, Status, Track};
use witty_mock_server::{Mock, NAME, PASSWORD};
use witty_paint::Text;
use witty_scene::{Action, Insets, Role, Scene};
use witty_shell::{App, Ask, Event, NamedKey, Viewport, Waker};

/// Draws the screen, and fails on anything on it that a screen reader would have no words for, so that every screen
/// these tests come to is held to that.
fn read(app: &mut Client, view: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
    let scene = app.scene(view, before, text);
    let spoken = app.dress(scene.clone(), view, before, text);
    let nameless: Vec<_> = witty_shell::unnamed(&spoken)
        .into_iter()
        .filter_map(|id| spoken.node(id).map(|node| (node.rect, node.action.clone())))
        .collect();
    assert!(nameless.is_empty(), "{} has things with no words for a screen reader: {nameless:?}", spoken.title);
    scene
}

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
    commands: u32,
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
    /// Signed in, on Home, and known to the server as a device.
    fn new() -> Self {
        let mut sam = Self::before();
        sam.sign_in();
        sam.until("a channel", |sam| !sam.mock.remote_state().is_null());
        sam
    }

    fn before() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("witty-remote-{}-{count}", std::process::id()));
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
        let scene = read(&mut app, &VIEW, None, &mut text);
        Self { app, mock, player, woken, text, scene, folder, pressed: Vec::new(), commands: 0 }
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
        self.scene = read(&mut self.app, &VIEW, Some(&self.scene), &mut self.text);
        out
    }

    fn until(&mut self, what: &str, there: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            self.does(|app, ask| app.wake(ask));
            if there(self) {
                return;
            }
            assert!(Instant::now() < end, "never {what}: {:?}; it said {}", self.words(), self.mock.remote_state());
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

    /// Another device asks this one to do something. What it is told.
    fn told(&mut self, command: Value) -> Result<(), String> {
        self.commands += 1;
        let id = format!("c{}", self.commands);
        assert!(self.mock.remote_command(&id, command));
        self.until("an answer", |sam| sam.mock.remote_answer(&id).is_some());
        self.mock.remote_answer(&id).unwrap()
    }

    fn says(&mut self, what: &str, is: impl Fn(&Value) -> bool) -> Value {
        self.until(what, |sam| is(&sam.mock.remote_state()));
        self.mock.remote_state()
    }
}

fn den(state: Value) -> Value {
    json!({"id": "den", "name": "Den", "kind": "tv", "userName": NAME, "v": 1, "online": true, "mine": true,
        "title": "Film 5", "stateAt": 1_700_000_000_000_i64, "state": state,
        "capabilities": {"mediaKinds": ["video", "audio"], "features": ["seek", "volume", "queue", "navigate"]}})
}

#[test]
fn a_title_opens_where_a_remote_asks_with_its_tracks_and_obeys() {
    let mut sam = Person::new();
    let known = &sam.mock.remote_announced()[0];
    assert!(known["capabilities"]["mediaKinds"].as_array().unwrap().contains(&json!("dvd-iso")));
    assert_eq!(sam.mock.remote_state()["status"], "idle");
    assert_eq!(sam.told(json!({"type": "pause"})), Err("Nothing is playing there.".into()));
    assert_eq!(sam.told(json!({"type": "stop"})), Ok(()), "nothing to stop is stopped");

    let play = json!({"type": "play", "itemId": "101", "positionSec": 90.0, "audio": "1", "subtitle": "1"});
    assert_eq!(sam.told(play), Ok(()));
    assert_eq!(sam.player.0.lock().unwrap().opened, [90.0], "opened there, not opened and moved");
    let said = sam.says("the tracks", |said| said["audio"] == "1" && said["subtitle"] == "1");
    assert_eq!(
        (&said["itemId"], &said["status"], &said["durationSec"]),
        (&json!("101"), &json!("playing"), &json!(3600.0))
    );
    assert_eq!(said["audioTracks"].as_array().unwrap().len(), 2);
    assert!(said.get("queue").is_none(), "one title is no queue");

    assert_eq!(sam.told(json!({"type": "seek", "bySec": -30.0})), Ok(()));
    assert_eq!(sam.player.status().position, 60.0);
    assert_eq!(sam.told(json!({"type": "pause"})), Ok(()));
    assert_eq!(sam.told(json!({"type": "pause"})), Ok(()), "a second time changes nothing");
    sam.says("the pause", |said| said["status"] == "paused" && said["positionSec"] == 60.0);
    assert_eq!(sam.told(json!({"type": "mute", "muted": true})), Ok(()));
    sam.says("the mute", |said| said["muted"] == true);
    assert_eq!(sam.told(json!({"type": "volume", "level": 0.4})), Ok(()));
    let said = sam.says("the volume", |said| said["volume"] == 0.4);
    assert_eq!(said["muted"], false, "turning it up turns it on");
    assert_eq!(sam.told(json!({"type": "rate", "rate": 1.5})), Ok(()));
    sam.says("the speed", |said| said["rate"] == 1.5);
    assert_eq!(sam.told(json!({"type": "subtitle", "subtitle": "off"})), Ok(()));
    sam.says("no subtitles", |said| said["subtitle"] == "off");
    assert_eq!(sam.told(json!({"type": "audio", "audio": "9"})), Err("That track isn't here.".into()));
    assert_eq!(sam.told(json!({"type": "dance"})), Err("This device can't do that.".into()));

    // What the person does here is said, too.
    sam.does(|app, ask| app.event(Event::PlayPause, ask));
    sam.says("that it goes on", |said| said["status"] == "playing");
    assert_eq!(sam.told(json!({"type": "stop"})), Ok(()));
    sam.says("nothing playing", |said| said["status"] == "idle" && said.get("itemId").is_none());
}

#[test]
fn a_queue_is_stepped_to_both_its_ends() {
    let mut sam = Person::new();
    let play = json!({"type": "play", "queue": ["101", "102", "103"], "queueIndex": 1});
    assert_eq!(sam.told(play), Ok(()));
    let said = sam.says("the queue", |said| said["itemId"] == "102" && said["queueIndex"] == 1);
    assert_eq!(said["queue"], json!(["101", "102", "103"]));
    assert_eq!(sam.told(json!({"type": "next"})), Ok(()));
    sam.says("the third", |said| said["itemId"] == "103" && said["queueIndex"] == 2);
    assert_eq!(sam.told(json!({"type": "next"})), Err("That is the last one.".into()));
    // Some way in, back is to the start of it. From there, to the one before.
    sam.player.clone().seek(50.0);
    assert_eq!(sam.told(json!({"type": "previous"})), Ok(()));
    assert_eq!(sam.player.status().position, 0.0);
    assert_eq!(sam.told(json!({"type": "previous"})), Ok(()));
    sam.says("the second", |said| said["itemId"] == "102");
}

#[test]
fn keys_go_to_the_window_and_home_goes_home() {
    let mut sam = Person::new();
    for key in ["up", "select", "back", "menu"] {
        assert_eq!(sam.told(json!({"type": "navigate", "key": key})), Ok(()));
    }
    assert_eq!(sam.pressed, [NamedKey::ArrowUp, NamedKey::Enter, NamedKey::Escape, NamedKey::ContextMenu]);
    assert_eq!(sam.told(json!({"type": "navigate", "key": "constructor"})), Err("This device can't do that.".into()));
    assert_eq!(sam.told(json!({"type": "navigate", "key": "playpause"})), Err("Nothing is playing there.".into()));
    sam.goes("/remote");
    assert!(sam.shows("Playing on other devices"));
    assert_eq!(sam.told(json!({"type": "navigate", "key": "home"})), Ok(()));
    sam.until("Home", |sam| sam.shows("Your libraries"));
}

#[test]
fn what_plays_here_goes_on_there_and_stops_here_only_once_it_does() {
    let mut sam = Person::new();
    assert_eq!(sam.told(json!({"type": "play", "itemId": "101", "positionSec": 90.0})), Ok(()));
    sam.mock.remote_device(den(json!({"status": "idle"})));
    sam.mock.remote_refuses("The den is asleep.");
    sam.press("Settings");
    sam.press("More");
    sam.press("Play on another device");
    sam.until("the den", |sam| sam.shows("Play on Den"));
    sam.press("Play on Den");
    sam.until("the refusal", |sam| sam.shows("The den is asleep."));
    assert_eq!(sam.player.status().state, State::Playing);

    let (device, command) = sam.mock.remote_asked().remove(0);
    assert_eq!((device.as_str(), &command["type"], &command["itemId"]), ("den", &json!("play"), &json!("101")));
    assert_eq!((&command["positionSec"], &command["audio"]), (&json!(90.0), &json!("0")));
    assert!(command.get("id").is_none());
    // Back is to the film, which never stopped.
    sam.does(|app, ask| app.event(Event::Back, ask));
    assert!(!sam.shows("Play on Den"));
    assert_eq!(sam.player.status().state, State::Playing);
}

#[test]
fn a_device_that_takes_the_title_ends_it_here() {
    let mut sam = Person::new();
    assert_eq!(sam.told(json!({"type": "play", "queue": ["101", "102"]})), Ok(()));
    sam.mock.remote_device(den(json!({"status": "idle"})));
    sam.press("Settings");
    sam.press("More");
    sam.press("Play on another device");
    sam.until("the den", |sam| sam.shows("Play on Den"));
    sam.press("Play on Den");
    sam.until("the page again", |sam| sam.shows("Your libraries"));
    let command = sam.mock.remote_asked().remove(0).1;
    assert_eq!((&command["queue"], &command["queueIndex"]), (&json!(["101", "102"]), &json!(0)));
    sam.says("nothing playing", |said| said["status"] == "idle");
}

#[test]
fn another_device_is_steered_and_what_it_plays_is_moved_here() {
    let mut sam = Person::new();
    let playing = json!({"status": "playing", "itemId": "105", "positionSec": 600.0, "durationSec": 1200.0,
        "volume": 0.5, "queue": ["105", "106"], "queueIndex": 0});
    sam.mock.remote_device(den(playing.clone()));
    sam.goes("/remote");
    sam.until("the den", |sam| sam.shows("Playing Film 5"));
    sam.press("Remote for Den");
    assert!(sam.shows("10:0"), "{:?}", sam.words());
    sam.press("Pause");
    sam.press("Louder");
    sam.until("both", |sam| sam.mock.remote_asked().len() == 2);
    let asked: Vec<Value> = sam.mock.remote_asked().into_iter().map(|(_, command)| command).collect();
    assert!(asked.contains(&json!({"type": "pause"})) && asked.contains(&json!({"type": "volume", "level": 0.6})));
    let mut paused = playing;
    paused["status"] = json!("paused");
    sam.mock.remote_device(den(paused));
    sam.until("the pause", |sam| sam.shows("Paused: Film 5"));
    sam.press("Back");
    sam.press("Move what Den plays");
    sam.until("the move", |sam| sam.mock.remote_asked().len() == 3);
    let (device, command) = sam.mock.remote_asked().remove(2);
    assert_eq!((device.as_str(), command), ("me-1", json!({"type": "cast", "from": "den"})));
}

#[test]
fn turned_off_here_or_by_the_server_this_device_is_in_no_list() {
    let mut sam = Person::new();
    sam.goes("/remote");
    sam.press("Let other devices play here");
    sam.until("gone", |sam| sam.mock.remote_forgotten() == ["me-1"]);
    sam.press("Let other devices play here");
    sam.until("back", |sam| sam.mock.remote_announced().len() == 2);
    sam.mock.remote_allows(true, false);
    sam.until("no devices", |sam| sam.shows("This profile can't play on other devices here."));
    assert_eq!(sam.mock.remote_forgotten().len(), 1, "others may still play here");
    sam.mock.remote_allows(false, false);
    sam.until("gone again", |sam| sam.mock.remote_forgotten().len() == 2);
}

#[test]
fn an_app_that_is_put_away_with_nothing_playing_leaves_and_comes_back() {
    let mut sam = Person::new();
    sam.does(|app, ask| app.event(Event::Hidden, ask));
    sam.until("gone", |sam| sam.mock.remote_forgotten().len() == 1);
    sam.does(|app, ask| app.event(Event::Shown, ask));
    sam.until("back", |sam| sam.mock.remote_announced().len() == 2);
    assert_eq!(sam.told(json!({"type": "play", "itemId": "101"})), Ok(()));
    sam.does(|app, ask| app.event(Event::Hidden, ask));
    assert_eq!(sam.told(json!({"type": "pause"})), Ok(()), "it plays, so it can be steered");
}
