//! Discs in the whole app, against a made-up disc module, with no window and nothing that makes a sound.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use witty_client::Client;
use witty_client::engine::{Engine, State, Status};
use witty_mock_server::{Mock, NAME, PASSWORD};
use witty_paint::Text;
use witty_scene::{Action, Direction, Insets, NodeId, Paint, Rect, Role, Scene};
use witty_shell::{App, Ask, Event, Key, NamedKey, Viewport, Waker};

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

#[derive(Default)]
struct Told {
    status: Status,
    done: Vec<String>,
}

/// Plays nothing, and says it does. A test moves its clock.
#[derive(Clone, Default)]
struct Silent(Arc<Mutex<Told>>);

impl Silent {
    fn note(&self, what: String, state: State) {
        let mut held = self.0.lock().unwrap();
        held.status.state = state;
        held.done.push(what);
    }

    fn told(&self) -> Vec<String> {
        self.0.lock().unwrap().done.clone()
    }

    fn at(&self, position: f64, state: State) {
        let mut held = self.0.lock().unwrap();
        (held.status.position, held.status.state) = (position, state);
    }

    fn position(&self) -> f64 {
        self.0.lock().unwrap().status.position
    }
}

impl Engine for Silent {
    fn open(&mut self, url: &str, start: f64) -> Result<(), String> {
        self.note(format!("open {url} at {start}"), State::Playing);
        self.0.lock().unwrap().status = Status { position: start, duration: Some(3600.0), state: State::Playing };
        Ok(())
    }

    fn play(&mut self) {
        self.note("play".into(), State::Playing);
    }

    fn pause(&mut self) {
        self.note("pause".into(), State::Paused);
    }

    fn seek(&mut self, seconds: f64) {
        let state = self.0.lock().unwrap().status.state;
        self.note(format!("seek {seconds}"), state);
        self.0.lock().unwrap().status.position = seconds;
    }

    fn mute(&mut self, _: bool) {}

    fn stop(&mut self) {
        self.note("stop".into(), State::Loading);
    }

    fn status(&self) -> Status {
        self.0.lock().unwrap().status
    }
}

struct Person {
    app: Client,
    mock: Mock,
    player: Silent,
    /// The one beside it, for songs and clicks.
    beside: Silent,
    woken: Receiver<()>,
    text: Text,
    scene: Scene,
    view: Viewport,
    folder: PathBuf,
    /// What has focus, as the window would have it.
    focus: Option<NodeId>,
    said: Vec<String>,
}

impl Drop for Person {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

const DESK: (f32, f32) = (1280.0, 720.0);

fn view(size: (f32, f32)) -> Viewport {
    Viewport {
        size,
        scale: 1.0,
        insets: Insets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
        tv: false,
        comfort: witty_shell::Comfort::USUAL,
    }
}

impl Person {
    /// Where the scene has the disc's picture.
    fn picture(&self) -> Rect {
        self.scene.nodes.iter().find(|node| node.paint == Paint::Video).expect("the disc's picture").rect
    }

    /// Signed in, on Home, in a window of this size.
    fn at(size: (f32, f32)) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("witty-disc-{}-{count}", std::process::id()));
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("trusted.json"), mock.trusted_file()).unwrap();
        let (wake, woken) = channel();
        let (player, beside) = (Silent::default(), Silent::default());
        let waker = Waker::new(move || {
            let _ = wake.send(());
        });
        let mut app = Client::new(&waker, Ok(Box::new(player.clone())), Some(folder.clone()));
        app.find_servers_at(([127, 0, 0, 1], 9).into(), witty_client::FindRules { quiet: true, ..Default::default() });
        let second = beside.clone();
        app.set_player_maker(move || Ok(Box::new(second.clone())));
        let (mut text, view) = (Text::default(), view(size));
        // A new install opens the start page: these journeys start at the sign-in form.
        app.show_sign_in_form();
        let scene = read(&mut app, &view, None, &mut text);
        let mut sam =
            Self { app, mock, player, beside, woken, text, scene, view, folder, focus: None, said: Vec::new() };
        let address = sam.mock.url();
        for (label, typed) in [("Server address", address.as_str()), ("Name", NAME), ("Password", PASSWORD)] {
            let field = |access: &witty_scene::Access| access.role == Role::TextField && access.label == label;
            let node = sam.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(field)).unwrap().id;
            assert!(sam.app.event(Event::Type(node, typed.into()), &mut Ask::default()));
        }
        sam.press("Sign in");
        sam.until("Home", |sam| sam.shows("Your libraries"));
        sam
    }

    fn new() -> Self {
        Self::at(DESK)
    }

    /// Does something as the window does: what is asked for is said, focused and drawn.
    fn does<T>(&mut self, work: impl FnOnce(&mut Client, &mut Ask) -> T) -> T {
        let mut ask = Ask::default();
        let out = work(&mut self.app, &mut ask);
        self.said.extend(ask.announcing().map(str::to_owned));
        let focus = ask.focusing();
        self.look();
        if let Some(id) = focus.filter(|id| self.scene.node(*id).is_some()) {
            self.focuses(id);
        }
        out
    }

    fn look(&mut self) {
        self.scene = read(&mut self.app, &self.view, Some(&self.scene), &mut self.text);
        if self.focus.is_none_or(|id| self.scene.node(id).is_none_or(|node| node.focus.is_none())) {
            self.focus = self.scene.default_focus;
        }
    }

    fn focuses(&mut self, id: NodeId) {
        self.focus = Some(id);
        self.app.focused(&self.scene, id);
        self.look();
    }

    fn wakes(&mut self) {
        self.does(|app, ask| app.wake(ask));
    }

    fn until(&mut self, what: &str, there: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            self.wakes();
            if there(self) {
                return;
            }
            assert!(
                Instant::now() < end,
                "never {what}, only {:?}; the disc heard {:?}; the player {:?}",
                self.words(),
                self.mock.disc_acts(),
                self.player.told()
            );
            let _ = self.woken.recv_timeout(Duration::from_millis(20));
        }
    }

    fn words(&self) -> Vec<&str> {
        self.scene.nodes.iter().filter_map(|node| Some(node.access.as_ref()?.label.as_str())).collect()
    }

    fn shows(&self, words: &str) -> bool {
        self.words().iter().any(|said| said.starts_with(words))
    }

    fn node(&self, label: &str) -> Option<&witty_scene::Node> {
        let said = |access: &witty_scene::Access| access.role != Role::Text && access.label.starts_with(label);
        self.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(said))
    }

    fn press(&mut self, label: &str) {
        let action = self.node(label).and_then(|node| node.action.clone());
        let action = action.unwrap_or_else(|| panic!("no {label} among {:?}", self.words()));
        self.does(|app, ask| app.act(action, ask));
    }

    fn event(&mut self, event: Event) -> bool {
        self.does(|app, ask| app.event(event, ask))
    }

    fn key(&mut self, key: Key) {
        assert!(self.event(Event::Key { key, ctrl: false, shift: false, alt: false }), "{key:?} did nothing");
    }

    fn typed(&mut self, key: char) {
        self.key(Key::Char(key));
    }

    /// An arrow, as the window goes about it.
    fn arrow(&mut self, direction: Direction) {
        let from = self.focus.filter(|id| self.scene.node(*id).is_some());
        let next = match from {
            Some(from) if self.app.keeps(&self.scene, from, direction) => None,
            Some(from) => {
                let own = self.app.next(&self.scene, from, direction);
                own.or_else(|| witty_scene::step(&self.scene, Some(from), direction))
            }
            None => self.scene.default_focus,
        };
        match next {
            Some(id) => self.focuses(id),
            None => {
                let event = match direction {
                    Direction::Up => Event::Up,
                    Direction::Down => Event::Down,
                    Direction::Left => Event::Left,
                    _ => Event::Right,
                };
                self.event(event);
            }
        }
        self.wakes();
    }

    fn enter(&mut self) {
        let action = self.focus.and_then(|id| self.scene.node(id)?.action.clone()).expect("something to press");
        self.does(|app, ask| app.act(action, ask));
    }

    fn focused(&self) -> &str {
        let node = self.focus.and_then(|id| self.scene.node(id));
        node.and_then(|node| node.access.as_ref()).map_or("", |access| access.label.as_str())
    }

    fn goes(&mut self, route: &str) {
        self.does(|app, ask| app.act(Action::Navigate(route.into()), ask));
    }

    /// Puts the made-up disc in with nothing in the way: no insert animation.
    fn inserts(&mut self, disc: Value) {
        self.mock.disc_answers("open", disc);
        self.goes("/play/disc/wittydvd/7?fx=off");
        self.until("the disc", |sam| !sam.mock.disc_opened().is_empty() && !sam.shows("Loading"));
    }

    /// The actions of one kind the disc was sent.
    fn acts(&self, kind: &str) -> Vec<Value> {
        self.mock.disc_acts().into_iter().filter(|act| act["type"] == kind).collect()
    }

    fn heard(&mut self, kind: &str, count: usize) -> Value {
        self.until(&format!("sent {count} × {kind}"), |sam| sam.acts(kind).len() >= count);
        self.acts(kind)[count - 1].clone()
    }

    fn pictures(&self) -> Vec<&str> {
        let url = |paint: &'_ Paint| matches!(paint, Paint::Image { .. });
        let nodes = self.scene.nodes.iter().filter(|node| url(&node.paint));
        nodes
            .filter_map(|node| match &node.paint {
                Paint::Image { url, .. } if url.contains("/sessions/") => Some(url.as_str()),
                _ => None,
            })
            .collect()
    }
}

