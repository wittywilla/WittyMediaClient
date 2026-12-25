//! Connecting, from the first address to being signed in: what is said while a server is reached and when it can't be
//! used yet, trusting a server and noticing when it isn't the same one, typing or scanning a code, approving another
//! device, and taking servers off the list with a way back. They run against the made-up server.

use super::settings_journeys::open_settings;
use super::*;
use witty_client::{Camera, CameraEvent, CameraSink, Frame};
use witty_mock_server::{Challenge, DEVICE_CODE, DEVICE_PIN, MADE_CODE, REDEEM_CODE};

const PRINT: &str = "AAAA-BBBB-CCCC-DDDD";

fn said(scene: &Scene, part: &str) -> bool {
    words(scene).iter().any(|said| said.contains(part))
}

impl Person {
    /// Types the address and the account's name and password, and presses Sign in.
    fn tries_to_sign_in(&mut self) {
        self.signs_in_as(NAME);
    }

    /// Starts again as a device that never trusted any server.
    fn forgets_trust(&mut self) {
        let _ = std::fs::remove_file(self.folder.join("trusted.json"));
        self.restart();
    }

    /// The made-up server's own folder of what this device keeps for it.
    fn server_folder(&self) -> PathBuf {
        let servers = self.folder.join("servers");
        std::fs::read_dir(servers).unwrap().filter_map(Result::ok).next().expect("a folder for the server").path()
    }

    /// Taps the key of the number pad with this digit: its name, as a screen reader says it, is just the digit.
    fn taps(&mut self, digit: &str) {
        let node = self.scene.nodes.iter().find(|node| {
            node.access.as_ref().is_some_and(|access| access.role == Role::Button && access.label == digit)
        });
        let action = node.and_then(|node| node.action.clone()).unwrap_or_else(|| panic!("no key {digit}"));
        self.app.act(action, &mut Ask::default());
        self.look();
    }

    fn at_the_code(&mut self) {
        let address = self.address();
        self.at_the_form();
        self.type_in("Server address", &address);
        self.press("Enter a code");
        self.until("the code boxes", |scene| words(scene).contains(&"Enter the code"));
    }
}

#[test]
fn reaching_a_server_that_is_updating_says_so_and_goes_on_when_it_is_ready() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().busy(Some((503, "update_pending")));
    sam.tries_to_sign_in();
    sam.until("the update", |scene| said(scene, "was just updated"));
    // Where it got to stays to be seen, in words as well as colour.
    assert!(said(&sam.scene, "Reaching"), "{:?}", words(&sam.scene));
    assert!(said(&sam.scene, ", failed"), "{:?}", words(&sam.scene));
    assert!(sam.app.alarm().is_some(), "it asks again by itself, at a time it chose");
    sam.server().busy(None);
    sam.press("Check now");
    sam.until("Home", home);
}

#[test]
fn a_server_that_is_only_starting_says_so_and_asks_again_by_itself() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().busy(Some((503, "")));
    sam.tries_to_sign_in();
    sam.until("the update", |scene| said(scene, "The server is updating"));
    assert!(said(&sam.scene, "asks again by itself"), "{:?}", words(&sam.scene));
    sam.server().busy(None);
    sam.press("Check now");
    sam.until("Home", home);
}

#[test]
fn a_server_that_has_no_account_yet_says_to_set_it_up_and_shows_a_code_for_it() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().api_says("2.0.0", true);
    sam.tries_to_sign_in();
    sam.until("the setup", |scene| said(scene, "Set this server up first"));
    assert!(sam.scene.nodes.iter().any(|node| matches!(node.paint, Paint::Code { .. })), "a QR code to scan");
    assert!(sam.scene.nodes.iter().any(|node| node.access.as_ref().is_some_and(|a| a.label == "Change server")));
}

#[test]
fn a_server_too_old_and_an_app_too_old_each_say_so() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().api_says("1.0.0", false);
    sam.tries_to_sign_in();
    sam.until("too old", |scene| said(scene, "This server is too old"));
    sam.server().api_says("3.0.0", false);
    sam.press("Try again");
    sam.until("the app is too old", |scene| said(scene, "This app is too old"));
    // Asking again can't help: there is only the way out.
    assert!(!words(&sam.scene).contains(&"Try again"));
}

