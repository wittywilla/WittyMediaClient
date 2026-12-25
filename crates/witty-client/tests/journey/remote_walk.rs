//! Someone holding only a remote: arrows, OK, OK held down and Back. Focus is moved and kept as the
//! window's shell does it, so what these lose, a person would lose.

use super::*;

struct Remote {
    sam: Person,
    focused: Option<NodeId>,
    places: HashMap<NodeId, NodeId>,
    rows: HashMap<(NodeId, String), NodeId>,
    left: bool,
}

#[derive(Clone, Copy)]
enum Press {
    Ok,
    Hold,
    Back,
}

impl Remote {
    fn new() -> Self {
        let sam = Person::framed(TV, "lumen");
        let mut remote = Self { sam, focused: None, places: HashMap::new(), rows: HashMap::new(), left: false };
        remote.settle();
        remote
    }

    fn lay(&mut self) {
        let before = self.sam.scene.clone();
        // Once each, as the window does: what a screen claims focus with is said only once.
        let sam = &mut self.sam;
        let scene = sam.app.scene(&sam.view, Some(&before), &mut sam.text);
        sam.scene = sam.app.dress(scene, &sam.view, Some(&before), &mut sam.text);
        let scene = &mut self.sam.scene;
        let there = |id: &NodeId| scene.node(*id).is_some_and(|node| node.focus.is_some());
        let same = before.id == scene.id;
        if let (false, Some(focused)) = (same, self.focused) {
            self.places.insert(before.id, focused);
        }
        let kept = self.focused.filter(|id| there(id) || (same && scene.outgrown_by(*id, Some(&before))));
        let near = || {
            if !same || before.default_focus != scene.default_focus {
                return None;
            }
            let gone = before.node(self.focused?).map(|node| before.on_screen(node).0)?;
            witty_scene::spatial::closest(scene, gone)
        };
        let had = self.focused;
        self.focused = scene
            .claim
            .filter(there)
            .or(kept)
            .or_else(|| self.places.get(&scene.id).copied().filter(|id| !same && there(id)))
            .or_else(near)
            .or(scene.default_focus);
        let moved = self.focused.filter(|id| Some(*id) != had && there(id));
        if let Some(id) = moved.filter(|_| same || scene.claim.is_some()) {
            self.sam.app.reveal(scene, id);
        }
        if let Some(id) = moved {
            self.sam.app.focused(scene, id);
        }
    }

    fn after(&mut self, mut ask: Ask) {
        if let Some(id) = ask.focusing() {
            self.focused = Some(id);
        }
        ask = Ask::default();
        _ = ask;
    }

    /// Until the screen is the same three times running, with nothing more asked of the server.
    fn settle(&mut self) {
        let end = Instant::now() + Duration::from_secs(6);
        let (mut before, mut same) = (None, 0);
        while same < 2 && Instant::now() < end {
            self.lay();
            let now: Vec<String> = words(&self.sam.scene).into_iter().map(str::to_owned).collect();
            let now = Some((now, self.sam.server().seen().len()));
            same = if before == now { same + 1 } else { 0 };
            before = now;
            let _ = self.sam.woken.recv_timeout(Duration::from_millis(100));
            let mut ask = Ask::default();
            self.sam.app.wake(&mut ask);
            self.after(ask);
        }
    }

    fn tell(&mut self, event: Event) -> bool {
        let mut ask = Ask::default();
        let taken = self.sam.app.event(event, &mut ask);
        self.after(ask);
        taken
    }

    fn next(&self, direction: Direction) -> Option<NodeId> {
        let scene = &self.sam.scene;
        let Some(from) = self.focused.filter(|id| scene.node(*id).is_some()) else {
            return witty_scene::step(scene, None, direction);
        };
        self.sam.app.next(scene, from, direction).or_else(|| {
            let left = |row: &str| self.rows.get(&(scene.id, row.to_owned())).copied();
            witty_scene::step_with(scene, Some(from), direction, &left)
        })
    }

