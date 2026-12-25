//! Content filters at work, for a child above all: a part that is to be skipped is never seen or heard, however it is come
//! to, and when the filters can't be read everything marked is skipped. The made-up server has no filters, so a small
//! one in front of it answers for them and passes everything else on.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::AtomicBool;

use serde_json::{Value, json};

use super::*;

const PREFERENCES: &str = "/api/v2/me/preferences";
const KINDS: [&str; 9] =
    ["violence", "language", "nudity", "sex", "drugs", "frightening", "flashing", "discrimination", "other"];

struct Front {
    address: SocketAddr,
    /// `None`: it can't say.
    filters: Arc<Mutex<Option<Value>>>,
    over: Arc<AtomicBool>,
}

impl Drop for Front {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect(self.address);
    }
}

impl Front {
    /// `some`: kinds, what is done about them and from how strong. The others are off.
    fn new(mock: &Mock, some: Option<&[(&str, &str, i32)]>) -> Self {
        let filters = some.map(|some| {
            let one = |kind: &&str| {
                let found = some.iter().find(|(named, ..)| named == kind);
                let (action, from) = found.map_or(("off", 1), |(_, action, from)| (*action, *from));
                ((*kind).to_owned(), json!({"action": action, "from": from}))
            };
            Value::Object(KINDS.iter().map(one).collect())
        });
        let filters = Arc::new(Mutex::new(filters));
        let over = Arc::new(AtomicBool::new(false));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let behind = mock.url().trim_start_matches("http://").to_owned();
        let (held, ended) = (filters.clone(), over.clone());
        std::thread::spawn(move || {
            for client in listener.incoming() {
                if ended.load(Ordering::Relaxed) {
                    return;
                }
                let (Ok(client), held, behind) = (client, held.clone(), behind.clone()) else { continue };
                // The app may have gone; that's its business.
                std::thread::spawn(move || drop(pass(client, &held, &behind)));
            }
        });
        Self { address, filters, over }
    }

    fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    fn done_about(&self, kind: &str) -> Value {
        self.filters.lock().unwrap().as_ref().unwrap()[kind].clone()
    }
}

