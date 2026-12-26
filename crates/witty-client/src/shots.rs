//! The app's own screens in every theme at every size, drawn in memory: what the design pass looks at. Nothing is
//! drawn unless `WITTY_SNAPSHOTS` names a folder; `WITTY_THEMES`, `WITTY_SIZES` and `WITTY_SCREENS` (lists with
//! commas; a screen by how its name begins) keep it to some.

use std::path::Path;

use witty_paint::{Marks, Pictures, Pixmap, Text, Views, render};
use witty_scene::{Insets, Paint, Scene, Theme};
use witty_screens::themes;
use witty_shell::{Comfort, Viewport};

use crate::screens::reaching;
use crate::music::looks::{Backing, Layout};
use crate::music::lyrics::{Line, Lyrics};
use crate::people::avatar::Avatar;
use crate::prefs::ArtLook;
use crate::queue::Steps;
use crate::screens::{
    self, Aim, Captions, Card, Field, Look, Playing, Reach, Row, Search, Secrecy, Servers, Sheet, Tab, Tag, View, Who,
    WhoPage, music, pairing, skip_mark,
};
use crate::settings_screens::{self, Show};

/// A size: its name, the window, pixels per point, and whether it is a television.
const SIZES: [(&str, (f32, f32), f32, bool); 13] = [
    ("phone", (393.0, 852.0), 2.0, false),
    ("tablet", (820.0, 1180.0), 1.0, false),
    ("desktop", (1440.0, 900.0), 1.0, false),
    ("wide", (1920.0, 1080.0), 1.0, false),
    ("ultra", (3440.0, 1440.0), 1.0, false),
    ("super", (5120.0, 1440.0), 1.0, false),
    ("tv", (2304.0, 1296.0), 1.0, true),
    // A headset's panel, and as narrow as it is under the player. Drawn only when asked for by name.
    ("headset", (947.0, 677.0), 2.0, false),
    ("headset-player", (710.0, 677.0), 2.0, false),
    // The smallest phone, and a phone and a tablet on their side. Also drawn only when asked for by name.
    ("phone-small", (375.0, 667.0), 2.0, false),
    ("phone-side", (852.0, 393.0), 2.0, false),
    ("tablet-side", (1180.0, 820.0), 1.0, false),
    // The window visionOS opens an app in. Drawn only when asked for by name, as those are.
    ("vision", (1280.0, 720.0), 1.0, false),
];

/// What the system keeps for itself at the edges of a phone and a tablet: the clock, the camera and the home indicator.
fn kept(size: &str) -> Insets {
    let (top, side, bottom) = match size {
        "phone" => (59.0, 0.0, 34.0),
        "phone-small" => (20.0, 0.0, 0.0),
        "phone-side" => (0.0, 59.0, 21.0),
        "tablet" | "tablet-side" => (24.0, 0.0, 20.0),
        _ => (0.0, 0.0, 0.0),
    };
    Insets { top, right: side, bottom, left: side }
}

/// What a television may cut off, as the shell gives it to the app.
const TV_EDGES: Insets = Insets { top: 65.0, right: 115.0, bottom: 65.0, left: 115.0 };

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
    // What the app makes of a cover to stand behind and under it.
    let mut made = Vec::new();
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
        if name == "cover" {
            let picture = image::RgbaImage::from_raw(wide, high, rgba).expect("a made-up picture");
            picture.write_to(&mut std::io::Cursor::new(&mut made), image::ImageFormat::Png).expect("a made-up file");
        }
    }
    let under = (512.0 * music::REFLECTION) as u32;
    for (prefix, picture) in [
        (music::MIRROR, crate::artwork::decode_reflection(&made, 512, under)),
        (music::SOFT, crate::artwork::decode_soft(&made, 0, 0)),
        (music::GLOW, crate::artwork::decode_glow(&made, 0, 0)),
    ] {
        pictures.insert(format!("{prefix}cover"), picture.expect("made of a picture"));
    }
    pictures.insert(crate::artwork::MARK.to_owned(), crate::artwork::server_mark().expect("the server's logo"));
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
        typed: "",
        finger: viewport.insets != Insets::default(),
    };
    let playing = Playing {
        tv: false,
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
        title: "Movie 1",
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
        ("loading", own(text, &|theme, _| screens::skeleton(viewport, theme))),
        (
            "failed",
            own(text, &|theme, text| {
                screens::trouble::failed(viewport, theme, text, "The server didn't answer. Check that it is on.", true)
            }),
        ),
        (
            "question",
            own(text, &|theme, text| screens::question(viewport, theme, text, "Remove Movie 1 from this device?")),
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
            over: "",
            leaving: "Back",
        };
        let name = if state == 0 { "parts" } else { "parts-on" };
        out.push((name, own(text, &|theme, text| settings_screens::page(viewport, theme, text, &show))));
    }
    let keys = crate::keys_page::items();
    let show = Show {
        title: "Keyboard shortcuts",
        items: &keys,
        note: None,
        busy: false,
        scrolled: None,
        fresh: true,
        names,
        over: "",
        leaving: "Back",
    };
    out.push(("keys", own(text, &|theme, text| settings_screens::page(viewport, theme, text, &show))));
    let mut out: Vec<(String, Scene)> = out.into_iter().map(|(name, scene)| (name.to_owned(), scene)).collect();
    out.extend(invitations(viewport, theme, names, text));
    let more = entering(viewport, theme, names, text, &servers, &people);
    out.extend(more.into_iter().map(|(name, scene)| (name.to_owned(), scene)));
    out.extend(players(viewport, theme, text));
    out.extend(watching_live(viewport, theme, names, text));
    out.extend(around_a_film(viewport, theme, names, text));
    out.push(("search".into(), found_nothing(viewport, theme, text)));
    out.extend([("party".into(), party(viewport, theme, names, text))]);
    out.extend(server_list(viewport, theme, names, text).map(|scene| ("servers-states".to_owned(), scene)));
    out.extend(listening(viewport, theme, text, false));
    out.extend(mixing(viewport, theme, text));
    if viewport.tv {
        out.extend(asked_of_a_film(viewport, theme, text));
        out.extend(music_across_the_room(viewport, theme, text));
    }
    out.push(("bell".into(), bell(viewport, theme, names, text)));
    if viewport.tv {
        out.push(("page-guide".into(), guide_page(viewport, names, text)));
        out.push(("page-home".into(), tv_page(viewport, names, text, tv_document("home", ""))));
        out.push(("page-movie".into(), tv_page(viewport, names, text, tv_document("detail", "101"))));
        // The pages of titles as a server makes them, with all they can hold.
        for (name, case) in [
            ("page-film", "detail-film-tv"),
            ("page-facts", "detail-film-facts-tv"),
            ("page-show", "detail-show-tv"),
            ("page-episode", "detail-episode-tv"),
            ("page-person", "detail-person-tv"),
        ] {
            out.push((name.into(), tv_page(viewport, names, text, tv_case(case))));
        }
        for (name, view) in [("home", ""), ("games", "games"), ("consoles", "consoles"), ("console-core", "n64"), ("console-bios", "ps1"), ("game", "game")] {
            out.push((format!("world-{name}"), game_world(viewport, theme, view)));
        }
    }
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
        Item::Text("It starts with Movie 1, from where it is now.".into(), Tone::Quiet),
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
        over: "",
        leaving: "Back",
    };
    screens::own(&viewport.comfort, theme, text, |theme, text| settings_screens::page(viewport, theme, text, &show))
}

