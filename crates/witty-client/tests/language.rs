//! The language on a new install: asked first, changed at once, found again by the globe, and not asked twice.

use witty_client::Client;
use witty_paint::Text;
use witty_scene::{Action, Insets, NodeId, Role, Scene};
use witty_shell::{App, Ask, Event, Viewport, Waker};

const PHONE: Viewport = Viewport {
    size: (393.0, 852.0),
    scale: 1.0,
    insets: Insets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
    tv: false,
    comfort: witty_shell::Comfort::USUAL,
};

fn said(scene: &Scene, key: &str) -> String {
    let node = scene.node(NodeId::of(key)).unwrap_or_else(|| panic!("no {key} on {}", scene.title));
    node.access.as_ref().map(|access| access.label.clone()).unwrap_or_default()
}

fn press(app: &mut Client, scene: &Scene, key: &str, view: &Viewport, text: &mut Text) -> Scene {
    let action = scene.node(NodeId::of(key)).and_then(|node| node.action.clone());
    app.act(action.unwrap_or_else(|| panic!("no {key} to press on {}", scene.title)), &mut Ask::default());
    app.scene(view, Some(scene), text)
}

#[test]
fn a_new_install_asks_first_and_the_globe_leads_back() {
    let folder = std::env::temp_dir().join(format!("witty-language-journey-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let start = || {
        let mut app = Client::new(&Waker::new(|| {}), Err("no player".into()), Some(folder.clone()));
        app.find_servers_at(([127, 0, 0, 1], 9).into(), witty_client::FindRules { quiet: true, ..Default::default() });
        app
    };
    let (mut app, mut text) = (start(), Text::default());

    let first = app.scene(&PHONE, None, &mut text);
    assert_eq!(first.title, "Language");
    assert_eq!(first.default_focus, Some(NodeId::of("language/continue")));
    assert!(first.node(NodeId::of("language/globe")).is_none(), "the screen is the choice itself");

    let german = press(&mut app, &first, "language/pick/de", &PHONE, &mut text);
    assert_eq!(said(&german, "language/continue"), "Weiter");
    assert_eq!(said(&german, "language/title"), "Wähle deine Sprache");

    let servers = press(&mut app, &german, "language/continue", &PHONE, &mut text);
    assert_eq!(servers.title, "Servers");
    assert_eq!(said(&servers, "language/globe"), "Deutsch");

    // By the globe, to another, and back to the same page. Arabic puts the globe on the left.
    let again = press(&mut app, &servers, "language/globe", &PHONE, &mut text);
    assert_eq!(again.title, "Language");
    let arabic = press(&mut app, &again, "language/pick/ar", &PHONE, &mut text);
    assert_eq!(said(&arabic, "language/continue"), "متابعة");
    assert!(app.event(Event::Back, &mut Ask::default()));
    let back = app.scene(&PHONE, Some(&arabic), &mut text);
    assert_eq!(back.title, "Servers");
    let globe = back.node(NodeId::of("language/globe")).unwrap();
    assert!(globe.rect.x < PHONE.size.0 / 4.0);
    assert_eq!(globe.action, Some(Action::App("language/globe")));

    // The search finds a language by its English name.
    let choosing = press(&mut app, &back, "language/globe", &PHONE, &mut text);
    assert!(app.event(Event::Type(NodeId::of("language/search"), "japan".into()), &mut Ask::default()));
    let found = app.scene(&PHONE, Some(&choosing), &mut text);
    let picks: Vec<_> = found
        .nodes
        .iter()
        .filter_map(|node| node.access.as_ref().filter(|access| access.role == Role::Radio))
        .map(|access| access.label.as_str())
        .collect();
    assert_eq!(picks, ["日本語"]);

    // Nothing is asked twice.
    drop(app);
    let mut app = start();
    let next = app.scene(&PHONE, None, &mut text);
    assert_eq!(next.title, "Servers");
    let _ = std::fs::remove_dir_all(&folder);
}
