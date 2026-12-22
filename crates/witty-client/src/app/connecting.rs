//! What the app does to connect: reaching a server and saying why it can't be used yet, checking it is the one that was
//! used before, typing a code or scanning one, approving another device from this one, asking again by itself with
//! growing waits, and taking servers off the list with a way back. The screens are `screens::reaching`; the rules are in
//! `crate::connect`.

use std::collections::HashMap;

use witty_client_api::types::PairingRequest;

use super::*;
use crate::api::{Answered, Logo, Redeemed};
use crate::connect::Stage;
use crate::connect::backoff::Backoff;
use crate::connect::camera::{Camera, CameraEvent, CameraSink};
use crate::connect::pad::Pad;
use crate::connect::reach::{Seen, Trouble};
use crate::connect::scan::{self, Link};
use crate::connect::trust::{Offered, Pin, Trusted, Verdict};
use crate::screens::reaching::{self, Approving as Step, Brand, ScanState};

/// How long a removal can be taken back.
const UNDO_FOR: Duration = Duration::from_secs(10);
/// The least time between two pictures from the camera that are looked at.
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// The side the camera's preview is shrunk to fit.
const PREVIEW: usize = 192;
/// What a server's own mark is called among the pictures.
fn logo_url(server: &str) -> String {
    format!("local:logo:{server}")
}
/// Pictures made on this device: never asked of the server.
pub(super) const LOCAL: &str = "local:";
const PENDING: &str = "removing.json";

/// What is done once a server has been reached and trusted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// Sign in with the name and password typed, or ask who is watching.
    SignIn,
    /// Ask for a code that someone approves.
    Pair,
    /// Sign in with a code someone read out.
    Redeem(String),
    /// Go on with the sign-in that is kept for this server.
    Resume(String),
}

impl Next {
    fn last_step(&self) -> &'static str {
        match self {
            Self::SignIn | Self::Resume(_) => "Signing in",
            Self::Pair => "Asking for a code",
            Self::Redeem(_) => "Checking the code",
        }
    }
}

/// What the status screen is saying.
pub(super) enum Kind {
    Steps(Stage),
    Trouble(Trouble),
}

/// A server being reached, or one that can't be used yet.
pub(super) struct Shown {
    pub(super) server: String,
    kind: Kind,
    next: Next,
    backoff: Backoff,
    /// When to ask again by itself.
    due: Option<Instant>,
    /// It is being asked now.
    busy: bool,
}

/// A server whose identity isn't the one remembered, or isn't known yet.
pub(super) struct Trusting {
    api: Api,
    seen: Seen,
    offered: Offered,
    was: Option<Pin>,
    next: Next,
    busy: bool,
}

/// The boxes a code is typed in.
pub(super) struct Entering {
    pad: Pad,
    server: Option<String>,
    problem: Option<String>,
    busy: bool,
}

/// Approving another device from this one.
pub(super) struct Approving {
    code: String,
    found: Option<PairingRequest>,
    /// What was typed of the PIN it shows.
    pin: String,
    /// The code made here, to type on the other device.
    made: Option<String>,
    done: Option<bool>,
    problem: Option<String>,
    busy: bool,
}

/// The camera, while it is on the screen.
pub(super) struct Scanning {
    state: Starting,
    /// The last picture shown, and when something was last read from one.
    preview: Option<String>,
    looked: Option<Instant>,
    serial: u64,
}

enum Starting {
    Asking,
    Looking,
    Unavailable(String),
}

/// A server that was taken off the list, and what was kept for it, until it can't be taken back.
struct Removed {
    saved: Saved,
    kept: Option<Kept>,
    last: Option<keep::Last>,
}

struct Undo {
    removed: Vec<Removed>,
    until: Instant,
}

/// A server of the list that may not be answering.
#[derive(Default)]
struct Lost {
    asking: bool,
    tried: bool,
    down: bool,
    backoff: Backoff,
    due: Option<Instant>,
}

/// What the app keeps for connecting.
#[derive(Default)]
pub(super) struct State {
    trusted: Trusted,
    lost: HashMap<String, Lost>,
    undo: Option<Undo>,
    logos: std::collections::HashSet<String>,
    camera: Option<Box<dyn Camera>>,
    sink: Option<CameraSink>,
}

impl State {
    pub(super) fn new(folder: Option<&std::path::Path>) -> Self {
        Self { trusted: folder.map(Trusted::load).unwrap_or_default(), ..Self::default() }
    }

    /// Whether a server of the list didn't answer when it was last asked.
    pub(super) fn is_down(&self, server: &str) -> bool {
        self.lost.get(server).is_some_and(|lost| lost.down)
    }

    /// The words of the way back over the list of servers, while there is one.
    pub(super) fn undo_words(&self) -> Option<String> {
        let undo = self.undo.as_ref()?;
        Some(match undo.removed.as_slice() {
            [one] => {
                let name = if one.saved.name.is_empty() { host_of(&one.saved.url) } else { one.saved.name.clone() };
                format!("Removed {name}")
            }
            many => format!("Removed {} servers", many.len()),
        })
    }
}

/// Where a server's logo is among the pictures, when this device has it.
pub(super) fn logo_peek(artwork: &Artwork, server: &str) -> Option<String> {
    let url = logo_url(server);
    artwork.pictures.contains(&url).then_some(url)
}

