//! The app's own settings, from the menu to the server and back: your password, two-step sign-in, the server's name and
//! badge, its network, and what this device keeps for itself. They run against the made-up server.

use super::*;
use witty_scene::Checked;

/// Opens the settings from the menu, as a person does.
pub(super) fn open_settings(sam: &mut Person) {
    sam.press("Settings");
    sam.until("the settings", |scene| words(scene).contains(&"Account"));
}

/// Opens a page of the settings by its row, and waits for something on it.
fn open_page(sam: &mut Person, row: &str, title: &str) {
    sam.press(row);
    until_said(sam, title);
}

/// Types into the line whose name starts so, and looks again, as a person would after a key.
fn write(sam: &mut Person, label: &str, words_typed: &str) {
    let id = sam
        .scene
        .nodes
        .iter()
        .find(|node| {
            node.access.as_ref().is_some_and(|access| access.role == Role::TextField && access.label.starts_with(label))
        })
        .unwrap_or_else(|| panic!("no {label} among {:?}", words(&sam.scene)))
        .id;
    assert!(sam.app.event(Event::Type(id, words_typed.into()), &mut Ask::default()));
    sam.look();
}

/// Takes everything out of a line, a letter at a time, as a keyboard does.
fn clear(sam: &mut Person, label: &str) {
    let id = sam
        .scene
        .nodes
        .iter()
        .find(|node| {
            node.access.as_ref().is_some_and(|access| access.role == Role::TextField && access.label.starts_with(label))
        })
        .unwrap_or_else(|| panic!("no {label} among {:?}", words(&sam.scene)))
        .id;
    for _ in 0..60 {
        sam.app.event(Event::Erase(id), &mut Ask::default());
    }
    sam.look();
}

fn said(sam: &Person, words_of: &str) -> bool {
    words(&sam.scene).iter().any(|said| said.contains(words_of))
}

/// Waits for words to be on the screen.
fn until_said(sam: &mut Person, what: &str) {
    // What was asked of the server has come back, so a button that was held is a button again.
    sam.until(what, |scene| words(scene).iter().any(|said| said.contains(what)) && !words(scene).contains(&"Working…"));
}

fn signed_in_framed() -> Person {
    let mut sam = Person::framed(DESKTOP, "lumen");
    open_settings(&mut sam);
    sam
}

#[test]
fn the_settings_open_from_the_menu_and_back_leaves_them() {
    mock_only!();
    let mut sam = signed_in_framed();
    for row in ["Password", "Two-step sign-in", "This device", "Playing on this device", "Name and logo", "Network"] {
        assert!(
            words(&sam.scene).iter().any(|said| said.starts_with(row)),
            "{row} is missing: {:?}",
            words(&sam.scene)
        );
    }
    open_page(&mut sam, "Password", "Current password");
    sam.back();
    assert!(said(&sam, "Account"));
    // On a computer the top menu stays and nothing at the foot closes the page: Back does.
    sam.back();
    sam.until("Home", home);
}

#[test]
fn an_adult_is_not_offered_the_servers_own_pages() {
    mock_only!();
    let mut kim = Person::new();
    kim.signs_in_as(ADULT);
    kim.until("Home", home);
    kim.app.act(Action::Navigate("native:settings".into()), &mut Ask::default());
    until_said(&mut kim, "Account");
    assert!(!said(&kim, "Name and logo"));
    assert!(!said(&kim, "Network"));
    assert!(said(&kim, "This device"));
}

#[test]
fn a_password_is_changed_and_a_wrong_one_is_told() {
    mock_only!();
    let mut sam = signed_in_framed();
    open_page(&mut sam, "Password", "Current password");
    write(&mut sam, "Current password", "not-the-password");
    write(&mut sam, "New password", "another-made-up-one");
    write(&mut sam, "Repeat the new password", "another-made-up-two");
    sam.press("Change password");
    assert!(said(&sam, "two new passwords are different"));
    assert_eq!(sam.asked("PUT /api/v2/me/password"), 0);
    write(&mut sam, "New password", "short");
    clear(&mut sam, "Repeat the new password");
    clear(&mut sam, "New password");
    write(&mut sam, "New password", "short");
    sam.press("Change password");
    assert!(said(&sam, "at least 8"));
    assert_eq!(sam.asked("PUT /api/v2/me/password"), 0);
    // Fill it in again, rightly except for the current password.
    sam.back();
    open_page(&mut sam, "Password", "Current password");
    write(&mut sam, "Current password", "not-the-password");
    write(&mut sam, "New password", "another-made-up-one");
    write(&mut sam, "Repeat the new password", "another-made-up-one");
    sam.press("Change password");
    until_said(&mut sam, "isn't your password");
    sam.back();
    open_page(&mut sam, "Password", "Current password");
    write(&mut sam, "Current password", PASSWORD);
    write(&mut sam, "New password", "another-made-up-one");
    write(&mut sam, "Repeat the new password", "another-made-up-one");
    sam.press("Change password");
    until_said(&mut sam, "Your password is changed");
    // The password is a secret: what was typed is never spoken.
    assert!(!words(&sam.scene).iter().any(|said| said.contains("another-made-up-one")));
}

