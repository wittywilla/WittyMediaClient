//! The whole app against a made-up server, with no window and nothing that makes a sound.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use witty_client::Client;
use witty_mock_server::{Mock, NAME, PASSWORD};
use witty_paint::Text;
use witty_player::{Player, State, Status};
use witty_scene::{Access, Action, Insets, NodeId, Paint, Role, Scene};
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

impl Person {
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "witty-journey-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let (app, woken, player) = Self::open(&folder);
        let mut text = Text::default();
        let mut app = app;
        let scene = app.scene(&VIEW, None, &mut text);
        Self { app, server: Mock::start("127.0.0.1:0", None).unwrap(), player, woken, text, scene, folder }
    }

    fn open(folder: &Path) -> (Client, Receiver<()>, Silent) {
        let (wake, woken) = channel();
        let player = Silent::default();
        let waker = Waker::new(move || {
            let _ = wake.send(());
        });
        (Client::new(&waker, Ok(Box::new(player.clone())), Some(folder.to_path_buf())), woken, player)
    }

    /// Closes the app and opens it again, with the same folder.
    fn restart(&mut self) {
        (self.app, self.woken, self.player) = Self::open(&self.folder);
        self.scene = self.app.scene(&VIEW, None, &mut self.text);
    }

    /// How many times Home was asked for.
    fn homes(&self) -> usize {
        self.server.seen().iter().filter(|seen| *seen == "POST /api/v2/screens/home").count()
    }

    /// Waits for what's asked of the server, and for no more than that.
    fn waits_for(&mut self, what: &str, there: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !there(self) {
            assert!(Instant::now() < end, "never {what}: {:?}", self.server.seen());
            let _ = self.woken.recv_timeout(Duration::from_millis(20));
            self.app.wake(&mut Ask::default());
        }
    }

    fn signs_in(&mut self) {
        let address = self.server.url();
        self.type_in("Server address", &address);
        self.type_in("Name", NAME);
        self.type_in("Password", PASSWORD);
        self.press("Sign in");
        self.until("Home", home);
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
        self.server.seen().iter().filter(|seen| seen.starts_with(start)).count()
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

fn asks_to_sign_in(scene: &Scene) -> bool {
    words(scene).contains(&"Server address")
}

#[test]
fn the_sign_in_is_kept_between_starts() {
    let mut sam = Person::new();
    sam.signs_in();
    assert!(sam.folder.join("sign-in.json").exists());

    // The same folder: no typing, no password.
    sam.restart();
    sam.until("Home without typing", home);
    assert!(sam.saw("GET /api/v2/me"));
    assert_eq!(sam.server.seen().iter().filter(|seen| *seen == "POST /api/v2/sessions").count(), 1);

    sam.app.sign_out();
    sam.look();
    assert!(asks_to_sign_in(&sam.scene), "{:?}", words(&sam.scene));
    sam.waits_for("told", |sam| sam.saw("DELETE /api/v2/sessions/current"));
    assert!(!sam.folder.join("sign-in.json").exists());
    sam.restart();
    assert!(asks_to_sign_in(&sam.scene));
}

#[test]
fn a_kept_sign_in_the_server_ended_is_forgotten() {
    let mut sam = Person::new();
    sam.signs_in();
    sam.server.revoke();
    sam.restart();
    sam.until("the sign-in screen", |scene| words(scene).contains(&"You were signed out. Sign in again."));
    assert!(!sam.folder.join("sign-in.json").exists());
}

#[test]
fn live_events_ask_for_home_again() {
    let mut sam = Person::new();
    sam.signs_in();
    assert_eq!(sam.homes(), 1);
    sam.waits_for("connected", |sam| sam.server.resumed().len() == 1);

    // Nothing is done about these yet.
    sam.server.send("tasks");
    sam.server.send("accounts");
    std::thread::sleep(Duration::from_millis(300));
    sam.app.wake(&mut Ask::default());
    assert_eq!(sam.homes(), 1);

    sam.server.send("libraries");
    sam.waits_for("asked again", |sam| sam.homes() == 2);
    sam.until("Home again", home);

    // The network drops: the app comes back, from the last event it saw.
    sam.server.cut();
    sam.waits_for("reconnected", |sam| sam.server.resumed().len() == 2);
    assert_eq!(sam.server.resumed()[1].as_deref(), Some("3"));
    sam.server.send("me");
    sam.waits_for("asked again", |sam| sam.homes() == 3);
    sam.until("Home again", home);

    // The session ends.
    sam.server.revoke();
    sam.until("the sign-in screen", |scene| words(scene).contains(&"You were signed out. Sign in again."));
}

/// Whether a page is on the screen: its ID and route.
fn on(scene: &Scene, page: &str, route: &str) -> bool {
    scene.id == NodeId::of(&format!("page/{page}/{route}"))
}

/// Whether some text on the screen has these words in it.
fn drawn(scene: &Scene, words: &str) -> bool {
    scene.nodes.iter().any(|node| matches!(&node.paint, Paint::Text { text, .. } if text.contains(words)))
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
    let mut sam = Person::new();
    sam.signs_in();
    let card = sam.focus("Film 5, 1995");
    let (home, offset, place) = (sam.scene.id, scrolled(&sam.scene), sam.scene.node(card).unwrap().rect);
    assert!(offset > 0.0, "Home wasn't scrolled");

    sam.press("Film 5, 1995");
    // The page stays up until the next one is there.
    assert_eq!(sam.scene.id, home);
    sam.until("the title's page", |scene| on(scene, "detail", "/item/105"));
    assert!(drawn(&sam.scene, "small crew sets out to find film 5"), "the synopsis isn't there");
    assert!(drawn(&sam.scene, "Made up for tests."), "the tagline isn't there");
    sam.back();
    assert_eq!(sam.scene.id, home);
    assert_eq!(scrolled(&sam.scene), offset);
    assert_eq!(sam.scene.node(card).unwrap().rect, place);
    // The same page, not another one asked for.
    assert_eq!(sam.homes(), 1);
    assert_eq!(sam.asked("POST /api/v2/screens/detail?item=105"), 1);
    // Home is as far back as it goes.
    assert!(!sam.app.event(Event::Back, &mut Ask::default()));
}

#[test]
fn see_all_opens_a_library_and_back_goes_through_each_page() {
    let mut sam = Person::new();
    sam.signs_in();
    sam.press("See all, Recommended for you");
    sam.until("the library", |scene| on(scene, "library", "/library/1"));
    sam.press("Film 2,");
    sam.until("the title's page", |scene| on(scene, "detail", "/item/102"));
    sam.back();
    assert!(on(&sam.scene, "library", "/library/1"));
    sam.back();
    sam.until("Home", home);
    assert_eq!(sam.homes(), 1);
    assert_eq!(sam.asked("POST /api/v2/screens/library?library=1"), 1);
}

#[test]
fn live_events_ask_again_for_the_page_on_screen_and_the_others_when_they_come_back() {
    let mut sam = Person::new();
    sam.signs_in();
    sam.waits_for("connected", |sam| sam.server.resumed().len() == 1);
    go(&mut sam, "/item/104");
    sam.until("the title's page", |scene| on(scene, "detail", "/item/104"));

    sam.server.send("libraries");
    sam.waits_for("asked again", |sam| sam.asked("POST /api/v2/screens/detail?item=104") == 2);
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
fn a_page_that_fails_says_why_and_can_be_tried_again() {
    let mut sam = Person::new();
    sam.signs_in();
    go(&mut sam, "/item/missing");
    assert!(home(&sam.scene), "Home should stay until the answer comes");
    sam.until("what's wrong", |scene| words(scene).contains(&"That isn't here. Go back and try something else."));
    assert!(words(&sam.scene).contains(&"Retry"));
    sam.press("Retry");
    sam.waits_for("asked again", |sam| sam.asked("POST /api/v2/screens/detail?item=missing") == 2);
    sam.until("what's wrong again", |scene| words(scene).contains(&"Retry"));
    sam.back();
    sam.until("Home", home);
    assert_eq!(sam.homes(), 1);
}

#[test]
fn playing_from_a_title_works_as_from_home() {
    let mut sam = Person::new();
    sam.signs_in();
    go(&mut sam, "/item/104");
    sam.until("the title's page", |scene| on(scene, "detail", "/item/104"));
    sam.press("Play");
    sam.until("the player", |scene| scene.nodes.iter().any(|node| node.paint == Paint::Video));
    let (_, done) = sam.player.0.lock().unwrap().clone();
    assert!(done[0].starts_with("open "), "{done:?}");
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
    let before = sam.asked("POST /api/v2/screens");
    for route in ["/tv/watch/lib-4", "/settings", "/nowhere", "https://example.com/"] {
        go(&mut sam, route);
    }
    sam.app.act(Action::Command { op: "watchlist.add".into(), item: "104".into() }, &mut Ask::default());
    sam.look();
    assert!(home(&sam.scene));
    assert_eq!(sam.asked("POST /api/v2/screens"), before);
    assert!(!sam.app.goes_back());
}

#[test]
fn only_a_few_pages_are_kept_and_the_others_are_asked_for_again() {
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