/// What came back to the screen from a thing that took time.
pub(super) enum Arrived {
    /// A server said what it is, or why it can't be used.
    Probed {
        api: Api,
        seen: Result<Seen, Trouble>,
        next: Next,
    },
    /// The server was challenged for its key.
    Identified {
        api: Api,
        seen: Seen,
        offered: Result<Offered, String>,
        next: Next,
    },
    /// What was found about the server of a kept sign-in before its token is sent.
    Verified {
        kept: Kept,
        outcome: Outcome,
    },
    Redeemed {
        api: Api,
        result: Redeemed,
    },
    Found {
        code: String,
        result: Result<PairingRequest, String>,
    },
    Answered {
        approved: bool,
        result: Answered,
    },
    /// A code to type on another device, or why there is none.
    Made(Result<String, Answered>),
    /// A server of the list answered, or didn't.
    Listed {
        server: String,
        trouble: Option<Trouble>,
    },
    /// A server's kept logo was read, or fetched and kept.
    Logo {
        server: String,
        picture: Option<Arc<Pixmap>>,
    },
}

/// What looking at the server of a kept sign-in found.
pub(super) enum Outcome {
    /// Nothing to be wary of; a server not seen before is trusted as it is, which it was by being signed in to.
    Fine(Option<(Seen, Offered)>),
    Changed {
        seen: Seen,
        offered: Offered,
        was: Pin,
    },
    /// It isn't to be sent anything.
    Refused(String),
}

impl Client {
    // ---- reaching a server ------------------------------------------------------------------------------------

    /// Starts connecting to a server: asks what it is, checks it is the one remembered, then does `next`.
    pub(super) fn reach(&mut self, server: String, next: Next) {
        let shown = Shown {
            server: server.clone(),
            kind: Kind::Steps(Stage::Reaching),
            next: next.clone(),
            backoff: Backoff::default(),
            due: None,
            busy: true,
        };
        self.screen = Screen::Status(Box::new(shown));
        self.probe(server, next);
    }

    fn probe(&mut self, server: String, next: Next) {
        self.work.start(move || {
            let api = Api::new(server);
            let seen = api.probe();
            Done::Connect(Box::new(Arrived::Probed { api, seen, next }))
        });
    }

    /// The server's answer to what it is.
    fn probed(&mut self, api: Api, seen: Result<Seen, Trouble>, next: Next) {
        // The person went somewhere else while it was being asked.
        let Screen::Status(shown) = &mut self.screen else { return };
        if shown.server != api.server() {
            return;
        }
        shown.busy = false;
        match seen {
            Err(trouble) => {
                log::info!("{} can't be used yet: {trouble:?}", api.server());
                shown.due = trouble.is_temporary().then(|| shown.backoff.next(Instant::now()));
                shown.kind = Kind::Trouble(trouble);
            }
            Ok(seen) => {
                shown.backoff.reset();
                shown.due = None;
                shown.kind = Kind::Steps(Stage::Identity);
                api.known(&seen.id, &seen.name);
                if seen.logo.is_some() {
                    self.connect.logos.remove(api.server());
                }
                self.work.start(move || {
                    let offered = api.challenge(&seen.id);
                    Done::Connect(Box::new(Arrived::Identified { api, seen, offered, next }))
                });
            }
        }
    }

    /// What the server offered of its key, against what is remembered.
    fn identified(&mut self, api: Api, seen: Seen, offered: Result<Offered, String>, next: Next) {
        let Screen::Status(shown) = &mut self.screen else { return };
        if shown.server != api.server() {
            return;
        }
        let offered = match offered {
            Ok(offered) => offered,
            Err(words) => {
                shown.kind = Kind::Trouble(Trouble::Said(words));
                return;
            }
        };
        match self.connect.trusted.check(&seen.id, &offered) {
            Verdict::Same => self.go_on(api, next),
            Verdict::New => {
                self.screen = Screen::Trust(Box::new(Trusting { api, seen, offered, was: None, next, busy: false }));
            }
            Verdict::Changed { was } => {
                let trusting = Trusting { api, seen, offered, was: Some(was), next, busy: false };
                self.screen = Screen::Trust(Box::new(trusting));
            }
        }
    }

    /// The server is the one to use: do what was asked of it.
    fn go_on(&mut self, api: Api, next: Next) {
        if let Screen::Status(shown) = &mut self.screen {
            shown.kind = Kind::Steps(Stage::Entering);
        }
        match next {
            Next::SignIn => {
                let (name, password) = (self.name.trim().to_owned(), self.password.clone());
                // No name: who's watching?
                if name.is_empty() && password.is_empty() {
                    self.work.start(move || {
                        let listed = api.profiles();
                        Done::Profiles(listed.map(|(shown, profiles)| (api, shown, profiles)), false, false)
                    });
                } else {
                    self.work.start(move || {
                        let mut api = api;
                        let step = api.sign_in(&name, typed(&password), None);
                        Done::SignedIn(step.map(|step| (api, step)))
                    });
                }
            }
            Next::Pair => {
                let tv = self.tv;
                self.work.start(move || Done::Pairing(api.pair(tv).map(|pairing| (api, pairing))));
            }
            Next::Redeem(code) => {
                let tv = self.tv;
                self.work.start(move || {
                    let mut api = api;
                    let result = api.redeem(&code, tv);
                    Done::Connect(Box::new(Arrived::Redeemed { api, result }))
                });
            }
            Next::Resume(server) => {
                if let Some(kept) = self.folder.as_deref().and_then(|folder| keep::load(folder, &server)) {
                    self.resume(kept);
                } else {
                    self.screen = Screen::Connect { problem: None, busy: false };
                }
            }
        }
    }