#[test]
fn two_step_sign_in_is_turned_on_with_the_password_again_and_off_again() {
    mock_only!();
    let mut sam = signed_in_framed();
    open_page(&mut sam, "Two-step sign-in", "Signing in will ask");
    sam.press("Turn on");
    // The server wants the password again, and what was asked is done after it has it.
    sam.until("the password asked for", |scene| words(scene).contains(&"Your password again"));
    write(&mut sam, "Your password", "wrong-made-up");
    sam.press("Confirm");
    until_said(&mut sam, "isn't your password");
    clear(&mut sam, "Your password");
    write(&mut sam, "Your password", PASSWORD);
    sam.press("Confirm");
    until_said(&mut sam, "Scan this");
    // The secret is a code to scan, and written for typing.
    assert!(sam.scene.nodes.iter().any(|node| matches!(node.paint, Paint::Code { .. })));
    assert!(said(&sam, "JBSW Y3DP EHPK 3PXP"));
    write(&mut sam, "The six digits", "000000");
    sam.press("Turn on");
    until_said(&mut sam, "That code isn't right");
    clear(&mut sam, "The six digits");
    write(&mut sam, "The six digits", CODE);
    sam.press("Turn on");
    until_said(&mut sam, "made-up-code-1");
    assert!(said(&sam, "won't be shown again"));
    sam.press("I've saved them");
    until_said(&mut sam, "Two-step sign-in is on");
    // It's on for the account, which the server now says.
    sam.press("Turn off");
    until_said(&mut sam, "Signing in will ask");
    assert!(sam.saw("DELETE /api/v2/me/two-factor"));
}

