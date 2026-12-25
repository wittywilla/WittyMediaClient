//! Search: typing, what is found, the recent searches, and the keyboard on a television's screen.

use super::*;
use witty_shell::Button;

const FIELD: &str = "search/field";

/// What the field says it holds, while Search is on the screen.
fn holds(scene: &Scene) -> Option<&str> {
    let access = scene.node(NodeId::of(FIELD))?.access.as_ref()?;
    assert_eq!((access.role, access.label.as_str()), (Role::SearchField, "Search your libraries"));
    access.value.as_deref()
}

/// How the search stands, as the line under the field says.
fn status(scene: &Scene) -> Option<&str> {
    Some(scene.node(NodeId::of("search/status"))?.access.as_ref()?.label.as_str())
}

/// The results as they are read: each heading, and the titles under it.
fn results(scene: &Scene) -> Vec<(String, Vec<String>)> {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for access in scene.nodes.iter().filter_map(|node| node.access.as_ref()) {
        match access.role {
            Role::Heading if access.level == 2 => groups.push((access.label.clone(), Vec::new())),
            Role::ListItem => groups.last_mut().expect("a heading over every title").1.push(access.label.clone()),
            _ => {}
        }
    }
    groups
}

/// Signs in to a window of this shape and opens Search from its menu's address.
fn searching(view: Viewport) -> Person {
    let mut sam = Person::framed(view, "lumen");
    open(&mut sam);
    sam
}

fn open(sam: &mut Person) {
    go(sam, "/search");
    sam.until("Search", |scene| holds(scene).is_some());
}

impl Person {
    /// Types on a keyboard: into the field, wherever focus is.
    fn types(&mut self, words: &str) {
        for letter in words.chars() {
            assert!(self.app.event(Event::Type(NodeId::of(FIELD), letter.into()), &mut Ask::default()));
        }
        self.look();
    }

    /// How many times these words were searched for.
    fn searched(&self, words: &str) -> usize {
        self.asked(&format!("GET /api/v2/search?q={words}&"))
    }

    /// Goes on until the app has this said, and says whether focus was asked to go somewhere with it.
    fn until_said(&mut self, words: &str) -> Option<NodeId> {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let mut ask = Ask::default();
            self.app.wake(&mut ask);
            self.look();
            if ask.announcing() == Some(words) {
                return ask.focusing();
            }
            assert!(Instant::now() < end, "never said {words}, only {:?}", super::words(&self.scene));
            let _ = self.woken.recv_timeout(Duration::from_millis(20));
        }
    }

    /// What is said when something is pressed, and where focus goes.
    fn pressing(&mut self, id: NodeId) -> (Option<String>, Option<NodeId>) {
        let action = self.scene.node(id).and_then(|node| node.action.clone()).expect("something to press");
        let mut ask = Ask::default();
        self.app.act(action, &mut ask);
        self.look();
        (ask.announcing().map(str::to_owned), ask.focusing())
    }

    /// Goes from one key of the keyboard on the screen to another with the arrows alone, as a person would: along to
    /// its column, and up or down to its row.
    fn walks_to(&mut self, from: NodeId, label: &str) -> NodeId {
        let place = |sam: &Self, id: NodeId| sam.scene.on_screen(sam.scene.node(id).unwrap()).0;
        let to = self.scene.nodes.iter().find(|node| {
            node.access.as_ref().is_some_and(|access| access.role == Role::Button && access.label == label)
        });
        let to = to.unwrap_or_else(|| panic!("no key {label}")).id;
        let mut at = from;
        for _ in 0..40 {
            if at == to {
                return at;
            }
            let (here, there) = (place(self, at), place(self, to));
            let way = match () {
                () if there.y >= here.bottom() => Direction::Down,
                () if there.bottom() <= here.y => Direction::Up,
                () if there.x >= here.right() => Direction::Right,
                () => Direction::Left,
            };
            at = self.go_to(at, way);
        }
        panic!("the arrows never came to {label}");
    }
}