fn info() -> Value {
    json!({"kind": "dvd", "label": "MADE UP DISC", "mainTitle": 1, "hasMenus": true,
        "titles": [{"n": 1, "main": true}, {"n": 2}]})
}

fn stream(token: &str) -> Value {
    json!({"url": format!("/api/v2/modules/wittydvd/hls/{token}/index.m3u8"), "token": token})
}

/// A menu of three buttons over a looping clip: 1 above 2, and 3 to the right of 1.
fn menu(serial: i64) -> Value {
    let button = |n: i64, x: i64, y: i64, links: [i64; 4]| {
        json!({"n": n, "x1": x, "y1": y, "x2": x + 200, "y2": y + 40, "lit": true,
            "up": links[0], "down": links[1], "left": links[2], "right": links[3]})
    };
    json!({"info": info(), "stream": stream("menu"), "presentation": {"kind": "menu", "serial": serial,
        "media": {"type": "clip", "loop": true, "durationSec": 30},
        "menu": {"width": 720, "height": 480, "aspect": "16:9", "selected": 1, "art": 5,
            "hasOverlay": true, "hasHighlights": true, "buttons": [
                button(1, 100, 100, [1, 2, 1, 3]),
                button(2, 100, 200, [1, 2, 2, 2]),
                button(3, 400, 100, [3, 3, 1, 3])]}}})
}

/// The film: three scenes, two sounds, and subtitles.
fn film(serial: i64) -> Value {
    json!({"info": info(), "stream": stream("film"), "chapterNames": ["", "The made-up middle", ""],
        "presentation": {"kind": "title", "serial": serial,
        "media": {"type": "clip", "durationSec": 3600},
        "title": {"ttn": 1, "durationSec": 3600, "chapters": [0, 600, 1200], "aspect": "16:9",
            "frameW": 720, "frameH": 480, "audioStream": 0, "subtitleStream": -1, "forcedStream": -1,
            "audio": [{"n": 0, "language": "en", "codec": "ac3", "channels": 6},
                {"n": 1, "language": "fr", "codec": "ac3", "channels": 2}],
            "subtitles": [{"n": 0, "language": "en"}, {"n": 1, "language": "nl"}]}}})
}

#[test]
fn a_disc_opens_on_its_menu_and_the_arrows_follow_the_discs_own_links() {
    let mut sam = Person::new();
    sam.inserts(menu(1));
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
    let how = &sam.mock.disc_opened()[0];
    assert_eq!(how["start"], json!({"mode": "menu", "menu": "root"}));
    assert_eq!(how["ignoreLocks"], false);
    assert!(sam.player.told().iter().any(|done| done.contains("/hls/menu/index.m3u8 at 0")));
    assert!(sam.said.iter().any(|said| said.starts_with("Disc menu, 3 options")), "{:?}", sam.said);
    assert_eq!(sam.focused(), "Menu option 1 of 3");

    sam.arrow(Direction::Right);
    assert_eq!(sam.focused(), "Menu option 3 of 3");
    assert_eq!(sam.heard("select", 1)["button"], 3);
    sam.arrow(Direction::Left);
    sam.arrow(Direction::Down);
    assert_eq!(sam.focused(), "Menu option 2 of 3");

    sam.mock.disc_answers("press 2", film(2));
    sam.enter();
    assert_eq!(sam.heard("press", 1)["button"], 2);
    sam.until("the movie", |sam| sam.player.told().iter().any(|done| done.contains("/hls/film/")));
    assert!(sam.said.iter().any(|said| said == "Playing Feature presentation"), "{:?}", sam.said);
}

#[test]
fn the_menus_pictures_lie_on_the_picture_at_the_size_they_are_seen() {
    let mut sam = Person::new();
    sam.inserts(menu(1));
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
    let pictures = sam.pictures();
    assert!(pictures.iter().any(|url| url.ends_with("/art/5/overlay/0?f=0&w=1280&h=720")), "{pictures:?}");
    assert!(pictures.iter().any(|url| url.ends_with("/art/5/highlight/1?f=0&w=1280&h=720")), "{pictures:?}");
    // The first button is at 100, 100 on the disc's frame of 720 by 480.
    let button = sam.node("Menu option 1 of 3").unwrap().rect;
    assert!((button.x - 100.0 * 1280.0 / 720.0).abs() < 0.1 && (button.y - 150.0).abs() < 0.1, "{button:?}");
    sam.arrow(Direction::Down);
    assert!(sam.pictures().iter().any(|url| url.contains("/art/5/highlight/2?")), "{:?}", sam.pictures());
}

