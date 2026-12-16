//! The whole app against a made-up server, with no window and nothing that makes a sound.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use witty_client::Client;
use witty_mock_server::{Mock, NAME, PASSWORD};
use witty_paint::Text;
use witty_player::{Player, State, Status};
use witty_scene::{Access, Insets, NodeId, Paint, Role, Scene};
use witty_shell::{App, Ask, Event, RawWindowHandle, Viewport, Waker};

/// Plays nothing, and says it does.
#[derive(Clone, Default)]
struct Silent(Arc<Mutex<(Status, Vec<String>)>>);

impl Silent {
    fn note(&mut self, what: String, state: State) {
        let mut held = self.0.lock().unwrap();
        held.0.state = state;
        held.1.push(what);
    }
}

impl Player for Silent {
    fn attach(&mut self, _: RawWindowHandle) {}

    fn open(&mut self, url: &str, start: f64) -> Result<(), String> {
        self.note(format!("open {url}"), State::Playing);
        self.0.lock().unwrap().0 = Status { position: start + 8.0, duration: Some(20.0), state: State::Playing };
        Ok(())
    }

    fn place(&mut self, _: f64, _: f64, _: f64, _: f64, _: f64) {}

    fn play(&mut self) {
        self.note("play".into(), State::Playing);
    }

    fn pause(&mut self) {
        self.note("pause".into(), State::Paused);
    }

    fn seek(&mut self, seconds: f64) {
        self.0.lock().unwrap().0.position = seconds;
    }

    fn mute(&mut self, _: bool) {}

    fn stop(&mut self) {
        self.note("stop".into(), State::Loading);
    }

    fn status(&self) -> Status {
        self.0.lock().unwrap().0
    }
}

struct Person {
    app: Client,
    server: Mock,
    player: Silent,
    woken: Receiver<()>,
    text: Text,
    scene: Scene,
}

const VIEW: Viewport = Viewport {
    size: (393.0, 852.0),
    scale: 1.0,
    insets: Insets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
    tv: false,
};

impl Person {
    fn new() -> Self {
        let (wake, woken) = channel();
        let player = Silent::default();
        let waker = Waker::new(move || {
            let _ = wake.send(());
        });
        let mut app = Client::new(&waker, Ok(Box::new(player.clone())));
        let mut text = Text::default();
        let scene = app.scene(&VIEW, None, &mut text);
        Self { app, server: Mock::start("127.0.0.1:0", None).unwrap(), player, woken, text, scene }
    }

    fn look(&mut self) {
        self.scene = self.app.scene(&VIEW, Some(&self.scene), &mut self.text);
    }

    /// Waits for something to be on the screen, as a person would.
    fn until(&mut self, what: &str, there: impl Fn(&Scene) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            self.look();
            if there(&self.scene) {
                return;
            }
            assert!(Instant::now() < end, "never saw {what}, only {:?}", words(&self.scene));
            let _ = self.woken.recv_timeout(Duration::from_millis(100));
            self.app.wake(&mut Ask::default());
        }
    }

    /// Finds something by what a screen reader says, and uses it.
    fn press(&mut self, label: &str) {
        let said = |access: &Access| access.role != Role::Text && access.label.starts_with(label);
        let node = self.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(said));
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

    fn saw(&self, request: &str) -> bool {
        self.server.seen().iter().any(|seen| seen == request)
    }
}

fn words(scene: &Scene) -> Vec<&str> {
    scene.nodes.iter().filter_map(|node| Some(node.access.as_ref()?.label.as_str())).collect()
}

fn home(scene: &Scene) -> bool {
    words(scene).contains(&"Your libraries")
}

#[test]
fn someone_signs_in_and_plays_a_film() {
    let mut sam = Person::new();
    let address = sam.server.url();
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
    let (_, done) = sam.player.0.lock().unwrap().clone();
    assert!(done[0].starts_with(&format!("open {address}/api/media/film.mp4")), "{done:?}");

    sam.press("Pause");
    sam.until("that it's paused", |scene| words(scene).contains(&"Play"));
    assert!(sam.app.event(Event::Back, &mut Ask::default()));
    sam.until("Home again", home);
    let end = Instant::now() + Duration::from_secs(10);
    while !(sam.saw("DELETE /api/v2/playbacks/made-up-playback") && sam.saw("PUT /api/v2/items/101/progress")) {
        assert!(Instant::now() < end, "the server wasn't told: {:?}", sam.server.seen());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_code_signs_in_without_a_password() {
    let mut tv = Person::new();
    let address = tv.server.url();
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
