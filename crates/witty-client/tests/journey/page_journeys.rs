//! What the app adds to Home, to a library's page and to a title's, used as a person would. The made-up server has none
//! of what is asked for there, so a small one in front of it answers for that and passes everything else on.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::AtomicBool;

use serde_json::{Value, json};

use super::*;

/// What the server in front answers to a request: its method, its address and its body. `None`: the made-up one's to
/// answer.
pub(super) type Says = fn(&str, &str, &Value) -> Option<Value>;

pub(super) struct Front {
    address: SocketAddr,
    /// Everything it was asked for and answered itself.
    asked: Arc<Mutex<Vec<(String, Value)>>>,
    over: Arc<AtomicBool>,
}

impl Drop for Front {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect(self.address);
    }
}

impl Front {
    fn new(mock: &Mock, says: Says) -> Self {
        let (asked, over) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicBool::new(false)));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let behind = mock.url().trim_start_matches("http://").to_owned();
        let (heard, ended) = (asked.clone(), over.clone());
        std::thread::spawn(move || {
            for client in listener.incoming() {
                if ended.load(Ordering::Relaxed) {
                    return;
                }
                let (Ok(client), heard, behind) = (client, heard.clone(), behind.clone()) else { continue };
                // The app may have gone; that's its business.
                std::thread::spawn(move || drop(pass(client, says, &heard, &behind)));
            }
        });
        Self { address, asked, over }
    }

    /// What was sent with the requests that start like this.
    fn sent(&self, start: &str) -> Vec<Value> {
        self.asked.lock().unwrap().iter().filter(|(asked, _)| asked.starts_with(start)).map(|(_, body)| body.clone()).collect()
    }
}

/// Answers one request, and closes.
fn pass(mut client: TcpStream, says: Says, heard: &Mutex<Vec<(String, Value)>>, behind: &str) -> std::io::Result<()> {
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
    let mut parts = first.split(' ');
    let (method, path) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let sent = serde_json::from_slice::<Value>(&body).unwrap_or_default();
    if let Some(answer) = says(method, path, &sent) {
        heard.lock().unwrap().push((format!("{method} {path}"), sent));
        let answer = answer.to_string();
        let length = answer.len();
        return write!(
            client,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{answer}"
        );
    }
    let mut server = TcpStream::connect(behind)?;
    server.write_all(format!("{head}Connection: close\r\n\r\n").as_bytes())?;
    server.write_all(&body)?;
    // It says that it closes, or the app would ask the next thing on the same connection.
    let (mut answer, mut first) = (BufReader::new(server), String::new());
    answer.read_line(&mut first)?;
    client.write_all(format!("{first}Connection: close\r\n").as_bytes())?;
    std::io::copy(&mut answer, &mut client)?;
    Ok(())
}

/// Somebody at Home, in a window of this shape, on a server that also answers this.
pub(super) fn at_home(name: &str, view: Viewport, look: &str, says: Says) -> (Person, Front) {
    let mut sam = Person::new();
    sam.server().look(look);
    sam.view = view;
    let front = Front::new(sam.server(), says);
    sam.look();
    sam.type_in("Server address", &format!("http://{}", front.address));
    sam.type_in("Name", name);
    if !matches!(name, KIDS | GUEST) {
        sam.type_in("Password", PASSWORD);
    }
    sam.press("Sign in");
    sam.until("Home", |scene| on(scene, "home", "/"));
    sam.settles();
    (sam, front)
}

/// A page as the server's own tests have it.
pub(super) fn canned(id: &str) -> Value {
    let case: Value = serde_json::from_str(witty_screens_assets::case(id).unwrap()).unwrap();
    case["expected"]["document"].clone()
}

fn form(body: &Value) -> &str {
    match body["formFactor"].as_str() {
        Some(form @ ("tv" | "phone")) => form,
        _ => "desktop",
    }
}

fn title(id: &str, kind: &str, more: Value) -> Value {
    let mut item = json!({"id": id, "libraryId": "1", "libraryKind": "movies", "kind": kind, "title": "Made up", "addedAt": "2026-01-01T00:00:00Z"});
    item.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    item
}