#[test]
fn a_menu_with_no_lit_pictures_of_its_own_still_shows_which_button_is_chosen() {
    let mut sam = Person::new();
    let mut bare = menu(1);
    bare["presentation"]["menu"]["hasHighlights"] = json!(false);
    sam.inserts(bare);
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
    assert!(matches!(sam.node("Menu option 1").unwrap().paint, Paint::Box { .. }));
    assert_eq!(sam.node("Menu option 2").unwrap().paint, Paint::None);
}

#[test]
fn an_arrow_that_leads_nowhere_goes_out_of_the_menu_to_the_controls_and_back() {
    let mut sam = Person::new();
    sam.inserts(menu(1));
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
    sam.arrow(Direction::Down);
    sam.arrow(Direction::Down);
    assert_eq!(sam.focused(), "Play movie");
    let up = |sam: &mut Person| {
        for _ in 0..4 {
            sam.arrow(Direction::Up);
            if sam.focused().starts_with("Menu option") {
                return;
            }
        }
    };
    up(&mut sam);
    assert_eq!(sam.focused(), "Menu option 2 of 3");
    sam.mock.disc_answers("title 1", film(2));
    sam.press("Play movie");
    assert_eq!(sam.heard("title", 1)["ttn"], 1);
}

#[test]
fn a_menus_buttons_come_when_the_disc_says() {
    let mut sam = Person::new();
    let mut late = menu(1);
    late["presentation"]["menu"]["buttonsFromSec"] = json!(5.0);
    sam.inserts(late);
    sam.until("waiting for it", |sam| sam.shows("Waiting for the menu"));
    assert!(!sam.shows("Menu option"));
    sam.player.at(5.5, State::Playing);
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
}

#[test]
fn a_clip_that_loops_starts_over_and_one_that_doesnt_tells_the_disc_once_after_its_still() {
    let mut sam = Person::new();
    sam.inserts(menu(1));
    sam.player.at(30.0, State::Ended);
    sam.until("starting over", |sam| sam.player.told().iter().any(|done| done == "seek 0"));
    assert!(sam.acts("ended").is_empty());

    let warning = json!({"stream": stream("warning"), "presentation": {"kind": "menu", "serial": 2,
        "media": {"type": "clip", "durationSec": 4, "stillSec": 0.2}}});
    sam.mock.disc_answers("press 1", warning);
    sam.mock.disc_answers("ended", film(3));
    sam.press("Menu option 1");
    sam.until("the warning", |sam| sam.player.told().iter().any(|done| done.contains("/hls/warning/")));
    assert!(sam.shows("Skip"));
    sam.player.at(4.0, State::Ended);
    sam.until("the movie", |sam| sam.player.told().iter().any(|done| done.contains("/hls/film/")));
    assert_eq!(sam.acts("ended").len(), 1);
}

#[test]
fn a_held_picture_waits_for_continue_and_a_timed_one_goes_on_by_itself() {
    let mut sam = Person::new();
    let still = |serial: i64, seconds: f64| {
        json!({"info": info(), "presentation": {"kind": "menu", "serial": serial,
            "media": {"type": "none", "stillSec": seconds}, "menu": {"width": 720, "height": 480, "art": 9,
            "hasOverlay": true}}})
    };
    sam.mock.disc_answers("ended", still(2, 0.4));
    sam.inserts(still(1, -1.0));
    sam.until("the picture", |sam| sam.pictures().iter().any(|url| url.contains("/art/9/overlay")));
    std::thread::sleep(Duration::from_millis(500));
    sam.wakes();
    assert!(sam.acts("ended").is_empty(), "it waits for the viewer");
    sam.press("Continue");
    sam.heard("ended", 1);
    sam.mock.disc_answers("ended", film(3));
    // The next one is only held for a moment.
    sam.heard("ended", 2);
}

#[test]
fn the_discs_own_clock_is_told_when_it_ran_out() {
    let mut sam = Person::new();
    let mut timed = menu(1);
    timed["presentation"]["timerSec"] = json!(0.3);
    sam.mock.disc_answers("tick", film(2));
    sam.inserts(timed);
    sam.heard("tick", 1);
    sam.until("the movie", |sam| sam.player.told().iter().any(|done| done.contains("/hls/film/")));
}

#[test]
fn a_disc_that_stops_says_why_and_offers_what_can_be_done() {
    let mut sam = Person::new();
    sam.mock
        .disc_answers("press 1", json!({"presentation": {"kind": "stop", "serial": 2, "reason": "The disc ended."}}));
    sam.inserts(menu(1));
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
    sam.enter();
    sam.until("why", |sam| sam.shows("The disc ended."));
    assert!(sam.player.told().last().is_some_and(|done| done == "stop"));
    sam.mock.disc_answers("menu title", menu(3));
    sam.press("Title menu");
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
}

#[test]
fn a_refused_disc_says_the_modules_own_words_and_a_missing_module_is_said_plainly() {
    let mut sam = Person::new();
    sam.mock.disc_refuses(403, "DISC403", "This disc is copy-protected, so it can't be played.");
    sam.goes("/play/disc/wittydvd/7");
    sam.until("why", |sam| sam.shows("This disc is copy-protected"));
    sam.press("Back");
    sam.until("Home", |sam| sam.shows("Your libraries"));
    sam.goes("/play/disc/not-there/7");
    sam.until("why", |sam| sam.shows("The disc player's module can't be reached."));
    sam.press("Back");
    sam.goes("/play/disc/Not_a_module/7");
    sam.until("why", |sam| sam.shows("This isn't a disc that can be played."));
}

#[test]
fn leaving_ends_the_session_and_stops_the_picture() {
    let mut sam = Person::new();
    sam.inserts(film(1));
    sam.until("the movie", |sam| sam.shows("Pause"));
    assert!(sam.event(Event::Back));
    sam.until("the corner", |sam| sam.shows("Playing in the corner"));
    sam.press("Stop");
    assert!(!sam.shows("Playing in the corner"));
    assert!(sam.player.told().last().is_some_and(|done| done == "stop"));
    sam.until("closed", |sam| sam.mock.disc_closed() == 1);
}

#[test]
fn playing_a_title_that_is_a_disc_goes_to_the_disc_player() {
    let mut sam = Person::new();
    sam.mock.titles_are_discs_at("/play/disc/wittydvd/7?fx=off");
    sam.mock.disc_answers("open", menu(1));
    sam.goes("/item/7");
    sam.until("the title", |sam| sam.shows("Play"));
    sam.press("Play");
    sam.until("the disc's menu", |sam| !sam.mock.disc_opened().is_empty() && !sam.pictures().is_empty());
    assert!(sam.player.told().iter().all(|done| !done.contains("/api/media/film.mp4")), "no film was opened");
}