#[test]
fn the_server_name_is_edited_with_a_preview_that_is_what_every_frame_draws() {
    mock_only!();
    let mut sam = signed_in_framed();
    open_page(&mut sam, "Name and logo", "Preview");
    clear(&mut sam, "Name");
    write(&mut sam, "Name", "Moon");
    sam.press("Rainbow");
    sam.look();
    // The preview's letters with their colours, in the order they are drawn.
    let runs: std::collections::HashSet<NodeId> =
        (0..80).flat_map(|at| (0..80).map(move |run| NodeId::of(&format!("pref/item/{at}/run/{run}")))).collect();
    let chars = |node: &witty_scene::Node| match &node.paint {
        Paint::Text { text, style, .. } => text.chars().map(|letter| (letter, style.color)).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let preview: Vec<(char, Rgba)> = sam
        .scene
        .nodes
        .iter()
        .filter(|node| runs.contains(&node.id))
        .flat_map(chars)
        .filter(|(letter, _)| !letter.is_whitespace())
        .collect();
    assert_eq!(preview.iter().map(|(letter, _)| *letter).collect::<String>(), "Moon");
    assert!(preview.windows(2).any(|pair| pair[0].1 != pair[1].1), "a rainbow has more than one colour");
    // A badge that is a picture, and one this device can't draw.
    sam.server().logo(Some((b"no picture".to_vec(), "none")));
    sam.press("Save");
    until_said(&mut sam, "Saved");
    assert!(sam.saw("PATCH /api/v2/settings"));
    sam.back();
    sam.back();
    // The frame draws the name it was told of: the same letters in the same colours.
    let found = |scene: &Scene| -> Option<Vec<(char, Rgba)>> {
        let all: Vec<(char, Rgba)> =
            scene.nodes.iter().flat_map(chars).filter(|(letter, _)| !letter.is_whitespace()).collect();
        all.windows(3)
            .find(|window| window.iter().map(|(letter, _)| *letter).collect::<String>() == "Moo")
            .map(<[_]>::to_vec)
    };
    let end = Instant::now() + Duration::from_secs(10);
    while found(&sam.scene).is_none() {
        let texts: Vec<String> = sam
            .scene
            .nodes
            .iter()
            .filter_map(|node| match &node.paint {
                Paint::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(Instant::now() < end, "the frame never drew the new name: {texts:?}");
        let _ = sam.woken.recv_timeout(Duration::from_millis(100));
        sam.app.wake(&mut Ask::default());
        sam.look();
    }
    // The frame cuts a long name short, so only the letters it drew are compared.
    assert_eq!(found(&sam.scene).unwrap(), preview[..3], "the frame draws what the preview showed");
    // The renamed server's badge is the app's own logo, not a letter or an address that nothing answers.
    let badges: Vec<&str> = sam
        .scene
        .nodes
        .iter()
        .filter_map(|node| match &node.paint {
            Paint::Image { url, .. } if url == "/icon.svg" || url == "local:logo:built-in" => Some(url.as_str()),
            _ => None,
        })
        .collect();
    assert!(!badges.is_empty() && badges.iter().all(|url| *url == "local:logo:built-in"), "{badges:?}");
}

#[test]
fn a_badge_of_its_own_is_chosen_and_kept() {
    mock_only!();
    let mut sam = signed_in_framed();
    open_page(&mut sam, "Name and logo", "Preview");
    // The server's saved "letter" kind is the first choice, and nothing more is asked for it.
    assert_eq!(chosen_of(&sam.scene, "WittyMediaServer logo"), Some(Checked::Yes));
    assert!(!said(&sam, "Your own one or two characters"));
    sam.press("Your own picture");
    assert!(said(&sam, "Upload a picture") && !said(&sam, "Remove the picture"));
    sam.press("Letters");
    assert!(said(&sam, "Left empty, the initials are used"));
    write(&mut sam, "Your own one or two characters", "WM");
    sam.press("Save");
    until_said(&mut sam, "Saved");
    sam.server().send("server");
    sam.waits_for("the name asked for again", |sam| sam.asked("GET /api/v2/server") > 1);
}

#[test]
fn the_port_is_changed_with_a_warning_and_the_app_follows_the_server_after_a_restart() {
    mock_only!();
    let mut sam = signed_in_framed();
    open_page(&mut sam, "Network", "Where it is");
    assert!(said(&sam, "answers on port"));
    assert!(said(&sam, "loses the server"), "the warning comes with the change");
    let before = sam.address();
    let port = {
        let url = before.rsplit(':').next().unwrap().parse::<u32>().unwrap();
        url + 1
    };
    write(&mut sam, "New port", &port.to_string());
    sam.press("Use this port");
    // The server doesn't ask for the password to change the port or to restart: it is said at once.
    until_said(&mut sam, "after it starts again");
    assert!(!words(&sam.scene).contains(&"Your password again"));
    sam.press("Restart the server");
    assert!(said(&sam, "Everyone watching is cut off"));
    sam.press("Restart now");
    // The app waits for the server and finds it at the new address.
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        sam.look();
        if words(&sam.scene).iter().any(|said| said.contains("The server is back")) {
            break;
        }
        assert!(Instant::now() < end, "never came back: {:?}", words(&sam.scene));
        let _ = sam.woken.recv_timeout(Duration::from_millis(100));
        sam.app.wake(&mut Ask::default());
    }
    assert!(said(&sam, &format!("port {port}")));
}

#[test]
fn this_device_keeps_where_it_opens_text_size_and_motion_to_itself() {
    mock_only!();
    let mut sam = signed_in_framed();
    open_page(&mut sam, "This device,", "Opens on");
    let before = sam.server().sent().len();
    sam.press("Movies");
    assert!(
        sam.scene.nodes.iter().any(|node| {
            node.access.as_ref().is_some_and(|a| a.label == "Movies" && a.checked == Some(Checked::Yes))
        })
    );
    sam.press("Larger");
    sam.press("Reduce");
    // Nothing is sent to the server.
    assert_eq!(sam.server().sent().len(), before);
    // The sign-in is kept, so the app opens where this device says.
    sam.restart();
    sam.until("Movies, where it opens", |scene| on(scene, "library", "/library/1"));
}

/// What a screen reader is told of the node with this label and role.
fn access<'a>(sam: &'a Person, role: Role, label: &str) -> &'a Access {
    sam.scene
        .nodes
        .iter()
        .filter_map(|node| node.access.as_ref())
        .find(|access| access.role == role && access.label.starts_with(label))
        .unwrap_or_else(|| panic!("no {role:?} {label} among {:?}", words(&sam.scene)))
}