#[test]
fn a_server_that_does_not_answer_is_asked_again_by_itself() {
    let mut sam = Person::new();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    sam.type_in("Server address", &format!("http://127.0.0.1:{port}"));
    sam.press("Sign in");
    sam.until("the trouble", |scene| said(scene, "Can't reach the server"));
    let first = sam.app.alarm().expect("a time to ask again");
    sam.press("Try again");
    sam.until("the trouble again", |scene| {
        said(scene, "Can't reach the server") && words(scene).contains(&"Try again")
    });
    let second = sam.app.alarm().expect("a time to ask again");
    assert!(second > first, "a wait starts at the answer before it");
}

#[test]
fn a_new_server_with_a_fingerprint_asks_to_be_trusted_once() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().identity(PRINT, 1, Challenge::Signs);
    sam.forgets_trust();
    sam.tries_to_sign_in();
    sam.until("the trust screen", |scene| said(scene, "Is this your server?"));
    assert!(
        said(&sam.scene, &format!("Fingerprint: {}", PRINT.replace('-', " ").to_lowercase()))
            || said(&sam.scene, "Fingerprint")
    );
    assert!(!sam.saw("POST /api/v2/sessions"), "nothing is sent before it is trusted");
    sam.press("Trust this server");
    sam.until("Home", home);
    // The next start doesn't ask again.
    sam.restart();
    sam.until("Home without the trust screen", home);
}

#[test]
fn a_server_that_shows_another_key_is_not_signed_in_to_until_it_is_trusted_again() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().identity(PRINT, 1, Challenge::Signs);
    sam.forgets_trust();
    sam.tries_to_sign_in();
    sam.until("the trust screen", |scene| said(scene, "Is this your server?"));
    sam.press("Trust this server");
    sam.until("Home", home);
    let kept_before = sam.kept_name();

    sam.server().identity("EEEE-FFFF-0000-1111", 2, Challenge::Signs);
    sam.restart();
    sam.until("the warning", |scene| said(scene, "This isn't the server you used before"));
    assert!(said(&sam.scene, &format!("It was {PRINT}")), "{:?}", words(&sam.scene));
    assert!(!sam.saw("GET /api/v2/me"), "the sign-in was not sent to it");
    // Not connecting leaves everything as it was.
    sam.press("Don't connect");
    assert!(!said(&sam.scene, "Is this your server?"));
    assert_eq!(sam.kept_name(), kept_before);

    sam.restart();
    sam.until("the warning again", |scene| said(scene, "This isn't the server you used before"));
    sam.press("This is my server, trust it");
    sam.until("Home", home);
}

/// Says in the list of servers that the one at this address was kept with another identity, as when another server has
/// taken its address.
fn kept_for_another(sam: &Person, id: &str) {
    let file = sam.folder.join("servers.json");
    let mut list: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    list[0]["id"] = id.into();
    std::fs::write(file, list.to_string()).unwrap();
}

#[test]
fn a_kept_sign_in_is_never_sent_to_another_server_at_the_same_address() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    // The server that answers is trusted for itself, and isn't the one the sign-in was made for.
    kept_for_another(&sam, "the server that was here");
    let asked = |sam: &Person| sam.server().seen().iter().filter(|seen| *seen == "GET /api/v2/me").count();
    let before = asked(&sam);
    sam.restart();
    sam.until("the warning", |scene| said(scene, "This isn't the server you used before"));
    assert_eq!(asked(&sam), before, "the sign-in was not sent to it");
    // Trusted, it is signed in to anew: the old sign-in still isn't sent.
    sam.press("This is my server, trust it");
    sam.until("who's watching", |scene| !said(scene, "This isn't the server you used before") && !home(scene));
    sam.waits_for("asked who's watching", |sam| sam.saw("GET /api/v2/profiles"));
    assert_eq!(asked(&sam), before, "the old sign-in was not sent after it was trusted either");
}

#[test]
fn a_kept_sign_in_whose_server_has_no_fingerprint_here_asks_first() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.forgets_trust();
    let asked = |sam: &Person| sam.server().seen().iter().filter(|seen| *seen == "GET /api/v2/me").count();
    let before = asked(&sam);
    // What forgets_trust reopened may have asked already: only a start of its own counts.
    sam.restart();
    sam.until("the question", |scene| said(scene, "Is this your server?"));
    assert_eq!(asked(&sam), before);
    sam.press("Trust this server");
    sam.until("Home", home);
}

