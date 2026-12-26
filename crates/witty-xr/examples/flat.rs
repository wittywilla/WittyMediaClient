//! Every screen of `keyboard.rs`, `menu.rs` and `plate.rs` in every state, drawn to pictures with no headset:
//! `cargo run -p witty-xr --example flat -- <folder>`. Each picture has the pixels it has to the eye on a Quest, 26 to a
//! degree; a number after the folder is another headset's.

use std::path::Path;

use witty_paint::{Marks, Pictures, Text, Views, render};
use witty_scene::{Action, NodeId, Rgba, Scene, Theme};
use witty_xr::bar;
use witty_xr::keyboard::{self, Keyboard, Purpose};
use witty_xr::menu::{self, Menu, Person, Shape, Stereo, Tab, View};
use witty_xr::plate;
use witty_xr::prefs::{PANEL_WIDE, Prefs};
use witty_xr::rooms::Kind;

fn colour(hex: &str) -> Rgba {
    Rgba::parse(hex).expect("a color")
}

/// The house looks, dark and light.
fn themes() -> [(&'static str, Theme); 2] {
    let of = |[background, card, border, text, text_secondary, accent, danger, focus]: [&str; 8]| Theme {
        background: colour(background),
        card: colour(card),
        border: colour(border),
        text: colour(text),
        text_secondary: colour(text_secondary),
        accent: colour(accent),
        on_accent: colour("#ffffff"),
        danger: colour(danger),
        focus: colour(focus),
        button: 10.0,
    };
    [
        ("dark", of(["#0f1115", "#1f232c", "#333947", "#e8eaf0", "#a9afbd", "#6334ff", "#ff5c6c", "#9271ff"])),
        ("light", of(["#f4f5f8", "#ffffff", "#d3d8e1", "#15171c", "#4a5160", "#5d3fe0", "#b92131", "#5d3fe0"])),
    ]
}

/// How much of the view a point of the row of buttons takes, in degrees: it is drawn as wide as a panel of 1400 is.
const BAR: f32 = PANEL_WIDE / 1400.0;

struct Out<'a> {
    folder: &'a Path,
    /// Pixels to a degree.
    density: f32,
    text: Text,
}

impl Out<'_> {
    fn draw(&mut self, name: &str, scene: &Scene, degrees: f32, marks: Marks) {
        let pixels =
            render(scene, degrees * self.density, marks, &mut self.text, &Pictures::default(), None, &Views::default());
        let png = pixels.into_png().expect("a PNG");
        std::fs::write(self.folder.join(format!("{name}.png")), png).expect("a picture is written");
    }

    /// As it is when the thumbstick has just come to it.
    fn shot(&mut self, name: &str, scene: &Scene, degrees: f32) {
        let focused = scene.claim.or(scene.default_focus);
        self.draw(name, scene, degrees, Marks { focused, ..Marks::default() });
    }
}

fn typing(language: &str, purpose: Purpose, label: &str, typed: &str, presses: &[&str]) -> Keyboard {
    let mut keyboard = Keyboard::new(language, purpose, label);
    keyboard.set_typed(typed);
    for item in presses {
        keyboard.press(&Action::command("keyboard", *item));
    }
    keyboard
}

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder for the pictures"));
    std::fs::create_dir_all(&folder).expect("the folder for the pictures");
    let density = std::env::args().nth(2).map_or(26.0, |said| said.parse().expect("pixels to a degree"));
    let mut out = Out { folder: &folder, density, text: Text::default() };
    for (look, theme) in themes() {
        keyboards(&mut out, look, &theme);
        menus(&mut out, look, &theme);
        for (name, hands, left) in [("controllers", false, false), ("hands", true, false), ("hands-left", true, true)] {
            let scene = plate::first_steps(hands, left, &theme);
            out.shot(&format!("{look}-first-{name}"), &scene, plate::DEGREES);
        }
        let scene = bar::scene(&theme, &mut out.text);
        out.draw(&format!("{look}-bar"), &scene, BAR, Marks::default());
    }
    let plates = [
        ("plate", "Sam", [244, 120, 80], ""),
        ("plate-state", "Kim", [80, 190, 150], "Paused"),
        ("plate-long", "Alexandria Montgomery-Winterbottom", [120, 140, 250], "Catching up"),
    ];
    for (name, who, colour, state) in plates {
        let scene = plate::name_plate(who, colour, state, &mut out.text);
        out.draw(name, &scene, plate::NAME_DEGREES, Marks::default());
    }
    let rows = [
        ("Grip", "Hold it to carry the panel somewhere else."),
        ("B or Y", "Goes back."),
        ("Look down", "Your own seat is below you, and the menu is beside it, a little to the right."),
    ];
    for scrolls in [false, true] {
        let scene = witty_xr::bar::scene(&themes()[0].1, &mut out.text, scrolls);
        out.draw(&format!("bar-{scrolls}"), &scene, plate::DEGREES, Marks::default());
    }
    out.draw("hint", &plate::hint(&rows), plate::DEGREES, Marks::default());
}