#[test]
fn the_address_says_where_a_disc_starts() {
    let mut sam = Person::new();
    sam.mock.disc_answers("open", film(1));
    sam.goes("/play/disc/wittydvd/7?ttn=1&chapter=2&t=700&audio=fr&subtitle=nl&angle=2");
    sam.until("opened", |sam| sam.shows("Pause"));
    let how = &sam.mock.disc_opened()[0];
    assert_eq!(how["start"], json!({"mode": "from", "ttn": 1, "chapter": 2, "sec": 700.0}));
    assert_eq!((&how["audioLanguage"], &how["subtitleLanguage"]), (&json!("fr"), &json!("nl")));
    assert_eq!(how["angle"], 2);
}

#[test]
fn the_films_keys_step_seek_change_chapters_and_pause() {
    let mut sam = Person::new();
    sam.inserts(film(1));
    sam.until("the movie", |sam| sam.shows("Pause"));
    sam.player.at(700.0, State::Playing);
    sam.arrow(Direction::Right);
    assert!((sam.player.position() - 710.0).abs() < 0.01);
    sam.arrow(Direction::Left);
    assert!((sam.player.position() - 700.0).abs() < 0.01);
    sam.typed('n');
    assert!((sam.player.position() - 1200.0).abs() < 0.01);
    sam.key(Key::Named(NamedKey::MediaPreviousTrack));
    assert!((sam.player.position() - 600.0).abs() < 0.01);
    sam.typed('3');
    assert!((sam.player.position() - 1200.0).abs() < 0.01, "a number is a chapter in a film");
    sam.typed('k');
    assert_eq!(sam.player.told().last().map(String::as_str), Some("pause"));
    assert!(sam.event(Event::PlayPause));
    assert_eq!(sam.player.told().last().map(String::as_str), Some("play"));
    sam.key(Key::Named(NamedKey::MediaFastForward));
    assert!((sam.player.position() - 1230.0).abs() < 0.01);
    sam.typed('n');
    sam.heard("ended", 1);
    sam.key(Key::Named(NamedKey::MediaStop));
    sam.until("stopped", |sam| sam.shows("Stopped"));
    sam.typed('t');
    assert_eq!(sam.heard("menu", 1)["menu"], "title");
    sam.key(Key::Named(NamedKey::ContextMenu));
    let root = sam.heard("menu", 2);
    assert_eq!((&root["menu"], &root["positionSec"]), (&json!("root"), &json!(1230.0)));
}

#[test]
fn a_number_presses_its_button_in_a_menu() {
    let mut sam = Person::new();
    sam.inserts(menu(1));
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
    sam.typed('3');
    assert_eq!(sam.heard("press", 1)["button"], 3);
}

#[test]
fn a_film_says_its_scene_and_the_seek_bar_goes_where_it_is_pressed() {
    let mut sam = Person::new();
    sam.inserts(film(1));
    sam.until("the movie", |sam| sam.shows("Seek"));
    sam.player.at(700.0, State::Playing);
    sam.typed('k');
    sam.look();
    let value = sam.node("Seek").and_then(|node| node.access.as_ref()?.value.clone()).unwrap_or_default();
    assert!(value.contains("11:40 of 1:00:00") && value.contains("The made-up middle"), "{value}");
    assert!(sam.event(Event::SetValue(NodeId::of("seek"), 1800.0)));
    assert!((sam.player.position() - 1800.0).abs() < 0.01);
}

#[test]
fn what_the_disc_forbids_is_refused_until_its_restrictions_are_switched_off() {
    let mut sam = Person::new();
    let mut locked = film(1);
    locked["presentation"]["title"]["locks"] = json!(["seek", "skip"]);
    sam.inserts(locked);
    sam.until("the movie", |sam| sam.shows("Pause"));
    sam.player.at(700.0, State::Playing);
    assert!(!sam.shows("Seek"));
    sam.arrow(Direction::Right);
    sam.typed('n');
    assert!((sam.player.position() - 700.0).abs() < 0.01);
    assert!(sam.said.iter().any(|said| said == "The disc doesn't allow that here."));
    sam.press("Viewing settings");
    sam.press("Obey the disc's restrictions");
    sam.press("Close");
    sam.focuses(NodeId::of("disc/picture"));
    sam.arrow(Direction::Right);
    assert!((sam.player.position() - 710.0).abs() < 0.01);
}

#[test]
fn another_sound_goes_on_from_this_place_and_is_remembered_for_the_disc() {
    let mut sam = Person::new();
    sam.inserts(film(1));
    sam.until("the movie", |sam| sam.shows("Audio and language"));
    sam.player.at(700.0, State::Playing);
    sam.typed('a');
    assert!(sam.shows("Changes what you hear"));
    sam.press("French");
    let act = sam.heard("audio", 1);
    assert_eq!((&act["stream"], &act["positionSec"]), (&json!(1), &json!(700.0)));
    sam.typed('s');
    sam.press("Dutch");
    assert_eq!(sam.heard("subtitle", 1), json!({"type": "subtitle", "stream": 1, "on": true}));
    sam.event(Event::Back);
    sam.press("Stop");
    sam.goes("/play/disc/wittydvd/7?fx=off");
    sam.until("opened again", |sam| sam.mock.disc_opened().len() == 2);
    let how = &sam.mock.disc_opened()[1];
    assert_eq!((&how["audioLanguage"], &how["subtitleLanguage"]), (&json!("fr"), &json!("nl")));
    // The film's own answer has no subtitles on, so they're put back.
    assert_eq!(sam.heard("subtitle", 2), json!({"type": "subtitle", "stream": 1, "on": true}));
}

#[test]
fn subtitles_are_drawn_over_the_picture_where_the_disc_has_them() {
    let mut sam = Person::new();
    let mut with = film(1);
    with["presentation"]["title"]["subtitleStream"] = json!(0);
    sam.mock.disc_subtitles(json!([
        {"start": 0, "end": 5, "x": 260, "y": 400, "w": 200, "h": 40, "pic": "one"},
        {"start": 10, "end": 15, "x": 60, "y": 400, "w": 600, "h": 60, "text": "Made-up words", "italic": true,
            "color": "#ffff00", "outline": "#000000", "valign": 3}]));
    sam.inserts(with);
    sam.until("the first", |sam| sam.pictures().iter().any(|url| url.ends_with("/subpic/one")));
    sam.player.at(12.0, State::Playing);
    let said = |sam: &Person| {
        sam.scene
            .nodes
            .iter()
            .any(|node| matches!(&node.paint, Paint::Text { text, style } if text == "Made-up words" && style.italic))
    };
    sam.until("the second", said);
    assert!(sam.pictures().iter().all(|url| !url.contains("/subpic/")));
    sam.player.at(16.0, State::Playing);
    sam.until("neither", |sam| !said(sam));
}

