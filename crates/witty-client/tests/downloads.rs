//! Titles kept on this device, from asking for one to playing it with no server: the whole app against the made-up server,
//! with a made-up film, a silent player, and no window.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use witty_client::Client;
use witty_client::engine::{Engine, Kind, State, Status, Track};
use witty_mock_server::{Mock, NAME, PASSWORD};
use witty_paint::Text;
use witty_scene::{Access, Action, Insets, NodeId, Role, Scene};
use witty_shell::{App, Ask, Event, Viewport, Waker};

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

/// A film that is not one byte over and over.
fn film() -> Vec<u8> {
    (0..300_000_u32).map(|at| (at.wrapping_mul(2_654_435_761) >> 24) as u8).collect()
}

#[derive(Default)]
struct Told {
    status: Status,
    done: Vec<String>,
}

/// Plays nothing, and says it does.
#[derive(Clone, Default)]
struct Silent(Arc<Mutex<Told>>);

impl Silent {
    fn told(&self) -> Vec<String> {
        self.0.lock().unwrap().done.clone()
    }
}

impl Engine for Silent {
    fn open(&mut self, url: &str, start: f64) -> Result<(), String> {
        let mut held = self.0.lock().unwrap();
        held.done.push(format!("open {url} at {start}"));
        held.status = Status { position: start + 8.0, duration: Some(20.0), state: State::Playing };
        Ok(())
    }

    fn play(&mut self) {}
    fn pause(&mut self) {}
    fn seek(&mut self, seconds: f64) {
        self.0.lock().unwrap().status.position = seconds;
    }
    fn mute(&mut self, _: bool) {}
    fn tracks(&self, _: Kind) -> Vec<Track> {
        Vec::new()
    }
    fn select(&mut self, _: Kind, _: Option<i64>) {}
    fn set_speed(&mut self, _: f64) {}
    fn speed(&self) -> f64 {
        1.0
    }
    fn stop(&mut self) {
        self.0.lock().unwrap().done.push("stop".into());
    }
    fn status(&self) -> Status {
        self.0.lock().unwrap().status
    }
}

const DESKTOP: Viewport = Viewport {
    size: (1280.0, 800.0),
    scale: 1.0,
    insets: Insets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
    tv: false,
    comfort: witty_shell::Comfort::USUAL,
};

const VIEW: Viewport = Viewport {
    size: (393.0, 852.0),
    scale: 1.0,
    insets: Insets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
    tv: false,
    comfort: witty_shell::Comfort::USUAL,
};

struct Person {
    app: Client,
    mock: Option<Mock>,
    player: Silent,
    woken: Receiver<()>,
    text: Text,
    scene: Scene,
    view: Viewport,
    folder: PathBuf,
}

