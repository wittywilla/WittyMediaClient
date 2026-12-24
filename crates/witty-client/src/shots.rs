//! The app's own screens in every theme at every size, drawn in memory: what the design pass looks at. Nothing is
//! drawn unless `WITTY_SNAPSHOTS` names a folder; `WITTY_THEMES` and `WITTY_SIZES` (lists with commas) keep it to some.

use std::path::Path;

use witty_paint::{Marks, Pictures, Pixmap, Text, Views, render};
use witty_scene::{Insets, Paint, Scene, Theme};
use witty_screens::themes;
use witty_shell::{Comfort, Viewport};

use crate::screens::reaching;
use crate::people::avatar::Avatar;
use crate::prefs::ArtLook;
use crate::queue::Steps;
use crate::screens::{
    self, Aim, Captions, Card, Field, Look, Playing, Reach, Row, Search, Secrecy, Servers, Sheet, Tab, Tag, View, Who,
    WhoPage, music, pairing, skip_mark,
};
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

/// Made-up pictures in two colours, for a cover and for a frame of a film.
fn pictures() -> Pictures {
    let mut pictures = Pictures::default();
    for (name, wide, high, from, to) in [
        ("cover", 512_u32, 512_u32, [214_u32, 120, 60], [70_u32, 40, 130]),
        ("frame", 640, 360, [190, 200, 210], [40, 90, 80]),
    ] {
        let mut rgba = Vec::new();
        for y in 0..high {
            for x in 0..wide {
                let part = (x + y) * 256 / (wide + high);
                let band = if (x / 64 + y / 64) % 2 == 0 { 0 } else { 18 };
                let mix = |at: usize| ((from[at] * (256 - part) + to[at] * part) / 256 + band).min(255) as u8;
                rgba.extend([mix(0), mix(1), mix(2), 255]);
            }
        }
        pictures.insert(name, Pictures::from_rgba(wide, high, &rgba).expect("a made-up picture"));
    }
    pictures
}

