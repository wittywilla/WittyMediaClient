//! Help and diagnostics, as a person meets them: the app's log, the connection check, crash reports, and the errors sent to
//! the server. The whole app against the made-up server, with no window, no player, and a clipboard that only listens.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, MutexGuard, Once, PoisonError};
use std::time::{Duration, Instant};

use witty_client::{Client, Outside};
use witty_mock_server::{Mock, NAME, PASSWORD};
use witty_paint::Text;
use witty_scene::{Access, Action, Insets, NodeId, Paint, Role, Scene};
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

const VIEW: Viewport = Viewport {
    size: (393.0, 852.0),
    scale: 1.0,
    insets: Insets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
    tv: false,
    comfort: witty_shell::Comfort::USUAL,
};

/// Hears what is copied, saved or shown, and does none of it.
struct Listener {
    heard: Mutex<Vec<String>>,
}

impl Listener {
    fn said(&self) -> Vec<String> {
        self.heard.lock().unwrap().clone()
    }
}

impl Outside for Listener {
    fn can_copy(&self) -> bool {
        true
    }

    fn can_share(&self) -> bool {
        false
    }

    fn can_show_folder(&self) -> bool {
        true
    }

    fn copy(&self, words: &str) -> Result<(), String> {
        self.heard.lock().unwrap().push(format!("copy {words}"));
        Ok(())
    }

    fn share(&self, _: &str, _: &str) -> Result<(), String> {
        Err("no share sheet".into())
    }

    fn show_folder(&self, folder: &std::path::Path) -> Result<(), String> {
        self.heard.lock().unwrap().push(format!("folder {}", folder.display()));
        Ok(())
    }
}

static LISTENER: Listener = Listener { heard: Mutex::new(Vec::new()) };

struct Person {
    app: Client,
    mock: Mock,
    woken: Receiver<()>,
    text: Text,
    scene: Scene,
    folder: PathBuf,
    /// Reports go to one server for the whole process, as an app has one, so these journeys take turns.
    _turn: MutexGuard<'static, ()>,
}