impl Drop for Person {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn words(scene: &Scene) -> Vec<&str> {
    scene.nodes.iter().filter_map(|node| Some(node.access.as_ref()?.label.as_str())).collect()
}

fn has(scene: &Scene, label: &str) -> bool {
    scene.nodes.iter().any(|node| node.access.as_ref().is_some_and(|access| access.label.starts_with(label)))
}

fn home(scene: &Scene) -> bool {
    words(scene).contains(&"Your libraries")
}

impl Person {
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "witty-downloads-journey-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let mock = Mock::start("127.0.0.1:0", Some(film())).unwrap();
        // A device that has used this server before already trusts it.
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("trusted.json"), mock.trusted_file()).unwrap();
        let (app, woken, player) = Self::open(&folder);
        let mut text = Text::default();
        let mut app = app;
        // A new install opens the start page: the sign-in form is one press from it.
        app.act(Action::App("enter-address"), &mut Ask::default());
        let scene = read(&mut app, &VIEW, None, &mut text);
        Self { app, mock: Some(mock), player, woken, text, scene, view: VIEW, folder }
    }

    fn open(folder: &std::path::Path) -> (Client, Receiver<()>, Silent) {
        let (wake, woken) = channel();
        let player = Silent::default();
        let waker = Waker::new(move || {
            let _ = wake.send(());
        });
        (Client::new(&waker, Ok(Box::new(player.clone())), Some(folder.to_path_buf())), woken, player)
    }

    fn mock(&self) -> &Mock {
        self.mock.as_ref().expect("the server is away")
    }

    fn restart(&mut self) {
        (self.app, self.woken, self.player) = Self::open(&self.folder);
        self.scene = read(&mut self.app, &self.view, None, &mut self.text);
    }

    fn look(&mut self) {
        self.scene = read(&mut self.app, &self.view, Some(&self.scene), &mut self.text);
    }

    fn until(&mut self, what: &str, there: impl Fn(&Scene) -> bool) {
        let end = Instant::now() + Duration::from_secs(25);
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

    fn type_in(&mut self, label: &str, said: &str) {
        let field = self.scene.nodes.iter().find(|node| {
            node.access.as_ref().is_some_and(|access| access.role == Role::TextField && access.label == label)
        });
        let field: NodeId = field.unwrap().id;
        assert!(self.app.event(Event::Type(field, said.into()), &mut Ask::default()));
    }

    /// Uses what a screen reader says starts like this.
    fn press(&mut self, label: &str) {
        let said = |access: &Access| access.role != Role::Text && access.label.starts_with(label);
        let action = self.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(said));
        let action = action.and_then(|node| node.action.clone());
        let action = action.unwrap_or_else(|| panic!("no {label} among {:?}", words(&self.scene)));
        self.app.act(action, &mut Ask::default());
        self.look();
    }

    /// Uses what a screen reader says is exactly this.
    fn press_exactly(&mut self, label: &str) {
        let said = |access: &Access| access.role == Role::Button && access.label == label;
        let action = self.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(said));
        let action = action.and_then(|node| node.action.clone());
        let action = action.unwrap_or_else(|| panic!("no {label} among {:?}", words(&self.scene)));
        self.app.act(action, &mut Ask::default());
        self.look();
    }

    fn signs_in(&mut self) {
        let address = self.mock().url();
        self.type_in("Server address", &address);
        self.type_in("Name", NAME);
        self.type_in("Password", PASSWORD);
        self.press("Sign in");
        self.until("Home", home);
    }

    fn go(&mut self, route: &str) {
        self.app.act(Action::Navigate(route.into()), &mut Ask::default());
        self.look();
    }

    fn back(&mut self) {
        assert!(self.app.event(Event::Back, &mut Ask::default()));
        self.look();
    }

    /// Opens a title's page, asks to keep it, and chooses the first size. Ends on the list.
    fn keeps_a_film(&mut self) {
        self.go("/item/101");
        self.until("the title's page", |scene| has(scene, "Download"));
        self.press_exactly("Download");
        self.until("the sizes", |scene| has(scene, "Keep Original"));
        self.press("Keep Original");
        self.until("the list", |scene| has(scene, "Film 1, "));
    }

    /// Waits for the copy to be all there.
    fn until_kept(&mut self) {
        self.until("the copy to be kept", |scene| has(scene, "Play Film 1"));
    }

    /// Ends the server, and starts the app again, as a device with no network does.
    fn goes_offline(&mut self) -> String {
        let address = self.mock().url();
        self.mock = None;
        std::thread::sleep(Duration::from_millis(200));
        self.restart();
        address
    }
}