#[test]
fn only_forced_captions_show_with_subtitles_off_unless_they_are_switched_off_too() {
    let mut sam = Person::new();
    let mut with = film(1);
    with["presentation"]["title"]["forcedStream"] = json!(0);
    let line = |pic: &str, forced: bool| json!({"start": 0, "end": 900, "x": 260, "y": 400, "w": 200, "h": 40, "pic": pic, "forced": forced});
    sam.mock.disc_subtitles(json!([line("plain", false), line("forced", true)]));
    sam.inserts(with);
    let has = |sam: &Person, pic: &str| sam.pictures().iter().any(|url| url.ends_with(pic));
    sam.until("the forced one", |sam| has(sam, "/subpic/forced"));
    assert!(!has(&sam, "/subpic/plain"));
    sam.press("Viewing settings");
    sam.press("Forced captions");
    sam.press("Close");
    assert!(!has(&sam, "/subpic/forced"));
}

#[test]
fn a_disc_plays_on_in_the_corner_of_every_page_and_comes_back_as_it_was() {
    let mut sam = Person::new();
    sam.inserts(film(1));
    sam.until("the movie", |sam| sam.shows("Pause"));
    sam.event(Event::Back);
    assert!(sam.shows("Playing in the corner") && sam.shows("Your libraries"));
    let place = sam.picture();
    assert!(place.w < 500.0 && place.x > 600.0, "{place:?}");
    assert!(sam.scene.nodes.iter().any(|node| node.paint == Paint::Video));
    sam.goes("/library/1");
    sam.until("the library", |sam| sam.shows("Movie 1") && sam.shows("Playing in the corner"));
    assert!(sam.event(Event::PlayPause));
    assert_eq!(sam.player.told().last().map(String::as_str), Some("pause"));
    sam.press("Open the player");
    assert!(sam.shows("The movie.") && !sam.shows("Playing in the corner"));
    assert_eq!(sam.mock.disc_opened().len(), 1, "it's the same session");
    assert_eq!(sam.mock.disc_closed(), 0);
}

#[test]
fn on_a_television_back_stops_the_disc() {
    let mut sam = Person::new();
    sam.view.tv = true;
    sam.look();
    sam.inserts(film(1));
    sam.until("the movie", |sam| sam.shows("Pause"));
    assert!(sam.event(Event::Back));
    assert!(!sam.shows("Playing in the corner"));
    sam.until("closed", |sam| sam.mock.disc_closed() == 1);
}

#[test]
fn the_remote_has_three_styles_and_its_choice_is_kept() {
    let mut sam = Person::new();
    sam.inserts(film(1));
    sam.until("the movie", |sam| sam.shows("Pause"));
    let top = |sam: &Person, key: &str| {
        let key = sam.scene.nodes.iter().find(|n| n.access.as_ref().is_some_and(|a| a.label == key));
        key.map(|node| node.rect.y)
    };
    sam.typed('r');
    assert!(sam.shows("Disc remote") && sam.shows("Eject"));
    let style = |sam: &mut Person, words: &str| {
        sam.press("Viewing settings");
        sam.press(words);
        sam.press("Close");
    };
    style(&mut sam, "Above the timeline");
    assert!(!sam.shows("Disc remote"));
    assert!(top(&sam, "Eject: stop the disc") < top(&sam, "Seek"));
    style(&mut sam, "Below the timeline");
    assert!(top(&sam, "Eject: stop the disc") > top(&sam, "Seek"));
    let kept = std::fs::read_to_string(sam.folder.join("viewing.json")).unwrap();
    assert!(kept.contains("\"remoteStyle\":\"barBelow\"") && kept.contains("\"remote\":true"), "{kept}");
    sam.press("Eject");
    sam.until("closed", |sam| sam.mock.disc_closed() == 1);
}

#[test]
fn on_a_small_window_the_remote_is_always_the_card_and_has_every_key() {
    let mut sam = Person::at((393.0, 852.0));
    sam.inserts(menu(1));
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
    sam.typed('r');
    assert!(sam.shows("Disc remote"));
    for key in ["Top menu", "Return", "Camera angle", "Forward 30 seconds", "Stop"] {
        assert!(sam.shows(key), "{key}");
    }
    let window = Rect::new(0.0, 0.0, 393.0, 852.0);
    for node in sam.scene.nodes.iter().filter(|node| node.focus.is_some()) {
        assert!(node.rect.x >= 0.0 && node.rect.right() <= window.w, "{:?} is off the window", node.access);
    }
    sam.press("Down");
    assert_eq!(sam.heard("select", 1)["button"], 2);
    sam.press("Numbers and colors");
    sam.press("3");
    assert_eq!(sam.heard("press", 1)["button"], 3);
    assert!(sam.event(Event::Back));
    assert!(!sam.shows("Disc remote") && sam.shows("Menu option 1 of 3"), "Back puts the remote away first");
}

#[test]
fn the_remote_never_lies_on_the_controls_of_a_film() {
    for size in [DESK, (393.0, 852.0), (852.0, 393.0)] {
        let mut sam = Person::at(size);
        sam.inserts(film(1));
        sam.until("the movie", |sam| sam.shows("Pause"));
        sam.typed('r');
        let card = sam.node("Disc remote").unwrap().rect;
        let foot = |node: &&witty_scene::Node| matches!(&node.action, Some(Action::App(name)) if ["disc/next", "disc/subtitles", "disc/title-menu"].contains(name));
        for node in sam.scene.nodes.iter().filter(foot) {
            let apart = node.rect.y >= card.bottom() || node.rect.right() <= card.x;
            assert!(apart, "{:?} is under the remote at {size:?}", node.access);
        }
    }
}

#[test]
fn a_pop_up_menu_opens_over_the_film_and_back_closes_it() {
    let mut sam = Person::new();
    let mut with = film(1);
    let mut popup = menu(1)["presentation"]["menu"].clone();
    popup["popup"] = json!(true);
    with["presentation"]["menu"] = popup;
    with["info"]["kind"] = json!("bluray");
    sam.inserts(with);
    sam.until("the movie", |sam| sam.shows("Pause"));
    assert!(!sam.shows("Menu option") && sam.pictures().is_empty());
    sam.typed('m');
    assert!(sam.shows("Menu option 1 of 3") && !sam.pictures().is_empty());
    sam.player.at(700.0, State::Playing);
    sam.typed('2');
    let act = sam.heard("press", 1);
    assert_eq!((&act["button"], &act["positionSec"]), (&json!(2), &json!(700.0)));
    assert!(sam.event(Event::Back));
    assert!(!sam.shows("Menu option"));
}

fn java(serial: i64) -> Value {
    json!({"info": {"kind": "bluray", "label": "MADE UP", "hasMenus": true}, "stream": stream("java"),
        "presentation": {"kind": "menu", "serial": serial, "media": {"type": "clip", "loop": true, "durationSec": 60},
            "bdj": {"video": [960, 540, 960, 540], "pointer": true}}})
}

