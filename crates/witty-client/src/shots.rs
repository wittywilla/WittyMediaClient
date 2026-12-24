//! The app's own screens in every theme at every size, drawn in memory: what the design pass looks at. Nothing is
//! drawn unless `WITTY_SNAPSHOTS` names a folder; `WITTY_THEMES` and `WITTY_SIZES` (lists with commas) keep it to some.

use std::path::Path;

use witty_paint::{Marks, Pictures, Pixmap, Text, Views, render};
use witty_scene::{Insets, Scene, Theme};
use witty_screens::themes;
use witty_shell::{Comfort, Viewport};

use crate::people::avatar::Avatar;
use crate::screens::{self, Captions, Card, Field, Playing, Search, Secrecy, Servers, Who, WhoPage};
use crate::settings_screens::{self, Show};

/// A size: its name, the window, pixels per point, and whether it is a television.
const SIZES: [(&str, (f32, f32), f32, bool); 5] = [
    ("phone", (393.0, 852.0), 2.0, false),
    ("tablet", (820.0, 1180.0), 1.0, false),
    ("desktop", (1440.0, 900.0), 1.0, false),
    ("wide", (1920.0, 1080.0), 1.0, false),
    ("tv", (1920.0, 1080.0), 1.0, true),
];

fn listed(variable: &str) -> Option<Vec<String>> {
    let said = std::env::var(variable).ok().filter(|said| !said.is_empty())?;
    Some(said.split(',').map(|one| one.trim().to_owned()).collect())
}

fn wanted(list: Option<&Vec<String>>, name: &str) -> bool {
    list.is_none_or(|list| list.iter().any(|one| one == name))
}

fn write(folder: &Path, name: &str, scene: &Scene, scale: f32, text: &mut Text) {
    let marks = Marks { focused: scene.default_focus, ..Marks::default() };
    let pixels: Pixmap = render(scene, scale, marks, text, &Pictures::default(), None, &Views::default());
    std::fs::create_dir_all(folder).expect("the folder for pictures");
    std::fs::write(folder.join(format!("{name}.png")), pixels.into_png().expect("a PNG"))
        .expect("a picture is written");
}