#[test]
fn a_title_is_kept_from_its_page_and_played_when_the_server_is_away() {
    let mut sam = Person::new();
    sam.signs_in();
    sam.keeps_a_film();
    // The sizes the server offered were asked, and the page's Download was the way in.
    assert!(sam.mock().seen().iter().any(|seen| seen == "GET /api/v2/offline/items/101"));
    sam.until_kept();
    assert!(has(&sam.scene, "Film 1, 300 KB"), "{:?}", words(&sam.scene));
    assert!(drawn(&sam.scene, "300 KB on this device"), "{:?}", words(&sam.scene));
    // Nothing of it is in the person's own folders: only the app's, under `downloads`.
    let kept: Vec<_> = std::fs::read_dir(sam.folder.join("downloads")).unwrap().filter_map(Result::ok).collect();
    assert!(kept.iter().any(|entry| entry.file_name().to_string_lossy().ends_with(".mp4")));

    let address = sam.goes_offline();
    // No server answers: the app opens on what is kept, saying so, and can try again.
    sam.until("what is kept", |scene| has(scene, "Play Film 1") && has(scene, "Try again"));
    assert!(drawn(&sam.scene, "What is kept on this device is below."), "{:?}", words(&sam.scene));
    assert!(!has(&sam.scene, "Back"), "there's nowhere to go back to");
    sam.press("Play Film 1");
    // The player reads its place once a second.
    sam.until("the place", |scene| drawn(scene, "0:13"));
    let told = sam.player.told();
    assert!(told.iter().any(|said| said.starts_with("open file://") && said.contains(".mp4")), "{told:?}");
    // Where it was left starts from where the server said it was, and what is played goes on from there.
    assert!(told.iter().any(|said| said.ends_with(" at 5")), "{told:?}");
    sam.back();
    sam.until("the list again", |scene| has(scene, "Film 1, ") && has(scene, "Try again"));
    assert!(drawn(&sam.scene, "Place not sent yet"), "{:?}", words(&sam.scene));

    // The server comes back: trying again signs in, and where it was left is sent.
    let again = Mock::start(address.trim_start_matches("http://"), Some(film())).unwrap();
    sam.press("Try again");
    sam.until("Home", home);
    let end = Instant::now() + Duration::from_secs(10);
    while !again.sent().iter().any(|sent| sent.starts_with("PUT /api/v2/items/101/progress") && sent.contains("13000"))
    {
        assert!(Instant::now() < end, "never sent: {:?}", again.sent());
        std::thread::sleep(Duration::from_millis(20));
    }
    sam.go("native:downloads");
    sam.until("the list with its place sent", |scene| has(scene, "Film 1, ") && !drawn(scene, "Place not sent yet"));
    sam.mock = Some(again);
}