#[test]
fn a_discs_programs_draw_take_the_keys_and_pointer_and_hold_and_move_the_film() {
    let mut sam = Person::new();
    sam.inserts(java(1));
    sam.until("the programs", |sam| sam.shows("Disc's own programs"));
    sam.mock.disc_did(json!({"change": 3, "frame": true, "sounds": [4], "pause": true, "seek": 42.0}));
    sam.until("their picture", |sam| sam.pictures().iter().any(|url| url.ends_with("/bdj/frame?c=3")));
    let place = sam.picture();
    assert_eq!((place.x, place.y, place.w, place.h), (640.0, 360.0, 640.0, 360.0), "where they put the film");
    assert!(sam.player.told().iter().any(|done| done == "pause") && sam.player.told().iter().any(|d| d == "seek 42"));
    sam.until("a sound", |sam| sam.beside.told().iter().any(|done| done.ends_with("4.wav at 0")));

    for direction in [Direction::Up, Direction::Down, Direction::Left, Direction::Right] {
        sam.arrow(direction);
    }
    sam.enter();
    sam.heard("key", 5);
    let keys: Vec<Value> = sam.acts("key").iter().map(|act| act["key"].clone()).collect();
    assert_eq!(keys, ["up", "down", "left", "right", "enter"]);
    sam.key(Key::Named(NamedKey::F1));
    assert_eq!(sam.heard("key", 6)["key"], "red");

    let picture = sam.focus.unwrap();
    assert!(sam.does(|app, ask| app.pointed(picture, 640.0, 360.0, ask)));
    let press = sam.heard("pointer", 1);
    assert_eq!((&press["x"], &press["y"]), (&json!(960), &json!(540)));

    sam.mock.disc_did(json!({"change": 4, "gone": true, "presentation": film(2)["presentation"]}));
    sam.until("the movie", |sam| sam.shows("The movie."));
}

/// A Java disc's opening clip: no pointer, nothing drawn, and Next passes it.
fn opening(serial: i64) -> Value {
    let mut java = java(serial);
    java["presentation"]["media"] = json!({"type": "clip", "token": "java", "durationSec": 20});
    java["presentation"]["bdj"] = json!({"skip": "next"});
    java["info"]["mainTitle"] = json!(1);
    java
}

fn keys(sam: &Person) -> Vec<String> {
    sam.acts("key").iter().filter_map(|act| Some(act["key"].as_str()?.to_owned())).collect()
}

#[test]
fn a_java_menu_that_is_starting_says_so_and_has_the_keys_from_the_first_moment() {
    let mut sam = Person::new();
    sam.inserts(opening(1));
    sam.until("starting", |sam| sam.shows("Starting the disc's menu"));
    assert!(sam.focused().starts_with("Disc's own programs"));
    for direction in [Direction::Up, Direction::Down, Direction::Left, Direction::Right] {
        sam.arrow(direction);
    }
    sam.enter();
    for key in [NamedKey::Red, NamedKey::Green, NamedKey::Yellow, NamedKey::Blue, NamedKey::ContextMenu] {
        sam.key(Key::Named(key));
    }
    sam.typed('7');
    sam.heard("key", 11);
    let all = ["up", "down", "left", "right", "enter", "red", "green", "yellow", "blue", "menu", "digit7"];
    assert_eq!(keys(&sam), all);
    // The window asks first what can be done with what has focus, and then sends the Menu key as it is.
    let focus = sam.focus.unwrap();
    assert!(!sam.event(Event::Context(focus)));

    sam.mock.disc_answers("title 1", film(2));
    sam.press("Play movie");
    assert_eq!(sam.heard("title", 1)["ttn"], 1);
    sam.until("the movie", |sam| sam.shows("Pause"));
    assert!(!sam.shows("Starting the disc's menu"));
}

#[test]
fn only_the_way_out_the_sound_and_the_full_screen_stand_over_a_java_menu() {
    let mut sam = Person::new();
    sam.inserts(opening(1));
    sam.mock.disc_did(json!({"change": 3, "frame": true}));
    sam.until("the menu's picture", |sam| sam.pictures().iter().any(|url| url.ends_with("/bdj/frame?c=3")));
    sam.wakes();
    sam.does(|app, ask| app.stirred(ask));
    for there in ["Back", "Turn the sound off", "Full screen", "Disc menu"] {
        assert!(sam.shows(there), "{there} among {:?}", sam.words());
    }
    for not in ["Play movie", "Title menu", "Viewing settings", "Show the remote", "Resume", "Starting", "Skip"] {
        assert!(!sam.shows(not), "{not} among {:?}", sam.words());
    }
    assert!(sam.said.iter().any(|said| said == "Disc menu"), "{:?}", sam.said);
    let heading = |node: &witty_scene::Node| node.access.as_ref().is_some_and(|access| access.role == Role::Heading);
    let name = sam.scene.nodes.iter().find(|node| heading(node)).and_then(|node| node.access.clone()).unwrap();
    assert!(!name.label.contains('_') && name.label != "MADE UP", "{}", name.label);
    sam.press("Turn the sound off");
    sam.until("no sound", |sam| sam.shows("Turn the sound on"));
    // From the top, down goes back to the disc.
    sam.focuses(NodeId::of("disc/hush"));
    sam.arrow(Direction::Down);
    assert!(sam.focused().starts_with("Disc's own programs"));
    assert!(keys(&sam).is_empty());
    sam.arrow(Direction::Down);
    sam.heard("key", 1);
    sam.press("Back");
    sam.until("the corner", |sam| sam.shows("Playing in the corner"));
    assert_eq!(keys(&sam), ["down"], "the button leaves at once");
    sam.press("Stop");
    sam.until("closed", |sam| sam.mock.disc_closed() == 1);
}

#[test]
fn a_finger_has_arrows_and_ok_where_the_disc_takes_no_pointer() {
    let mut sam = Person::at((393.0, 852.0));
    sam.inserts(opening(1));
    sam.until("starting", |sam| sam.shows("Starting the disc's menu"));
    // Held upright, a phone has room for them under the picture, so they are always there.
    std::thread::sleep(Duration::from_millis(4200));
    sam.wakes();
    assert!(!sam.shows("Full screen"));
    let picture = sam.picture();
    for key in ["Up", "Left", "OK", "Right", "Down"] {
        let rect = sam.node(key).unwrap_or_else(|| panic!("no {key}")).rect;
        assert!(rect.y > picture.bottom() && rect.w >= 44.0 && rect.h >= 44.0, "{key} at {rect:?}");
        sam.press(key);
    }
    sam.heard("key", 5);
    assert_eq!(keys(&sam), ["up", "left", "enter", "right", "down"]);

    // On its side they come with a tap on the picture, which is no key of the disc's.
    let mut sam = Person::at((852.0, 393.0));
    sam.inserts(opening(1));
    sam.until("starting", |sam| sam.shows("Starting the disc's menu"));
    std::thread::sleep(Duration::from_millis(4200));
    sam.wakes();
    assert!(!sam.shows("OK"));
    let picture = NodeId::of("disc/picture");
    assert!(sam.does(|app, ask| app.pointed(picture, 300.0, 200.0, ask)));
    assert!(sam.shows("OK") && keys(&sam).is_empty());

    // Where it takes a pointer, the picture itself is what is pressed.
    let mut sam = Person::at((393.0, 852.0));
    sam.inserts(java(1));
    sam.until("the programs", |sam| sam.shows("Disc's own programs"));
    assert!(!sam.shows("OK"));
}