    /// Asks the server of a kept sign-in who it is, before the token is sent to it.
    pub(super) fn verify_server(&mut self, kept: Kept) {
        let trusted = self.connect.trusted.clone();
        self.work.start(move || {
            let outcome = verify(&Api::new(kept.server.clone()), &trusted);
            Done::Connect(Box::new(Arrived::Verified { kept, outcome }))
        });
    }

    // ---- what came back ----------------------------------------------------------------------------------------

    pub(super) fn connect_finished(&mut self, arrived: Arrived, ask: &mut Ask) {
        match arrived {
            Arrived::Probed { api, seen, next } => self.probed(api, seen, next),
            Arrived::Identified { api, seen, offered, next } => self.identified(api, seen, offered, next),
            Arrived::Verified { kept, outcome } => match outcome {
                Outcome::Fine(first) => {
                    if let Some((seen, offered)) = first {
                        self.pin(&seen, &offered);
                    }
                    self.ask_if_signed_in_now(kept);
                }
                Outcome::Refused(words) => {
                    log::warn!("Not signing in to {}: {words}", kept.server);
                    self.go_offline(words);
                }
                Outcome::Changed { seen, offered, was } => {
                    let api = Api::new(kept.server.clone());
                    api.known(&seen.id, &seen.name);
                    let trusting =
                        Trusting { api, seen, offered, was: Some(was), next: Next::Resume(kept.server), busy: false };
                    self.screen = Screen::Trust(Box::new(trusting));
                }
            },
            Arrived::Redeemed { api, result } => self.redeemed(api, result, ask),
            Arrived::Found { code, result } => self.found(&code, result),
            Arrived::Answered { approved, result } => self.answered(approved, result),
            Arrived::Made(result) => self.made_code(result),
            Arrived::Listed { server, trouble } => {
                if let Some(lost) = self.connect.lost.get_mut(&server) {
                    lost.asking = false;
                    lost.tried = true;
                    lost.down = trouble.is_some();
                    lost.due = if lost.down { Some(lost.backoff.next(Instant::now())) } else { None };
                    if !lost.down {
                        lost.backoff.reset();
                    }
                }
            }
            Arrived::Logo { server, picture } => {
                if let Some(picture) = picture {
                    self.artwork.arrived(logo_url(&server), picture);
                }
            }
        }
        ask.refresh();
    }

    fn pin(&mut self, seen: &Seen, offered: &Offered) {
        self.connect.trusted.trust(&seen.id, &seen.name, offered);
        if let Some(folder) = &self.folder {
            self.connect.trusted.save(folder);
        }
    }

    fn redeemed(&mut self, api: Api, result: Redeemed, ask: &mut Ask) {
        let (Screen::Status(_) | Screen::Enter(_)) = &self.screen else { return };
        let words = match result {
            Redeemed::SignedIn => return self.finish(Done::SignedIn(Ok((api, SignIn::Done))), ask),
            Redeemed::Wrong => {
                "That code doesn't work. Check it, or ask for a new one: each works once, for ten minutes.".to_owned()
            }
            Redeemed::Slow => "Too many wrong codes. Wait a few minutes before trying again.".to_owned(),
            Redeemed::Said(words) => words,
        };
        let server = api.server().to_owned();
        self.screen = Screen::Enter(Box::new(Entering {
            pad: Pad::default(),
            server: Some(server),
            problem: Some(words),
            busy: false,
        }));
    }

    // ---- trusting a server ------------------------------------------------------------------------------------

    fn trust_pressed(&mut self) {
        let Screen::Trust(trusting) = std::mem::replace(&mut self.screen, Screen::Loading) else { return };
        let Trusting { api, seen, offered, next, .. } = *trusting;
        self.pin(&seen, &offered);
        self.screen = Screen::Status(Box::new(Shown {
            server: api.server().to_owned(),
            kind: Kind::Steps(Stage::Entering),
            next: next.clone(),
            backoff: Backoff::default(),
            due: None,
            busy: true,
        }));
        self.go_on(api, next);
    }

    /// Takes a server whose identity changed off this device altogether.
    fn forget_untrusted(&mut self) {
        let Screen::Trust(trusting) = &self.screen else { return };
        let (url, id) = (trusting.api.server().to_owned(), trusting.seen.id.clone());
        self.connect.trusted.forget(&id);
        if let Some(folder) = &self.folder {
            self.connect.trusted.save(folder);
        }
        if let Some(saved) =
            self.book.list().iter().find(|saved| saved.url == url || (!id.is_empty() && saved.id == id)).cloned()
        {
            self.forget_server(&saved);
        }
        self.choose_server();
    }