/// The pages about invitations, and setting up a television from both sides.
fn invitations(
    viewport: &Viewport,
    theme: &Theme,
    names: &witty_screens::scene::Theme,
    text: &mut Text,
) -> Vec<(String, Scene)> {
    use crate::away::giving::{Giving, Step};
    use crate::away::invite_pages::{self as invites, Line, Made, Opened};
    use crate::away::making::Lock;
    use crate::away::opening::{Entry, Offer, Used, tests};
    use crate::away::pages::{self, Cx, Do, For, Person, View};
    use crate::away::showing::{Now, Offered, Showing};
    use crate::settings::Press;
    let (picture, digits) = ("drum".to_owned(), "0561".to_owned());
    let offer = |used: &[Used], administrator: bool| {
        let mut contents = tests::contents(&tests::key(1));
        contents.invite.as_mut().expect("an invitation").administrator = administrator;
        Box::new(Offer::new(contents, used).ok().expect("an offer"))
    };
    let mine = [Used { name: "Den".into(), id: Some("another".into()) }];
    let info = serde_json::from_value(serde_json::json!({"enabled": true})).expect("an answer");
    let people = [("1", "Ada"), ("2", "Kit"), ("3", "Kim")].map(|(id, name)| Person { id: id.into(), name: name.into() });
    let out_there = Cx { can_scan: !viewport.tv, ..Cx::empty() };
    let cx = Cx {
        signed_in: true,
        admin: true,
        info: Some(&info),
        people: &people,
        can_copy: true,
        can_share: true,
        can_scan: !viewport.tv,
        ..Cx::empty()
    };
    let device = |name: &str| serde_json::json!({"id": name, "name": name, "platform": "ios", "at": "2030-01-01T12:00:00Z"});
    let one = |name: &str, state: &str, devices: Vec<_>, waiting: Vec<_>| {
        serde_json::json!({"id": name, "way": "file", "name": name, "user": "Kim", "by": "Ada",
            "madeAt": "2030-01-01T12:00:00Z", "until": "2030-01-02T12:00:00Z", "uses": 2, "used": devices.len(),
            "asks": true, "state": state, "others": 0, "devices": devices, "waiting": waiting})
    };
    let list = serde_json::json!([
        one("For Kim", "open", vec![device("Phone")], vec![device("Tablet")]),
        one("For the cabin", "open", vec![], vec![]),
        one("Last week", "expired", vec![], vec![]),
    ]);
    let list: Vec<witty_client_api::types::P2pInvitation> = serde_json::from_value(list).expect("a list");
    let showing = |now| Showing {
        now,
        code: "K7QM-2XHD".into(),
        link: format!("wittymedia://tv/{}?code=K7QM2XHD&a=/ip4/192.168.1.9/tcp/40001", tests::id_of(&tests::key(3))),
        ..Showing::default()
    };
    let giving = |step| {
        let mut giving = Giving::new(true);
        (giving.step, giving.name) = (step, "WittyMediaClient on an Apple TV".into());
        giving
    };
    let view = View::new;
    let made = Made {
        file_name: "Den for Kim.wittyrelay".into(),
        file: Vec::new(),
        password: Some("lantern orbit maple quiet river stone".into()),
        own: false,
        until: "2030-01-02T12:00:00Z".into(),
        saved: false,
    };
    let whole = View { whose: 1, ..view(For::Invite) };
    let mut open = View { whose: 1, ..view(For::Invite) };
    open.form.choose(Lock::Without);
    let waits = View { whose: 1, answering: Some(("For Kim".into(), "Tablet".into())), number: "4821".into(), ..view(For::Invite) };
    let told = View { number: "482193".into(), ..View { whose: 1, answering: waits.answering.clone(), ..view(For::Invite) } };
    let offered = |used: &[Used]| Now::Offer { offered: Offered::File(offer(used, false)), said: None };
    let compare = || Now::Compare { picture: picture.clone(), digits: digits.clone() };
    let mut off = showing(Now::Code);
    off.nearby_off = true;
    let mut over = showing(Now::Over);
    over.problem = "The code ran out. Show a new one.".into();
    let same = Step::Compare { picture: picture.clone(), digits: digits.clone() };
    let locked = Opened::Locked { wrong: Some("The password isn't right, or the file was damaged on its way. Check the password, then ask for a new file.".into()), working: false };
    let typed = View { file_password: "lantern".into(), ..view(For::File) };
    let coded = View { whose: 1, code: "K7QM2XHD".into(), ..view(For::Give) };
    let refused = Opened::Refused("This file is damaged or was changed after it was made. Ask for a new one.".into());
    let failed = Entry::Failed { words: "The administrator turned this device away. Ask for a new one.".into(), again: false };
    assert!(Line::Unlock.secret());
    let pages: Vec<(&str, &str, Vec<crate::settings::Item>)> = vec![
        ("invite-code", "Set up this device with a code", invites::code(&showing(Now::Code))),
        ("invite-code-off", "Set up this device with a code", invites::code(&off)),
        ("invite-code-over", "The code has ended", invites::code(&over)),
        ("invite-tv-compare", "Is it the same on your phone?", invites::code(&showing(compare()))),
        ("invite-tv-offer", "Connect to this server?", invites::code(&showing(offered(&[])))),
        ("invite-tv-alike", "Connect to this server?", invites::code(&showing(offered(&mine)))),
        ("invite-give", "Set up a TV", invites::give(None, &coded, &cx, false)),
        ("invite-give-admin", "Set up a TV", invites::give(None, &view(For::Give), &cx, false)),
        ("invite-give-compare", "Is it the same on the TV?", invites::give(Some(&giving(same)), &coded, &cx, false)),
        ("invite-give-handed", "Setting up the TV", invites::give(Some(&giving(Step::Handed)), &coded, &cx, false)),
        ("invite-give-done", "The TV is ready", invites::give(Some(&giving(Step::Done)), &coded, &cx, false)),
        ("invite-locked", "An invitation", invites::opened(&locked, &typed, &out_there)),
        ("invite-refused", "This file can't be used", invites::opened(&refused, &typed, &out_there)),
        (
            "invite-offer",
            "Connect to this server?",
            invites::opened(&Opened::Offer { offer: offer(&[], false) }, &typed, &out_there),
        ),
        (
            "invite-offer-alike",
            "Connect to this server?",
            invites::opened(&Opened::Offer { offer: offer(&mine, true) }, &typed, &out_there),
        ),
        ("invite-number", "Waiting to be let in", invites::asking(&Entry::Waiting("482913".into()), "Sam")),
        ("invite-turned-away", "Not connected", invites::asking(&failed, "Sam")),
        ("invite-page", "Invite someone", invites::invite(&whole, &cx, Some(&list))),
        ("invite-page-open", "Invite someone", invites::invite(&open, &cx, Some(&[]))),
        ("invite-page-admin", "Invite someone", invites::invite(&view(For::Invite), &cx, Some(&[]))),
        ("invite-page-waits", "Invite someone", invites::invite(&waits, &cx, Some(&list))),
        ("invite-page-told", "Invite someone", invites::invite(&told, &cx, Some(&list))),
        ("invite-made", "Your invitation", invites::invite(&View { made: Some(made), ..view(For::Invite) }, &cx, None)),
        ("invite-settings", "Away from home", pages::settings(&view(For::Settings), &cx)),
        ("first-look", "Choose a layout", first_look()),
    ];
    let mut out = Vec::new();
    for (name, title, items) in pages {
        let show = Show {
            title,
            items: &items,
            note: None,
            busy: false,
            scrolled: None,
            fresh: true,
            names,
            over: "",
            leaving: if viewport.tv && (name.starts_with("invite-code") || name.starts_with("invite-tv")) {
                ""
            } else if name == "first-look" {
                "Follow the server"
            } else {
                "Back"
            },
        };
        let mut scene = screens::own(&viewport.comfort, theme, text, |theme, text| {
            settings_screens::page(viewport, theme, text, &show)
        });
        // As the app does: what is new or unsure starts on No.
        let starts = match name {
            "invite-tv-offer" | "invite-tv-alike" => Some(Do::Answer(false)),
            "invite-give-compare" => Some(Do::Same(false)),
            "invite-offer" | "invite-offer-alike" => Some(Do::Leave),
            _ => None,
        };
        settings_screens::start_on(&mut scene, &items, starts.map(Press::Away));
        out.push((name.to_owned(), scene));
    }
    out
}