#[test]
fn skip_sends_the_discs_own_key_once_and_says_when_it_did_nothing() {
    let mut sam = Person::new();
    sam.inserts(opening(1));
    sam.until("skip", |sam| sam.shows("Skip"));
    sam.press("Skip");
    assert_eq!(sam.heard("key", 1)["key"], "next");
    assert!(!sam.shows("Skip"));
    sam.until("that it did nothing", |sam| sam.shows("The disc doesn't skip this part."));

    let mut sam = Person::new();
    sam.inserts(opening(1));
    sam.until("skip", |sam| sam.shows("Skip"));
    sam.typed('n');
    assert_eq!(sam.heard("key", 1)["key"], "next");
}

#[test]
fn back_goes_to_a_java_disc_and_a_second_one_leaves_a_disc_that_does_nothing_with_it() {
    let mut sam = Person::new();
    sam.view.tv = true;
    sam.look();
    sam.inserts(opening(1));
    sam.until("starting", |sam| sam.shows("Starting the disc's menu"));
    sam.event(Event::Back);
    assert_eq!(sam.heard("key", 1)["key"], "menu");
    sam.until("what to do", |sam| sam.shows("Press Back again to leave the disc."));
    assert_eq!(sam.mock.disc_closed(), 0);
    sam.event(Event::Back);
    sam.until("closed", |sam| sam.mock.disc_closed() == 1);
    assert_eq!(keys(&sam), ["menu"]);

    // One that answers with another picture stays.
    let mut sam = Person::new();
    sam.inserts(opening(1));
    sam.until("starting", |sam| sam.shows("Starting the disc's menu"));
    sam.key(Key::Named(NamedKey::Backspace));
    sam.heard("key", 1);
    sam.mock.disc_did(json!({"change": 3, "frame": true}));
    sam.until("its answer", |sam| !sam.pictures().is_empty());
    std::thread::sleep(Duration::from_millis(1000));
    sam.wakes();
    assert!(!sam.shows("Press Back again") && sam.mock.disc_closed() == 0);
}

#[test]
fn a_televisions_remote_reaches_skip_and_the_film_before_the_menu_is_there_and_only_the_disc_after() {
    let mut sam = Person::new();
    sam.view.tv = true;
    sam.look();
    sam.inserts(opening(1));
    sam.until("skip", |sam| sam.focused() == "Skip");
    assert!(sam.scene.ring.is_some());
    sam.arrow(Direction::Right);
    assert_eq!(sam.focused(), "Play movie");
    sam.arrow(Direction::Left);
    assert_eq!(sam.focused(), "Skip");
    sam.arrow(Direction::Down);
    assert_eq!(sam.heard("key", 1)["key"], "down", "what leads to neither is the disc's");
    assert!(!sam.shows("Full screen") && !sam.shows("OK"));
    sam.mock.disc_did(json!({"change": 3, "frame": true}));
    sam.until("the menu", |sam| !sam.pictures().is_empty());
    sam.until("the disc's keys", |sam| sam.focused().starts_with("Disc's own programs"));
    assert!(sam.scene.ring.is_none());
    sam.arrow(Direction::Right);
    assert_eq!(sam.heard("key", 2)["key"], "right");
    // The disc's remote, for a television whose own has no colours.
    sam.key(Key::Named(NamedKey::Info));
    sam.wakes();
    assert_eq!(sam.focused(), "OK");
    sam.arrow(Direction::Left);
    assert_eq!(sam.focused(), "Left");
}

#[test]
fn back_in_a_menu_goes_to_the_menu_above_it_and_out_from_the_first() {
    let mut sam = Person::new();
    sam.inserts(menu(1));
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
    let mut above = menu(2);
    above["presentation"]["menu"]["art"] = json!(9);
    sam.mock.disc_answers("key return", above);
    sam.event(Event::Back);
    sam.until("the one above", |sam| sam.pictures().iter().any(|url| url.contains("/art/9/")));
    assert!(!sam.shows("Playing in the corner"));
    sam.event(Event::Back);
    sam.until("the corner", |sam| sam.shows("Playing in the corner"));
    assert_eq!(sam.acts("key").len(), 2);
}

#[test]
fn a_server_that_is_busy_as_a_clip_begins_is_asked_again() {
    let mut sam = Person::new();
    sam.inserts(opening(1));
    let opened = |sam: &Person| sam.player.told().iter().filter(|done| done.contains("/hls/java/")).count();
    sam.until("the clip", |sam| opened(sam) == 1);
    sam.player.at(0.0, State::Failed);
    sam.until("another try", |sam| opened(sam) == 2);
    assert!(!sam.shows("Try again"));
}

#[test]
fn a_gallerys_song_plays_beside_its_pictures_and_goes_on_from_one_to_the_next() {
    let mut sam = Person::new();
    let picture = |serial: i64| {
        json!({"info": info(), "music": stream("song"), "presentation": {"kind": "menu", "serial": serial,
            "media": {"type": "none", "stillSec": -1}, "menu": {"width": 1920, "height": 1080, "art": serial,
            "hasOverlay": true}}})
    };
    sam.mock.disc_answers("ended", picture(2));
    sam.inserts(picture(1));
    sam.until("the song", |sam| sam.beside.told().iter().any(|done| done.contains("/hls/song/")));
    sam.press("Continue");
    sam.until("the next", |sam| sam.pictures().iter().any(|url| url.contains("/art/2/overlay")));
    assert_eq!(sam.beside.told().iter().filter(|done| done.contains("/hls/song/")).count(), 1);
    sam.press("Pause");
    assert_eq!(sam.beside.told().last().map(String::as_str), Some("pause"));
}

#[test]
fn a_song_the_disc_repeats_starts_over_and_one_it_plays_once_stays_over() {
    for repeats in [true, false] {
        let mut sam = Person::new();
        sam.inserts(json!({"info": info(), "music": stream("song"), "presentation": {"kind": "menu", "serial": 1,
            "media": {"type": "none", "stillSec": -1}, "music": {"type": "clip", "loop": repeats},
            "menu": {"width": 1920, "height": 1080, "art": 1, "hasOverlay": true}}}));
        sam.until("the song", |sam| sam.beside.told().iter().any(|done| done.contains("/hls/song/")));
        sam.beside.at(180.0, State::Ended);
        sam.wakes();
        assert_eq!(sam.beside.told().ends_with(&["seek 0".to_owned(), "play".to_owned()]), repeats, "{repeats}");
    }
}