    // ---- typing and scanning a code ---------------------------------------------------------------------------

    /// The server a typed code is tried at: the address typed, the one the network showed, or the one used last.
    fn code_target(&self) -> Option<String> {
        address::normalise(&self.address)
            .ok()
            .or_else(|| self.found_servers().first().map(|found| found.url.clone()))
            .or_else(|| self.book.latest().map(|saved| saved.url.clone()))
    }

    fn open_enter(&mut self, problem: Option<String>) {
        self.stop_camera();
        let server = self.code_target();
        let problem = problem
            .or_else(|| server.is_none().then(|| "Type the server's address first, then enter the code.".to_owned()));
        self.screen = Screen::Enter(Box::new(Entering { pad: Pad::default(), server, problem, busy: false }));
    }

    fn pad_pressed(&mut self, name: &str, ask: &mut Ask) {
        let Screen::Enter(entering) = &mut self.screen else { return };
        if entering.busy {
            return;
        }
        entering.problem = None;
        match name {
            reaching::PAD_ERASE => entering.pad.erase(),
            reaching::PAD_CLEAR => entering.pad.clear(),
            key => {
                if let Some(at) = screens::numbered_by(key, reaching::PAD)
                    && let Some(char) = crate::connect::pad::KEYS.chars().nth(at)
                {
                    entering.pad.push(char);
                }
            }
        }
        ask.announce(entering.pad.spoken());
        self.enter_if_full();
    }

    /// The last letter makes the code ready, and it is sent at once.
    fn enter_if_full(&mut self) {
        let Screen::Enter(entering) = &mut self.screen else { return };
        if !entering.pad.full() || entering.busy {
            return;
        }
        let Some(server) = entering.server.clone() else { return };
        let code = entering.pad.text().to_owned();
        entering.busy = true;
        self.reach(server, Next::Redeem(code));
    }

    /// Something was typed in the boxes, or the code to approve.
    pub(super) fn connect_typing(&mut self, field: NodeId, words: Option<&str>) -> bool {
        match &mut self.screen {
            Screen::Enter(entering) if field == NodeId::of(reaching::BOXES) && !entering.busy => {
                entering.problem = None;
                match words {
                    Some(words) => drop(entering.pad.paste(words)),
                    None => entering.pad.erase(),
                }
                self.enter_if_full();
                true
            }
            Screen::Approve(approving) if field == NodeId::of(reaching::APPROVE_CODE) && approving.found.is_none() => {
                match words {
                    Some(words) => approving.code.push_str(words),
                    None => drop(approving.code.pop()),
                }
                true
            }
            Screen::Approve(approving) if field == NodeId::of(reaching::APPROVE_PIN) && !approving.busy => {
                match words {
                    Some(words) => approving.pin.extend(words.chars().filter(char::is_ascii_digit)),
                    None => drop(approving.pin.pop()),
                }
                true
            }
            _ => false,
        }
    }

    // ---- approving another device ------------------------------------------------------------------------------

    /// Opens the screen that approves another device's sign-in, with a code when there is one.
    pub(super) fn open_approve(&mut self, code: Option<String>) {
        if self.api.is_none() {
            return;
        }
        self.stop_camera();
        let has = code.is_some();
        self.screen = Screen::Approve(Box::new(Approving {
            code: code.unwrap_or_default(),
            found: None,
            pin: String::new(),
            made: None,
            done: None,
            problem: None,
            busy: false,
        }));
        if has {
            self.find_device();
        }
    }

    fn find_device(&mut self) {
        let (Screen::Approve(approving), Some(api)) = (&mut self.screen, self.api.clone()) else { return };
        let Some(code) = scan::tidy(&approving.code) else {
            approving.problem = Some("Type the code the other device shows.".into());
            return;
        };
        approving.busy = true;
        approving.problem = None;
        self.work.start(move || {
            let result = api.find_code(&code);
            Done::Connect(Box::new(Arrived::Found { code, result }))
        });
    }

    fn found(&mut self, code: &str, result: Result<PairingRequest, String>) {
        let Screen::Approve(approving) = &mut self.screen else { return };
        approving.busy = false;
        match result {
            Ok(request) => {
                approving.code = code.to_owned();
                approving.found = Some(request);
            }
            Err(words) => approving.problem = Some(words),
        }
    }

    fn answer_device(&mut self, approve: bool) {
        let (Screen::Approve(approving), Some(api)) = (&mut self.screen, self.api.clone()) else { return };
        let Some(request) = approving.found.clone() else { return };
        if approving.busy {
            return;
        }
        let pin = approve.then(|| approving.pin.clone()).filter(|_| request.pin_needed);
        if pin.as_ref().is_some_and(String::is_empty) {
            approving.problem = Some("Type the PIN the other device shows beside its code.".into());
            return;
        }
        approving.busy = true;
        approving.problem = None;
        let code = approving.code.clone();
        self.work.start(move || {
            let result = api.answer_code(&request.id, &code, pin, approve);
            Done::Connect(Box::new(Arrived::Answered { approved: approve, result }))
        });
    }

    /// Makes a code to type on the other device.
    fn make_code(&mut self) {
        let (Screen::Approve(approving), Some(api)) = (&mut self.screen, self.api.clone()) else { return };
        if approving.busy {
            return;
        }
        approving.busy = true;
        approving.problem = None;
        self.work.start(move || Done::Connect(Box::new(Arrived::Made(api.make_code()))));
    }