impl Drop for Person {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn words(scene: &Scene) -> Vec<&str> {
    scene.nodes.iter().filter_map(|node| Some(node.access.as_ref()?.label.as_str())).collect()
}

fn drawn(scene: &Scene, said: &str) -> bool {
    scene.nodes.iter().any(|node| matches!(&node.paint, Paint::Text { text, .. } if text.contains(said)))
}

fn home(scene: &Scene) -> bool {
    words(scene).contains(&"Your libraries")
}

impl Person {
    fn new() -> Self {
        static TURN: Mutex<()> = Mutex::new(());
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        static COUNT: AtomicU32 = AtomicU32::new(0);
        static ONCE: Once = Once::new();
        ONCE.call_once(|| witty_client::replace_outside(&LISTENER));
        let folder = std::env::temp_dir().join(format!(
            "witty-diagnostics-journey-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        // A device that has used this server before already trusts it.
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("trusted.json"), mock.trusted_file()).unwrap();
        let (wake, woken) = channel();
        let waker = Waker::new(move || {
            let _ = wake.send(());
        });
        let mut app = Client::new(&waker, Err("no player".into()), Some(folder.clone()));
        let mut text = Text::default();
        // A new install opens the start page: these journeys start at the sign-in form.
        app.show_sign_in_form();
        let scene = read(&mut app, &VIEW, None, &mut text);
        Self { app, mock, woken, text, scene, folder, _turn: turn }
    }

    fn look(&mut self) {
        self.scene = read(&mut self.app, &VIEW, Some(&self.scene), &mut self.text);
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

    fn press(&mut self, label: &str) {
        let said = |access: &Access| access.role != Role::Text && access.label.starts_with(label);
        let action = self.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(said));
        let action = action.and_then(|node| node.action.clone());
        let action = action.unwrap_or_else(|| panic!("no {label} among {:?}", words(&self.scene)));
        self.app.act(action, &mut Ask::default());
        self.look();
    }

    fn type_in(&mut self, label: &str, said: &str) {
        let field = self.scene.nodes.iter().find(|node| {
            node.access.as_ref().is_some_and(|access| access.role == Role::TextField && access.label == label)
        });
        let field: NodeId = field.unwrap().id;
        assert!(self.app.event(Event::Type(field, said.into()), &mut Ask::default()));
    }

    fn signs_in(&mut self) {
        let address = self.mock.url();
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

    fn log_lines(&self, lines: &str) {
        let logs = self.folder.join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("client.log"), lines).unwrap();
    }

    fn until_sent(&self, needle: &str) -> String {
        let end = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(found) = self
                .mock
                .sent()
                .into_iter()
                .find(|sent| sent.starts_with("POST /api/v2/logs/client") && sent.contains(needle))
            {
                return found;
            }
            assert!(Instant::now() < end, "never sent {needle}: {:?}", self.mock.sent());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[test]
fn the_log_is_reached_from_settings_read_copied_and_filtered_and_back_returns_to_where_it_was() {
    let mut sam = Person::new();
    sam.log_lines(
        "2026-12-18T10:00:00Z  INFO witty_client::api: first made-up line\n\
         2026-12-18T10:00:01Z  INFO witty_client::connecting: Reach the server: Passed\n\
         2026-12-18T10:00:02Z  WARN witty_client::keep: a third line with token=abc123\n",
    );
    sam.signs_in();
    sam.go("native:settings");
    sam.until("Settings", |scene| words(scene).iter().any(|said| said.starts_with("Help and diagnostics")));
    sam.press("Help and diagnostics");
    for node in sam.scene.nodes.iter().filter(|node| node.access.as_ref().is_some_and(|a| a.label.contains("WittyMediaClient "))) {
        eprintln!("DEBUG {:?} {:?}", node.paint, node.access);
    }
    sam.until("the help page", |scene| drawn(scene, "WittyMediaClient"));
    sam.press("This app's log");
    sam.until("the log", |scene| drawn(scene, "first made-up line"));
    // Keys and passwords are out even of a file that has them.
    sam.press("Copy");
    let heard = LISTENER.said();
    let copied = heard.iter().rev().find(|said| said.starts_with("copy ")).expect("something was copied");
    assert!(copied.contains("first made-up line") && copied.contains("App: WittyMediaClient"), "{copied}");
    assert!(!copied.contains("abc123"), "{copied}");
    // Only the connecting lines, and everything again.
    sam.press("Show only connecting");
    assert!(drawn(&sam.scene, "Reach the server: Passed") && !drawn(&sam.scene, "first made-up line"));
    sam.press("Show everything");
    assert!(drawn(&sam.scene, "first made-up line"));
    sam.press("Open logs folder");
    assert!(LISTENER.said().iter().any(|said| said.starts_with("folder ") && said.ends_with("logs")));
    // Saved in the app's own folder, never the person's.
    sam.press("Save as a file");
    let saved = sam.folder.join("exports").join("WittyMediaClient log.txt");
    assert!(saved.exists(), "{saved:?}");
    // Back goes one page at a time, then to the settings it was opened from.
    sam.back();
    sam.until("the help page", |scene| drawn(scene, "When something goes wrong"));
    sam.back();
    sam.until("Settings", |scene| words(scene).iter().any(|said| said.starts_with("Help and diagnostics")));
}

#[test]
fn the_connection_check_follows_every_step_to_the_server_and_its_report_is_copied_without_a_key() {
    let mut sam = Person::new();
    sam.signs_in();
    sam.go("native:connection-check");
    sam.until("the check to end", |scene| drawn(scene, "Every step that could be checked passed."));
    assert!(drawn(&sam.scene, "1. Find the server's address: Passed"), "{:?}", words(&sam.scene));
    assert!(drawn(&sam.scene, "2. Reach the server: Passed"));
    assert!(drawn(&sam.scene, "3. Make the secure connection: Skipped"));
    assert!(drawn(&sam.scene, "4. Ask what the server is: Passed"));
    assert!(drawn(&sam.scene, "5. Check the sign-in: Passed"));
    assert!(drawn(&sam.scene, "6. Open the live updates: Passed"));
    sam.press("Copy");
    let heard = LISTENER.said();
    let report = heard.iter().rev().find(|said| said.contains("connection check")).expect("the report was copied");
    assert!(
        report.contains("Every step that could be checked passed.") && report.contains(&sam.mock.url()),
        "{report}"
    );
    assert!(!report.contains("Bearer"), "{report}");
    // The steps are in the log too, as the connecting log.
    sam.press("Try again");
    sam.until("the check to end again", |scene| drawn(scene, "Every step that could be checked passed."));
}

#[test]
fn a_server_that_is_away_stops_the_check_at_reaching_it_and_says_what_to_try() {
    let mut sam = Person::new();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    sam.type_in("Server address", &format!("http://127.0.0.1:{port}"));
    sam.go("native:connection-check");
    sam.until("where it stopped", |scene| drawn(scene, "It stopped at: reach the server."));
    assert!(drawn(&sam.scene, "What to try:"), "{:?}", words(&sam.scene));
    assert!(drawn(&sam.scene, "5. Check the sign-in: Skipped"));
    // Back is the connect screen again, with what was typed.
    sam.back();
    sam.until("the connect screen", |scene| words(scene).contains(&"Server address"));
}

#[test]
fn a_crash_is_found_read_and_sent_to_the_server_only_once_the_person_agreed() {
    let mut sam = Person::new();
    let crashes = sam.folder.join("crashes");
    std::fs::create_dir_all(&crashes).unwrap();
    std::fs::write(
        crashes.join("crash-1000.txt"),
        "WittyMediaClient crash report\nWhat: made-up fault at made_up.rs:3\n\nsent token=abc123\n",
    )
    .unwrap();
    sam.signs_in();
    sam.go("native:diagnostics");
    sam.until("the page", |scene| drawn(scene, "The app stopped unexpectedly last time."));
    sam.press("Crash reports");
    sam.until("the list", |scene| drawn(scene, "made-up fault at made_up.rs:3"));
    sam.press("1970-01-01");
    sam.until("the report", |scene| drawn(scene, "sent token=hidden"));
    // Nothing goes before the person agrees.
    sam.press("Send to the server");
    assert!(drawn(&sam.scene, "Turn on error reports"), "{:?}", words(&sam.scene));
    assert!(sam.mock.sent().iter().all(|sent| !sent.starts_with("POST /api/v2/logs/client")));
    sam.back();
    sam.back();
    sam.press("Error reports");
    sam.press("Send error reports to this server");
    let sent = sam.until_sent("made-up fault");
    assert!(sent.contains("\"kind\":\"crash\"") && sent.contains("\"events\""), "{sent}");
    assert!(!sent.contains("abc123"), "{sent}");
    assert!(sam.folder.join("crashes").join("crash-1000.sent.txt").exists());
    // The choice is kept on this device.
    assert!(std::fs::read_to_string(sam.folder.join("diagnostics.json")).unwrap().contains("true"));
    // The log goes when it is asked for, in parts.
    sam.log_lines("2026-12-18T10:00:00Z  INFO witty_client::api: a line for the server\n");
    sam.back();
    sam.press("This app's log");
    sam.until("the log", |scene| drawn(scene, "a line for the server"));
    sam.press("Send to the server");
    sam.until_sent("a line for the server");
}