    fn focus(&mut self, id: NodeId) {
        self.focused = Some(id);
        if let Some(row) = self.sam.scene.node(id).and_then(|node| node.focus.as_ref()?.group.clone()) {
            self.rows.insert((self.sam.scene.id, row), id);
        }
        self.sam.app.focused(&self.sam.scene, id);
        self.sam.app.reveal(&mut self.sam.scene, id);
        self.lay();
    }

    fn arrow(&mut self, direction: Direction) {
        let kept = self.focused.is_some_and(|from| {
            self.sam.scene.node(from).is_some() && self.sam.app.keeps(&self.sam.scene, from, direction)
        });
        if !kept && let Some(from) = self.focused && self.sam.scene.scroll_box(from, direction) {
            return self.lay();
        }
        let next = if kept { None } else { self.next(direction) };
        match next.filter(|next| Some(*next) != self.focused) {
            Some(id) => self.focus(id),
            None => {
                let event = match direction {
                    Direction::Up => Event::Up,
                    Direction::Down => Event::Down,
                    Direction::Left => Event::Left,
                    _ => Event::Right,
                };
                self.tell(event);
                self.lay();
            }
        }
    }

    fn confirm(&mut self) {
        let node = self.focused.and_then(|id| self.sam.scene.node(id));
        let field = node.is_some_and(|node| {
            node.access.as_ref().is_some_and(|access| matches!(access.role, Role::TextField | Role::SearchField))
        });
        let action = node.and_then(|node| node.action.clone());
        if field && self.focused.is_some_and(|id| self.tell(Event::Typing(id))) {
            return;
        }
        match action {
            Some(action) => {
                let mut ask = Ask::default();
                self.sam.app.act(action, &mut ask);
                self.after(ask);
            }
            None => _ = self.tell(Event::PlayPause),
        }
    }

    fn press(&mut self, press: Press) {
        match press {
            Press::Ok => self.confirm(),
            Press::Hold => {
                let held = self.focused.filter(|id| self.sam.app.offers(*id));
                if !held.is_some_and(|id| self.tell(Event::Context(id))) {
                    self.confirm();
                }
            }
            Press::Back => {
                if !self.sam.app.goes_back() {
                    self.left = true;
                    return;
                }
                self.tell(Event::Back);
            }
        }
        self.settle();
    }

    fn label(&self, id: Option<NodeId>) -> String {
        let node = id.and_then(|id| self.sam.scene.node(id));
        let label = node.and_then(|node| node.access.as_ref()).map(|access| access.label.clone());
        label.unwrap_or_else(|| if node.is_some() { "(no words)".into() } else { "(nothing)".into() })
    }

    fn here(&self) -> String {
        format!("[{}] on {:?}", self.sam.scene.title, self.label(self.focused))
    }

    /// Everything that the arrows get to, from where focus is, without pressing anything.
    fn reachable(&mut self) -> Vec<NodeId> {
        let start = self.focused;
        let mut seen: Vec<NodeId> = start.into_iter().collect();
        let mut at = 0;
        while at < seen.len() && seen.len() < 120 {
            for direction in [Direction::Up, Direction::Down, Direction::Left, Direction::Right] {
                self.focused = Some(seen[at]);
                if self.sam.scene.node(seen[at]).is_none() {
                    continue;
                }
                if let Some(next) = self.next(direction).filter(|next| !seen.contains(next)) {
                    seen.push(next);
                }
            }
            at += 1;
        }
        self.focused = start;
        seen
    }
}

fn arrive(route: &str) -> Remote {
    let mut remote = Remote::new();
    if route != "/" {
        let mut ask = Ask::default();
        remote.sam.app.act(Action::Navigate(route.into()), &mut ask);
        remote.after(ask);
        remote.settle();
    }
    remote
}

impl Remote {
    /// The arrows bring focus to what these words are of, among what they get to from here.
    fn goes_to(&mut self, label: &str) -> NodeId {
        let all = self.reachable();
        let found = all.iter().copied().find(|id| self.label(Some(*id)).starts_with(label));
        let id = found.unwrap_or_else(|| {
            panic!("no {label} among {:?}", all.iter().map(|id| self.label(Some(*id))).collect::<Vec<_>>())
        });
        self.focus(id);
        self.settle();
        id
    }
}