    fn made_code(&mut self, result: Result<String, Answered>) {
        match result {
            Ok(code) => {
                if let Screen::Approve(approving) = &mut self.screen {
                    approving.busy = false;
                    approving.made = Some(code);
                }
            }
            Err(why) => self.answered(false, why),
        }
    }

    fn answered(&mut self, approved: bool, result: Answered) {
        let Screen::Approve(approving) = &mut self.screen else { return };
        approving.busy = false;
        // The PIN is another one by the time it's typed again.
        approving.pin.clear();
        match result {
            Answered::Done => approving.done = Some(approved),
            Answered::Confirm => {
                approving.problem =
                    Some("Give your password again first: open Settings, confirm it's you, then come back.".into());
            }
            Answered::Said(words) => approving.problem = Some(words),
        }
    }

    // ---- the camera ------------------------------------------------------------------------------------------

    /// Gives the app the camera this system has. `make` is given where the camera tells the app what happens.
    pub fn set_camera(&mut self, make: impl FnOnce(CameraSink) -> Box<dyn Camera>) {
        let sink = CameraSink::new(&self.waker);
        self.connect.camera = Some(make(sink.clone()));
        self.connect.sink = Some(sink);
    }

    fn open_scan(&mut self) {
        let state = if self.connect.camera.is_some() {
            Starting::Asking
        } else {
            Starting::Unavailable("This device has no camera the app can use. Type the code instead.".to_owned())
        };
        self.screen = Screen::Scan(Box::new(Scanning { state, preview: None, looked: None, serial: 0 }));
        if let Some(camera) = &mut self.connect.camera {
            camera.start();
        }
    }

    fn stop_camera(&mut self) {
        if let Some(camera) = &mut self.connect.camera {
            camera.stop();
        }
        if let Some(sink) = &self.connect.sink {
            sink.clear();
        }
    }

    /// What the camera said, read in the window's own time.
    fn camera_heard(&mut self, ask: &mut Ask) {
        while let Some(event) = self.connect.sink.as_ref().and_then(CameraSink::take) {
            let Screen::Scan(scanning) = &mut self.screen else { continue };
            match event {
                CameraEvent::Started => scanning.state = Starting::Looking,
                CameraEvent::Denied => {
                    let words = "The camera is off for this app. Turn it on in this device's settings, or type the code instead.";
                    scanning.state = Starting::Unavailable(words.into());
                }
                CameraEvent::Missing => {
                    let words = "There's no camera to use here, or another app has it. Type the code instead.";
                    scanning.state = Starting::Unavailable(words.into());
                }
                CameraEvent::Frame(frame) => {
                    let now = Instant::now();
                    if scanning.looked.is_some_and(|last| now.duration_since(last) < LOOK_EVERY) {
                        continue;
                    }
                    scanning.looked = Some(now);
                    scanning.state = Starting::Looking;
                    if let Some((w, h, rgba)) = frame.preview(PREVIEW)
                        && let Some(picture) = Pictures::from_rgba(w as u32, h as u32, &rgba)
                    {
                        scanning.serial += 1;
                        let url = format!("{LOCAL}camera:{}", scanning.serial);
                        self.artwork.arrived(url.clone(), picture);
                        scanning.preview = Some(url);
                    }
                    if let Some(link) = scan::read(&frame).and_then(|text| scan::parse(&text)) {
                        self.scanned(link);
                    }
                }
            }
            ask.refresh();
        }
    }

    /// A QR code was read. Signed in, it is a device to approve; not, it is a server to connect to.
    fn scanned(&mut self, link: Link) {
        self.stop_camera();
        if let Some(api) = &self.api {
            if link.server.as_deref().is_some_and(|server| server != api.server()) {
                let words = "That code is for another server than the one you are signed in to.".to_owned();
                self.screen = Screen::Approve(Box::new(Approving {
                    code: String::new(),
                    found: None,
                    pin: String::new(),
                    made: None,
                    done: None,
                    problem: Some(words),
                    busy: false,
                }));
                return;
            }
            return self.open_approve(Some(link.code));
        }
        let Some(server) = link.server.clone().or_else(|| self.code_target()) else {
            return self.open_enter(Some(
                "That code doesn't say which server it is for. Type the server's address first.".into(),
            ));
        };
        self.address.clone_from(&server);
        self.reach(server, Next::Redeem(link.code));
    }

    // ---- the list of servers: lost contact, logos, removing with a way back -----------------------------------

    /// The servers on the list that aren't answering are asked again, a little later each time, while the list is open.
    fn listing(&mut self) {
        let now = Instant::now();
        if !matches!(self.screen, Screen::Servers(_)) {
            for lost in self.connect.lost.values_mut() {
                lost.tried = false;
            }
            return;
        }
        let mut ask_now = Vec::new();
        for saved in self.book.list() {
            let lost = self.connect.lost.entry(saved.url.clone()).or_default();
            let due = !lost.tried || (lost.down && lost.due.is_none_or(|due| due <= now));
            if !lost.asking && due {
                lost.asking = true;
                ask_now.push(saved.url.clone());
            }
        }
        for server in ask_now {
            self.logo_wanted(&server);
            self.work.start(move || {
                let trouble = Api::new(server.clone()).probe().err();
                Done::Connect(Box::new(Arrived::Listed { server, trouble }))
            });
        }
    }

