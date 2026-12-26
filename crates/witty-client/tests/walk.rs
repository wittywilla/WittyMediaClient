//! Drives the whole app by hand against a real server, with no window: it reads commands from a file as they are added to
//! it, does each as a person would, and draws what is on the screen to pictures. Nothing is heard, and films are decoded
//! by the real engine. It runs only when asked for:
//!
//! `WITTY_MUTE=1 WITTY_WALK=<folder> cargo test -p witty-client --test walk -- --ignored`
//!
//! The folder holds `accounts.json` (`server`, and a `name` and `password` for each account), `do.txt` (the commands) and
//! gets `said.txt`; pictures go in `WITTY_WALK_PICTURES`. Passwords are read from that file only, and are never said.
//! With `WITTY_WALK_MADE_UP` set, the walk starts the made-up server itself: `<server>` in a command is its address.
//!
//! A remote is led with `arrow up|down|left|right`, `ok`, `hold` (OK held down) and `back`; each says what has focus, and
//! `LOST` or `OUT OF SIGHT` when a person couldn't see it.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use witty_client::Client;
use witty_paint::{Marks, Text, Views, render};
use witty_scene::{Action, Checked, Direction, NodeId, Paint, Role, Scene};
use witty_shell::{App, Ask, Event, Key, Viewport, Waker};

const VIEW: Viewport = Viewport {
    size: (1440.0, 900.0),
    scale: 1.0,
    insets: witty_scene::Insets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
    tv: false,
    comfort: witty_shell::Comfort::USUAL,
};

struct Device {
    app: Client,
    woken: Receiver<()>,
    text: Text,
    scene: Scene,
    view: Viewport,
    folder: PathBuf,
    focused: Option<NodeId>,
    /// Where focus was on the screens left behind, and in each row, as a window remembers them.
    places: HashMap<NodeId, NodeId>,
    rows: HashMap<(NodeId, String), NodeId>,
}

fn open(folder: &std::path::Path) -> (Client, Receiver<()>) {
    let (wake, woken) = channel();
    let waker = Waker::new(move || {
        let _ = wake.send(());
    });
    let mut app = witty_client::host::silent(&waker, Some(folder.to_path_buf()));
    // Nothing here asks the real network for servers.
    app.find_servers_at(([127, 0, 0, 1], 9).into(), witty_client::FindRules { quiet: true, ..Default::default() });
    (app, woken)
}

impl Device {
    fn new(folder: PathBuf, view: Viewport) -> Self {
        std::fs::create_dir_all(&folder).unwrap();
        let (mut app, woken) = open(&folder);
        let mut text = Text::default();
        let scene = app.scene(&view, None, &mut text);
        let focused = scene.default_focus;
        Self { app, woken, text, scene, view, folder, focused, places: HashMap::new(), rows: HashMap::new() }
    }

    /// Makes the screen again and settles focus on it, as the window does.
    fn look(&mut self) {
        self.view.tv |= self.app.television();
        let scene = self.app.scene(&self.view, Some(&self.scene), &mut self.text);
        let mut scene = self.app.dress(scene, &self.view, Some(&self.scene), &mut self.text);
        let there = |id: &NodeId| scene.node(*id).is_some_and(|node| node.focus.is_some());
        let same = self.scene.id == scene.id;
        if let (false, Some(focused)) = (same, self.focused) {
            self.places.insert(self.scene.id, focused);
        }
        let near = || {
            let before = Some(&self.scene).filter(|before| same && before.default_focus == scene.default_focus)?;
            let gone = before.node(self.focused?).map(|node| before.on_screen(node).0)?;
            witty_scene::spatial::closest(&scene, gone)
        };
        let had = self.focused;
        let kept = had.filter(|id| there(id) || (same && scene.outgrown_by(*id, Some(&self.scene))));
        self.focused = scene
            .claim
            .filter(there)
            .or(kept)
            .or_else(|| self.places.get(&scene.id).copied().filter(|id| !same && there(id)))
            .or_else(near)
            .or(scene.default_focus);
        let moved = self.focused.filter(|id| Some(*id) != had && there(id));
        if let Some(id) = moved.filter(|_| same || scene.claim.is_some()) {
            self.app.reveal(&mut scene, id);
        }
        if let Some(id) = moved {
            self.app.focused(&scene, id);
        }
        self.scene = scene;
        // The window tells the app what is on the screen, which is what it fetches.
        let height = self.view.size.1;
        let shown: Vec<_> = self
            .scene
            .nodes
            .iter()
            .filter(|node| node.rect.y < height && node.rect.y + node.rect.h > 0.0)
            .filter_map(|node| match &node.paint {
                Paint::Image { url, .. } => Some((url.clone(), node.rect.w as u32, node.rect.h as u32)),
                _ => None,
            })
            .collect();
        for (url, wide, high) in shown {
            self.app.showing(&url, wide, high);
        }
    }