#[test]
fn choices_are_radio_groups_switches_have_a_state_and_letters_are_tick_boxes() {
    mock_only!();
    let mut sam = signed_in_framed();
    open_page(&mut sam, "This device,", "Opens on");
    // The sizes are one group, named by their heading, and exactly one is chosen.
    let group = sam
        .scene
        .nodes
        .iter()
        .find(|node| node.access.as_ref().is_some_and(|a| a.role == Role::RadioGroup && a.label == "Text size"))
        .expect("the sizes are a group");
    let radios: Vec<&Access> = sam
        .scene
        .nodes
        .iter()
        .filter_map(|node| node.access.as_ref())
        .filter(|a| a.role == Role::Radio && a.parent == Some(group.id))
        .collect();
    assert_eq!(radios.len(), 6, "as the system sets it, and five sizes");
    let group_id = group.id;
    assert_eq!(radios.iter().filter(|a| a.checked == Some(Checked::Yes)).count(), 1);
    assert_eq!(access(&sam, Role::Radio, "Automatic").checked, Some(Checked::Yes));
    sam.press("Larger");
    assert_eq!(access(&sam, Role::Radio, "Larger").checked, Some(Checked::Yes));
    // Of the sizes: the page has another "Automatic" in another group.
    let still = sam.scene.nodes.iter().filter_map(|node| node.access.as_ref()).find(|a| {
        a.role == Role::Radio && a.parent == Some(group_id) && a.label.starts_with("Automatic")
    });
    assert_eq!(still.and_then(|a| a.checked), Some(Checked::No));
    sam.back();
    // A switch says whether it is on, and pressing it turns it the other way.
    open_page(&mut sam, "Sign-in and security", "Parents' PIN");
    sam.until("the settings", |scene| {
        scene.nodes.iter().filter_map(|node| node.access.as_ref()).any(|a| a.role == Role::Switch)
    });
    assert_eq!(access(&sam, Role::Switch, "Adults without limits").checked, Some(Checked::Yes));
    sam.press("Adults without limits");
    sam.until("the switch off", |scene| {
        scene.nodes.iter().filter_map(|node| node.access.as_ref()).any(|a| {
            a.role == Role::Switch && a.label.starts_with("Adults without limits") && a.checked == Some(Checked::No)
        })
    });
    assert!(
        sam.server().sent().iter().any(|sent| sent.starts_with("PATCH /api/v2/settings") && sent.contains("false"))
    );
    // Saving says so politely, without interrupting.
    assert!(sam.scene.nodes.iter().filter_map(|node| node.access.as_ref()).any(|a| a.role == Role::Status));
    sam.back();
    // The name's letters are tick boxes.
    open_page(&mut sam, "Name and logo", "Preview");
    assert_eq!(access(&sam, Role::Checkbox, "T, letter 1").checked, Some(Checked::No));
    sam.press("T, letter 1");
    assert_eq!(access(&sam, Role::Checkbox, "T, letter 1").checked, Some(Checked::Yes));
    assert_eq!(access(&sam, Role::Switch, "Bold").checked, Some(Checked::No));
    // A button that can't be used now says so.
    assert!(access(&sam, Role::Button, "Save").disabled);
}

#[test]
fn a_library_is_added_by_looking_through_the_servers_folders() {
    mock_only!();
    let mut sam = signed_in_framed();
    open_page(&mut sam, "Libraries", "Add a library");
    open_page(&mut sam, "Add a library", "What do you want to add?");
    open_page(&mut sam, "Movies", "Where are your movies?");
    until_said(&mut sam, "Media");
    open_page(&mut sam, "Media", "/srv/media");
    until_said(&mut sam, "Recordings");
    sam.press("Choose \u{201c}media\u{201d}");
    sam.press("Continue with 1 folder");
    assert!(said(&sam, "Check and add"));
    // Back goes a step at a time, and keeps what was chosen.
    sam.back();
    assert!(said(&sam, "Where are your movies?"));
    sam.press("Continue with 1 folder");
    sam.press("Add library");
    sam.waits_for("the library asked for", |sam| sam.asked("POST /api/v2/libraries") == 1);
}