/// Two libraries, a film with everything to say about it, a show, and what an administrator asks about them.
pub(super) fn films(method: &str, path: &str, body: &Value) -> Option<Value> {
    let path = path.strip_prefix("/api/v2/")?;
    let (at, query) = path.split_once('?').unwrap_or((path, ""));
    let library = |id: &str, name: &str, kind: &str| json!({"id": id, "name": name, "kind": kind, "titles": 24, "createdAt": "2026-01-01T00:00:00Z"});
    Some(match (method, at) {
        ("GET", "libraries") => json!({"libraries": [library("1", "Movies", "movies"), library("2", "Shows", "shows")]}),
        ("GET", "libraries/1/scan" | "libraries/2/scan") => json!({"scanning": at.contains("/1/"), "state": "idle", "problems": []}),
        ("POST", "libraries/1/scan") => json!({"outcome": "started", "mode": body["mode"]}),
        ("GET", "saved-views") => json!({"views": []}),
        ("GET", "modules/actions") => json!({"actions": [], "playerControls": []}),
        ("GET", "items/103") => title("103", "movie", json!({"genres": ["Adventure", "Family"]})),
        ("GET", "items/1205") => title("1205", "episode", json!({"libraryId": "2", "index": 5, "parentId": "20"})),
        ("GET", "items/20") => title("20", "season", json!({"libraryId": "2", "index": 2, "parentId": "1"})),
        ("GET", "items/1") => title("1", "show", json!({"libraryId": "2", "title": "Show 1", "network": "Channel One", "genres": ["Drama"]})),
        ("GET", "items/103/watch-offers" | "items/1/watch-offers") => json!({"region": "US", "groups": [
            {"kind": "subscription", "services": [{"key": "one", "name": "Example Stream"}]},
            {"kind": "rent", "services": [{"key": "two", "name": "Example Rentals"}, {"key": "three", "name": "Sample Shop"}]}]}),
        ("GET", "match/queue") => json!({"rows": [], "total": 3, "counts": [{"state": "review", "count": 3}]}),
        ("GET", "browse/filters") => {
            let none = json!([]);
            json!({"genres": none, "studios": none, "networks": none, "decades": none, "content": none, "resolutions": none,
                "audio": none, "subtitles": none, "audioFormats": none, "tags": none, "editions": none, "titles": none,
                "services": none, "years": [{"value": "1950", "label": "1950", "count": 4}],
                "series": [{"value": "One", "label": "One", "count": 2}]})
        }
        ("GET", "browse") if query.contains("shuffle") => json!({"total": 1, "items": [title("103", "movie",
            json!({"title": "Movie 3", "year": 1993, "runtimeMs": 6_300_000, "genres": ["Adventure"]}))]}),
        ("POST", "meta/item/103/preview") => json!({"id": "9", "url": "", "sourceLabel": "A source", "title": "Movie 3",
            "unchanged": 3, "changes": [
                {"field": "overview", "label": "Overview", "current": "Old", "incoming": "New words", "locked": false,
                    "change": true, "apply": true, "note": ""},
                {"field": "title", "label": "Title", "current": "Movie 3", "incoming": "Movie three", "locked": false,
                    "change": true, "apply": true, "note": ""}]}),
        ("POST", "screens/detail") => {
            let id = match (form(body), body["params"]["item"].as_str(), body["params"]["show"].as_str()) {
                ("tv", Some("103"), _) => "detail-film-tv",
                ("phone", Some("103"), _) => "detail-film-phone",
                (_, Some("103"), _) => "detail-film-facts-desktop",
                (_, Some("1205"), _) => "detail-episode-tv",
                ("tv", _, Some("1")) => "detail-show-tv",
                (_, _, Some("1")) => "detail-show",
                _ => return None,
            };
            canned(id)
        }
        ("POST", "screens/library") => match form(body) {
            "tv" => canned("library-films-tv"),
            "phone" => canned("library-films-phone"),
            _ => canned("library-films-desktop"),
        },
        _ => return None,
    })
}