fn keyboards(out: &mut Out<'_>, look: &str, theme: &Theme) {
    let shots = [
        ("words", typing("en", Purpose::Words, "Name", "Sam", &[])),
        ("shift", typing("en", Purpose::Words, "Name", "", &["shift"])),
        ("caps-qwertz", typing("de-DE", Purpose::Search, "Search", "grün", &["shift", "shift"])),
        ("azerty", typing("fr", Purpose::Search, "Search", "l'été", &[])),
        ("address", typing("en", Purpose::Address, "Server address", "https://media.example.org:8096/", &[])),
        (
            "address-long",
            typing(
                "en",
                Purpose::Address,
                "Server address",
                &"https://media.example.org/a/very/long/path".repeat(2),
                &[],
            ),
        ),
        ("password", typing("en", Purpose::Password, "Password", "made-up-words", &[])),
        ("password-shown", typing("en", Purpose::Password, "Password", "made-up-words", &["eye"])),
        ("code", typing("en", Purpose::Code, "Pairing code", "4821", &[])),
        ("signs", typing("en", Purpose::Words, "Name", "", &["signs"])),
        ("more-signs", typing("de", Purpose::Words, "Name", "", &["signs", "more"])),
    ];
    for (name, keyboard) in shots {
        let scene = keyboard.scene(theme, &mut out.text);
        out.shot(&format!("{look}-keyboard-{name}"), &scene, keyboard::DEGREES);
    }
    for (name, letter) in [("accents", "type:e"), ("accents-edge", "type:a"), ("accents-top", "type:0")] {
        let mut keyboard = typing("en", Purpose::Words, "Name", "Ren", &[]);
        keyboard.held(&Action::command("keyboard", letter)).expect("it has accents");
        let scene = keyboard.scene(theme, &mut out.text);
        out.shot(&format!("{look}-keyboard-{name}"), &scene, keyboard::DEGREES);
    }
    let scene = typing("en", Purpose::Words, "Name", "Sam", &[]).scene(theme, &mut out.text);
    let marks =
        Marks { hovered: Some(NodeId::of("key/r1/2")), pressed: Some(NodeId::of("key/r2/6")), ..Marks::default() };
    out.draw(&format!("{look}-keyboard-touched"), &scene, keyboard::DEGREES, marks);
}

fn menus(out: &mut Out<'_>, look: &str, theme: &Theme) {
    let base = || {
        let mut menu = Menu::new(Prefs::default());
        menu.real = true;
        menu.rates = vec![72, 90, 120];
        menu.found = Shape { stereo: Stereo::SideBySide, view: View::Half, ..Shape::default() };
        menu
    };
    let mut show = |name: &str, menu: &Menu| {
        let scene = menu.scene(theme, &mut out.text);
        out.shot(&format!("{look}-menu-{name}"), &scene, plate::DEGREES * menu::LARGER);
    };
    for tab in Tab::ALL {
        let mut menu = base();
        menu.tab = tab;
        if matches!(tab, Tab::Tv | Tab::Games) {
            // Only where a television can stand.
            (menu.prefs.room, menu.prefs.tv.stands) = (Kind::Living, true);
        }
        show(&tab.words().to_lowercase(), &menu);
        if tab == Tab::Games {
            menu.prefs.console = Some("micro".into());
            let titles = ["Star Tide", "Moth Racer", "Harbor Run", "Paper Knight", "Night Gardener", "Comet Post"];
            menu.games.titles = titles.map(str::to_owned).to_vec();
            menu.games.inside = Some(1);
            show("games-listed", &menu);
        }
    }
    for (name, tab, eyes) in [("panel", Tab::Screen, false), ("hands-eyes", Tab::Comfort, true)] {
        let mut menu = base();
        (menu.tab, menu.panel, menu.pointing, menu.eyes) = (tab, true, true, eyes);
        show(name, &menu);
        menu.press(&Action::command("menu", "posture:lying"));
        menu.press(&Action::command("menu", "dwell:1.5"));
        menu.prefs.place = witty_xr::prefs::Place::Real;
        show(&format!("{name}-picked"), &menu);
    }
    let mut menu = base();
    menu.tab = Tab::Comfort;
    menu.press(&Action::command("menu", "calm"));
    show("comfort-asking", &menu);
    let mut menu = base();
    menu.prefs.place = witty_xr::prefs::Place::Real;
    show("place-real", &menu);

    let mut menu = base();
    menu.real = false;
    show("place-no-real", &menu);

    let mut menu = base();
    menu.tab = Tab::Screen;
    menu.prefs = Prefs { screen: 110.0, curve: 0.0, seat: -2, ..Prefs::default() };
    show("screen-ends", &menu);

    let mut menu = base();
    menu.tab = Tab::Picture;
    menu.shape = Some(Shape::default());
    show("picture-flat", &menu);
    menu.shape = Some(Shape { stereo: Stereo::OverUnder, view: View::Full, swapped: true, full_width: Some(true) });
    show("picture-picked", &menu);

    let mut menu = base();
    menu.tab = Tab::Music;
    menu.press(&Action::command("menu", "calm"));
    show("music-asking", &menu);
    menu.press(&Action::command("menu", "calm-off"));
    show("music-calm-off", &menu);

    let mut menu = base();
    menu.tab = Tab::Together;
    let person = |name: &str, colour, state: &str| Person { name: name.into(), colour, state: state.into() };
    menu.people = vec![
        person("Sam", [244, 120, 80], "Watching"),
        person("Kim", [80, 190, 150], "Paused"),
        person("Alexandria Montgomery-Winterbottom", [120, 140, 250], "Catching up"),
    ];
    show("together-some", &menu);
    menu.people = (1..14).map(|at| person(&format!("Guest {at}"), [200, 170, 60], "Watching")).collect();
    show("together-many", &menu);
}