    /// An arrow of the remote, as the window takes it.
    fn arrow(&mut self, way: Direction) {
        let event = match way {
            Direction::Up => Event::Up,
            Direction::Down => Event::Down,
            Direction::Left => Event::Left,
            _ => Event::Right,
        };
        let from = self.focused.filter(|id| self.scene.node(*id).is_some());
        let kept = from.is_some_and(|from| self.app.keeps(&self.scene, from, way));
        if let Some(from) = from.filter(|_| !kept)
            && self.scene.scroll_box(from, way)
        {
            self.app.scrolled(&self.scene);
            return;
        }
        let next = if kept {
            None
        } else if let Some(from) = from {
            self.app.next(&self.scene, from, way).or_else(|| {
                let left = |row: &str| self.rows.get(&(self.scene.id, row.to_owned())).copied();
                witty_scene::step_with(&self.scene, Some(from), way, &left)
            })
        } else {
            witty_scene::step(&self.scene, None, way)
        };
        if let Some(id) = next.filter(|id| Some(*id) != from) {
            self.focused = Some(id);
            if let Some(row) = self.scene.node(id).and_then(|node| node.focus.as_ref()?.group.clone()) {
                self.rows.insert((self.scene.id, row), id);
            }
            self.app.focused(&self.scene, id);
            self.app.reveal(&mut self.scene, id);
            self.app.scrolled(&self.scene);
        } else if next.is_none() && !self.app.event(event, &mut Ask::default()) && !kept {
            let by = match way {
                Direction::Up => -0.3,
                Direction::Down => 0.3,
                _ => return,
            };
            let (wide, high) = self.view.size;
            self.scene.scroll_at(wide / 2.0, high / 2.0, 0.0, high * by);
            self.app.scrolled(&self.scene);
        }
    }

    /// What has focus, where it is, and whether a person can see it: a television may hide its outermost part.
    fn at(&self) -> String {
        let Some(node) = self.focused.and_then(|id| self.scene.node(id)) else { return "LOST".into() };
        let label = node.access.as_ref().map(|access| access.label.chars().take(80).collect::<String>());
        let (rect, clip) = self.scene.on_screen(node);
        let seen = rect.intersect(&clip);
        let (wide, high) = self.view.size;
        let hidden = seen.w * seen.h < rect.w * rect.h * 0.95
            || rect.x < 0.0
            || rect.y < 0.0
            || rect.right() > wide + 1.0
            || rect.bottom() > high + 1.0;
        let edge = !hidden
            && self.view.tv
            && (rect.x < wide * 0.03 || rect.y < high * 0.03 || rect.right() > wide * 0.97 || rect.bottom() > high * 0.97);
        format!(
            "at \"{}\" {:.0},{:.0} {:.0}x{:.0}{}{} in [{}]",
            label.unwrap_or_default(),
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            if hidden { " OUT OF SIGHT" } else { "" },
            if edge { " at the very edge" } else { "" },
            self.scene.title
        )
    }

    /// Lets the app live for a while, as its window would.
    fn lives(&mut self, long: Duration, until: impl Fn(&Scene) -> bool) -> bool {
        let end = Instant::now() + long;
        loop {
            self.look();
            if until(&self.scene) {
                return true;
            }
            if Instant::now() >= end {
                return false;
            }
            let _ = self.woken.recv_timeout(Duration::from_millis(40));
            self.app.wake(&mut Ask::default());
            // Frames are taken as they come, or the engine waits.
            let _ = self.app.sources();
        }
    }

    fn find(&self, label: &str) -> Option<&witty_scene::Node> {
        let (label, nth) = match label.rsplit_once('#') {
            Some((label, nth)) if nth.parse::<usize>().is_ok() => (label, nth.parse().unwrap()),
            _ => (label, 0),
        };
        let named = |whole: bool| {
            self.scene.nodes.iter().filter(move |node| {
                node.action.is_some()
                    && node.access.as_ref().is_some_and(|access| {
                        access.role != Role::Text
                            && if whole { access.label == label } else { access.label.starts_with(label) }
                    })
            })
        };
        named(true).nth(nth).or_else(|| named(false).nth(nth))
    }