fn has(scene: &Scene, label: &str) -> bool {
    words(scene).iter().any(|said| said.starts_with(label))
}

#[test]
fn a_title_leads_to_its_library_and_what_can_be_done_with_it_is_in_one_menu() {
    mock_only!();
    let (mut sam, _front) = at_home(NAME, DESKTOP, "classic", films);
    go(&mut sam, "/item/103");
    sam.until("where it is", |scene| has(scene, "Adventure") && has(scene, "With a subscription"));
    for label in ["Watch later", "Share"] {
        assert!(has(&sam.scene, label), "{label}: {:?}", words(&sam.scene));
    }
    assert!(!has(&sam.scene, "Artwork"), "upkeep is behind More");
    sam.press("More");
    for label in ["Save to collection or playlist", "Extras and versions", "Check for new details", "Artwork"] {
        assert!(has(&sam.scene, label), "{label}: {:?}", words(&sam.scene));
    }
    sam.back();
    sam.press("Adventure");
    sam.until("the library", |scene| has(scene, "Clear filters"));
}

#[test]
fn a_guest_is_not_offered_what_only_others_may() {
    mock_only!();
    let (mut sam, _front) = at_home(GUEST, DESKTOP, "classic", films);
    go(&mut sam, "/item/103");
    sam.until("where it is", |scene| has(scene, "Adventure"));
    // Without its upkeep there may be few enough buttons for no More at all.
    if has(&sam.scene, "More") {
        sam.press("More");
    }
    for label in ["Save to collection", "Artwork", "Check for new details"] {
        assert!(!has(&sam.scene, label), "{label}");
    }
}

#[test]
fn new_details_are_taken_one_by_one() {
    mock_only!();
    let says: Says = |method, path, body| match (method, path) {
        ("POST", "/api/v2/meta/item/103/refresh") => Some(json!({"batch": "b1", "editor": editor()})),
        ("POST", "/api/v2/meta/undo") => Some(json!({"undone": 1})),
        _ => films(method, path, body),
    };
    let (mut sam, front) = at_home(NAME, DESKTOP, "classic", says);
    go(&mut sam, "/item/103");
    sam.until("the title", |scene| has(scene, "Adventure"));
    sam.press("More");
    sam.press("Check for new details");
    sam.until("what would change", |scene| has(scene, "Overview: New words"));
    sam.press("Title: Movie three");
    assert!(has(&sam.scene, "Title: stays as it is"));
    sam.press("Update it");
    sam.until("a way back", |scene| has(scene, "Undo"));
    assert_eq!(front.sent("POST /api/v2/meta/item/103/refresh"), [json!({"fields": ["overview"]})]);
    sam.press("Undo");
    sam.waits_for("it to be put back", |_| front.sent("POST /api/v2/meta/undo") == [json!({"batch": "b1"})]);
}

pub(super) fn editor() -> Value {
    let field = |name: &str, value: &str| json!({"name": name, "label": name, "value": value, "locked": false, "canRevert": false});
    json!({"target": "item", "id": "103", "libraryId": "1", "name": "Movie 3", "file": "", "kind": "movie",
        "updatedAt": "2026-01-01T00:00:00Z", "fields": [field("title", "Movie 3"), field("poster", "/api/items/103/poster?w=480"), field("backdrop", "")],
        "matching": {"mode": "auto", "confidence": 90, "reasons": [], "suggestions": [], "canUndo": false},
        "moveInfo": {"can": false, "options": []}, "introAuto": false, "canDelete": false})
}