#[test]
fn typing_finds_titles_and_groups_them_in_order() {
    mock_only!();
    let mut sam = searching(DESKTOP);
    assert_eq!(holds(&sam.scene), Some(""));
    assert_eq!(sam.scene.default_focus, Some(NodeId::of(FIELD)));
    sam.types("lantern");
    assert_eq!((holds(&sam.scene), status(&sam.scene)), (Some("lantern"), Some("Searching…")));
    sam.until_said("13 results");
    let found = results(&sam.scene);
    let headings: Vec<&str> = found.iter().map(|(heading, _)| heading.as_str()).collect();
    let all = [
        "Movies",
        "Shows",
        "Videos",
        "Music",
        "Audiobooks",
        "Podcasts",
        "Books",
        "Games",
        "Photos",
        "Radio",
        "Everything else",
    ];
    assert_eq!(headings, all);
    assert_eq!(found[0].1, ["Lantern Bay, 1972", "The Paper Lantern, 1987"]);
    assert_eq!(found[1].1, ["Lantern Street, 2011", "The Lantern Thief, Episode, 2012"]);
    assert_eq!(found[3].1, ["Track, 2003"].map(|line| format!("Lantern Waltz, {line}")));
    // It was asked for once, when the typing stopped, and not with every key.
    assert_eq!(sam.asked("GET /api/v2/search?"), 1);
    assert_eq!(status(&sam.scene), Some("13 results"));
    // The pictures come through the app's own fetching.
    let picture = sam.scene.nodes.iter().find_map(|node| match &node.paint {
        Paint::Image { url, .. } if url.contains("search-902") => Some(url.clone()),
        _ => None,
    });
    let picture = picture.expect("a picture of the film");
    sam.app.showing(&picture, 200, 300);
    sam.waits_for("asked for the picture", |sam| sam.asked(&format!("GET {picture}")) == 1);
}

#[test]
fn the_menus_search_opens_the_search_and_back_leaves_it() {
    mock_only!();
    for view in [DESKTOP, VIEW, TV] {
        let mut sam = Person::framed(view, "lumen");
        // A menu without room for it has it among the rest, as a phone's and a television's do here.
        let entry = |sam: &Person, label: &str| {
            let named = |node: &&witty_scene::Node| {
                node.action.is_some() && node.access.as_ref().is_some_and(|access| access.label == label)
            };
            sam.scene.nodes.iter().find(named).map(|node| node.id)
        };
        if entry(&sam, "Search").is_none() {
            let more = entry(&sam, "More").expect("a way to the rest of the menu");
            sam.pressing(more);
        }
        sam.press("Search");
        assert_eq!(holds(&sam.scene), Some(""), "{:?}", view.size);
        assert!(sam.app.goes_back());
        assert!(!sam.saw("POST /api/v2/screens/search"), "the server isn't asked for a page {:?} {:?}", view.size, sam.server().seen());
        sam.back();
        assert!(on(&sam.scene, "home", "/"));
    }
}

#[test]
fn an_answer_for_older_words_is_ignored() {
    mock_only!();
    let mut sam = searching(DESKTOP);
    sam.server().slow_search("lantern", Duration::from_millis(900));
    sam.types("lantern");
    sam.waits_for("searched for the first words", |sam| sam.searched("lantern") == 1);
    sam.types(" w");
    sam.until_said("2 results");
    let found = results(&sam.scene);
    std::thread::sleep(Duration::from_millis(1200));
    let mut ask = Ask::default();
    sam.app.wake(&mut ask);
    sam.look();
    assert_eq!(ask.announcing(), None);
    assert_eq!((results(&sam.scene), status(&sam.scene)), (found, Some("2 results")));
}

#[test]
fn return_searches_without_waiting() {
    mock_only!();
    let mut sam = searching(VIEW);
    sam.types("paper");
    sam.pressing(NodeId::of(FIELD));
    // The app isn't woken in between, so it isn't the wait that ran out.
    let end = Instant::now() + Duration::from_secs(20);
    while sam.searched("paper") == 0 {
        assert!(Instant::now() < end, "never searched");
        std::thread::sleep(Duration::from_millis(10));
    }
    sam.until_said("1 result");
    assert_eq!(sam.searched("paper"), 1);
}

#[test]
fn nothing_found_says_for_what() {
    mock_only!();
    let mut sam = searching(VIEW);
    sam.types("zzyzzy");
    sam.until_said("Nothing found for “zzyzzy”");
    assert_eq!(status(&sam.scene), Some("Nothing found for “zzyzzy”"));
    assert!(results(&sam.scene).is_empty());
    // Clearing it is one press, and focus goes back to typing.
    let (_, focus) = sam.pressing(NodeId::of("search/clear"));
    assert_eq!((focus, holds(&sam.scene), status(&sam.scene)), (Some(NodeId::of(FIELD)), Some(""), None));
}

#[test]
fn a_search_that_fails_says_why_and_can_be_tried_again() {
    mock_only!();
    let mut sam = searching(DESKTOP);
    sam.server().searching_fails(true);
    sam.types("tin moon");
    let why = "The search is being made ready. Try again in a moment.";
    sam.until("why", |scene| words(scene).contains(&why));
    let alert = sam.scene.node(NodeId::of("search/problem")).and_then(|node| node.access.as_ref()).unwrap();
    assert_eq!(alert.role, Role::Alert);
    sam.server().searching_fails(false);
    sam.press("Try again");
    assert_eq!(status(&sam.scene), Some("Searching…"));
    sam.until_said("2 results");
    assert_eq!(sam.searched("tin+moon"), 2);
}