#[test]
fn a_server_that_cannot_prove_its_key_is_refused() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().identity(PRINT, 1, Challenge::Lies);
    sam.tries_to_sign_in();
    sam.until("the refusal", |scene| said(scene, "couldn't prove"));
    assert!(!sam.saw("POST /api/v2/sessions"));
}

#[test]
fn a_changed_server_can_be_removed_from_the_device() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().identity(PRINT, 1, Challenge::Signs);
    sam.forgets_trust();
    sam.tries_to_sign_in();
    sam.until("the trust screen", |scene| said(scene, "Is this your server?"));
    sam.press("Trust this server");
    sam.until("Home", home);
    sam.server().identity("EEEE-FFFF-0000-1111", 2, Challenge::Signs);
    sam.restart();
    sam.until("the warning", |scene| said(scene, "This isn't the server you used before"));
    sam.press("Remove this server from this device");
    assert!(!sam.kept());
}

#[test]
fn the_token_is_not_in_the_file_of_the_sign_in() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    let file = sam.kept_files().remove(0);
    let text = std::fs::read_to_string(file).unwrap();
    assert!(!text.contains("made-up-token"), "{text}");
    assert!(text.contains(&called(NAME)), "the name is kept for the list");
    // And it is still found at the next start.
    sam.restart();
    sam.until("Home", home);
}

#[test]
fn a_typed_code_signs_in_and_a_wrong_one_says_so() {
    mock_only!();
    let mut tv = Person::new();
    tv.at_the_code();
    tv.type_in("Code", "ABCDEFGHJK");
    tv.until("the problem", |scene| said(scene, "That code doesn't work"));
    assert!(
        tv.server().asked_of_codes() == 1 && tv.server().redeemed().is_empty(),
        "it was asked, and not told the code"
    );
    // The boxes are empty again, for another try.
    tv.type_in("Code", REDEEM_CODE);
    tv.until("Home", home);
    assert_eq!(tv.server().redeemed(), [REDEEM_CODE]);
    assert!(!tv.saw("POST /api/v2/sessions") && !tv.saw("POST /api/v2/pairings/redeem"));
    assert!(said(&tv.scene, "A code signed this device in"), "{:?}", words(&tv.scene));
}

#[test]
fn a_server_that_only_says_it_made_the_code_is_given_nothing() {
    mock_only!();
    let mut tv = Person::new();
    tv.server().lies_of_codes(true);
    tv.at_the_code();
    tv.type_in("Code", REDEEM_CODE);
    tv.until("the warning", |scene| said(scene, "couldn't prove it"));
    assert!(!tv.saw("POST /api/v2/pairings/prove") && !tv.kept());
}

#[test]
fn a_code_is_asked_of_a_server_used_before_with_no_address_typed() {
    mock_only!();
    let mut tv = Person::new();
    tv.signs_in();
    tv.app.sign_out();
    tv.restart();
    tv.at_the_form();
    tv.press("Enter a code");
    tv.type_in("Code", REDEEM_CODE);
    tv.until("Home", home);
    assert_eq!(tv.server().redeemed(), [REDEEM_CODE]);
}

#[test]
fn letters_that_no_code_has_are_said_to_be_wrong() {
    mock_only!();
    let mut tv = Person::new();
    tv.at_the_code();
    tv.type_in("Code", "0");
    tv.look();
    assert!(said(&tv.scene, "no letters I or O"), "{:?}", words(&tv.scene));
}

#[test]
fn a_code_can_be_typed_on_the_number_pad_with_erase() {
    mock_only!();
    let mut tv = Person::new();
    tv.at_the_code();
    for digit in "K7MP2QRSZZ"[..9].chars() {
        tv.taps(&digit.to_string());
    }
    tv.press("Erase");
    tv.press("Erase");
    for digit in "S4T".chars() {
        tv.taps(&digit.to_string());
    }
    tv.until("Home", home);
    assert_eq!(tv.server().redeemed(), [REDEEM_CODE]);
}