    /// Where a server's logo is among the pictures, once this device has it.
    pub(super) fn logo_of(&mut self, server: &str) -> Option<String> {
        self.logo_wanted(server);
        logo_peek(&self.artwork, server)
    }

    /// Reads a server's kept logo, once.
    fn logo_wanted(&mut self, server: &str) {
        let Some(folder) = self.folder.clone() else { return };
        if !self.connect.logos.insert(server.to_owned()) {
            return;
        }
        let server = server.to_owned();
        self.work.start(move || {
            let file = keep::server_folder(&folder, &server).join("logo");
            let picture = std::fs::read(file).ok().and_then(|bytes| decode(&bytes, 128, 128));
            Done::Connect(Box::new(Arrived::Logo { server, picture }))
        });
    }

    /// The server's own mark is a picture: it is fetched when it has changed from the one kept, and kept for each server
    /// apart, so the next start shows it before the server has answered.
    pub(super) fn fetch_logo(&mut self) {
        let (Some(api), Some(folder)) = (self.api.clone(), self.folder.clone()) else { return };
        let server = api.server().to_owned();
        self.work.start(move || {
            let at = keep::server_folder(&folder, &server);
            let tag_file = at.join("logo.tag");
            let have = std::fs::read_to_string(&tag_file).ok().filter(|tag| !tag.is_empty());
            let picture = match api.logo(have.as_deref()) {
                Ok(Logo::New(bytes, tag)) => {
                    let picture = decode(&bytes, 128, 128);
                    if picture.is_some() {
                        let kept = std::fs::create_dir_all(&at)
                            .and_then(|()| std::fs::write(at.join("logo"), &bytes))
                            .and_then(|()| std::fs::write(&tag_file, tag));
                        if let Err(error) = kept {
                            log::warn!("The server's logo wasn't kept: {error}");
                        }
                    }
                    picture
                }
                Ok(Logo::None) => {
                    drop(std::fs::remove_file(at.join("logo")));
                    drop(std::fs::remove_file(&tag_file));
                    None
                }
                Ok(Logo::Same) => None,
                Err(words) => {
                    log::info!("No logo: {words}");
                    None
                }
            };
            Done::Connect(Box::new(Arrived::Logo { server, picture }))
        });
    }

    /// Takes servers off the list. What was kept for each stays until the way back has closed.
    pub(super) fn remove_servers(&mut self, servers: Vec<Saved>) {
        if servers.is_empty() {
            return;
        }
        // One removal after another: the earlier one can't be taken back any more.
        self.finish_removal();
        let removed: Vec<Removed> = servers
            .into_iter()
            .map(|saved| {
                self.book.remove(&saved.url);
                let kept = self.folder.as_deref().and_then(|folder| keep::load(folder, &saved.url));
                let last = self.folder.as_deref().and_then(|folder| keep::last(folder, &saved.url));
                Removed { saved, kept, last }
            })
            .collect();
        if let Some(folder) = &self.folder {
            self.book.save(folder);
            let urls: Vec<&str> = removed.iter().map(|removed| removed.saved.url.as_str()).collect();
            // If the app stops before the way back closes, the removal stands at the next start.
            if let Ok(bytes) = serde_json::to_vec(&urls)
                && let Err(error) = std::fs::write(folder.join(PENDING), bytes)
            {
                log::warn!("What is being removed wasn't noted: {error}");
            }
        }
        self.connect.undo = Some(Undo { removed, until: Instant::now() + UNDO_FOR });
    }

    /// The removal can't be taken back any more: what was kept for those servers goes.
    pub(super) fn finish_removal(&mut self) {
        let Some(undo) = self.connect.undo.take() else { return };
        for removed in undo.removed {
            self.forget_server(&removed.saved);
            self.connect.lost.remove(&removed.saved.url);
        }
        if let Some(folder) = &self.folder {
            drop(std::fs::remove_file(folder.join(PENDING)));
        }
    }

    /// Puts the servers that were just taken off back, with their sign-ins.
    fn undo_removal(&mut self) {
        let Some(undo) = self.connect.undo.take() else { return };
        for removed in undo.removed {
            self.book.restore(removed.saved);
            if let (Some(folder), Some(kept)) = (&self.folder, &removed.kept) {
                keep::save(folder, kept);
            }
            if let (Some(folder), Some(last)) = (&self.folder, &removed.last) {
                keep::remember(folder, last);
            }
        }
        if let Some(folder) = &self.folder {
            self.book.save(folder);
            drop(std::fs::remove_file(folder.join(PENDING)));
        }
    }

    /// A removal the app stopped in the middle of, which stands.
    pub(super) fn settle_pending_removal(&mut self) {
        let Some(folder) = self.folder.clone() else { return };
        let Ok(bytes) = std::fs::read(folder.join(PENDING)) else { return };
        if let Ok(urls) = serde_json::from_slice::<Vec<String>>(&bytes) {
            for url in urls {
                self.downloads.forget_server(&url);
                keep::forget_server(&folder, &url);
            }
        }
        drop(std::fs::remove_file(folder.join(PENDING)));
    }