#[test]
fn recent_searches_are_chosen_and_forgotten() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    sam.server().searched_for(NAME, &["tin moon", "paper", "reel 00"]);
    open(&mut sam);
    sam.until("the recent searches", |scene| words(scene).contains(&"Search for tin moon"));
    sam.press("Search for paper");
    assert_eq!(holds(&sam.scene), Some("paper"));
    sam.until_said("1 result");
    sam.press("Clear the search");
    // One is forgotten, and focus goes to the one that takes its place.
    let forget = |sam: &Person, words: &str| {
        let label = format!("Forget {words}");
        sam.scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(|a| a.label == label)).map(|node| node.id)
    };
    let paper = forget(&sam, "paper").unwrap();
    let (said, focus) = sam.pressing(paper);
    assert_eq!(said.as_deref(), Some("Forgot paper"));
    assert_eq!(focus, forget(&sam, "reel 00"));
    assert!(focus.is_some());
    assert!(!words(&sam.scene).contains(&"Search for paper"));
    sam.waits_for("forgot one", |sam| sam.server().recent_searches(NAME) == ["tin moon", "reel 00"]);
    // One the server won't forget comes back, with the reason.
    sam.server().forgetting_fails(true);
    sam.press("Forget tin moon");
    let why = "That wasn't forgotten. The server is busy. Try again in a moment.";
    sam.until("why", |scene| words(scene).contains(&why) && words(scene).contains(&"Search for tin moon"));
    sam.server().forgetting_fails(false);
    sam.press("Forget all recent searches");
    assert!(words(&sam.scene).iter().any(|words| words.starts_with("Find anything on this server")));
    sam.waits_for("forgot all", |sam| sam.server().recent_searches(NAME).is_empty());
}

#[test]
fn a_television_is_typed_on_with_the_arrows_alone() {
    mock_only!();
    let mut sam = searching(TV);
    let mut at = sam.at();
    let label = |sam: &Person, id| sam.scene.node(id).and_then(|node| Some(node.access.as_ref()?.label.clone()));
    assert_eq!(label(&sam, at).as_deref(), Some("A"), "focus starts on the first key");
    let mut typed = String::new();
    for key in ["T", "I", "N", "Space", "M", "O", "X", "Delete", "O", "0", "Delete"] {
        at = sam.walks_to(at, key);
        let (said, _) = sam.pressing(at);
        match key {
            "Space" => typed.push(' '),
            "Delete" => drop(typed.pop()),
            letter => typed.push_str(&letter.to_lowercase()),
        }
        assert_eq!(holds(&sam.scene), Some(typed.as_str()));
        assert_eq!(said.as_deref(), Some(if key == "Space" { "Space" } else { typed.as_str() }));
    }
    assert_eq!(typed, "tin moo");
    sam.until_said("2 results");
    // Along to the end of the row and on into the results, and into a title from there.
    for _ in 0..8 {
        at = sam.go_to(at, Direction::Right);
    }
    assert_eq!(sam.scene.node(at).and_then(|node| Some(node.access.as_ref()?.role)), Some(Role::ListItem));
    if label(&sam, at).as_deref() == Some("Tin Moon Dances, Album, 2001") {
        at = sam.go_to(at, Direction::Up);
    }
    assert_eq!(label(&sam, at).as_deref(), Some("Seven Tin Moons, 1995"));
    sam.pressing(at);
    sam.until("the title's page", |scene| on(scene, "detail", "/item/913"));
    sam.back_past_the_menu();
    assert_eq!(holds(&sam.scene), Some("tin moo"));
    // Back into the keyboard, which clears it all; then Back leaves.
    let from = sam.go_to(at, Direction::Left);
    let clear = sam.walks_to(from, "Clear");
    assert_eq!(sam.pressing(clear).0.as_deref(), Some("Empty"));
    assert_eq!(holds(&sam.scene), Some(""));
    sam.back();
    assert!(on(&sam.scene, "home", "/"));
}

impl Person {
    /// Back on a television's page goes to the menu first, and from there to the place before.
    fn back_past_the_menu(&mut self) {
        let mut ask = Ask::default();
        assert!(self.app.event(Event::Back, &mut ask));
        self.look();
        if let Some(menu) = ask.focusing() {
            self.app.focused(&self.scene, menu);
            self.back();
        }
    }
}