#[test]
fn a_code_that_ran_out_says_to_ask_for_another() {
    mock_only!();
    let mut tv = Person::new();
    tv.server().redeem_fails(Some((404, "not_found")));
    tv.at_the_code();
    tv.type_in("Code", REDEEM_CODE);
    tv.until("run out", |scene| said(scene, "ask for a new one"));
    tv.server().redeem_fails(Some((429, "too_many_tries")));
    tv.type_in("Code", REDEEM_CODE);
    tv.until("too many", |scene| said(scene, "Too many wrong codes"));
}

#[test]
fn a_signed_in_device_approves_the_code_of_another() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    open_settings(&mut sam);
    sam.press("Connect a device");
    sam.until("the code field", |scene| words(scene).contains(&"The code it shows"));
    sam.type_in("The code it shows", DEVICE_CODE);
    sam.press("Find the device");
    sam.until("the device", |scene| said(scene, "Sign in Living room TV?"));
    assert!(said(&sam.scene, "192.168.1.40"), "{:?}", words(&sam.scene));
    sam.type_in("The PIN it shows now", DEVICE_PIN);
    sam.press("Sign it in");
    sam.until("approved", |scene| words(scene).contains(&"Done"));
    assert_eq!(sam.server().answered(), [(DEVICE_CODE.to_owned(), true)]);
}

#[test]
fn a_device_can_be_refused_and_the_password_may_be_asked_for_first() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    open_settings(&mut sam);
    sam.press("Connect a device");
    sam.type_in("The code it shows", DEVICE_CODE);
    sam.press("Find the device");
    sam.until("the device", |scene| said(scene, "Sign in Living room TV?"));
    sam.server().approving_needs_password(true);
    sam.type_in("The PIN it shows now", DEVICE_PIN);
    sam.press("Sign it in");
    sam.until("the password asked for", |scene| said(scene, "Is it still you?"));
    assert!(sam.server().answered().is_empty());
    // Going back lets nobody in.
    sam.server().approving_needs_password(false);
    sam.press("Back");
    sam.press("Refuse");
    sam.until("refused", |scene| words(scene).contains(&"Done"));
    assert_eq!(sam.server().answered(), [(DEVICE_CODE.to_owned(), false)]);
}

#[test]
fn the_password_given_again_lets_the_device_in_and_a_wrong_one_does_not() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    open_settings(&mut sam);
    sam.press("Connect a device");
    sam.type_in("The code it shows", DEVICE_CODE);
    sam.press("Find the device");
    sam.until("the device", |scene| said(scene, "Sign in Living room TV?"));
    sam.server().approving_needs_password(true);
    sam.type_in("The PIN it shows now", DEVICE_PIN);
    sam.press("Sign it in");
    sam.until("the password asked for", |scene| said(scene, "Is it still you?"));
    sam.type_in("Your password", "not it");
    sam.look();
    sam.press("Continue");
    sam.until("the wrong password", |scene| said(scene, "isn't your password"));
    assert!(sam.server().answered().is_empty());
    sam.type_in("Your password", PASSWORD);
    sam.look();
    sam.press("Continue");
    sam.until("approved", |scene| words(scene).contains(&"Done"));
    assert_eq!(sam.server().answered(), [(DEVICE_CODE.to_owned(), true)]);
}

#[test]
fn a_made_code_says_which_device_used_it_and_is_taken_back_when_nobody_did() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    open_settings(&mut sam);
    sam.press("Connect a device");
    sam.press("Make a code to type on it");
    sam.until("the code", |scene| words(scene).contains(&"W X Y Z 2 3 4 5 6 7"));
    sam.server().made_code_used_by(Some("Living room TV"));
    sam.until("who used it", |scene| said(scene, "A code signed Living room TV in"));
    sam.press("Done");
    assert!(!sam.server().made_code_taken_back());

    sam.server().made_code_used_by(None);
    sam.until("Home", home);
    open_settings(&mut sam);
    sam.press("Connect a device");
    sam.press("Make a code to type on it");
    sam.until("the code", |scene| words(scene).contains(&"W X Y Z 2 3 4 5 6 7"));
    sam.press("Done");
    sam.waits_for("the code taken back", |sam| sam.server().made_code_taken_back());
}