#[test]
fn a_session_that_ended_on_the_server_is_said_and_not_asked_about_again() {
    let mut sam = Person::new();
    sam.inserts(java(1));
    sam.until("the programs", |sam| sam.shows("Disc's own programs"));
    sam.mock.disc_is_over("This disc session has ended.");
    sam.until("the module's words", |sam| sam.shows("This disc session has ended."));
    // Nobody is left to take this.
    sam.mock.disc_did(json!({"change": 9, "sounds": [4]}));
    std::thread::sleep(Duration::from_millis(2500));
    sam.wakes();
    assert!(!sam.beside.told().iter().any(|done| done.ends_with("4.wav at 0")));
    assert!(sam.shows("Try again"));
}

#[test]
fn a_disc_that_is_put_in_shows_it_going_in_and_plays_only_after_that() {
    let mut sam = Person::new();
    sam.mock.disc_answers("open", menu(1));
    sam.goes("/play/disc/wittydvd/7");
    assert!(sam.shows("Loading"));
    sam.until("the disc being ready", |sam| !sam.mock.disc_opened().is_empty());
    std::thread::sleep(Duration::from_millis(300));
    sam.wakes();
    assert!(sam.shows("Skip the animation"));
    assert!(!sam.player.told().iter().any(|done| done.starts_with("open")), "the picture waits for it");
    assert!(sam.beside.told().iter().any(|done| done.starts_with("open file://")), "the drive is heard");
    sam.press("Skip the animation");
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
    assert!(sam.player.told().iter().any(|done| done.contains("/hls/menu/")));
}

#[test]
fn someone_who_chose_the_film_gets_it_without_the_menu() {
    let mut sam = Person::new();
    sam.inserts(menu(1));
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
    sam.press("Viewing settings");
    sam.press("Skip menus, play the movie");
    sam.press("Disc insert animation");
    assert!(sam.node("Drive sounds").is_some_and(|node| node.action.is_none()), "no animation, no sounds");
    sam.press("Close");
    sam.event(Event::Back);
    // The disc has nothing above this menu.
    sam.until("the corner", |sam| sam.shows("Playing in the corner"));
    assert_eq!(sam.acts("key")[0]["key"], "return");
    sam.press("Stop");
    sam.mock.disc_answers("title 1", film(2));
    sam.goes("/play/disc/wittydvd/7");
    sam.until("the movie", |sam| sam.shows("The movie."));
    assert_eq!(sam.acts("title").len(), 1);
}

#[test]
fn three_d_is_shown_as_on_with_a_way_to_turn_it_off() {
    let mut sam = Person::new();
    sam.inserts(film(1));
    sam.until("the movie", |sam| sam.shows("Pause"));
    sam.press("Viewing settings");
    sam.press("Side by side");
    assert!(sam.said.iter().any(|said| said == "3D on: side by side, for this disc only"), "{:?}", sam.said);
    sam.press("Close");
    assert!(sam.shows("3D on: side by side"));
    sam.press("Turn 3D off");
    assert!(!sam.shows("3D on"));
}

#[test]
fn nothing_is_asked_or_drawn_while_a_menu_stands_still() {
    let mut sam = Person::new();
    let mut held = menu(1);
    held["presentation"]["media"] = json!({"type": "none", "stillSec": -1});
    held["stream"] = Value::Null;
    sam.inserts(held);
    sam.until("the menu", |sam| sam.shows("Menu option 1 of 3"));
    // Until the controls have gone, and what the page behind asked for has come.
    std::thread::sleep(Duration::from_millis(4300));
    sam.wakes();
    while sam.woken.recv_timeout(Duration::from_millis(300)).is_ok() {
        sam.wakes();
    }
    // A loaded machine is late with what was still on its way, so it has a while to become still. A menu that keeps
    // asking or waking itself never does.
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let before = sam.mock.seen().len();
        std::thread::sleep(Duration::from_millis(1200));
        let woke = sam.woken.try_recv().is_ok();
        let asked = sam.mock.seen().len() != before;
        let due = sam.app.alarm().is_some_and(|at| at < Instant::now() + Duration::from_secs(2));
        if !woke && !asked && !due {
            break;
        }
        assert!(Instant::now() < end, "never still: woke {woke}, asked {asked}, due {due}");
        sam.wakes();
    }
}

#[test]
fn a_remote_on_another_device_steers_the_disc_and_hears_what_it_forbids() {
    let mut sam = Person::new();
    sam.until("a channel", |sam| !sam.mock.remote_state().is_null());
    let told = |sam: &mut Person, id: &str, command: Value| {
        assert!(sam.mock.remote_command(id, command));
        sam.until("an answer", |sam| sam.mock.remote_answer(id).is_some());
        sam.mock.remote_answer(id).unwrap()
    };
    sam.mock.titles_are_discs_at("/play/disc/wittydvd/7?fx=off");
    sam.mock.disc_answers("open", film(1));
    assert_eq!(told(&mut sam, "a", json!({"type": "play", "itemId": "7"})), Ok(()));
    sam.until("what plays", |sam| {
        let said = sam.mock.remote_state();
        said["itemId"] == "7" && said["status"] == "playing" && said["audioTracks"].as_array().is_some()
    });
    assert_eq!(told(&mut sam, "b", json!({"type": "seek", "positionSec": 42.0})), Ok(()));
    sam.until("the seek", |sam| sam.player.position() == 42.0);
    assert_eq!(told(&mut sam, "c", json!({"type": "pause"})), Ok(()));
    sam.until("the pause", |sam| sam.mock.remote_state()["status"] == "paused");
    assert_eq!(told(&mut sam, "d", json!({"type": "audio", "audio": "77"})), Err("That track isn't here.".into()));
    let mut locked = film(2);
    locked["presentation"]["title"]["locks"] = json!(["seek", "pause"]);
    (locked["presentation"]["title"]["audioStream"], locked["presentation"]["title"]["ttn"]) = (json!(1), json!(1));
    sam.mock.disc_answers("audio", locked);
    assert_eq!(told(&mut sam, "e", json!({"type": "audio", "audio": "1"})), Ok(()));
    sam.until("the other sound", |sam| sam.mock.remote_state()["audio"] == "1");
    let refused = Err("The disc doesn't allow that here.".to_owned());
    // Where the other sound left it: a refused seek moves nothing.
    let stayed = sam.player.position();
    assert_eq!(told(&mut sam, "f", json!({"type": "seek", "positionSec": 5.0})), refused);
    assert_eq!(sam.player.position(), stayed);
    assert_eq!(told(&mut sam, "g", json!({"type": "stop"})), Ok(()));
    sam.until("the disc is out", |sam| sam.mock.disc_closed() == 1);
}