    // ---- what the app asks of this part ---------------------------------------------------------------------

    /// A route a page or button has that is about connecting. `true` when it was one.
    pub(super) fn connect_route(&mut self, to: &str) -> bool {
        if !matches!(to, "/approve" | "native:approve") {
            return false;
        }
        if matches!(self.screen, Screen::Page) {
            self.open_approve(None);
        }
        true
    }

    /// A button of these screens. `true` when it was one.
    pub(super) fn connecting(&mut self, name: &str, ask: &mut Ask) -> bool {
        let on_status = matches!(self.screen, Screen::Status(_));
        match name {
            screens::RETRY if on_status => self.retry_now(),
            reaching::TRUST => self.trust_pressed(),
            reaching::FORGET => self.forget_untrusted(),
            reaching::ENTER_CODE => self.open_enter(None),
            reaching::SCAN => self.open_scan(),
            reaching::CHECK => self.open_diagnostics(crate::diagnostics::Page::Check),
            reaching::LOGS => self.open_logs_folder(),
            reaching::BOXES => {}
            reaching::APPROVE_FIND => self.find_device(),
            reaching::APPROVE_YES => self.answer_device(true),
            reaching::APPROVE_NO => self.answer_device(false),
            reaching::APPROVE_MAKE => self.make_code(),
            reaching::APPROVE_PIN => {}
            reaching::CONTINUE => drop(self.connect_back()),
            screens::UNDO_REMOVE => self.undo_removal(),
            screens::REMOVE_ALL => {
                let all = self.book.list().to_vec();
                self.remove_servers(all);
            }
            _ if name.starts_with(reaching::PAD) => self.pad_pressed(name, ask),
            _ => return false,
        }
        true
    }

    /// Shows the folder the app's log is in, from the screen that says a server can't be used.
    fn open_logs_folder(&mut self) {
        let Some(folder) = self.folder.as_deref() else { return };
        if let Err(why) =
            crate::diagnostics::outside::get().show_folder(&crate::diagnostics::logfile::folder_of(folder))
        {
            log::warn!("The logs folder couldn't be opened: {why}");
        }
    }

    /// Asks again now, which a person pressed, instead of at the moment the app chose.
    fn retry_now(&mut self) {
        let Screen::Status(shown) = &mut self.screen else { return };
        if shown.busy {
            return;
        }
        let (server, next) = (shown.server.clone(), shown.next.clone());
        shown.busy = true;
        shown.due = None;
        self.probe(server, next);
    }

    /// Back from one of these screens. `false` when this isn't one.
    pub(super) fn connect_back(&mut self) -> bool {
        let from_trust = matches!(self.screen, Screen::Trust(_));
        match &self.screen {
            Screen::Status(_) | Screen::Trust(_) | Screen::Enter(_) | Screen::Scan(_) | Screen::Approve(_) => {}
            _ => return false,
        }
        self.stop_camera();
        if self.api.is_some() {
            self.settle();
        } else if from_trust && !self.book.list().is_empty() {
            self.choose_server();
        } else {
            self.screen = Screen::Connect { problem: None, busy: false };
        }
        true
    }

    /// The camera, the lost servers and the way back are looked after in the window's own time.
    pub(super) fn connect_wake(&mut self, ask: &mut Ask) {
        self.camera_heard(ask);
        self.listing();
        let now = Instant::now();
        if self.connect.undo.as_ref().is_some_and(|undo| undo.until <= now) {
            self.finish_removal();
            ask.refresh();
        }
        // A server that isn't ready is asked again by itself, at the moment its wait ends.
        let Screen::Status(shown) = &mut self.screen else { return };
        if shown.due.is_some_and(|due| due <= now) && !shown.busy {
            shown.due = None;
            shown.busy = true;
            let (server, next) = (shown.server.clone(), shown.next.clone());
            self.probe(server, next);
            ask.refresh();
        }
    }

    /// When the app wants to wake for connecting: a server to ask again, the end of the way back.
    pub(super) fn connect_alarm(&self) -> Option<Instant> {
        let status = match &self.screen {
            Screen::Status(shown) if !shown.busy => shown.due,
            _ => None,
        };
        let lost = matches!(self.screen, Screen::Servers(_))
            .then(|| {
                self.connect.lost.values().filter(|lost| !lost.asking && lost.down).filter_map(|lost| lost.due).min()
            })
            .flatten();
        status.into_iter().chain(lost).chain(self.connect.undo.as_ref().map(|undo| undo.until)).min()
    }