    fn field(&self, label: &str) -> Option<NodeId> {
        let fields = self.scene.nodes.iter().filter(|node| {
            node.access.as_ref().is_some_and(|access| {
                matches!(access.role, Role::TextField | Role::SearchField) && access.label.starts_with(label)
            })
        });
        fields.map(|node| node.id).next()
    }
}

/// What is on the screen in words, with nothing secret in it: not what a password field holds, nor a code.
fn words(scene: &Scene) -> String {
    let mut out = format!("[{}]", scene.title);
    for node in &scene.nodes {
        let Some(access) = &node.access else { continue };
        let coded = |said: &str| {
            let tight: String = said.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
            (6..=12).contains(&tight.len())
                && tight.chars().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
                && tight.chars().any(|c| c.is_ascii_digit())
        };
        let mut label = access.label.chars().take(160).collect::<String>();
        if coded(&label) {
            label = "<a code>".into();
        }
        let hidden = access.label.to_lowercase().contains("password") || access.label.to_lowercase().contains("code");
        let value = match &access.value {
            Some(_) if hidden => "=<hidden>".into(),
            Some(value) => format!("={}", if coded(value) { "<a code>" } else { value }),
            None => String::new(),
        };
        let marks = [
            (access.selected, "*"),
            (access.checked == Some(Checked::Yes), "+"),
            (access.disabled, "~"),
            (node.action.is_none() && access.role == Role::Button, "!"),
        ];
        let marks: String = marks.iter().filter(|(on, _)| *on).map(|(_, mark)| *mark).collect();
        out += &format!("\n  {:?}{marks} {label}{value} @{:.0},{:.0} {:.0}x{:.0}", access.role, node.rect.x, node.rect.y, node.rect.w, node.rect.h);
    }
    out
}