#[test]
fn a_real_keyboard_types_straight_in_on_a_television() {
    mock_only!();
    let mut sam = searching(TV);
    let (key, field) = (sam.at(), NodeId::of(FIELD));
    // Whatever has focus, the field takes it: also C and Space, which do other things elsewhere.
    assert_eq!(sam.app.types_into(Some(key), "c"), Some(field));
    assert_eq!(sam.app.types_into(Some(key), " "), Some(field));
    assert_eq!(sam.app.types_into(Some(key), ""), Some(field), "Backspace");
    let mut ask = Ask::default();
    assert!(sam.app.event(Event::Type(field, "p".into()), &mut ask));
    sam.look();
    assert_eq!((holds(&sam.scene), ask.focusing()), (Some("p"), Some(field)));
    assert!(sam.scene.node(key).is_none(), "whoever types needs no keyboard on the screen");
    assert!(sam.app.event(Event::Erase(field), &mut Ask::default()));
    sam.look();
    assert_eq!(holds(&sam.scene), Some(""));
    // A title that has focus is pressed by Space, and letters still go to the field.
    assert_eq!(sam.app.types_into(Some(NodeId::of("search/hit/902")), " "), None);
    assert_eq!(sam.app.types_into(Some(NodeId::of("search/hit/902")), "x"), Some(field));
    sam.press("Show the keyboard on the screen");
    assert_eq!(sam.at(), key);
    sam.back();
    assert_eq!(sam.app.types_into(Some(key), "c"), None, "only on Search");
}

#[test]
fn a_controller_brings_the_keyboard_and_a_click_on_the_field_takes_it_away() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    assert!(sam.app.event(Event::Button(Button::Search), &mut Ask::default()));
    sam.look();
    let key = sam.at();
    assert_ne!(key, NodeId::of(FIELD));
    let mut ask = Ask::default();
    assert!(sam.app.pointed(NodeId::of(FIELD), 0.0, 0.0, &mut ask));
    sam.look();
    assert_eq!((ask.focusing(), sam.at()), (Some(NodeId::of(FIELD)), NodeId::of(FIELD)));
    // A button of the controller brings it back. Paging stays the window's.
    assert!(!sam.app.event(Event::Button(Button::RightTrigger), &mut Ask::default()));
    sam.look();
    assert_eq!(sam.at(), key);
}

#[test]
fn a_result_opens_its_page_and_back_finds_the_search_as_it_was_left() {
    mock_only!();
    let mut sam = searching(VIEW);
    sam.types("lantern");
    sam.until_said("13 results");
    let card = sam.focus("Lantern in the attic");
    let (offset, place) = (scrolled(&sam.scene), sam.scene.node(card).unwrap().rect);
    assert!(offset > 0.0, "the results weren't scrolled");
    let found = results(&sam.scene);
    sam.press("Lantern in the attic");
    // The search stays up until the page is there.
    assert_eq!(holds(&sam.scene), Some("lantern"));
    sam.until("the title's page", |scene| on(scene, "detail", "/item/901"));
    assert!(drawn(&sam.scene, "Lantern in the attic"));
    sam.waits_for("kept the search", |sam| sam.server().recent_searches(NAME) == ["lantern"]);
    sam.back();
    assert_eq!((holds(&sam.scene), status(&sam.scene)), (Some("lantern"), Some("13 results")));
    assert_eq!((results(&sam.scene), scrolled(&sam.scene)), (found, offset));
    assert_eq!(sam.scene.node(card).unwrap().rect, place);
    assert_eq!(sam.searched("lantern"), 1, "it isn't searched for again");
    // It is among the recent ones now.
    sam.press("Clear the search");
    sam.until("the recent search", |scene| words(scene).contains(&"Search for lantern"));
    sam.back();
    sam.until("Home", |scene| on(scene, "home", "/"));
}

#[test]
fn more_results_come_when_asked_for() {
    mock_only!();
    let mut sam = searching(DESKTOP);
    sam.types("reel");
    sam.until_said("Showing 100 of 130 results");
    sam.press("More results");
    let focus = sam.until_said("130 results");
    assert_eq!(focus, Some(NodeId::of("search/hit/2101")), "focus goes to the first of the new ones");
    assert_eq!(results(&sam.scene)[0].1.len(), 130);
    assert!(!words(&sam.scene).contains(&"More results"));
}

#[test]
fn an_address_with_words_searches_for_them() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    go(&mut sam, "/search?q=tin%20moon");
    sam.until("Search", |scene| holds(scene) == Some("tin moon"));
    sam.until_said("2 results");
    // Another one, from the search itself, is put in the same place.
    go(&mut sam, "/search?q=paper");
    sam.until_said("1 result");
    assert_eq!(holds(&sam.scene), Some("paper"));
    sam.back();
    assert!(on(&sam.scene, "home", "/"));
}