/// The first sign-in's choice of a layout.
fn first_look() -> Vec<crate::settings::Item> {
    use crate::settings::{Card, Chip, Item, Press, Tone};
    let cards = ["Classic", "Cinema", "Shelves", "Simple"].into_iter().enumerate().map(|(at, name)| Card {
        words: name.into(),
        detail: "The menu at the top, rows of covers".into(),
        scene: None,
        wire: None,
        works: true,
        chosen: at == 0,
        press: Press::FirstLook(name.into()),
    });
    let detail = "Each look is a layout of its own: the menu, Home and the cards, drawn as they are on this device. \
        You can change it any time in Settings.";
    vec![
        Item::Heading("Welcome, Sam".into()),
        Item::Text(detail.into(), Tone::Quiet),
        Item::Cards(cards.collect()),
        Item::Chips(vec![Chip::new("Use this", Press::FirstUse).main()]),
    ]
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
            no_steps: false,
            title: "The server didn't answer",
            body: "Check that it is switched on and on the same network as this device.",
            code: None,
            browser: false,
            again: Some("Try again"),
            secure: false,
            by_itself: true,
            busy: false,
            can_show_logs: viewport.insets == Insets::default(),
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
        canvas: true,
        fingerprint: None,
        reach: Reach::AtHome,
        unread: 0,
    };
    let home = crate::settings_home::Home {
        account: Some(&account),
        admin: true,
        looks_after: true,
        features: &Default::default(),
        modules: &[],
        mine: &Default::default(),
        find: "",
        leaving: false,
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
        over: "",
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
    let used_up = witty_client_api::types::ScreenTime {
        allowed: false,
        reason: Some(witty_client_api::types::ScreenTimeReason::Episodes),
        message: Some("That was the last episode for today. More tomorrow!".into()),
        allowance_seconds: None,
        used_seconds: 0,
        extra_seconds: 0,
        remaining_seconds: None,
        until: None,
        next_at: None,
    };
    let over = Pages::time_over(used_up);
    let items = over.items(&cx);
    let over = Show { title: over.page.title(), items: &items, ..show };
    pages.push(("episodes-over", own(text, &|t| settings_screens::page(v, theme, t, &over))));
    pages.push(("notices-list", own(text, &|t| settings_screens::page(v, theme, t, &news))));
    pages.push((
        "notices-card",
        own(text, &|t| {
            let mut scene = screens::servers(v, theme, t, &back);
            let card = screens::notices::Card { title: "5 new episodes", body: "Harbor Lights, The Evening Garden", buttons: &["Open", "Later"] };
            screens::notices::card(&mut scene, v, theme, t, &card, 0.0);
            scene
        }),
    ));
    pages.extend([
        (
            "servers-more",
            own(text, &|t| reaching::one_server(v, theme, t, ("Den", "media.example"), (true, &[(90, 2)]))),
        ),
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
        tv: false,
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
        title: "Movie 1",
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
            said: true,
            elsewhere: true,
            can_remote: true,
            party: Some(0),
            next_episode: true,
            method: Some("Original file"),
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
    let sheet = |tab, rows| Sheet { tab, tabs: &tabs, rows, grid: matches!(tab, Tab::Audio | Tab::Speed), coming: None, scrolled: None, equalizer: None };
    let aim = Aim { at: 0.62, chapter: Some("Chapter 4"), picture: Some("frame") };
    let sized: Vec<Row> = [row("Off", false), row("English · Text", true), row("French · Text", false)]
        .into_iter()
        .chain(["Small", "Normal", "Large", "Huge"].map(|size| row(&format!("{size} text · Subtitle size"), size == "Normal")))
        .collect();
    let drawn = [
        row("Off", false),
        row("English · Pictures", true),
        Row { label: "These subtitles are pictures, so their size can't be changed.".into(), look: Look::Text, ..Row::default() },
    ];
    let mut out = vec![
        ("player-film".to_owned(), player_one(viewport, theme, text, &film(None, None))),
        ("player-quality".to_owned(), player_one(viewport, theme, text, &film(Some(sheet(Tab::More, &qualities)), None))),
        ("player-audio".to_owned(), player_one(viewport, theme, text, &film(Some(sheet(Tab::Audio, &tracks)), None))),
        ("player-timeline".to_owned(), player_one(viewport, theme, text, &film(None, Some(aim)))),
        ("player-subtitles".to_owned(), player_one(viewport, theme, text, &film(Some(sheet(Tab::Subtitles, &sized)), None))),
        ("player-subtitles-pictures".to_owned(), player_one(viewport, theme, text, &film(Some(sheet(Tab::Subtitles, &drawn)), None))),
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

/// Six made-up channels, each with four programmes around now, and one of them with nothing known of it.
fn channels(now: i64) -> Vec<crate::livetv::Channel> {
    use crate::livetv::{Channel, Programme};
    let start = now - now.rem_euclid(1800);
    let on = [
        ("Harbor Lights", "The Long Way Round", 2, 5),
        ("The Evening Garden", "", 0, 0),
        ("A Very Long Program Title That Goes On For Quite A While", "Part One: Everything Before Breakfast", 1, 12),
        ("Mountain Weather", "", 0, 0),
        ("Quiet Trains", "Across the Valley", 4, 3),
    ];
    let names =
        ["Harbor One", "Garden", "Lantern Movies", "North Weather & Travel Channel", "Rails", "Attic Classics", "Kite Kids"];
    names
        .into_iter()
        .enumerate()
        .map(|(at, name)| Channel {
            key: format!("made/{at}"),
            number: if at == 3 { "104.12".into() } else { format!("{}.1", at + 2) },
            name: name.into(),
            logo: if at % 3 == 0 { "cover".into() } else { String::new() },
            favourite: at == 1,
            hd: at % 2 == 0,
            encrypted: if at == 5 { "drm".into() } else { String::new() },
            can_record: true,
            programmes: (0..4_i64)
                .filter(|_| at != 5)
                .map(|step| {
                    let (title, sub, season, episode) = on[(at + step as usize) % on.len()];
                    Programme {
                        start: start + step * 1800,
                        end: start + (step + 1) * 1800,
                        title: title.into(),
                        sub: sub.into(),
                        desc: "A ferry pilot finds a letter that was never sent, and the whole harbour has an opinion \
                               about it. Meanwhile the lamp keeper counts one light too many."
                            .into(),
                        genre: "Drama".into(),
                        rating: "PG".into(),
                        year: 2024,
                        season,
                        episode,
                        ..Programme::default()
                    }
                })
                .collect(),
            ..Channel::default()
        })
        .collect()
}

/// A channel being watched, and each thing that comes up over it.
fn watching_live(
    viewport: &Viewport,
    theme: &Theme,
    names: &witty_screens::scene::Theme,
    text: &mut Text,
) -> Vec<(String, Scene)> {
    use crate::livetv::banner::Banner;
    use crate::livetv::watch::{Place, Watch, When, Wish};
    use crate::livetv::{Alternative, Refusal, Tuned};
    use crate::screens::livetv as live;
    let list = channels(crate::livetv::seconds() as i64);
    let all: Vec<_> = list.iter().collect();
    let mut out = Vec::new();
    #[derive(Clone, Copy, PartialEq)]
    enum Shown {
        Banner,
        Bare,
        Next,
        Controls,
        Mini,
        Info,
        Recent,
        Channels,
        Finding,
        Starting,
        Encrypted,
        Silent,
        Typing,
    }
    let plain = [
        ("live-banner", Shown::Banner, 0),
        ("live-banner-long", Shown::Banner, 2),
        ("live-banner-bare", Shown::Bare, 5),
        ("live-next", Shown::Next, 0),
        ("live-controls", Shown::Controls, 0),
        ("live-mini", Shown::Mini, 1),
        ("live-info", Shown::Info, 0),
        ("live-recent", Shown::Recent, 0),
        ("live-channels", Shown::Channels, 1),
        ("live-finding", Shown::Finding, 1),
        ("live-starting", Shown::Starting, 0),
        ("live-encrypted", Shown::Encrypted, 5),
        ("live-silent", Shown::Silent, 3),
        ("live-typing", Shown::Typing, 0),
    ];
    let mut shows: Vec<(String, Shown, usize, &str)> =
        plain.into_iter().map(|(name, shown, at)| (name.to_owned(), shown, at, "")).collect();
    // A television has each look of the guide: the banner and the small guide in every one.
    for look in witty_screens::TV_LOOKS.into_iter().filter(|_| viewport.tv) {
        shows.push((format!("tvlook-banner-{look}"), Shown::Banner, 0, look));
        shows.push((format!("tvlook-guide-{look}"), Shown::Mini, 1, look));
    }
    for (name, shown, at, look) in shows {
        let mut own = serde_json::Map::new();
        if !look.is_empty() {
            own.insert("guideTheme".to_owned(), look.into());
        }
        let tv = crate::livetv::look::dressed(theme, names, &own, "", "");
        let channel = &list[at];
        let mut watch = Watch::new(&channel.key, When::Now, Place::Full, Wish::Auto, None);
        let mut tuned = Tuned {
            key: channel.key.clone(),
            number: channel.number.clone(),
            name: channel.name.clone(),
            can_record: true,
            start_over: true,
            now: channel.programmes.first().cloned(),
            next: channel.programmes.get(1).cloned(),
            ..Tuned::default()
        };
        if shown == Shown::Next {
            let from = crate::livetv::seconds() as i64 - 1;
            tuned.up_next = Some(crate::livetv::UpNext { at: vec![from], sec: 60, ..Default::default() });
        }
        watch.take(tuned);
        watch.started = shown != Shown::Starting;
        watch.status.state = crate::engine::State::Playing;
        if shown != Shown::Controls {
            watch.controls_until = None;
        }
        if !matches!(shown, Shown::Banner | Shown::Bare) {
            watch.banner_until = None;
        }
        use crate::livetv::watch::Panel;
        watch.panel = match shown {
            Shown::Mini => Some(Panel::Mini),
            Shown::Info => Some(Panel::Info),
            Shown::Recent => Some(Panel::Recent),
            Shown::Channels | Shown::Finding => Some(Panel::Channels),
            _ => None,
        };
        watch.refusal = match shown {
            Shown::Encrypted => Some(Refusal::Encrypted {
                words: "The broadcaster protects this channel, so it can't be played here.".into(),
                instead: Some(Alternative { key: "made/2".into(), number: "4.1".into(), name: "Lantern Movies".into() }),
            }),
            Shown::Silent => Some(Refusal::Unreachable("The channel didn't answer. It may be off the air.".into())),
            _ => None,
        };
        let badges = if shown == Shown::Bare { Vec::new() } else { vec!["HD".into(), "English · 5.1".into(), "CC".into()] };
        let banner = Banner::of(&watch, Some(channel), badges);
        let heading = live::named(&channel.number, &channel.name);
        let said = ["The lamp keeper counts the lights".to_owned(), "and finds one too many.".to_owned()];
        let words: &[String] = if matches!(shown, Shown::Controls | Shown::Banner | Shown::Mini) { &said } else { &[] };
        let over = live::Over {
            tv: &tv,
            watch: &watch,
            channel: Some(channel),
            heading: &heading,
            typed: if shown == Shown::Typing { "4" } else { "" },
            typed_name: if shown == Shown::Typing { "4.1 Lantern Movies" } else { "" },
            captions: Captions { words, ..Captions::default() },
            muted: false,
            fullscreen: false,
            last: true,
            dress: viewport.tv,
            can_record: true,
            recording: false,
            reminded: false,
            banner: &banner,
            pointer: !viewport.tv,
            again: "On again: 21:30 on 6.1 Rails",
            toast: None,
        };
        let find = if shown == Shown::Finding { "zebra" } else { "" };
        let page = live::Channels {
            set: "All channels",
            channels: if shown == Shown::Finding { &[] } else { &all },
            find,
            every: false,
            search: shown == Shown::Finding,
            current: &channel.key,
            at: watch.server_now(),
            scrolled: None,
            note: (shown == Shown::Finding).then_some("No channel here has that name or number."),
        };
        let lately = live::Channels { set: "", channels: &all[1..6], find: "", search: false, note: None, ..page };
        let scene = screens::own(&viewport.comfort, theme, text, |theme, _| {
            let mut scene = live::channel(viewport, theme, &over);
            match shown {
                Shown::Mini => live::mini_guide(&mut scene, viewport, &tv, &page),
                Shown::Info => live::about(&mut scene, viewport, &tv, &over),
                Shown::Channels | Shown::Finding => live::channels(&mut scene, viewport, &tv, &page),
                Shown::Recent => live::recent(&mut scene, viewport, &tv, &lately),
                _ => {}
            }
            scene
        });
        out.push((name, scene));
    }
    out
}

/// What is asked and said around a film: still watching, the sleep timer, why it stopped, a card's menu, and a disc's
/// chapters and titles.
fn around_a_film(
    viewport: &Viewport,
    theme: &Theme,
    names: &witty_screens::scene::Theme,
    text: &mut Text,
) -> Vec<(String, Scene)> {
    let mut out = Vec::new();
    let mut asked = film(None, None);
    asked.view.asking = true;
    out.push(("player-still".to_owned(), player_one(viewport, theme, text, &asked)));
    let mut said = film(None, None);
    said.view.said = true;
    said.paused = false;
    (said.view.party, said.view.elsewhere, said.view.can_remote) = (Some(0), true, true);
    out.push(("player-said".to_owned(), player_one(viewport, theme, text, &said)));
    said.options = Some(None);
    out.push(("player-options-said".to_owned(), player_one(viewport, theme, text, &said)));

    let line = |label: &str, chosen| Row { label: label.into(), chosen, works: true, look: Look::Radio, ..Row::default() };
    let mut sleep = vec![
        Row { label: "‹ More".into(), works: true, look: Look::Link, detail: Some("Sleep timer".into()), ..Row::default() },
        Row { label: "Playing stops in 24 min.".into(), look: Look::Text, ..Row::default() },
        line("Turn off", false),
        line("At the end of this title", false),
    ];
    sleep.extend(crate::video::sleep::MINUTES.iter().map(|minutes| line(&format!("In {minutes} minutes"), false)));
    let tabs = [Tab::Audio, Tab::Subtitles, Tab::Speed, Tab::More];
    let sheet = Sheet { tab: Tab::More, tabs: &tabs, rows: &sleep, grid: false, coming: None, scrolled: None, equalizer: None };
    out.push(("player-sleep".to_owned(), player_one(viewport, theme, text, &film(Some(sheet), None))));

    let stopped = |why, detail, trying, never, quality| screens::Stopped { why, detail, trying, never, quality };
    for (name, one) in [
        (
            "player-failed",
            stopped(
                "This device can't play this kind of video, and the server couldn't convert it.",
                Some("Video: made-up codec, 10-bit, 4096 × 2160"),
                false,
                true,
                true,
            ),
        ),
        ("player-stopped", stopped("The server stopped answering.", None, false, false, false)),
        ("player-trying", stopped("The server stopped answering.", None, true, false, false)),
    ] {
        let mut failed = film(None, None);
        failed.view.stopped = Some(one);
        out.push((name.to_owned(), player_one(viewport, theme, text, &failed)));
    }

    let mut preparing = film(None, None);
    preparing.view.preparing = true;
    out.push(("player-preparing".to_owned(), player_one(viewport, theme, text, &preparing)));

    let radio = |label: String, chosen, detail: Option<String>| Row {
        label,
        chosen,
        works: true,
        look: Look::Radio,
        detail,
        ..Row::default()
    };
    let chapters: Vec<Row> = (0..14_usize)
        .map(|at| {
            let name = match at {
                2 => Some("The Lamp Keeper Counts One Light Too Many"),
                4 => Some("Low Tide"),
                _ => None,
            };
            let label = crate::disc::chapter_words(at, name);
            radio(label, at == 3, Some(screens::clock(at as f64 * 412.0)))
        })
        .collect();
    let titles: Vec<Row> = (1..=4).map(|n| crate::disc::title_row(n, n == 1, n == 1))
        .collect();
    for (name, heading, rows) in [("disc-chapters", "Chapters", &chapters), ("disc-titles", "Titles", &titles)] {
        let scene = screens::own(&viewport.comfort, theme, text, |theme, _| {
            let mut scene = Scene::new("Disc", viewport.size, theme);
            let everything = witty_scene::Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
            scene.push("video", everything, None, Paint::Video);
            let dim = Paint::Box { fill: witty_scene::Fill::Solid(screens::black(150)), radius: 0.0, border: None };
            scene.push("dim", everything, None, dim);
            screens::list_panel(&mut scene, viewport, theme, heading, rows, None, crate::disc::PANEL_CLOSE);
            scene
        });
        out.push((name.to_owned(), scene));
    }

    let mut menu = found_nothing(viewport, theme, text);
    let lines =
        ["Open", "Play", "Play from the start", "Add to Watch later", "Mark as watched", "Mark as not watched"];
    let lines: Vec<String> = lines.into_iter().map(str::to_owned).collect();
    let title = "Harbor Lights: The Long Way Round, Extended Edition";
    screens::television::list(&mut menu, viewport, theme, text, title, &lines, None);
    out.push(("card-menu".to_owned(), menu));
    let _ = names;
    out
}

/// What comes up over a film on a television that nobody asked for with the bar, and the remote on the screen.
fn asked_of_a_film(viewport: &Viewport, theme: &Theme, text: &mut Text) -> Vec<(String, Scene)> {
    let mut out = Vec::new();
    let words = ["The lamp keeper counts the lights".to_owned(), "and finds one too many.".to_owned()];
    let card = |seconds| screens::NextCard { because: None, title: "Across the Valley", subtitle: Some("S4 E3"), seconds };
    for (name, controls) in [("player-prompt", false), ("player-prompt-bar", true)] {
        let mut playing = film(None, None);
        (playing.controls, playing.paused) = (controls, !controls);
        playing.captions = Captions { words: &words, ..Captions::default() };
        (playing.view.prompt, playing.view.undo) = (Some("Skip intro"), Some("Skipped recap"));
        playing.view.note = Some("Skipped a scene your filters leave out");
        playing.next = Some(card(Some(12)));
        out.push((name.to_owned(), player_one(viewport, theme, text, &playing)));
    }
    let offered = |item: u32, title: &str| crate::video::Offered {
        item: item.to_string(),
        title: title.into(),
        line: Some("1994".into()),
        picture: Some("frame".into()),
    };
    let next = vec![offered(1, "Harbor Lights"), offered(2, "Quiet Trains"), offered(3, "The Evening Garden"), offered(4, "Low Tide")];
    let over = crate::video::Over { because: "Because you watched Movie 1".into(), next };
    let mut ended = film(None, None);
    ended.view.over = Some(&over);
    out.push(("player-over".to_owned(), player_one(viewport, theme, text, &ended)));
    for (name, strip) in [("player-pad", false), ("player-pad-strip", true)] {
        let mut held = film(None, None);
        held.view.pad = Some(crate::video::viewing::Pad { strip, ..Default::default() });
        out.push((name.to_owned(), player_one(viewport, theme, text, &held)));
    }
    let mut disc = film(None, None);
    disc.view.remote = true;
    out.push(("player-disc-remote".to_owned(), player_one(viewport, theme, text, &disc)));
    out
}

/// Now playing on a television with its panels, its words and its bar of buttons as the app has them there.
fn music_across_the_room(viewport: &Viewport, theme: &Theme, text: &mut Text) -> Vec<(String, Scene)> {
    use crate::music::lyrics::{Line, Lyrics};
    use music::{Following, Item, Kind, Middle, Panel};
    let sung = [
        "Leave the lantern in the window",
        "Leave the kettle on the stove",
        "I will find the harbor sleeping",
        "I will come the way I know",
        "Past the breakwater and the bell",
        "Past the boats the winter kept",
        "Every light that you left burning",
        "Every hour that you slept",
    ];
    let lines = sung.iter().enumerate().map(|(at, words)| Line {
        at_ms: at as f64 * 20_000.0,
        end_ms: Some((at + 1) as f64 * 20_000.0),
        text: (*words).to_owned(),
        words: Vec::new(),
    });
    let lyrics = Lyrics { synced: true, lines: lines.collect(), ..Lyrics::default() };
    let entry = |at: usize, title: &str| {
        Item::new(Kind::Entry { now: at == 1 }, title).detail("Artist 1 · Album 1")
    };
    let queue = vec![
        Item::new(Kind::Heading, "Now playing"),
        entry(1, "Song 1"),
        Item::new(Kind::Heading, "Next up").detail("4 to come · 17:00"),
        entry(2, "A Song With a Rather Long Name That Goes On"),
        entry(3, "Breakwater"),
        entry(4, "The Winter Boats"),
        entry(5, "Slept"),
        Item::new(Kind::Heading, "Earlier in the queue").detail("1 song"),
        entry(0, "Leave the Lantern"),
        Item::new(Kind::Button, "Save the queue as a playlist"),
        Item::new(Kind::Button, "Stop and clear the queue"),
    ];
    let sound = vec![
        Item::new(Kind::Level(0.7), "Volume").detail("70%"),
        Item::new(Kind::Button, "Equalizer").detail("Off"),
        Item::new(Kind::Level(0.5), "Key, for this song").detail("As recorded"),
        Item::new(Kind::Heading, "Volume leveling"),
        Item::new(Kind::Choice(true), "Off"),
        Item::new(Kind::Choice(false), "Each song"),
        Item::new(Kind::Choice(false), "Each album"),
        Item::new(Kind::Heading, "From one song to the next"),
        Item::new(Kind::Switch(true), "No gaps"),
        Item::new(Kind::Off, "Crossfade").detail("Not with what plays this one"),
    ];
    let chip = |name, words: &str| music::Chip { name, words: words.into(), spoken: None, on: Some(false) };
    let chips = vec![
        chip(music::FACE_LYRICS, "Lyrics"),
        chip(music::FACE_KARAOKE, "Karaoke"),
        chip(music::LIKE, "Like"),
        chip(music::QUEUE, "Queue"),
        chip(music::LOOK, "Look"),
        chip(music::VISUAL, "Visualizer"),
        chip(music::MORE, "More"),
    ];
    let words = |karaoke| {
        Middle::Words(Following { lyrics: &lyrics, ms: 74_000.0, karaoke, scrolled: None, read: false })
    };
    let panel = |title, items| Panel { title, inner: false, act: None, items, scrolled: None, first: None };
    let ticks = [];
    [
        ("music-lyrics", words(false), None),
        ("music-karaoke", words(true), None),
        ("music-no-words", Middle::Note("No words were found for this song."), None),
        ("music-queue", Middle::Cover, Some(panel("Queue", queue.as_slice()))),
        ("music-sound", Middle::Cover, Some(panel("Sound", sound.as_slice()))),
    ]
    .into_iter()
    .map(|(name, middle, panel)| {
        let now = music::Listening {
            title: "Song 1",
            line: Some("Artist 1 · Album 1"),
            cover: Some("cover"),
            art: ArtLook::Cover,
            layout: Layout::Classic,
            backing: Backing::Blur,
            reflection: true,
            volume: None,
            singer: (name == "music-karaoke").then_some(music::Singer::On),
            offset: None,
            rtl: false,
            turn: 0.1,
            full: None,
            out: 1.0,
            behind: music::Behind::Cover,
            middle,
            loading: false,
            paused: false,
            position: 74.0,
            duration: Some(215.0),
            ticks: &ticks,
            chapter: None,
            spoken: false,
            shuffle: Some(false),
            repeat: Some("off"),
            steps: Some(Steps { previous: true, next: true }),
            chips: &chips,
            note: None,
            bare: false,
            panel,
        };
        let scene =
            screens::own(&viewport.comfort, theme, text, |theme, text| music::scene(viewport, theme, text, &now, None));
        (name.to_owned(), scene)
    })
    .collect()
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
        typed: "",
        finger: viewport.insets != Insets::default(),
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
                layout: Layout::Classic,
                backing: Backing::Blur,
                reflection: true,
                volume: None,
                singer: Some(music::Singer::Guide),
                offset: None,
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
                bare: false,
                panel: Some(music::Panel { title: "Mix", inner: false, act: None, items: &items, scrolled: None, first: Some(3) }),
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
    let space = witty_page::Space { size: viewport.size, insets: screens::page_insets(viewport), ..witty_page::Space::default() };
    let mut menu = witty_page::parse_menu(&witty_mock_server::menu(form, "lumen").expect("a menu")).expect("a menu");
    let entry = serde_json::json!({"id": "bell", "label": "Notifications", "icon": "notifications", "kind": "native",
        "route": "/notifications", "placement": "end", "screen": "notifications"});
    menu.items.extend(serde_json::from_value(entry).ok());
    let mut document =
        witty_page::parse(&witty_mock_server::page("home", form, "").expect("a page")).expect("a page");
    if viewport.tv {
        crate::app::television::margins(&mut document, viewport);
    }
    let name = witty_screens::ServerName::plain("Den");
    let mut chrome = witty_page::Chrome::new(menu, name, &space, names, text);
    let around = chrome.as_ref().map_or(space, |chrome| chrome.page_space(&document));
    let mut page = witty_page::Page::new(document.clone(), around.clone(), names, text);
    let mut scene = page.scene(&around, None, text);
    if let Some(chrome) = &mut chrome {
        document.page.route = "/".into();
        chrome.show(&document, false);
        chrome.set_logo(Some(crate::artwork::MARK.to_owned()));
        chrome.paint(&mut scene, None, text);
        if let Some(stop) = chrome.stop_for("/notifications") {
            screens::notices::count(&mut scene, theme, stop, 3);
        }
    }
    // A phone's notices are the system's.
    if viewport.tv || viewport.size.0 >= 600.0 {
        let card = screens::notices::Card { title: "5 new episodes", body: "Harbor Lights, The Evening Garden", buttons: &["Open", "Later"] };
        screens::notices::card(&mut scene, viewport, theme, text, &card, 0.0);
    }
    scene
}

/// A page of the server as a television draws it.
/// WittyPlay's screens on a television, with made-up games: Home, "games", "consoles" or a console by its id.
fn game_world(viewport: &Viewport, theme: &Theme, view: &str) -> Scene {
    use crate::gameworld::{self, Top, View, World};
    let game = |id: u32, title: &str, console: &str| serde_json::json!({ "id": id, "title": title, "console": console });
    let home = serde_json::json!({
        "continue": [
            { "item": game(1, "Harbor Run", "gba"), "lastPlayed": 9, "save": {} },
            { "item": game(2, "Attic Blocks", "nes"), "lastPlayed": 8 },
            { "item": game(3, "Lantern Maze", "gb"), "lastPlayed": 7 },
        ],
        "recent": [game(4, "Quiet Trains", "md"), game(5, "Paper Planes", "snes"), game(6, "A Very Long Name of a Second Adventure", "n64")],
        "favourites": [],
    });
    let console = |id: &str, short: &str, ready: bool| serde_json::json!({ "id": id, "short": short, "name": short, "ready": ready, "totalGames": 3 });
    let consoles = serde_json::json!([console("gba", "GBA", true), console("nes", "NES", true), console("gb", "GB", true), console("n64", "N64", false)]);
    let machine = |id: &str, name: &str, games: u32, launched: u32, lacks: &str| {
        serde_json::json!({
            "id": id, "short": id.to_uppercase(), "name": name, "totalGames": games, "launched": launched,
            "ready": lacks.is_empty(), "reason": lacks, "biosMissing": if id == "ps1" { "made-up-bios.bin" } else { "" },
            "cores": [{ "id": "made_up", "name": "Lantern", "license": "GPL-3.0" }],
        })
    };
    let machines = serde_json::json!([
        machine("gb", "Pocket", 6, 1989, ""), machine("nes", "Eight Bit", 12, 1983, ""), machine("gba", "Handheld", 3, 2001, ""),
        machine("n64", "Sixty-four", 3, 1996, "core"), machine("ps1", "Disc Box", 2, 1994, ""),
        machine("dc", "Spiral", 0, 1998, "gpu"), machine("ps2", "Disc Box Two", 0, 2000, "emulator"),
    ]);
    let mut world = World {
        home: Some(gameworld::read(&home, &consoles)),
        machines: Some(gameworld::consoles::read(&machines)),
        ..World::default()
    };
    match view {
        "" | "game" => {}
        "games" => world.go(View::Games),
        "consoles" => world.go(View::Consoles),
        id => world.go(View::Console(id.into())),
    }
    let names = ["Harbor Run", "Attic Blocks", "Lantern Maze", "Quiet Trains", "Paper Planes", "A Very Long Name of a Second Adventure"];
    let list: Vec<_> = (0..24u32).map(|at| game(at + 1, names[at as usize % 6], ["gb", "nes", "gba", "n64"][at as usize % 4])).collect();
    if let Some(list_of) = world.list()
        && let Some(query) = list_of.start()
    {
        list_of.take(&query, Ok(gameworld::games::read(&serde_json::json!({ "items": list, "total": 24 }))));
    }
    if view == "game" {
        let item = serde_json::json!({ "id": 1, "title": "Harbor Run", "console": "gba", "year": 2019,
            "overview": "A small boat, a long harbor and the tide coming in. Made up for these pictures." });
        let saves = serde_json::json!([{ "slot": 0, "updatedAt": 9 }, { "slot": 1, "updatedAt": 5, "name": "Before the lighthouse" }]);
        let metadata = serde_json::json!({ "players": 2 });
        let none = serde_json::Value::Null;
        let mut page = gameworld::game::Page::of("1");
        page.detail = gameworld::game::read(&item, &none, &saves, &metadata, &none, Some("Game Boy Advance"));
        world.open = Some(Box::new(page));
    }
    let top = Top { person: "Robin", server: "Harbor House", clock: "04:58", admin: true };
    gameworld::scene(&mut world, viewport, theme, &top, &|_, _| None)
}

fn tv_page(
    viewport: &Viewport,
    names: &witty_screens::scene::Theme,
    text: &mut Text,
    mut document: witty_screens::Document,
) -> Scene {
    let space = witty_page::Space { size: viewport.size, insets: screens::page_insets(viewport), ..witty_page::Space::default() };
    let menu = witty_page::parse_menu(&witty_mock_server::menu("tv", "lumen").expect("a menu")).expect("a menu");
    // The made-up server's pages say nothing of the menu round them until a look is chosen.
    if let Some(layout) = &mut document.layout {
        layout.shell.clone_from(&menu.shell);
    }
    let route = document.page.route.clone();
    crate::app::television::only_shown(&mut document, &route);
    crate::app::television::margins(&mut document, viewport);
    let name = witty_screens::ServerName::plain("Den");
    let mut chrome = witty_page::Chrome::new(menu, name, &space, names, text);
    let around = chrome.as_ref().map_or(space, |chrome| chrome.page_space(&document));
    let mut page = witty_page::Page::new(document.clone(), around.clone(), names, text);
    let mut scene = page.scene(&around, None, text);
    if let Some(chrome) = &mut chrome {
        chrome.show(&document, false);
        chrome.set_logo(Some(crate::artwork::MARK.to_owned()));
        chrome.paint(&mut scene, None, text);
    }
    scene
}

/// The full guide on a television: the made-up channels as a page of the server's.
fn guide_page(viewport: &Viewport, names: &witty_screens::scene::Theme, text: &mut Text) -> Scene {
    use serde_json::{Value, json};
    let now = crate::livetv::seconds() as i64;
    let start = now - now.rem_euclid(1800);
    let mut order = 0;
    let rows: Vec<Value> = channels(now)
        .iter()
        .cycle()
        .take(21)
        .enumerate()
        .map(|(row, channel)| {
            let slots: Vec<Value> = channel
                .programmes
                .iter()
                .map(|one| {
                    order += 1;
                    let id = format!("s{row}-{}", one.start);
                    json!({"type": "TimeSlot", "id": id, "focus": {"order": order},
                        "props": {"title": one.title, "subtitle": one.sub, "description": one.desc, "rating": one.rating,
                            "start": one.start, "end": one.end},
                        "action": {"type": "navigate", "to": "/m/madeuptv/programme/1"}})
                })
                .collect();
            let props = json!({"title": channel.name, "number": channel.number});
            json!({"type": "TimeRow", "id": format!("c{row}"), "props": props, "children": slots})
        })
        .collect();
    let mut page: Value = serde_json::from_slice(&witty_mock_server::page("home", "tv", "").expect("a page")).expect("JSON");
    page["root"]["children"] = json!([{"type": "TimeGrid", "id": "guide",
        "props": {"title": "Guide", "look": {"name": "modern"}, "start": start, "end": start + 7200, "now": now}, "children": rows}]);
    let space = witty_page::Space { size: viewport.size, insets: screens::page_insets(viewport), ..witty_page::Space::default() };
    let menu = witty_page::parse_menu(&witty_mock_server::menu("tv", "lumen").expect("a menu")).expect("a menu");
    let document = witty_page::parse(&serde_json::to_vec(&page).expect("JSON")).expect("a page");
    let mut chrome = witty_page::Chrome::new(menu, witty_screens::ServerName::plain("Den"), &space, names, text);
    let around = chrome.as_ref().map_or(space, |chrome| chrome.page_space(&document));
    let mut shown = witty_page::Page::new(document.clone(), around.clone(), names, text);
    let mut scene = shown.scene(&around, None, text);
    if let Some(chrome) = &mut chrome {
        chrome.show(&document, false);
        chrome.set_logo(Some(crate::artwork::MARK.to_owned()));
        chrome.paint(&mut scene, None, text);
    }
    scene
}

/// A page of the made-up server, as it answers a television.
fn tv_document(kind: &str, item: &str) -> witty_screens::Document {
    witty_page::parse(&movies(witty_mock_server::page(kind, "tv", item).expect("a page").as_ref())).expect("a page")
}

/// A page the page maker is tested with, as a server would send it.
fn tv_case(id: &str) -> witty_screens::Document {
    let case = witty_screens_assets::case(id).expect("a case");
    let case: witty_screens::canned::Case = serde_json::from_str(case).expect("a case that reads");
    let page = case.input.run().expect("a page").document.expect("a page");
    witty_page::parse(&movies(&serde_json::to_vec(&page).expect("json"))).expect("a page")
}

/// Now playing: once for each look of the cover, in each layout, with the words, in karaoke, and with the panels.
fn listening(viewport: &Viewport, theme: &Theme, text: &mut Text, rtl: bool) -> Vec<(String, Scene)> {
    use music::{Item, Kind, Middle, Panel, Tile};
    let chip = |name, words: &str, on| music::Chip { name, words: words.into(), spoken: None, on };
    let big = !viewport.tv && viewport.size.0.min(viewport.size.1) >= 600.0;
    let chips = |lyrics: bool| {
        let mut chips = vec![
            chip(music::FACE_LYRICS, "Lyrics", Some(lyrics)),
            chip(music::FACE_KARAOKE, "Karaoke", Some(false)),
            chip(music::LOOK, "Look", Some(false)),
            chip(music::VISUAL, "Visualizer", Some(false)),
            chip(music::LIKE, "Like", Some(true)),
            chip(music::QUEUE, "Queue", Some(false)),
            chip(music::MORE, "More", Some(false)),
        ];
        if lyrics {
            chips.push(chip(music::READ, "Whole text", Some(false)));
        }
        if big {
            chips.push(chip(screens::HUSH, "Mute", Some(false)));
        }
        chips
    };
    let (plain, reading) = (chips(false), chips(true));
    let ticks = [0.3, 0.6];
    let now = || music::Listening {
        title: "Song 1",
        line: Some("Artist 1"),
        cover: Some("cover"),
        art: ArtLook::Cover,
        layout: Layout::Classic,
        backing: Backing::Blur,
        reflection: true,
        volume: big.then_some(0.7),
        singer: None,
        offset: None,
        rtl,
        turn: 0.1,
        full: big.then_some(false),
        out: 1.0,
        behind: music::Behind::Cover,
        middle: Middle::Cover,
        loading: false,
        paused: false,
        position: 74.0,
        duration: Some(215.0),
        ticks: &ticks,
        chapter: None,
        spoken: false,
        shuffle: Some(false),
        repeat: Some("all"),
        steps: Some(Steps { previous: true, next: true }),
        chips: &plain,
        note: None,
        bare: false,
        panel: None,
    };
    let mut drawn = Vec::new();
    let mut draw = |name: String, now: &music::Listening<'_>| {
        let scene =
            screens::own(&viewport.comfort, theme, text, |theme, text| music::scene(viewport, theme, text, now, None));
        drawn.push((format!("playing-{name}").to_lowercase(), scene));
    };
    for art in ArtLook::ALL {
        draw(format!("{art:?}"), &music::Listening { art, ..now() });
    }
    for layout in Layout::ALL {
        draw(format!("layout-{layout:?}"), &music::Listening { layout, ..now() });
    }
    for backing in Backing::ALL {
        draw(format!("behind-{backing:?}"), &music::Listening { backing, ..now() });
    }
    let sung = [
        "Somebody left the harbor light on", "And every window hums a different name", "We counted all the boats before the dawn",
        "The tide came in and no one was to blame", "Hold on, hold on", "The morning keeps its promise to the bay",
        "And you were only half a song away", "Somebody left the harbor light on", "So I am coming home",
    ];
    let line = |(at, words): (usize, &str)| {
        let at_ms = (at as f64 + 9.0) * 6000.0;
        Line { at_ms, end_ms: Some(at_ms + 5000.0), text: words.to_owned(), words: Vec::new() }
    };
    let lines = sung.into_iter().enumerate().map(line).collect();
    let lyrics = Lyrics { synced: true, lines, ..Lyrics::default() };
    let words = |karaoke, ms| {
        Middle::Words(music::Following { lyrics: &lyrics, ms, karaoke, scrolled: None, read: false })
    };
    let offset = Some("Words on time".to_owned());
    draw("lyrics".into(), &music::Listening { middle: words(false, 74_000.0), chips: &reading, offset, ..now() });
    let note = Some("Quick version: the voice is turned down, not gone.");
    let singer = Some(music::Singer::Off);
    draw("karaoke".into(), &music::Listening { middle: words(true, 74_500.0), singer, note, ..now() });
    let entry = |at: usize| {
        let mut item = Item::new(Kind::Entry { now: at == 0 }, format!("Song {}", at + 1)).detail("Artist 1");
        (item.picture, item.long) = (Some("cover".into()), Some(format!("3:{}", 10 + at)));
        item
    };
    let mut queue = vec![Item::new(Kind::Heading, "Now playing"), entry(0)];
    queue.push(Item::new(Kind::Heading, "Next up").detail("16 to come · 1:00:39"));
    queue.extend((1..17).map(entry));
    let act = Some(("Clear", "Clear what's to come"));
    let panel = Some(Panel { title: "Queue", inner: false, act, items: &queue, scrolled: None, first: None });
    draw("queue".into(), &music::Listening { panel, ..now() });
    let mut looks = Vec::new();
    for (at, words) in ["Every song", "This album", "This song"].into_iter().enumerate() {
        looks.push(Item::new(Kind::Part(Some(at == 0)), words));
    }
    looks.extend(["Surprise me", "Reset to default"].map(|words| Item::new(Kind::Part(None), words)));
    let tile = |tile, on, name: &str| {
        let mut item = Item::new(Kind::Tile(on), name);
        (item.tile, item.picture) = (Some(tile), Some("cover".to_owned()));
        item
    };
    looks.push(Item::new(Kind::Heading, "Cover"));
    looks.extend(ArtLook::ALL.map(|art| tile(Tile::Art(art), art == ArtLook::Cover, art.name())));
    looks.push(Item::new(Kind::Switch(true), "Reflection"));
    looks.push(Item::new(Kind::Heading, "Layout"));
    looks.extend(Layout::ALL.map(|layout| tile(Tile::Layout(layout), layout == Layout::Classic, layout.name())));
    looks.push(Item::new(Kind::Heading, "Background"));
    looks.extend(Backing::ALL.map(|backing| tile(Tile::Backing(backing), backing == Backing::Blur, backing.name())));
    looks.push(tile(Tile::Moving, false, "Visualizer"));
    for (name, scrolled) in [("look", Some(0.0)), ("look-more", Some(5000.0))] {
        let panel = Some(Panel { title: "Look", inner: false, act: None, items: &looks, scrolled, first: None });
        draw(name.into(), &music::Listening { panel, ..now() });
    }
    drawn
}

/// The music bar over the foot of a page.
fn bar_over(viewport: &Viewport, theme: &Theme, rtl: bool) -> Scene {
    let mut scene = Scene::new("Page", viewport.size, theme);
    let bar = screens::Bar {
        kind: screens::BarKind::Now {
            paused: false,
            steps: Some(Steps { previous: true, next: true }),
            collapsed: false,
        },
        title: "Song 1",
        subtitle: Some("Artist 1"),
        picture: Some("cover"),
        volume: true,
        rtl,
        done: Some(0.35),
        extras: Some(screens::BarExtras {
            song: true,
            lyrics: true,
            shuffle: true,
            repeat: "all",
            liked: Some(true),
            time: "1:12 / 3:25".to_owned(),
        }),
    };
    screens::bar(&mut scene, viewport, theme, &bar, 0.0);
    scene
}

/// Whether the keys' strip stands at the foot of a screen of a television, which then ends above it.
fn has_strip(name: &str) -> bool {
    !["player", "page-", "world-", "live-", "playing", "music", "disc-", "video", "dim", "tvlook", "bell"].iter().any(|start| name.starts_with(start))
}

/// The screens as the app leaves them on a television with a remote in hand: above the keys' strip, larger, and with
/// what has focus lifted.
fn television(
    viewport: &Viewport,
    theme: &Theme,
    names: &witty_screens::scene::Theme,
    text: &mut Text,
) -> Vec<(String, Scene)> {
    use crate::screens::television as far;
    let hand = witty_shell::Hand::Remote;
    let mut roomy = *viewport;
    roomy.insets.bottom = roomy.insets.bottom.max(far::legend_room(viewport, hand));
    let with = all(&roomy, theme, names, text);
    let without = all(viewport, theme, names, text);
    let mut out = Vec::new();
    for ((name, with), (_, without)) in with.into_iter().zip(without) {
        let strip = has_strip(&name);
        let mut scene = if strip { reaching::fits(&roomy, None, with) } else { without };
        scene.far = true;
        far::at_a_distance(&mut scene, theme);
        scene.lift = if name.starts_with("page-") || name.starts_with("world-") { 1.06 } else { crate::app::television::OWN_LIFT };
        if strip {
            far::legend(&mut scene, viewport, theme, text, hand, false);
        }
        crate::app::readable(&mut scene, viewport, text);
        out.push((name, scene));
    }
    out
}

/// What is wrong with a television's screen for someone holding a remote: a control no arrow leads to, and one that
/// stands in the edge a television may cut off.
fn faults(scene: &Scene) -> Vec<String> {
    use witty_scene::{Direction, NodeId, step};
    let mut faults = Vec::new();
    let named = |id: NodeId| {
        let node = scene.node(id).expect("a node");
        let label = node.access.as_ref().map_or("", |access| access.label.as_str());
        format!("{label:?} at {:.0},{:.0} {:.0}x{:.0}", node.rect.x, node.rect.y, node.rect.w, node.rect.h)
    };
    let mut seen: Vec<NodeId> = step(scene, None, Direction::Down).into_iter().collect();
    let mut at = 0;
    while at < seen.len() {
        let mut shown = scene.clone();
        shown.reveal(seen[at]);
        for way in [Direction::Up, Direction::Down, Direction::Left, Direction::Right] {
            if let Some(next) = step(&shown, Some(seen[at]), way).filter(|next| !seen.contains(next)) {
                seen.push(next);
            }
        }
        at += 1;
    }
    for node in scene.nodes.iter().filter(|node| node.focus.is_some()) {
        if !seen.contains(&node.id) {
            faults.push(format!("no arrow leads to {}", named(node.id)));
        }
        let mut shown = scene.clone();
        shown.reveal(node.id);
        let (place, _) = shown.on_screen(node);
        // A bar may be easier to hit than it looks: what is hit reaches a little past what is seen.
        let (side, end) = (TV_EDGES.left - 14.0, TV_EDGES.top - 14.0);
        let whole = place.w >= scene.size.0 * 0.95;
        if !whole && (place.x < side || place.right() > scene.size.0 - side || place.y < end || place.bottom() > scene.size.1 - end) {
            faults.push(format!("in the edge that may be cut off: {}", named(node.id)));
        }
    }
    faults
}

#[test]
fn the_apps_own_screens_draw_in_every_theme_at_every_size() {
    let folder = std::env::var_os("WITTY_SNAPSHOTS").map(std::path::PathBuf::from);
    let (chosen, sizes, some) = (listed("WITTY_THEMES"), listed("WITTY_SIZES"), listed("WITTY_SCREENS"));
    let mut text = Text::default();
    let mut pictures = pictures();
    for id in themes::built_in_ids().filter(|id| wanted(chosen.as_ref(), id)) {
        let names = witty_screens::scene::Theme::named(id).expect("a built-in theme");
        let theme = witty_page::app_theme(&names);
        for (size, window, scale, tv) in SIZES.iter().filter(|size| wanted(sizes.as_ref(), size.0)) {
            let headset = size.starts_with("headset");
            let vision = *size == "vision";
            if sizes.is_none() && (headset || vision || size.ends_with("-small") || size.ends_with("-side")) {
                continue;
            }
            crate::host::HEADSET.store(headset, std::sync::atomic::Ordering::Relaxed);
            let viewport = Viewport {
                size: *window,
                scale: *scale,
                insets: if *tv { TV_EDGES } else { kept(size) },
                tv: *tv,
                comfort: Comfort { min_target: if vision { 60.0 } else if headset { 44.0 } else { 0.0 }, ..Comfort::default() },
            };
            screens::drawn_for(&viewport);
            crate::keys_page::small(*tv);
            let shown = if *tv { television(&viewport, &theme, &names, &mut text) } else { all(&viewport, &theme, &names, &mut text) };
            for (name, mut scene) in shown {
                assert!(!scene.nodes.is_empty(), "{id} {size} {name} is empty");
                if *tv {
                    let faults = faults(&scene);
                    assert!(faults.is_empty(), "{id} {name}: {}", faults.join("\n"));
                }
                let drawn = some.as_ref().is_none_or(|some| some.iter().any(|start| name.starts_with(start.as_str())));
                if vision {
                    crate::app::readable(&mut scene, &viewport, &mut text);
                }
                if let Some(folder) = folder.as_ref().filter(|_| drawn) {
                    if name.starts_with("page-") || name == "bell" {
                        illustrate(&scene, &mut pictures);
                    }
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

/// Gives each picture of a page something made up to show.
fn illustrate(scene: &Scene, pictures: &mut Pictures) {
    for node in &scene.nodes {
        let Paint::Image { url, .. } = &node.paint else { continue };
        if url == crate::artwork::MARK {
            continue;
        }
        let (wide, high) = if node.rect.h > node.rect.w { (320, 480) } else { (640, 360) };
        let turn = url.bytes().map(u32::from).sum::<u32>();
        pictures.insert(url.clone(), Pictures::from_rgba(wide, high, &view_of(wide, high, turn)).expect("a made-up picture"));
    }
}

/// A made-up picture of a place at dusk, or a plain poster of it: sky, a sun and two ridges.
fn view_of(wide: u32, high: u32, turn: u32) -> Vec<u8> {
    const SKIES: [([u32; 3], [u32; 3]); 4] =
        [([28, 36, 82], [222, 132, 96]), ([16, 58, 74], [142, 198, 180]), ([52, 26, 74], [214, 120, 150]), ([30, 44, 60], [200, 178, 120])];
    let (top, low) = SKIES[turn as usize % SKIES.len()];
    let (w, h) = (wide as f32, high as f32);
    let sun = (w * (0.62 + 0.08 * (turn % 3) as f32), h * 0.5, h.min(w) * 0.13);
    let mut rgba = Vec::new();
    for y in 0..high {
        for x in 0..wide {
            let (fx, fy) = (x as f32 / w, y as f32 / h);
            let mix = (fy * 256.0) as u32;
            let mut ink: [u32; 3] = std::array::from_fn(|at| (top[at] * (256 - mix) + low[at] * mix) / 256);
            if (x as f32 - sun.0).hypot(y as f32 - sun.1) < sun.2 {
                ink = [248, 226, 176];
            }
            let far = 0.68 + 0.07 * (fx * 7.0 + turn as f32).sin();
            let near = 0.82 + 0.08 * (fx * 4.0 + 2.0 + turn as f32).sin();
            if fy > far {
                ink = std::array::from_fn(|at| top[at] * 3 / 4 + low[at] / 8);
            }
            if fy > near {
                ink = std::array::from_fn(|at| top[at] / 3);
            }
            rgba.extend([ink[0].min(255) as u8, ink[1].min(255) as u8, ink[2].min(255) as u8, 255]);
        }
    }
    rgba
}

/// The made-up server's page or menu, with its titles called movies.
fn movies(json: &[u8]) -> Vec<u8> {
    let words = String::from_utf8_lossy(json).replace("Film", "Movie").replace("film ", "movie ");
    words.replace("\"Movie 1\"", "\"The Paper Lighthouse\"").into_bytes()
}

/// Home, a movie's page, playing, Live TV and the settings, as a computer shows them in the house theme: the pictures
/// that are put side by side with the web's. Only where `WITTY_PAGES` names a folder.
#[test]
fn the_pages_put_beside_the_webs() {
    let Some(folder) = std::env::var_os("WITTY_PAGES").map(std::path::PathBuf::from) else { return };
    let names = witty_screens::scene::Theme::sample();
    let theme = witty_page::app_theme(&names);
    let viewport = Viewport { size: (1440.0, 900.0), scale: 1.0, insets: Insets::default(), tv: false, comfort: Comfort::default() };
    let mut text = Text::default();
    let mut pictures = Pictures::default();
    let add = |pictures: &mut Pictures, name: &str, wide: u32, high: u32, turn: u32| {
        pictures.insert(name, Pictures::from_rgba(wide, high, &view_of(wide, high, turn)).expect("a made-up picture"));
    };
    add(&mut pictures, "frame", 1440, 900, 0);
    add(&mut pictures, "cover", 512, 512, 2);
    pictures.insert(crate::artwork::MARK.to_owned(), crate::artwork::server_mark().expect("the server's logo"));
    let space = witty_page::Space { size: viewport.size, ..witty_page::Space::default() };
    let menu = movies(&witty_mock_server::menu("desktop", "lumen").expect("a menu"));
    let menu = witty_page::parse_menu(&menu).expect("a menu");
    let shell = menu.shell.clone();
    let name = witty_screens::ServerName::plain("Den");
    let mut chrome = witty_page::Chrome::new(menu, name, &space, &names, &mut text).expect("a frame");

    let page = |screen: &str, about: &str| {
        let json = movies(&witty_mock_server::page(screen, "desktop", about).expect("a page"));
        let mut document = witty_page::parse(&json).expect("a page");
        // The made-up pages say nothing of the frame they stand in: the menu's own is theirs, as a server has it.
        if let Some(layout) = &mut document.layout {
            layout.shell.clone_from(&shell);
        }
        document
    };
    for (file, document) in [("home", page("home", "")), ("movie", page("detail", "101"))] {
        let around = chrome.page_space(&document);
        let mut shown = witty_page::Page::new(document.clone(), around.clone(), &names, &mut text);
        let mut scene = shown.scene(&around, None, &mut text);
        chrome.show(&document, false);
        chrome.set_logo(Some(crate::artwork::MARK.to_owned()));
        chrome.paint(&mut scene, None, &mut text);
        let urls: Vec<(String, bool)> = scene
            .nodes
            .iter()
            .filter_map(|node| match &node.paint {
                Paint::Image { url, .. } => Some((url.clone(), node.rect.h > node.rect.w)),
                _ => None,
            })
            .collect();
        for (url, tall) in urls {
            let turn = url.bytes().map(u32::from).sum::<u32>();
            let (wide, high) = if tall { (320, 480) } else { (640, 360) };
            add(&mut pictures, &url, wide, high, turn);
        }
        write(&folder, file, &mut scene, 1.0, &mut text, &pictures);
    }

    let mut playing = film(None, None);
    (playing.title, playing.subtitle) = ("The Paper Lighthouse", Some("1993"));
    let mut scene = player_one(&viewport, &theme, &mut text, &playing);
    write(&folder, "playing", &mut scene, 1.0, &mut text, &pictures);

    let live = watching_live(&viewport, &theme, &names, &mut text);
    let (_, mut scene) = live.into_iter().find(|(name, _)| name == "live-controls").expect("live TV");
    write(&folder, "livetv", &mut scene, 1.0, &mut text, &pictures);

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
        version: "1.0",
        look: "",
        form: witty_client_api::types::FormFactor::Desktop,
        arranged: None,
        shows: Default::default(),
        canvas: true,
        fingerprint: None,
        reach: Reach::AtHome,
        unread: 0,
    };
    let mine = crate::people::mine::Mine::read(
        br#"{"features":{"sharing":true,"watchParties":true,"remoteControl":true,"away":true,"editLayout":true,"activity":true,"games":true}}"#,
    )
    .expect("what may be done");
    let home = crate::settings_home::Home {
        account: Some(&account),
        admin: true,
        looks_after: true,
        features: &Default::default(),
        modules: &[],
        mine: &mine,
        find: "",
        leaving: false,
    };
    let items = crate::settings_home::items(&home, &cx);
    let show = Show {
        title: "Settings",
        items: &items,
        note: None,
        busy: false,
        scrolled: None,
        fresh: true,
        names: &names,
        over: "",
        leaving: "",
    };
    let mut around = page("home", "");
    around.page.route = "/settings".into();
    let room = chrome.page_space(&around);
    let room = Viewport { size: room.size, insets: room.insets, ..viewport };
    let mut scene =
        screens::own(&viewport.comfort, &theme, &mut text, |theme, text| settings_screens::page(&room, theme, text, &show));
    chrome.show(&around, false);
    chrome.paint(&mut scene, None, &mut text);
    write(&folder, "settings", &mut scene, 1.0, &mut text, &pictures);
}