#[test]
#[ignore = "it is led by hand, against a real server"]
fn a_walk_led_by_hand() {
    let root = PathBuf::from(std::env::var("WITTY_WALK").expect("WITTY_WALK names the folder of the walk"));
    let pictures = PathBuf::from(std::env::var("WITTY_WALK_PICTURES").expect("WITTY_WALK_PICTURES names a folder"));
    assert!(std::env::var_os("WITTY_MUTE").is_some(), "a walk is silent: set WITTY_MUTE");
    std::fs::create_dir_all(&pictures).unwrap();
    let made_up = std::env::var_os("WITTY_WALK_MADE_UP")
        .map(|_| witty_mock_server::Mock::start("127.0.0.1:0", None).expect("the made-up server"));
    // Its pages have a menu round them once a look is chosen.
    if let Some(server) = &made_up {
        server.look("lumen");
    }
    let accounts: serde_json::Value = match &made_up {
        Some(_) => serde_json::json!({"made-up": {"password": witty_mock_server::PASSWORD}}),
        None => serde_json::from_slice(&std::fs::read(root.join("accounts.json")).unwrap()).expect("accounts.json"),
    };
    let mut said = std::fs::File::create(root.join("said.txt")).unwrap();
    let mut devices: HashMap<String, Device> = HashMap::new();
    let mut at = String::new();
    let mut kept = String::new();
    let mut done = 0;
    let mut quiet = Instant::now();
    loop {
        let lines: Vec<String> =
            std::fs::read_to_string(root.join("do.txt")).unwrap_or_default().split_inclusive('\n').filter(|line| line.ends_with('\n')).map(|line| line.trim().to_owned()).collect();
        let address = made_up.as_ref().map(witty_mock_server::Mock::url).unwrap_or_default();
        let Some(line) = lines.get(done).map(|line| line.replace("<server>", &address)) else {
            assert!(quiet.elapsed() < Duration::from_secs(45 * 60), "nothing was asked for 45 minutes");
            // The devices live on between commands: events come, films play.
            for device in devices.values_mut() {
                device.lives(Duration::from_millis(20), |_| false);
            }
            std::thread::sleep(Duration::from_millis(30));
            continue;
        };
        done += 1;
        quiet = Instant::now();
        let (what, rest) = line.split_once(' ').unwrap_or((&line, ""));
        let answer = if what == "quit" {
            let _ = writeln!(said, "{done} quit: ok\n.");
            return;
        } else if what == "device" {
            // `device <name> [phone|tv]`
            let (name, shape) = rest.split_once(' ').unwrap_or((rest, ""));
            let view = match shape {
                "phone" => Viewport { size: (393.0, 852.0), ..VIEW },
                "tv" => Viewport { size: (2304.0, 1296.0), tv: true, ..VIEW },
                _ => VIEW,
            };
            at = name.to_owned();
            if let Some(server) = made_up.as_ref().filter(|_| !devices.contains_key(name)) {
                let folder = root.join("devices").join(name);
                std::fs::create_dir_all(&folder).unwrap();
                std::fs::write(folder.join("trusted.json"), server.trusted_file()).unwrap();
            }
            devices.entry(at.clone()).or_insert_with(|| Device::new(root.join("devices").join(name), view));
            "ok".to_owned()
        } else if let Some(it) = devices.get_mut(&at) {
            let account = |who: &str, what: &str| accounts[who][what].as_str().unwrap_or_default().to_owned();
            let mut ask = Ask::default();
            match what {
                "press" => match it.find(rest).and_then(|node| node.action.clone()) {
                    Some(action) => {
                        it.app.act(action, &mut ask);
                        it.lives(Duration::from_millis(300), |_| false);
                        "ok".into()
                    }
                    None => "NOTHING THERE".into(),
                },
                "context" => match it.find(rest).map(|node| node.id) {
                    Some(id) => {
                        let took = it.app.event(Event::Context(id), &mut ask);
                        it.lives(Duration::from_millis(300), |_| false);
                        format!("took {took}")
                    }
                    None => "NOTHING THERE".into(),
                },
                "type" | "secret" | "kept" => {
                    // `type <field>|<words>`, `secret <field>|<account>`, `kept <field>`
                    let (field, words) = rest.split_once('|').unwrap_or((rest, ""));
                    let words = match what {
                        "secret" => account(words, "password"),
                        "kept" => kept.clone(),
                        _ => words.to_owned(),
                    };
                    match it.field(field) {
                        Some(id) => {
                            let took = it.app.event(Event::Type(id, words), &mut ask);
                            it.lives(Duration::from_millis(300), |_| false);
                            format!("took {took}")
                        }
                        None => "NO FIELD".into(),
                    }
                }
                "erase" => match it.field(rest) {
                    Some(id) => {
                        for _ in 0..60 {
                            it.app.event(Event::Erase(id), &mut ask);
                        }
                        it.look();
                        "ok".into()
                    }
                    None => "NO FIELD".into(),
                },
                // Remembers, without saying it, a code that is on this screen: letters and digits with gaps.
                "keep" => {
                    let codes = it.scene.nodes.iter().filter_map(|node| node.access.as_ref()).filter_map(|access| {
                        let tight: String = access.label.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
                        let plain = access.label.chars().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase() || c == ' ' || c == '-');
                        (plain && (6..=16).contains(&tight.len()) && tight.chars().any(|c| c.is_ascii_digit())).then_some(tight)
                    });
                    let codes: Vec<String> = codes.collect();
                    kept = codes.get(rest.parse().unwrap_or(0)).cloned().unwrap_or_default();
                    format!("{} codes, kept one of {} characters", codes.len(), kept.len())
                }
                "pad" => {
                    // Types what was kept on a number pad, or on boxes that take it a key at a time.
                    for digit in kept.clone().chars() {
                        it.app.event(Event::Key { key: Key::Char(digit), ctrl: false, shift: false, alt: false }, &mut ask);
                    }
                    it.lives(Duration::from_millis(300), |_| false);
                    "ok".into()
                }
                "go" => {
                    it.app.act(Action::Navigate(rest.to_owned()), &mut ask);
                    it.lives(Duration::from_millis(300), |_| false);
                    "ok".into()
                }
                "back" => {
                    let took = it.app.event(Event::Back, &mut ask);
                    it.focused = ask.focusing().or(it.focused);
                    it.lives(Duration::from_millis(300), |_| false);
                    format!("took {took}, {}", it.at())
                }
                "arrow" => {
                    match rest {
                        "up" => it.arrow(Direction::Up),
                        "down" => it.arrow(Direction::Down),
                        "left" => it.arrow(Direction::Left),
                        _ => it.arrow(Direction::Right),
                    }
                    it.lives(Duration::from_millis(200), |_| false);
                    it.at()
                }
                "ok" | "hold" => {
                    let node = it.focused.and_then(|id| it.scene.node(id)).map(|node| (node.id, node.action.clone()));
                    match node {
                        Some((id, _)) if what == "hold" => drop(it.app.event(Event::Context(id), &mut ask)),
                        Some((_, Some(action))) => it.app.act(action, &mut ask),
                        _ => drop(it.app.event(Event::PlayPause, &mut ask)),
                    }
                    it.focused = ask.focusing().or(it.focused);
                    it.lives(Duration::from_millis(600), |_| false);
                    it.at()
                }
                // An alert comes from the server, as a real one would.
                "alert" => {
                    if let Some(server) = &made_up {
                        server.send(rest);
                    }
                    it.lives(Duration::from_millis(800), |_| false);
                    it.at()
                }
                "key" => {
                    let key = match rest {
                        "space" => Key::Char(' '),
                        other => Key::Char(other.chars().next().unwrap_or(' ')),
                    };
                    let took = it.app.event(Event::Key { key, ctrl: false, shift: false, alt: false }, &mut ask);
                    it.lives(Duration::from_millis(300), |_| false);
                    format!("took {took}")
                }
                "playpause" => {
                    let took = it.app.event(Event::PlayPause, &mut ask);
                    it.lives(Duration::from_millis(300), |_| false);
                    format!("took {took}")
                }
                "right" | "left" => {
                    let took = it.app.event(if what == "right" { Event::Right } else { Event::Left }, &mut ask);
                    it.lives(Duration::from_millis(300), |_| false);
                    format!("took {took}")
                }
                "file" => {
                    let took = it.app.event(Event::FilesOpened(vec![PathBuf::from(rest)]), &mut ask);
                    it.lives(Duration::from_millis(300), |_| false);
                    format!("took {took}")
                }
                "scroll" => {
                    let (x, y) = (it.view.size.0 * 0.6, it.view.size.1 * 0.6);
                    it.scene.scroll_at(x, y, 0.0, rest.parse().unwrap_or(400.0));
                    let scene = it.scene.clone();
                    it.app.scrolled(&scene);
                    it.lives(Duration::from_millis(300), |_| false);
                    "ok".into()
                }
                "wait" => {
                    it.lives(Duration::from_secs_f64(rest.parse().unwrap_or(1.0)), |_| false);
                    "ok".into()
                }
                "until" => {
                    let from = Instant::now();
                    let there = |scene: &Scene| {
                        scene.title.contains(rest)
                            || scene
                                .nodes
                                .iter()
                                .any(|node| node.access.as_ref().is_some_and(|access| access.label.contains(rest)))
                    };
                    match it.lives(Duration::from_secs(20), there) {
                        true => format!("seen after {:.1} s", from.elapsed().as_secs_f64()),
                        false => format!("NEVER SEEN\n{}", words(&it.scene)),
                    }
                }
                "again" => {
                    // Closes the app and starts it again.
                    (it.app, it.woken) = open(&it.folder);
                    it.scene = it.app.scene(&it.view, None, &mut it.text);
                    "ok".into()
                }
                "say" => {
                    it.look();
                    let nameless = witty_shell::unnamed(&it.scene).len();
                    format!("{}\n  things with no words: {nameless}", words(&it.scene))
                }
                "clock" => {
                    let video = it.app.sources().1.map(|video| (video.width, video.height, video.serial));
                    format!("video {video:?}")
                }
                "shot" => {
                    it.lives(Duration::from_millis(1200), |_| false);
                    let marks = Marks { focused: it.focused, ..Marks::default() };
                    let mut views = Views::default();
                    it.app.views(None, &mut views);
                    let (drawn, video) = it.app.sources();
                    let pixels = render(&it.scene, 1.0, marks, &mut it.text, drawn, video, &views);
                    match pixels.into_png() {
                        Ok(png) => {
                            std::fs::write(pictures.join(format!("{rest}.png")), png).unwrap();
                            "ok".into()
                        }
                        Err(_) => "NO PICTURE".into(),
                    }
                }
                "at" => it.at(),
                "" => "ok".into(),
                _ => "WHAT?".into(),
            }
        } else {
            "NO DEVICE".into()
        };
        let _ = writeln!(said, "{done} {what} {rest}: {answer}\n.");
        let _ = said.flush();
    }
}