impl Remote {
    /// Focus goes to something, OK is pressed, and then Back once: what came up, and focus is where it was.
    fn opens_and_comes_back(&mut self, label: &str, shows: &str) {
        let at = self.goes_to(label);
        let was = self.here();
        self.press(Press::Ok);
        // What has to be asked of the server first comes a little later.
        let end = Instant::now() + Duration::from_secs(8);
        while !drawn(&self.sam.scene, shows) && Instant::now() < end {
            let _ = self.sam.woken.recv_timeout(Duration::from_millis(100));
            self.sam.app.wake(&mut Ask::default());
            self.settle();
        }
        assert!(drawn(&self.sam.scene, shows), "{label} opened {} instead of {shows}", self.here());
        self.press(Press::Back);
        assert_eq!(self.focused, Some(at), "Back from {shows} gave {}, not {was}", self.here());
    }
}

#[test]
fn back_from_a_page_of_the_settings_comes_to_the_row_it_was_opened_from() {
    mock_only!();
    let mut remote = arrive("/settings");
    remote.opens_and_comes_back("Name and username", "Profile");
    // And again from the same page, which was the first one's to forget.
    remote.opens_and_comes_back("Password", "Password");
}

#[test]
fn back_from_what_the_diagnostics_opened_comes_to_them_again() {
    mock_only!();
    let mut remote = arrive("native:diagnostics");
    remote.opens_and_comes_back("What this device does with the app", "This app");
    assert!(drawn(&remote.sam.scene, "Help and diagnostics"), "{}", remote.here());
}

#[test]
fn a_pages_menu_gives_focus_back_to_its_button() {
    mock_only!();
    let mut remote = arrive("/library/1");
    remote.opens_and_comes_back("More", "Ask for this page again");
}

#[test]
fn a_card_held_down_opens_its_menu_and_back_comes_to_the_card() {
    mock_only!();
    let mut remote = arrive("/");
    let card = remote.goes_to("Film 3, 1993, 42 percent");
    remote.press(Press::Hold);
    assert!(drawn(&remote.sam.scene, "Open"), "{}", remote.here());
    remote.press(Press::Back);
    assert_eq!(remote.focused, Some(card), "{}", remote.here());
}

#[test]
fn a_sheet_of_the_player_gives_focus_back_to_its_button_and_every_screen_can_be_left() {
    mock_only!();
    let mut remote = arrive("/");
    let play = remote.goes_to("Play");
    remote.press(Press::Ok);
    remote.opens_and_comes_back("Choose subtitles", "Off");
    remote.opens_and_comes_back("Choose the sound track", "French");
    remote.opens_and_comes_back("More: speed", "Audio & language");
    // Back takes the controls away if the film is going, and then leaves, to where it was played from.
    for _ in 0..2 {
        if !on(&remote.sam.scene, "home", "/") {
            remote.press(Press::Back);
        }
    }
    assert!(on(&remote.sam.scene, "home", "/") && remote.focused == Some(play), "{}", remote.here());
}

#[test]
fn back_from_the_bell_and_the_profiles_comes_to_what_opened_them() {
    mock_only!();
    let mut remote = arrive("/");
    remote.opens_and_comes_back("Alerts", "What is new on the server");
    remote.opens_and_comes_back("Profiles", "Who's watching?");
}

#[test]
fn no_screen_is_a_dead_end() {
    mock_only!();
    let routes = [
        "/item/105", "/library/1", "/search", "/settings", "native:notifications", "native:profiles",
        "native:diagnostics", "native:away", "native:party", "native:remote", "native:credits", "native:downloads",
        "/settings/network", "/settings/playback",
    ];
    for route in routes {
        let mut remote = arrive(route);
        let mut steps = 0;
        while !on(&remote.sam.scene, "home", "/") {
            assert!(steps < 4, "{route} is not left: {}", remote.here());
            remote.press(Press::Back);
            assert!(!remote.left, "{route} leaves the app");
            assert!(remote.focused.is_some(), "{route} loses focus: {}", remote.here());
            steps += 1;
        }
    }
}