fn write(folder: &Path, name: &str, scene: &mut Scene, scale: f32, text: &mut Text, pictures: &Pictures) {
    // The video is drawn by the player under the screen; here a made-up frame stands for it.
    for node in &mut scene.nodes {
        if matches!(node.paint, Paint::Video) {
            node.paint = Paint::Image { url: "frame".into(), fill: true, radius: 0.0, placeholder: witty_scene::Rgba([60, 60, 60, 255]) };
        }
    }
    let marks = Marks { focused: scene.default_focus, ..Marks::default() };
    let pixels: Pixmap = render(scene, scale, marks, text, pictures, None, &Views::default());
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
) -> Vec<(String, Scene)> {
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
        person("Alexandra Quillfeather", None, true, false),
    ];
    let who = WhoPage { problem: None, busy: false, server: None, switching: false, sign_out: false, view: crate::screens::WhoView::Grid };
    let card = |name: &str, line: &str, found| Card {
        face: screens::face::Face::new(name.to_owned(), None, None, names),
        own: None,
        help: None,
        address: if found { String::new() } else { "media.example".into() },
        who: (!found).then(|| "Signed in as Sam".into()),
        line: line.into(),
        tags: Vec::new(),
        asked: None,
        reach: if found { screens::Reach::AtHome } else { screens::Reach::Unknown },
    };
    let saved = [card("Den", "Reached today", false), card("Cabin", "Reached 40 days ago", false)];
    let found = [card("Attic", "Found on your network · attic.local", true)];
    let servers = Servers {
        saved: &saved,
        found: &found,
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
    let den = screens::face::Face::new("Den".into(), None, None, names);
    let reason = "The server didn't answer in time. Check that it is switched on and that this device is online.";
    for (name, way, failed) in [
        ("away-finding", reaching::Way::Finding, None),
        ("away-direct", reaching::Way::Direct, None),
        ("away-relay", reaching::Way::Connected { relayed: true }, None),
        ("away-connected", reaching::Way::Connected { relayed: false }, None),
        ("away-failed", reaching::Way::Direct, Some(reason)),
    ] {
        let view = reaching::FromAway { brand: &den, way, failed };
        out.push((name, own(text, &|theme, text| reaching::from_away(viewport, theme, text, &view))));
    }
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
    let mut out: Vec<(String, Scene)> = out.into_iter().map(|(name, scene)| (name.to_owned(), scene)).collect();
    let more = entering(viewport, theme, names, text, &servers, &people);
    out.extend(more.into_iter().map(|(name, scene)| (name.to_owned(), scene)));
    out.extend(players(viewport, theme, text));
    out.push(("search".into(), found_nothing(viewport, theme, text)));
    out.extend([("party".into(), party(viewport, theme, names, text))]);
    out.extend(server_list(viewport, theme, names, text).map(|scene| ("servers-states".to_owned(), scene)));
    out.extend(listening(viewport, theme, text, false));
    out.extend(mixing(viewport, theme, text));
    out.push(("bell".into(), bell(viewport, theme, names, text)));
    out.push(("music-bar".into(), own(text, &|theme, _| bar_over(viewport, theme, false))));
    let view = pairing::Pair {
        code: "KDM4-7QXW",
        pin: Some(("4821", 24)),
        link: "https://media.example/pair/KDM4-7QXW",
        server: "media.example",
        fingerprint: Some("3A:9F:21:7C:55:0B:E4:12:8D:66:C1:4A:90:2F:B7:03"),
        left: pairing::Left::Minutes(9),
        lost: None,
        ended: None,
    };
    out.push(("pairing".into(), own(text, &|theme, text| pairing::pair(viewport, theme, text, &view))));
    // The same again in a language that reads right to left.
    crate::words::speak(Some("ar"));
    out.extend(players(viewport, theme, text).into_iter().map(|(name, scene)| (format!("{name}-rtl"), scene)));
    out.extend(server_list(viewport, theme, names, text).map(|scene| ("servers-states-rtl".to_owned(), scene)));
    out.extend(listening(viewport, theme, text, true).into_iter().map(|(name, scene)| (format!("{name}-rtl"), scene)));
    out.push(("music-bar-rtl".into(), own(text, &|theme, _| bar_over(viewport, theme, true))));
    crate::words::speak(Some("en"));
    out
}

fn found_nothing(viewport: &Viewport, theme: &Theme, text: &mut Text) -> Scene {
    let search = crate::search::Search::new(viewport.tv);
    let recent = ["lantern".to_owned(), "quiet harbour".to_owned()];
    let page = screens::search::Page {
        search: &search,
        recent: &recent,
        note: None,
        rtl: false,
        voice: Some(false),
        notice: None,
        wishes: false,
    };
    screens::own(&viewport.comfort, theme, text, |theme, text| screens::search::scene(viewport, theme, text, &page))
}

/// The watch party's page as it is outside a party, with made-up words.
fn party(viewport: &Viewport, theme: &Theme, names: &witty_screens::scene::Theme, text: &mut Text) -> Scene {
    use crate::settings::{Field, Item, Tone};
    let items = [
        Item::Text("Watch or listen to the same thing at the same moment, each on your own screen.".into(), Tone::Quiet),
        Item::Heading("Join with a code or a link".into()),
        Item::Field { field: Field::PartyCode, label: "Code or link".into(), value: String::new() },
        Item::Chips(vec![
            crate::settings::Chip::new("Join the party", crate::settings::Press::Party(crate::party::pages::Do::Join))
                .works(false),
        ]),
        Item::Heading("Start a watch party".into()),
        Item::Text("It starts with Film 1, from where it is now.".into(), Tone::Quiet),
        Item::Field { field: Field::PartyName, label: "Name (optional)".into(), value: String::new() },
    ];
    let show = Show {
        title: "Watch party",
        items: &items,
        note: None,
        busy: false,
        scrolled: None,
        fresh: true,
        names,
        leaving: "Back",
    };
    screens::own(&viewport.comfort, theme, text, |theme, text| settings_screens::page(viewport, theme, text, &show))
}