    /// What is on the screen for connecting.
    pub(super) fn connect_scene(&mut self, viewport: &Viewport, text: &mut Text) -> Scene {
        let comfort = viewport.comfort;
        let server = match &self.screen {
            Screen::Status(shown) => Some(shown.server.clone()),
            Screen::Trust(trusting) => Some(trusting.api.server().to_owned()),
            Screen::Enter(entering) => entering.server.clone(),
            _ => None,
        };
        let (name, logo) = server.as_deref().map(|server| self.brand_of(server)).unwrap_or_default();
        match &self.screen {
            Screen::Status(shown) => {
                let server = shown.server.as_str();
                let brand = Brand { name: &name, logo: logo.as_deref() };
                let words;
                let what = match &shown.kind {
                    Kind::Steps(stage) => reaching::What::Steps { stage: *stage, last: shown.next.last_step() },
                    Kind::Trouble(trouble) => {
                        words = trouble.words(server);
                        let waits = matches!(trouble, Trouble::Updating | Trouble::UpdateWaiting);
                        let setup = matches!(trouble, Trouble::SetupNeeded { .. });
                        let again = match trouble {
                            Trouble::AppTooOld | Trouble::NotAServer | Trouble::Certificate(_) => None,
                            _ if waits => Some("Check now"),
                            _ => Some("Try again"),
                        };
                        reaching::What::Trouble(reaching::Trouble {
                            title: words.0,
                            body: &words.1,
                            code: setup.then_some(server),
                            again,
                            by_itself: shown.due.is_some(),
                            busy: shown.busy,
                            can_show_logs: self.folder.is_some()
                                && crate::diagnostics::outside::get().can_show_folder(),
                        })
                    }
                };
                let view = reaching::Status { brand, server, what };
                screens::own(&comfort, &self.theme, text, |theme, text| reaching::status(viewport, theme, text, &view))
            }
            Screen::Trust(trusting) => {
                let was = trusting.was.as_ref().map(|pin| pin.fingerprint.as_str());
                let shown = if trusting.seen.name.is_empty() { name.as_str() } else { trusting.seen.name.as_str() };
                let view = reaching::Trust {
                    brand: Brand { name: shown, logo: logo.as_deref() },
                    server: trusting.api.server(),
                    fingerprint: &trusting.offered.fingerprint,
                    was,
                    busy: trusting.busy,
                };
                screens::own(&comfort, &self.theme, text, |theme, text| reaching::trust(viewport, theme, text, &view))
            }
            Screen::Enter(entering) => {
                let boxes = entering.pad.boxes();
                let spoken = entering.pad.spoken();
                let whereto = entering.server.as_deref().map_or_else(|| "the server you choose".to_owned(), host_of);
                let view = reaching::Enter {
                    brand: Brand { name: &name, logo: logo.as_deref() },
                    boxes: &boxes,
                    spoken: &spoken,
                    problem: entering.problem.as_deref(),
                    busy: entering.busy,
                    whereto: &whereto,
                };
                screens::own(&comfort, &self.theme, text, |theme, text| reaching::enter(viewport, theme, text, &view))
            }
            Screen::Approve(approving) => {
                let step = match (&approving.done, &approving.found) {
                    _ if approving.made.is_some() => Step::Made { code: approving.made.as_deref().unwrap_or_default() },
                    (Some(approved), found) => Step::Done {
                        approved: *approved,
                        device: found.as_ref().map_or("The device", |found| found.device.as_str()),
                    },
                    (None, Some(found)) => Step::Found {
                        device: &found.device,
                        platform: &found.platform,
                        address: &found.address,
                        pin: found.pin_needed.then_some(approving.pin.as_str()),
                    },
                    (None, None) => Step::Code { value: &approving.code },
                };
                let view = reaching::Approve { step, problem: approving.problem.as_deref(), busy: approving.busy };
                screens::own(&comfort, &self.theme, text, |theme, text| reaching::approve(viewport, theme, text, &view))
            }
            Screen::Scan(scanning) => {
                let state = match &scanning.state {
                    Starting::Asking => ScanState::Starting,
                    Starting::Looking => ScanState::Looking,
                    Starting::Unavailable(why) => ScanState::Unavailable(why),
                };
                let view = reaching::Scan { preview: scanning.preview.as_deref(), state };
                screens::own(&comfort, &self.theme, text, |theme, text| reaching::scan(viewport, theme, text, &view))
            }
            _ => unreachable!("only the screens of connecting come here"),
        }
    }

    /// A server's name and logo as the screens of connecting show it.
    fn brand_of(&mut self, server: &str) -> (String, Option<String>) {
        let name = self
            .book
            .list()
            .iter()
            .find(|saved| saved.url == server)
            .map(|saved| saved.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| host_of(server));
        (name, self.logo_of(server))
    }
}

/// Looks at the server of a kept sign-in, with nothing of the sign-in sent.
fn verify(api: &Api, trusted: &Trusted) -> Outcome {
    let seen = match api.probe() {
        Ok(seen) => seen,
        // What isn't there, or is only busy, is for the sign-in itself to find out the usual way.
        Err(Trouble::Certificate(kind)) => {
            let words = Trouble::Certificate(kind).words(api.server()).1;
            return Outcome::Refused(words);
        }
        Err(_) => return Outcome::Fine(None),
    };
    let offered = match api.challenge(&seen.id) {
        Ok(offered) => offered,
        Err(words) => return Outcome::Refused(words),
    };
    match trusted.check(&seen.id, &offered) {
        Verdict::Same => Outcome::Fine(None),
        // It was signed in to before this was remembered: what it shows now is what is trusted from here on.
        Verdict::New => Outcome::Fine(Some((seen, offered))),
        Verdict::Changed { was } => Outcome::Changed { seen, offered, was },
    }
}