#[test]
fn a_librarys_filters_and_its_files_are_seen_to_from_its_title() {
    mock_only!();
    let (mut sam, front) = at_home(NAME, DESKTOP, "classic", films);
    go(&mut sam, "/library/1");
    sam.until("the library", |scene| has(scene, "More filters"));
    assert!(!has(&sam.scene, "Clear filters"));
    sam.press("More filters");
    sam.until("the filters", |scene| has(scene, "Year: Any"));
    sam.press("Year: Any");
    sam.press("1950 (4)");
    sam.until("the filtered library", |scene| has(scene, "More filters · 1"));
    let asked = front.sent("POST /api/v2/screens/library");
    assert_eq!(asked.last().unwrap()["params"]["query"]["year"], "1950");
    sam.press("Clear filters");
    sam.until("all of it", |scene| !has(scene, "Clear filters"));

    sam.press("Manage");
    sam.until("the menu", |scene| has(scene, "Fix matches: 3 waiting"));
    sam.press("Scan for changes");
    sam.waits_for("a scan", |_| front.sent("POST /api/v2/libraries/1/scan") == [json!({"mode": "changes"})]);
    // All of it is only read again once that is said to be meant.
    sam.press("Manage");
    sam.until("the menu", |scene| has(scene, "Full rescan"));
    sam.press("Full rescan");
    sam.look();
    assert_eq!(front.sent("POST /api/v2/libraries/1/scan").len(), 1);
}

#[test]
fn home_says_that_files_are_being_read_and_lets_an_administrator_add_a_library() {
    mock_only!();
    // Only what can be seen is drawn, so the window is large enough for all of Home.
    let all = Viewport { size: (2600.0, 6000.0), ..DESKTOP };
    for (name, may) in [(NAME, true), (KIDS, false)] {
        let (mut sam, _front) = at_home(name, all, "classic", films);
        sam.until("the news", |scene| has(scene, "Still reading your files"));
        assert_eq!(has(&sam.scene, "Add a library"), may, "{name}");
        assert_eq!(has(&sam.scene, "Manage libraries"), may, "{name}");
        if may {
            // It is pressed, not only seen.
            sam.press("Add a library");
        }
    }
}

/// The same with pictures to choose from for the film.
pub(super) fn pictured(method: &str, path: &str, body: &Value) -> Option<Value> {
    let choice = |id: &str, from: &str| json!({"url": format!("/api/items/{id}/poster?w=480"), "source": "made", "sourceLabel": from, "selected": id == "103"});
    match (method, path) {
        ("GET", "/api/v2/meta/item/103") => Some(editor()),
        ("GET", path) if path.starts_with("/api/v2/meta/item/103/artwork?") => {
            Some(json!({"candidates": [choice("103", "Made here"), choice("104", "A source"), choice("105", "Another")], "warnings": []}))
        }
        ("PUT", "/api/v2/meta/item/103") => Some(json!({"batch": "b2", "editor": editor()})),
        ("POST", "/api/v2/meta/undo") => Some(json!({"undone": 1})),
        _ => films(method, path, body),
    }
}

#[test]
fn a_titles_picture_is_chosen_on_a_page_of_its_own_and_put_back() {
    mock_only!();
    let (mut sam, front) = at_home(NAME, DESKTOP, "classic", pictured);
    go(&mut sam, "/item/103");
    sam.until("the title", |scene| has(scene, "Adventure"));
    sam.press("More");
    sam.press("Artwork");
    sam.until("the pictures", |scene| has(scene, "Artwork for Movie 3") && has(scene, "A source"));
    assert!(has(&sam.scene, "In use"));
    sam.press("A source");
    sam.until("a way back", |scene| has(scene, "Undo"));
    let sent = front.sent("PUT /api/v2/meta/item/103");
    assert_eq!(sent, [json!({"fields": [{"name": "poster", "value": "/api/items/104/poster?w=480"}]})]);
    sam.press("Undo");
    sam.waits_for("it to be put back", |_| front.sent("POST /api/v2/meta/undo") == [json!({"batch": "b2"})]);
    // Another kind of picture, and then the title again.
    sam.until("the kinds", |scene| has(scene, "Backdrop"));
    sam.press("Backdrop");
    sam.waits_for("the backdrops", |_| !front.sent("GET /api/v2/meta/item/103/artwork?kind=backdrop").is_empty());
    sam.back();
    sam.until("the title", |scene| has(scene, "Watch later"));
}