#[test]
fn a_child_does_not_get_a_copy_whose_marked_parts_are_not_known() {
    let mut kit = Person::new();
    kit.signs_in();
    kit.keeps_a_film();
    kit.until_kept();
    kit.goes_offline();
    // The made-up server lets no child keep anything, so the one who did becomes one here.
    for server in std::fs::read_dir(kit.folder.join("servers")).unwrap().filter_map(Result::ok) {
        for file in std::fs::read_dir(server.path()).unwrap().filter_map(Result::ok) {
            let held = std::fs::read_to_string(file.path()).unwrap_or_default();
            if held.contains(r#""grown_up":true"#) {
                std::fs::write(file.path(), held.replace(r#""grown_up":true"#, r#""grown_up":false"#)).unwrap();
            }
        }
    }
    let index = kit.folder.join("downloads").join("index.json");
    let marked = |marks: serde_json::Value| {
        let mut held: serde_json::Value = serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
        held["items"][0]["marks"] = marks;
        std::fs::write(&index, held.to_string()).unwrap();
    };
    let opened = |kit: &Person| kit.player.told().iter().any(|said| said.starts_with("open"));

    // The filters were never read, so everything marked is left out, and what is marked isn't known.
    marked(serde_json::Value::Null);
    kit.restart();
    kit.until("what is kept", |scene| has(scene, "Play Film 1"));
    kit.press("Play Film 1");
    kit.until("why not", |scene| drawn(scene, "doesn't say which parts"));
    assert!(!opened(&kit));

    // Known, it plays, but for the part that is marked: left at 5 seconds, it goes on after it.
    marked(serde_json::json!([{"category": "violence", "severity": 1, "startMs": 4000, "endMs": 7000, "action": "warn"}]));
    kit.restart();
    kit.until("what is kept", |scene| has(scene, "Play Film 1"));
    kit.press("Play Film 1");
    assert!(opened(&kit) && kit.player.told().iter().any(|said| said.ends_with(" at 7")), "{:?}", kit.player.told());
}

/// Whether some text on the screen has these words in it.
fn drawn(scene: &Scene, words: &str) -> bool {
    scene.nodes.iter().any(|node| matches!(&node.paint, witty_scene::Paint::Text { text, .. } if text.contains(words)))
}

#[test]
fn the_list_is_reached_from_the_menu_and_back_goes_to_where_it_was_opened() {
    let mut sam = Person::new();
    sam.signs_in();
    sam.go("native:downloads");
    sam.until("the list", |scene| has(scene, "Downloads") && drawn(scene, "Nothing is kept on this device yet"));
    sam.press("Back");
    sam.until("Home again", home);
}

#[test]
fn with_nothing_kept_and_no_server_the_app_still_opens_on_the_list_and_signing_in_is_one_press_away() {
    let mut sam = Person::new();
    sam.signs_in();
    let address = sam.goes_offline();
    sam.until("the list", |scene| has(scene, "Try again") && drawn(scene, "Nothing is kept on this device yet"));
    // The server is back.
    let again = Mock::start(address.trim_start_matches("http://"), Some(film())).unwrap();
    sam.press("Try again");
    sam.until("Home", home);
    sam.mock = Some(again);
}

#[test]
fn a_download_is_paused_resumed_and_deleted_with_buttons_that_name_the_title() {
    let mut sam = Person::new();
    sam.signs_in();
    sam.mock().throttle(80);
    sam.keeps_a_film();
    // Pausing before the first piece is asked for would pause nothing: wait for the film to be coming.
    let end = Instant::now() + Duration::from_secs(20);
    while sam.mock().ranges().is_empty() {
        assert!(Instant::now() < end, "the film was never asked for");
        std::thread::sleep(Duration::from_millis(10));
    }
    sam.until("some of it", |scene| has(scene, "Pause Film 1") && drawn(scene, "%"));
    sam.press("Pause Film 1");
    sam.until("the pause", |scene| has(scene, "Resume Film 1"));
    assert!(drawn(&sam.scene, "Paused at"), "{:?}", words(&sam.scene));
    sam.mock().throttle(0);
    sam.press("Resume Film 1");
    sam.until_kept();
    assert!(sam.mock().ranges().len() >= 2, "{:?}", sam.mock().ranges());
    sam.press("Delete Film 1");
    sam.until("an empty list", |scene| drawn(scene, "Nothing is kept on this device yet"));
    let left: Vec<_> = std::fs::read_dir(sam.folder.join("downloads")).unwrap().filter_map(Result::ok).collect();
    assert_eq!(left.len(), 1, "only the index is left");
}

#[test]
fn a_profile_that_may_not_keep_downloads_is_told() {
    let mut sam = Person::new();
    sam.signs_in();
    sam.mock().downloads_off(true);
    sam.app.act(Action::Navigate("native:download/102".into()), &mut Ask::default());
    sam.until("the reason", |scene| drawn(scene, "turned off"));
    sam.press("Cancel");
    sam.until("the page", |scene| !drawn(scene, "turned off"));
}

#[test]
fn every_control_of_the_list_and_the_sizes_can_be_reached_and_is_named() {
    let mut sam = Person::new();
    sam.signs_in();
    sam.go("/item/101");
    sam.until("the title's page", |scene| has(scene, "Download"));
    sam.press_exactly("Download");
    sam.until("the sizes", |scene| has(scene, "Keep Original"));
    reachable(&sam.scene);
    assert!(has(&sam.scene, "Keep Smaller"), "{:?}", words(&sam.scene));
    sam.press("Keep Smaller");
    sam.until_kept();
    reachable(&sam.scene);
    // The smaller one is half.
    assert!(has(&sam.scene, "Film 1, 150 KB"), "{:?}", words(&sam.scene));
}

/// Everything that can be focused is named, and everything that does something can be focused.
fn reachable(scene: &Scene) {
    for node in &scene.nodes {
        if node.focus.is_some() {
            assert!(node.access.as_ref().is_some_and(|access| !access.label.is_empty()), "{:?} has no name", node.id);
        }
        if node.action.is_some() {
            assert!(node.focus.is_some(), "{:?} does something and can't be reached by the keys", node.id);
        }
    }
}

#[test]
fn the_servers_menu_entry_opens_the_list() {
    let mut sam = Person::new();
    sam.view = DESKTOP;
    sam.mock().look("classic");
    sam.mock().downloads_in_menu(true);
    sam.signs_in();
    sam.until("the menu", |scene| has(scene, "Downloads"));
    sam.press("Downloads");
    sam.until("the list", |scene| drawn(scene, "Nothing is kept on this device yet"));
    sam.press("Back");
    sam.until("Home again", home);
}