/// A camera that sees one QR code.
struct Sees {
    sink: CameraSink,
    shows: Option<Frame>,
    denied: bool,
}

impl Camera for Sees {
    fn start(&mut self) {
        if self.denied {
            return self.sink.send(CameraEvent::Denied);
        }
        self.sink.send(CameraEvent::Started);
        if let Some(frame) = self.shows.take() {
            self.sink.send(CameraEvent::Frame(frame));
        }
    }

    fn stop(&mut self) {}
}

/// What a camera sees of a QR code: dark modules on a light ground, with room around it.
fn picture(text: &str) -> Frame {
    use qrcodegen::{QrCode, QrCodeEcc};
    let code = QrCode::encode_text(text, QrCodeEcc::Medium).unwrap();
    let (scale, border) = (6, 4);
    let side = (code.size() as usize + border * 2) * scale;
    let mut luma = vec![255_u8; side * side];
    for y in 0..side {
        for x in 0..side {
            let (mx, my) = ((x / scale) as i32 - border as i32, (y / scale) as i32 - border as i32);
            if code.get_module(mx, my) {
                luma[y * side + x] = 0;
            }
        }
    }
    Frame::new(side, side, luma).unwrap()
}

impl Person {
    fn with_camera(&mut self, shows: Option<Frame>, denied: bool) {
        self.app.set_camera(move |sink| Box::new(Sees { sink, shows, denied }));
    }
}

#[test]
fn a_scanned_code_signs_in_at_the_server_it_names() {
    mock_only!();
    let mut tv = Person::new();
    let link = format!("wms://pair?v=1&u={}&c={REDEEM_CODE}", tv.address().replace(':', "%3A").replace('/', "%2F"));
    // Scanning is offered where servers are chosen, which a new start comes to.
    tv.restart();
    tv.with_camera(Some(picture(&link)), false);
    tv.look();
    tv.press("Scan a QR code");
    tv.until("Home", home);
    assert_eq!(tv.server().redeemed(), [REDEEM_CODE]);
}

#[test]
fn a_camera_that_is_not_allowed_says_so_and_the_code_can_be_typed_instead() {
    mock_only!();
    let mut tv = Person::new();
    // Scanning is offered where servers are chosen, which a new start comes to.
    tv.restart();
    tv.with_camera(None, true);
    tv.look();
    tv.press("Scan a QR code");
    tv.until("the camera is off", |scene| said(scene, "The camera is off for this app"));
    tv.press("Type the code instead");
    tv.until("the boxes", |scene| words(scene).contains(&"Enter the code"));
}

#[test]
fn a_device_with_no_camera_says_so() {
    mock_only!();
    let mut tv = Person::new();
    tv.restart();
    tv.press("Scan a QR code");
    tv.until("no camera", |scene| said(scene, "no camera"));
}

#[test]
fn a_scanned_code_of_another_device_is_approved_when_signed_in() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    let link = format!("wms://pair?v=1&u={}&c={DEVICE_CODE}", sam.address().replace(':', "%3A").replace('/', "%2F"));
    sam.with_camera(Some(picture(&link)), false);
    open_settings(&mut sam);
    sam.press("Connect a device");
    sam.press("Scan its QR code");
    sam.until("the device", |scene| said(scene, "Sign in Living room TV?"));
}

#[test]
fn removing_all_servers_can_be_taken_back_and_otherwise_stands() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.app.sign_out();
    // Removing them all is offered once there is more than one. Every made-up server proves the same identity, which
    // makes it one entry, so the other one is written into the list.
    let file = sam.folder.join("servers.json");
    let mut list: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let other = serde_json::json!({"url": "http://media.example", "name": "Den", "id": "another"});
    list.as_array_mut().unwrap().push(other);
    std::fs::write(&file, serde_json::to_vec(&list).unwrap()).unwrap();
    sam.restart();
    assert!(words(&sam.scene).contains(&"Used before"), "{:?}", words(&sam.scene));
    let remove_all = |sam: &mut Person| {
        sam.press("More for");
        sam.press("Remove all servers");
        sam.press("Remove all");
    };
    remove_all(&mut sam);
    assert!(!words(&sam.scene).contains(&"Used before"));
    assert!(said(&sam.scene, "Removed"), "{:?}", words(&sam.scene));
    sam.press("Undo");
    assert!(words(&sam.scene).contains(&"Used before"), "{:?}", words(&sam.scene));
    assert!(!said(&sam.scene, "Removed"));

    remove_all(&mut sam);
    // The app stops before the way back closes: the removal stands, with what was kept for the server.
    sam.restart();
    assert!(!sam.folder.join("servers").read_dir().is_ok_and(|mut left| left.next().is_some()));
    assert!(!words(&sam.scene).contains(&"Used before"));
}