/// Each of the app's own screens, with made-up words in it.
fn all(
    viewport: &Viewport,
    theme: &Theme,
    names: &witty_screens::scene::Theme,
    text: &mut Text,
) -> Vec<(&'static str, Scene)> {
    let fields = [
        Field { key: "address", label: "Server address", value: "media.example", secrecy: Secrecy::Open },
        Field { key: "name", label: "Name", value: "Sam", secrecy: Secrecy::Open },
        Field { key: "password", label: "Password", value: "made-up", secrecy: Secrecy::Hidden },
    ];
    let person = |name: &'static str, kind, password, last| Who {
        name,
        avatar: Avatar::new(name, None),
        signs_in_as: None,
        kind,
        password,
        current: false,
        last,
    };
    let people = [
        person("Sam", None, true, true),
        person("Kim", None, true, false),
        person("Kit", Some("Kids"), false, false),
        person("Gus", Some("Guest"), false, false),
    ];
    let who = WhoPage { problem: None, busy: false, server: None, switching: false, sign_out: false };
    let card = |name: &str, line: &str, found| Card {
        face: screens::face::Face::new(name.to_owned(), None, None, names),
        own: None,
        help: None,
        address: if found { String::new() } else { "media.example".into() },
        who: (!found).then(|| "Signed in as Sam".into()),
        line: line.into(),
        tags: Vec::new(),
        found,
        asked: None,
        reach: screens::Reach::Unknown,
    };
    let saved = [card("Den", "Reached today", false), card("Cabin", "Reached 40 days ago", false)];
    let found = [card("Attic", "Found on your network · attic.local", true)];
    let servers = Servers {
        saved: &saved,
        found: &found,
        manage: false,
        old: &[],
        saved_first: true,
        scrolled: None,
        undo: None,
        search: Search::Looked,
        chosen: None,
        back: false,
        logs: true,
    };
    let playing = Playing {
        skip: None,
        status: "",
        paused: true,
        position: 1500.0,
        duration: Some(5700.0),
        controls: true,
        back: 10.0,
        forward: 30.0,
        sheet: None,
        options: None,
        heard: None,
        read: None,
        title: "Film 1",
        subtitle: Some("1991"),
        music: false,
        steps: None,
        next: None,
        view: screens::View { can_full: true, buffered: Some(0.4), ..screens::View::default() },
        captions: Captions::default(),
    };
    let own = |text: &mut Text, draw: &dyn Fn(&Theme, &mut dyn witty_scene::TextMeasure) -> Scene| {
        screens::own(&viewport.comfort, theme, text, |theme, text| draw(theme, text))
    };
    let mut out = vec![
        ("connect", own(text, &|theme, text| screens::connect(viewport, theme, text, &fields, None, false, None, false))),
        (
            "connect-problem",
            own(text, &|theme, text| {
                screens::connect(
                    viewport,
                    theme,
                    text,
                    &fields,
                    Some("That name or password isn't right."),
                    false,
                    None,
                    false,
                )
            }),
        ),
        ("who", own(text, &|theme, text| screens::who(viewport, theme, text, &people, &who))),
        ("servers", own(text, &|theme, text| screens::servers(viewport, theme, text, &servers))),
        (
            "start",
            own(text, &|theme, text| {
                let new = Servers { saved: &[], found: &[], search: Search::Looking, ..servers };
                screens::servers(viewport, theme, text, &new)
            }),
        ),
        ("loading", own(text, &|theme, text| screens::message(viewport, theme, text, "Loading…", false, false))),
        (
            "failed",
            own(text, &|theme, text| {
                screens::trouble::failed(viewport, theme, text, "The server didn't answer. Check that it is on.", true)
            }),
        ),
        (
            "question",
            own(text, &|theme, text| screens::question(viewport, theme, text, "Remove Film 1 from this device?")),
        ),
        ("player", own(text, &|theme, _| screens::player(viewport, theme, &playing))),
    ];
    for state in [0, 1] {
        let items = crate::design::items(state);
        let show = Show {
            title: "Every part",
            items: &items,
            note: None,
            busy: false,
            scrolled: None,
            fresh: true,
            names,
            leaving: "Back",
        };
        let name = if state == 0 { "parts" } else { "parts-on" };
        out.push((name, own(text, &|theme, text| settings_screens::page(viewport, theme, text, &show))));
    }
    out
}

#[test]
fn the_apps_own_screens_draw_in_every_theme_at_every_size() {
    let folder = std::env::var_os("WITTY_SNAPSHOTS").map(std::path::PathBuf::from);
    let (chosen, sizes) = (listed("WITTY_THEMES"), listed("WITTY_SIZES"));
    let mut text = Text::default();
    for id in themes::built_in_ids().filter(|id| wanted(chosen.as_ref(), id)) {
        let names = witty_screens::scene::Theme::named(id).expect("a built-in theme");
        let theme = witty_page::app_theme(&names);
        for (size, window, scale, tv) in SIZES.iter().filter(|size| wanted(sizes.as_ref(), size.0)) {
            let viewport = Viewport {
                size: *window,
                scale: *scale,
                insets: Insets::default(),
                tv: *tv,
                comfort: Comfort::default(),
            };
            for (name, scene) in all(&viewport, &theme, &names, &mut text) {
                assert!(scene.nodes.len() > 2, "{id} {size} {name} has only {} nodes", scene.nodes.len());
                if let Some(folder) = &folder {
                    write(&folder.join(id), &format!("{name}-{size}"), &scene, *scale, &mut text);
                }
            }
        }
        // Without a folder, one theme is enough to know the screens lay out.
        if folder.is_none() {
            break;
        }
    }
}