/// The screens before and around signing in, and the first page of the settings.
fn entering(
    viewport: &Viewport,
    theme: &Theme,
    names: &witty_screens::scene::Theme,
    text: &mut Text,
    servers: &Servers<'_>,
    people: &[Who<'_>],
) -> Vec<(&'static str, Scene)> {
    use crate::screens::{codes, reaching};
    let face = screens::face::Face::new("Den".to_owned(), None, None, names);
    let own = |text: &mut Text, draw: &dyn Fn(&mut dyn witty_scene::TextMeasure) -> Scene| {
        screens::own(&viewport.comfort, theme, text, |_, text| draw(text))
    };
    let back = Servers { back: true, ..*servers };
    let switching = WhoPage { problem: None, busy: false, server: None, switching: true, sign_out: true, view: crate::screens::WhoView::List };
    let secret = screens::Secret {
        name: "Sam",
        pin: false,
        value: "secret",
        secrecy: Secrecy::Hidden,
        problem: Some("That password isn't right."),
        busy: false,
        server: None,
    };
    let code = [Some('K'), Some('D'), Some('M'), None, None, None, None, None];
    let enter = reaching::Enter {
        brand: &face,
        fingerprint: Some("3A-9F-21-7C"),
        boxes: &code,
        spoken: "K D M",
        aside: 0.0,
        caret: true,
        problem: None,
        busy: false,
    };
    let two = codes::TwoFactor { value: "12", problem: None, busy: false, aside: 0.0 };
    let trust = reaching::Trust {
        brand: &face,
        server: "https://media.example",
        fingerprint: "3A-9F-21-7C",
        was: None,
        resuming: false,
        busy: false,
    };
    let steps = reaching::Steps {
        first: None,
        stage: crate::connect::Stage::Reaching,
        last: "Signing in",
        server: "https://media.example",
        secure: true,
        failed: true,
        turn: None,
    };
    let trouble = reaching::Status {
        brand: &face,
        steps,
        what: reaching::What::Trouble(reaching::Trouble {
            title: "The server didn't answer",
            body: "Check that it is switched on and on the same network as this device.",
            code: None,
            browser: false,
            again: Some("Try again"),
            secure: false,
            by_itself: true,
            busy: false,
            can_show_logs: true,
        }),
        copy: Some("Copy what happened"),
    };
    let account: witty_client_api::types::Account = serde_json::from_value(serde_json::json!({
        "id": "1", "name": "sam", "role": "admin", "hasPassword": true, "twoFactor": false,
        "showUsername": false, "createdAt": "2030-01-01T00:00:00Z",
    }))
    .expect("an account");
    let (prefs, habits) = (crate::prefs::Prefs::default(), crate::habits::Habits::default());
    let cx = crate::settings::Context {
        prefs: &prefs,
        habits: &habits,
        viewing: &Default::default(),
        destinations: &[],
        who: "sam",
        server_name: "Den",
        address: "https://media.example",
        version: "1",
        look: "",
        form: witty_client_api::types::FormFactor::Desktop,
        arranged: None,
        shows: Default::default(),
        fingerprint: None,
        reach: Reach::AtHome,
        unread: 0,
    };
    let home = crate::settings_home::Home {
        account: Some(&account),
        admin: true,
        looks_after: true,
        features: &Default::default(),
        mine: &Default::default(),
    };
    let items = crate::settings_home::items(&home, &cx);
    let show = Show {
        title: "Settings",
        items: &items,
        note: None,
        busy: false,
        scrolled: None,
        fresh: true,
        names,
        leaving: "Back",
    };
    let v = viewport;
    use crate::settings::{Page, View as Pages};
    let mut pages: Vec<(&'static str, Scene)> = [
        ("sub-device", Page::Device),
        ("sub-playing", Page::Playing),
        ("sub-keys", Page::Keys),
        ("sub-password", Page::Password),
        ("sub-about", Page::About),
        ("sub-notes", Page::Notes),
        ("sub-everywhere", Page::Everywhere),
    ]
    .into_iter()
    .map(|(name, page)| {
        let items = Pages::sample(page).items(&cx);
        let show = Show { title: page.title(), items: &items, ..show };
        (name, own(text, &|t| settings_screens::page(v, theme, t, &show)))
    })
    .collect();
    let items = Pages::sample_notes().items(&cx);
    let news = Show { title: "Notifications", items: &items, ..show };
    pages.push(("notices-list", own(text, &|t| settings_screens::page(v, theme, t, &news))));
    pages.push((
        "notices-card",
        own(text, &|t| {
            let mut scene = screens::servers(v, theme, t, &back);
            let card = screens::notices::Card { title: "5 new episodes", body: "Harbour Lights, The Evening Garden", buttons: &["Open", "Later"] };
            screens::notices::card(&mut scene, v, theme, t, &card, 0.0);
            scene
        }),
    ));
    pages.extend([
        ("servers-back", own(text, &|t| screens::servers(v, theme, t, &back))),
        ("who-switching", own(text, &|t| screens::who(v, theme, t, people, &switching))),
        ("secret", own(text, &|t| screens::secret(v, theme, t, &secret))),
        ("forgotten", own(text, &|t| reaching::forgotten(v, theme, t))),
        ("enter-code", own(text, &|t| reaching::enter(v, theme, t, &enter))),
        ("two-factor", own(text, &|t| codes::two_factor(v, theme, t, &two))),
        ("trust", own(text, &|t| reaching::trust(v, theme, t, &trust))),
        ("trouble", own(text, &|t| reaching::status(v, theme, t, &trouble))),
        ("settings-home", own(text, &|t| settings_screens::page(v, theme, t, &show))),
    ]);
    pages
}

fn film<'a>(sheet: Option<Sheet<'a>>, aim: Option<Aim<'a>>) -> Playing<'a> {
    Playing {
        skip: None,
        status: "",
        paused: true,
        position: 1500.0,
        duration: Some(5700.0),
        controls: true,
        back: 10.0,
        forward: 30.0,
        sheet,
        options: None,
        heard: Some("English · 5.1".into()),
        read: Some("Off".into()),
        title: "Film 1",
        subtitle: Some("1991"),
        music: false,
        steps: Some(Steps { previous: true, next: true }),
        next: None,
        view: View {
            can_full: true,
            buffered: Some(0.4),
            audio: true,
            subtitles: true,
            served: true,
            scenes: true,
            quality: "Auto",
            speed: 1.0,
            volume: 0.7,
            source_kbps: Some(12_000),
            ticks: vec![0.2, 0.45, 0.7],
            aim,
            rtl: crate::words::mirrored(),
            ..View::default()
        },
        captions: Captions::default(),
    }
}

fn player_one(viewport: &Viewport, theme: &Theme, text: &mut Text, playing: &Playing<'_>) -> Scene {
    screens::own(&viewport.comfort, theme, text, |theme, _| screens::player(viewport, theme, playing))
}

/// The player with each of the things that come up over it.
fn players(viewport: &Viewport, theme: &Theme, text: &mut Text) -> Vec<(String, Scene)> {
    let row = |label: &str, chosen| Row { label: label.into(), chosen, works: true, ..Row::default() };
    let tabs = [Tab::Audio, Tab::Subtitles, Tab::Speed, Tab::More];
    let qualities: Vec<Row> = ["Auto", "Original", "1080p · 8 Mbit/s", "720p · 4 Mbit/s", "480p · 2 Mbit/s", "360p · 1 Mbit/s"]
        .iter()
        .enumerate()
        .map(|(at, label)| row(label, at == 0))
        .chain([Row { label: "Advanced…".into(), works: true, look: Look::Link, ..Row::default() }])
        .collect();
    let tracks = [
        row("English · 5.1", true),
        row("English · Stereo · Commentary", false),
        row("French · 5.1", false),
        row("German · Stereo", false),
        row("Spanish · 5.1", false),
        row("Japanese · Stereo", false),
    ];
    let sheet = |tab, rows| Sheet { tab, tabs: &tabs, rows, grid: tab == Tab::Audio, coming: None, scrolled: None, equalizer: None };
    let aim = Aim { at: 0.62, chapter: Some("Chapter 4"), picture: Some("frame") };
    let mut out = vec![
        ("player-film".to_owned(), player_one(viewport, theme, text, &film(None, None))),
        ("player-quality".to_owned(), player_one(viewport, theme, text, &film(Some(sheet(Tab::More, &qualities)), None))),
        ("player-audio".to_owned(), player_one(viewport, theme, text, &film(Some(sheet(Tab::Audio, &tracks)), None))),
        ("player-timeline".to_owned(), player_one(viewport, theme, text, &film(None, Some(aim)))),
    ];
    let mut options = film(None, None);
    options.options = Some(None);
    out.push(("player-options".to_owned(), player_one(viewport, theme, text, &options)));
    let mut skipped = film(None, None);
    skipped.controls = false;
    let rtl = crate::words::mirrored();
    let at = (if rtl { 0.2 } else { 0.8 }, 0.5);
    let mark = skip_mark::Mark { forward: true, total: 20.0, at, age_ms: 120, shown_ms: 400, fade: 1.0, rtl };
    skipped.skip = Some(mark);
    out.push(("player-skip".to_owned(), player_one(viewport, theme, text, &skipped)));
    let speeds: Vec<Row> = crate::settings::SPEEDS
        .iter()
        .map(|speed| Row {
            label: screens::speed_words(*speed),
            chosen: (*speed - 1.0).abs() < 0.01,
            works: true,
            detail: (*speed > witty_player::SOUND_MAX_SPEED).then(|| "May be muted".to_owned()),
            ..Row::default()
        })
        .collect();
    out.push(("player-speed".to_owned(), player_one(viewport, theme, text, &film(Some(sheet(Tab::Speed, &speeds)), None))));
    let equalizer = screens::equalizer::View {
        on: true,
        preset: Some(1),
        gains: [5.0, 4.0, 2.0, 0.0, -1.0, -2.0, 0.0, 2.0, 4.0, 5.0],
        preamp: -3.0,
    };
    let mut equal = sheet(Tab::More, &[]);
    equal.equalizer = Some(equalizer);
    out.push(("player-equalizer".to_owned(), player_one(viewport, theme, text, &film(Some(equal), None))));
    out
}

/// Servers used before: one at home, one away, one that is off, and one given a name on this device.
fn server_list(viewport: &Viewport, theme: &Theme, names: &witty_screens::scene::Theme, text: &mut Text) -> Option<Scene> {
    let card = |name: &str, line: &str, reach, tags: Vec<Tag>| Card {
        face: screens::face::Face::new(name.to_owned(), None, None, names),
        own: None,
        help: None,
        address: "media.example".into(),
        who: Some("Signed in as Sam".into()),
        line: line.into(),
        tags,
        asked: None,
        reach,
    };
    let straight = card("Lake house", "Reached today", Reach::Direct, Vec::new());
    let relayed = card("Workshop", "Reached today", Reach::Relayed, Vec::new());
    let mut off = card("Cabin", "Reached 40 days ago", Reach::Offline, vec![Tag::Stale]);
    off.help = Some("It didn't answer. Check that it is switched on.".into());
    let mut labelled = card("Grandma's", "Reached today", Reach::AtHome, Vec::new());
    labelled.own = Some(screens::face::Face::new("Server 4".to_owned(), None, None, names));
    let saved = [
        card("Den", "Reached today", Reach::AtHome, vec![Tag::InUse]),
        card("Office", "Reached yesterday", Reach::Private, Vec::new()),
        straight,
        relayed,
        off,
        labelled,
    ];
    let servers = Servers {
        saved: &saved,
        found: &[],
        saved_first: true,
        scrolled: None,
        undo: None,
        search: Search::Looked,
        chosen: None,
        back: false,
        logs: true,
    };
    Some(screens::own(&viewport.comfort, theme, text, |theme, text| screens::servers(viewport, theme, text, &servers)))
}

/// Now playing with the mix open: with the voice apart from the music, and with only the amount of it to take out.
fn mixing(viewport: &Viewport, theme: &Theme, text: &mut Text) -> Vec<(String, Scene)> {
    use music::{Item, Kind};
    let level = |label: &str, at: f32, words: &str| Item::new(Kind::Level(at), label).detail(words);
    let apart = vec![
        Item::new(Kind::Words, "The voice and the music are apart for this song."),
        Item::new(Kind::Switch(false), "Sing: the voice is off"),
        Item::new(Kind::Switch(true), "Keep the singer quietly, as a guide"),
        level("Voice", 0.3, "30%"),
        level("Background music", 1.0, "100%"),
        level("Track", 1.0, "100%"),
        Item::new(Kind::Button, "Voice").detail("Mid-range vocal, medium"),
        level("Key", 0.5, "As recorded"),
        Item::new(Kind::Button, "Reset every level"),
    ];
    let whole = vec![
        level("Take out the voice", 0.6, "60%"),
        level("Key", 0.5, "As recorded"),
        Item::new(Kind::Button, "Reset every level"),
    ];
    [("playing-mix", apart), ("playing-voice", whole)]
        .into_iter()
        .map(|(name, items)| {
            let now = music::Listening {
                title: "Song 1",
                line: Some("Artist 1 · Album 1"),
                cover: Some("cover"),
                art: ArtLook::ALL[0],
                rtl: false,
                turn: 0.1,
                full: None,
                out: 1.0,
                behind: music::Behind::Cover,
                middle: music::Middle::Cover,
                loading: false,
                paused: false,
                position: 74.0,
                duration: Some(215.0),
                ticks: &[],
                chapter: None,
                spoken: false,
                shuffle: Some(false),
                repeat: Some("Repeat: off"),
                steps: Some(Steps { previous: true, next: true }),
                chips: &[],
                note: None,
                panel: Some(music::Panel { title: "Mix", inner: false, items: &items, scrolled: None, first: Some(3) }),
            };
            let scene = screens::own(&viewport.comfort, theme, text, |theme, text| {
                music::scene(viewport, theme, text, &now, None)
            });
            (name.to_owned(), scene)
        })
        .collect()
}

/// A made-up Home with the bell's count on its menu, and the card of a notification.
fn bell(viewport: &Viewport, theme: &Theme, names: &witty_screens::scene::Theme, text: &mut Text) -> Scene {
    let form = if viewport.tv {
        "tv"
    } else if viewport.size.0 < 600.0 {
        "phone"
    } else {
        "desktop"
    };
    let space = witty_page::Space { size: viewport.size, insets: viewport.insets, ..witty_page::Space::default() };
    let mut menu = witty_page::parse_menu(&witty_mock_server::menu(form, "lumen").expect("a menu")).expect("a menu");
    let entry = serde_json::json!({"id": "bell", "label": "Notifications", "icon": "notifications", "kind": "native",
        "route": "/notifications", "placement": "end", "screen": "notifications"});
    menu.items.extend(serde_json::from_value(entry).ok());
    let mut document =
        witty_page::parse(&witty_mock_server::page("home", form, "").expect("a page")).expect("a page");
    let name = witty_screens::ServerName::plain("Den");
    let mut chrome = witty_page::Chrome::new(menu, name, &space, names, text);
    let around = chrome.as_ref().map_or(space, |chrome| chrome.page_space(&document));
    let mut page = witty_page::Page::new(document.clone(), around.clone(), names, text);
    let mut scene = page.scene(&around, None, text);
    if let Some(chrome) = &mut chrome {
        document.page.route = "/".into();
        chrome.show(&document, false);
        chrome.paint(&mut scene, None, text);
        if let Some(stop) = chrome.stop_for("/notifications") {
            screens::notices::count(&mut scene, theme, stop, 3);
        }
    }
    // A phone's notices are the system's.
    if viewport.tv || viewport.size.0 >= 600.0 {
        let card = screens::notices::Card { title: "5 new episodes", body: "Harbour Lights, The Evening Garden", buttons: &["Open", "Later"] };
        screens::notices::card(&mut scene, viewport, theme, text, &card, 0.0);
    }
    scene
}

/// Now playing, once for each look of the cover.
fn listening(viewport: &Viewport, theme: &Theme, text: &mut Text, rtl: bool) -> Vec<(String, Scene)> {
    let chip = |name, words: &str| music::Chip { name, words: words.into(), spoken: None, on: None };
    let mut chips = vec![
        chip(music::FACE_LYRICS, "Lyrics"),
        chip(music::SING, "Sing"),
        chip(music::MIX, "Mix"),
        chip(music::LIKE, "Like"),
        chip(music::QUEUE, "Queue"),
        chip(music::SLEEP, "Sleep"),
        chip(music::SPEED, "Speed"),
        chip(music::SOUND, "Sound"),
    ];
    let big = !viewport.tv && viewport.size.0.min(viewport.size.1) >= 600.0;
    if big {
        chips.push(chip(screens::HUSH, "Mute"));
    }
    chips.push(chip(music::BACKDROP, "Background"));
    chips.push(chip(music::MORE, "More"));
    let ticks = [0.3, 0.6];
    ArtLook::ALL
        .into_iter()
        .map(|art| {
            let now = music::Listening {
                title: "Song 1",
                line: Some("Artist 1 · Album 1"),
                cover: Some("cover"),
                art,
                rtl,
                turn: 0.1,
                full: big.then_some(false),
                out: 1.0,
                behind: music::Behind::Cover,
                middle: music::Middle::Cover,
                loading: false,
                paused: false,
                position: 74.0,
                duration: Some(215.0),
                ticks: &ticks,
                chapter: None,
                spoken: false,
                shuffle: Some(false),
                repeat: Some("Repeat: off"),
                steps: Some(Steps { previous: true, next: true }),
                chips: &chips,
                note: None,
                panel: None,
            };
            let scene = screens::own(&viewport.comfort, theme, text, |theme, text| {
                music::scene(viewport, theme, text, &now, None)
            });
            (format!("playing-{art:?}").to_lowercase(), scene)
        })
        .collect()
}

/// The music bar over the foot of a page.
fn bar_over(viewport: &Viewport, theme: &Theme, rtl: bool) -> Scene {
    let mut scene = Scene::new("Page", viewport.size, theme);
    let bar = screens::Bar {
        kind: screens::BarKind::Now { paused: false, steps: Some(Steps { previous: true, next: true }) },
        title: "Song 1",
        subtitle: Some("Artist 1"),
        picture: Some("cover"),
        volume: true,
        rtl,
        done: Some(0.35),
    };
    screens::bar(&mut scene, viewport, theme, &bar, 0.0);
    scene
}

#[test]
fn the_apps_own_screens_draw_in_every_theme_at_every_size() {
    let folder = std::env::var_os("WITTY_SNAPSHOTS").map(std::path::PathBuf::from);
    let (chosen, sizes) = (listed("WITTY_THEMES"), listed("WITTY_SIZES"));
    let mut text = Text::default();
    let pictures = pictures();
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
            for (name, mut scene) in all(&viewport, &theme, &names, &mut text) {
                assert!(!scene.nodes.is_empty(), "{id} {size} {name} is empty");
                if let Some(folder) = &folder {
                    write(&folder.join(id), &format!("{name}-{size}"), &mut scene, *scale, &mut text, &pictures);
                }
            }
        }
        // Without a folder, one theme is enough to know the screens lay out.
        if folder.is_none() {
            break;
        }
    }
}