/// Answers one request, and closes.
fn pass(mut client: TcpStream, filters: &Mutex<Option<Value>>, behind: &str) -> std::io::Result<()> {
    let mut reader = BufReader::new(client.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let (mut head, mut length) = (first.clone(), 0);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        let lower = line.to_lowercase();
        if let Some(said) = lower.strip_prefix("content-length:") {
            length = said.trim().parse().unwrap_or(0);
        }
        if !lower.starts_with("connection:") {
            head.push_str(&line);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    if first.split(' ').nth(1) != Some(PREFERENCES) {
        let mut server = TcpStream::connect(behind)?;
        server.write_all(format!("{head}Connection: close\r\n\r\n").as_bytes())?;
        server.write_all(&body)?;
        // It says that it closes, or the app would ask the next thing on the same connection.
        let (mut answer, mut first) = (BufReader::new(server), String::new());
        answer.read_line(&mut first)?;
        client.write_all(format!("{first}Connection: close\r\n").as_bytes())?;
        std::io::copy(&mut answer, &mut client)?;
        return Ok(());
    }
    let mut held = filters.lock().unwrap();
    if let (Some(held), Ok(change)) = (held.as_mut(), serde_json::from_slice::<Value>(&body)) {
        for (kind, one) in change["contentFilters"].as_object().into_iter().flatten() {
            for (name, value) in one.as_object().into_iter().flatten() {
                held[kind][name] = value.clone();
            }
        }
    }
    let (status, answer) = match held.as_ref() {
        None => ("500 Internal Server Error", json!({"error": {"code": "internal", "message": "It broke."}})),
        Some(filters) => (
            "200 OK",
            json!({"autoSkip": {"intros": false, "recaps": false, "credits": true, "adverts": false, "previews": false,
                "others": false, "asFileSays": true}, "contentFilters": filters, "gameTitles": "english",
                "canvases": true, "posterTilt": true, "keyLegend": true, "legalNotes": false, "activityButton": true,
                "spoilers": "shown", "together": false, "updateLater": "", "stillWatching": 3}),
        ),
    };
    let answer = answer.to_string();
    let length = answer.len();
    write!(
        client,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{answer}"
    )
}

/// Somebody at Home, with these filters.
fn at_home(name: &str, some: Option<&[(&str, &str, i32)]>) -> (Person, Front) {
    let mut kit = Person::new();
    kit.server().marked(true);
    let front = Front::new(kit.server(), some);
    kit.type_in("Server address", &front.url());
    kit.type_in("Name", name);
    if !matches!(name, KIDS | GUEST) {
        kit.type_in("Password", PASSWORD);
    }
    kit.press("Sign in");
    kit.until("Home", home);
    (kit, front)
}

impl Person {
    fn plays(&mut self) {
        self.press("Play");
        let player = self.player.clone();
        self.until("the player", |_| player.told().iter().any(|told| told.starts_with("open")));
        self.look();
    }

    fn seeks(&mut self, to: f64) {
        assert!(self.app.event(Event::SetValue(NodeId::of("seek"), to), &mut Ask::default()));
    }

    /// The film has played on to here.
    fn comes_to(&mut self, at: f64) {
        self.player.0.lock().unwrap().status.position = at;
    }

    fn place(&self) -> f64 {
        self.player.status().position
    }

    /// Whether the last thing the player heard about its sound was to be silent.
    fn silent(&self) -> bool {
        self.player.told().iter().rev().find(|told| told.starts_with("mute")).is_some_and(|told| told == "mute true")
    }

    fn sees_a_picture(&mut self) -> bool {
        self.app.sources().1.is_some()
    }

    fn wakes(&mut self) {
        self.app.wake(&mut Ask::default());
        self.look();
    }
}

#[test]
fn a_childs_filters_skip_and_mute_and_the_child_is_not_offered_them() {
    mock_only!();
    let (mut kit, _front) = at_home(KIDS, Some(&[("language", "mute", 3), ("other", "skip", 2)]));
    kit.plays();
    assert!(kit.sees_a_picture() && !kit.silent());
    // The recap is skipped once by itself, which has nothing to do with the filters.
    kit.seeks(9.5);
    let player = kit.player.clone();
    kit.until("the recap skipped", |_| player.status().position >= 12.0);

    kit.seeks(10.4);
    kit.wakes();
    assert!(kit.silent() && kit.sees_a_picture());
    kit.until("the note", |scene| words(scene).iter().any(|words| words.contains("Part muted")));
    kit.comes_to(11.2);
    kit.wakes();
    assert!(!kit.silent(), "{:?}", kit.player.told());

    // Played into: not one picture of it is shown, not even before the app has looked.
    kit.comes_to(16.5);
    assert!(!kit.sees_a_picture());
    kit.wakes();
    assert_eq!(kit.place(), 17.0);
    kit.until("the note", |scene| words(scene).iter().any(|words| words.contains("Part skipped")));
    kit.wakes();
    assert!(kit.sees_a_picture() && !kit.silent());
    // What it was is never told.
    let told = words(&kit.scene).join(" ").to_lowercase();
    assert!(!told.contains("scare") && !told.contains("fright") && !told.contains("rude"), "{told}");

    // A seek into it lands past it, or before it when going back, so that one can go back past it.
    kit.seeks(16.4);
    assert_eq!(kit.place(), 13.0);
    kit.seeks(16.4);
    assert_eq!(kit.place(), 17.0);

    kit.press("Options: audio, subtitles, quality and more");
    kit.press("All playback settings");
    kit.press("More");
    assert!(!words(&kit.scene).iter().any(|words| words.starts_with("Content filters")), "{:?}", words(&kit.scene));
}

#[test]
fn filters_that_cannot_be_read_skip_everything_marked() {
    mock_only!();
    for name in [KIDS, GUEST, NAME] {
        let (mut kit, _front) = at_home(name, None);
        // Left in the middle of a marked part: it goes on after it. The player here opens eight seconds further on.
        kit.server().left_at(10_400);
        kit.plays();
        assert_eq!(kit.place(), 19.0, "{name}");
        for (into, past) in [(10.4, 11.0), (16.5, 17.0)] {
            kit.comes_to(into);
            assert!(!kit.sees_a_picture(), "{name}");
            kit.wakes();
            assert!(kit.place() >= past, "{name}: {}", kit.place());
        }
    }
}

#[test]
fn a_grown_up_chooses_in_the_player_and_it_is_kept_on_the_server() {
    mock_only!();
    let (mut sam, front) = at_home(NAME, Some(&[]));
    sam.plays();
    sam.comes_to(16.5);
    sam.wakes();
    assert!(sam.place() == 16.5 && sam.sees_a_picture() && !sam.silent(), "off is off");
    sam.press("Options: audio, subtitles, quality and more");
    sam.press("All playback settings");
    sam.press("More");
    sam.press("Content filters");
    for now in ["Warn", "Mute", "Skip"] {
        sam.press("Anything else marked");
        sam.waits_for("kept", |_| front.done_about("other")["action"] == now.to_lowercase().as_str());
        sam.until("the choice", |scene| drawn(scene, now));
    }
    // It goes for what is playing at once.
    sam.waits_for("past it", |sam| sam.place() >= 17.0);
    assert_eq!(front.done_about("language")["action"], "off");
}

#[test]
fn the_settings_have_the_filters_for_a_grown_up_only() {
    mock_only!();
    let (mut sam, front) = at_home(NAME, Some(&[]));
    go(&mut sam, "/settings");
    sam.until("the settings", |scene| words(scene).iter().any(|words| words.starts_with("Playing on this device")));
    sam.press("Playing on this device");
    let idle = |scene: &Scene| !words(scene).contains(&"Working…");
    sam.until("the filters", |scene| idle(scene) && words(scene).contains(&"Strong language: Mute"));
    sam.press("Strong language: Mute");
    sam.waits_for("kept", |_| front.done_about("language")["action"] == "mute");
    sam.until("how strong", |scene| idle(scene) && words(scene).contains(&"Strong language: Strong only"));
    sam.press("Strong language: Strong only");
    sam.waits_for("kept", |_| front.done_about("language")["from"] == 3);
}

#[test]
fn a_disc_with_a_part_a_childs_filters_leave_out_is_not_played() {
    mock_only!();
    let disc = "/play/disc/wittydvd/101";
    let opened = |kit: &Person| {
        kit.server().seen().iter().any(|seen| seen.starts_with("POST") && seen.ends_with("/discs/101/sessions"))
    };
    // Its marks, or the filters, can't be got past by a disc: its player has no filters.
    for some in [Some(&[("other", "skip", 1)][..]), None] {
        let (mut kit, _front) = at_home(KIDS, some);
        go(&mut kit, disc);
        kit.until("why not", |scene| words(scene).iter().any(|words| words.contains("done on a disc")));
        assert!(!opened(&kit), "{:?}", kit.server().seen());
    }
    // With none that need it, it goes on to the disc.
    let (mut kit, _front) = at_home(KIDS, Some(&[("other", "warn", 1)]));
    go(&mut kit, disc);
    kit.waits_for("the disc asked for", opened);
}