#[test]
fn a_server_of_the_list_that_does_not_answer_says_so() {
    mock_only!();
    let mut sam = Person::new();
    sam.signs_in();
    sam.app.sign_out();
    sam.restart();
    sam.server().busy(Some((503, "")));
    sam.until("the server not answering", |scene| {
        scene
            .node(NodeId::of("server/0"))
            .and_then(|node| node.access.clone())
            .is_some_and(|a| a.label.ends_with("Offline"))
    });
}

#[test]
fn a_servers_logo_is_kept_and_asked_for_again_only_when_it_changed() {
    mock_only!();
    let mut sam = Person::new();
    sam.server().logo(Some((tiny_png(), "v1")));
    sam.signs_in();
    // The tag is written last.
    let tag = |sam: &Person| std::fs::read_to_string(sam.server_folder().join("logo.tag"));
    sam.waits_for("the logo kept", |sam| tag(sam).is_ok_and(|tag| tag == "v1"));
    assert_eq!(sam.server().logo_calls(), 1);
    sam.restart();
    sam.until("Home", home);
    sam.waits_for("the logo asked for again", |sam| sam.server().logo_calls() == 2);
    // Said to be the same: nothing is fetched or changed.
    assert!(sam.server_folder().join("logo").exists());
}

/// A picture of one pixel.
fn tiny_png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    let pixel = image::RgbaImage::from_pixel(1, 1, image::Rgba([200, 40, 40, 255]));
    pixel.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

#[test]
fn a_device_shows_the_pin_beside_its_code_and_the_next_one_when_it_changes() {
    mock_only!();
    let mut tv = Person::new();
    tv.server().pairing_waits(true);
    let address = tv.address();
    tv.at_the_form();
    tv.type_in("Server address", &address);
    tv.press("Use a code instead");
    tv.until("the code and its PIN", |scene| words(scene).contains(&"PIN 1 3 5 2 4 6"));
    assert!(said(&tv.scene, "A new PIN in"), "{:?}", words(&tv.scene));
    assert!(said(&tv.scene, "10 more minutes"), "{:?}", words(&tv.scene));
    tv.until("the next PIN", |scene| words(scene).contains(&"PIN 9 7 5 3 1 0"));
    tv.server().pairing_waits(false);
    tv.until("Home", home);
}

#[test]
fn approving_takes_the_pin_and_a_wrong_one_says_so() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    open_settings(&mut sam);
    sam.press("Connect a device");
    sam.type_in("The code it shows", DEVICE_CODE);
    sam.press("Find the device");
    sam.until("the device", |scene| said(scene, "Sign in Living room TV?"));
    sam.press("Sign it in");
    assert!(said(&sam.scene, "Type the PIN"), "{:?}", words(&sam.scene));
    sam.type_in("The PIN it shows now", "111111");
    sam.press("Sign it in");
    sam.until("the wrong PIN", |scene| said(scene, "isn't the PIN"));
    assert!(sam.server().answered().is_empty());
    sam.type_in("The PIN it shows now", DEVICE_PIN);
    sam.press("Sign it in");
    sam.until("approved", |scene| words(scene).contains(&"Done"));
}

#[test]
fn a_signed_in_device_makes_a_code_to_type_on_another() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    open_settings(&mut sam);
    sam.press("Connect a device");
    sam.press("Make a code to type on it");
    // Drawn in its two halves, and spelled out to a screen reader.
    sam.until("the code", |scene| {
        scene.nodes.iter().any(|node| matches!(&node.paint, Paint::Text { text, .. } if text == MADE_CODE))
    });
    assert!(words(&sam.scene).contains(&"W X Y Z 2 3 4 5 6 7"));
    sam.press("Done");
    sam.until("Home", home);
}
