//! What the app does to connect: reaching a server and saying why it can't be used yet, checking it is the one that was
//! used before, typing a code or scanning one, approving another device from this one, asking again by itself with
//! longer waits, and taking servers off the list with a way back. The screens are `screens::reaching`; the rules are in
//! `crate::connect`.

use std::collections::HashMap;

use witty_client_api::types::{Account, PairingRequest, Role as AccountRole};

use super::away::inviting::Source;
use super::*;
use crate::api::{Answered, Logo, Redeemed};
use crate::artwork::decode_logo;
use crate::connect::Stage;
use crate::connect::backoff::Backoff;
use crate::connect::camera::{Camera, CameraEvent, CameraSink};
use crate::connect::details::{Standing, details};
use crate::connect::elapsed::Elapsed;
use crate::connect::pad::Pad;
use crate::connect::reach::{Seen, Trouble};
use crate::connect::scan::{self, Link};
use crate::connect::trust::{Offered, Pin, Trusted, Verdict};
use crate::recognise::Recognised;
use crate::screens::pairing as pairing_screen;
use crate::screens::reaching::{self, Approving as Step, ScanState};

pub(super) mod asking;
mod editing;
pub(super) mod letting;
mod moving;
mod over;
pub(super) mod pairing;
mod proving;
mod two_factor;

use over::Over;
pub(crate) use proving::{Outcome, verify};

/// How long the network is listened to for a server that doesn't answer where it was.
const LOOK_FOR: Duration = Duration::from_secs(2);

/// Where the server with this id announces itself on the network, if that is another address than `was`.
fn heard_at(id: &str, was: &str, discovery: (std::net::SocketAddr, Rules), waker: &witty_shell::Waker) -> Option<String> {
    if id.is_empty() || discovery.1.quiet {
        return None;
    }
    let browser = Browser::start(discovery.0, discovery.1, waker);
    let until = Instant::now() + LOOK_FOR;
    while Instant::now() < until {
        let found = browser.list().into_iter().find(|found| found.id == id);
        if let Some(found) = found {
            return (found.url != was && keep::may_carry(was, &found.url)).then_some(found.url);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

/// How long a removal can be taken back.
const UNDO_FOR: Duration = Duration::from_secs(10);
/// The same with VoiceOver or Switch Control, which take longer to get to the button.
const UNDO_FOR_ASSISTED: Duration = Duration::from_secs(30);
/// How often it is noted that a kept sign-in is in use.
const NOTE_EVERY: Duration = Duration::from_secs(12 * 60 * 60);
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

/// What the card of a server says that can't be taken off the list yet.
const STAYS: &str = "A child's or guest's profile is signed in here. Switch it or sign it out first";

/// How this device was signed in, said once it is.
const SIGNED_BY_CODE: &str = "A code signed this device in";

/// What is said of a letter that no code has.
const NO_SUCH_LETTER: &str = "Codes have no letters I or O and no digits 0 or 1, as they look alike.";

/// What is said of a QR code that is something else.
const NOT_OURS: &str = "That QR code isn't from a WittyMediaServer. Look for the one under Connect a device.";

/// What is done once a server has been reached and trusted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// Sign in with the name and password typed, or ask who is watching.
    SignIn,
    /// Ask for a code that someone approves.
    Pair,
    /// Sign in with a code someone typed or scanned, by proving to the server that made it that this device knows it.
    Prove(String),
    /// Sign in with the code a private connection gave this device alone.
    Redeem(String),
    /// Go on with the sign-in that is kept for this server.
    Resume(String),
}

impl Next {
    /// What was read before the server was asked anything, for the first of the steps.
    fn first_step(&self) -> Option<&'static str> {
        match self {
            Self::Prove(_) => Some("Code read"),
            Self::Redeem(_) => Some("Invite read"),
            Self::SignIn | Self::Resume(_) | Self::Pair => None,
        }
    }

    fn last_step(&self) -> &'static str {
        match self {
            Self::SignIn | Self::Resume(_) => "Signing in",
            Self::Pair => "Asking for a code",
            Self::Prove(_) | Self::Redeem(_) => "Checking the code",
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
    /// How far it got: what was being done when it went wrong.
    stage: Stage,
    next: Next,
    backoff: Backoff,
    /// When to ask again by itself.
    due: Option<Instant>,
    /// It is being asked now.
    busy: bool,
    elapsed: Elapsed,
    /// What happened is on the clipboard.
    copied: bool,
}

impl Shown {
    fn new(server: String, stage: Stage, next: Next) -> Self {
        Self {
            server,
            kind: Kind::Steps(stage),
            stage,
            next,
            backoff: Backoff::default(),
            due: None,
            busy: true,
            elapsed: Elapsed::new(Instant::now()),
            copied: false,
        }
    }

    /// The next step has begun.
    fn step(&mut self, stage: Stage) {
        (self.stage, self.kind) = (stage, Kind::Steps(stage));
    }

    /// Why the server can't be used yet. What was copied is still what the clipboard has when it is the same trouble.
    fn trouble(&mut self, trouble: Trouble) {
        self.copied &= matches!(&self.kind, Kind::Trouble(before) if *before == trouble);
        self.kind = Kind::Trouble(trouble);
    }

    fn details(&self) -> String {
        match &self.kind {
            Kind::Steps(stage) => {
                details(&self.server, &Standing::Waiting { stage: *stage, waited: &self.elapsed.words() })
            }
            Kind::Trouble(trouble) => {
                let (title, body) = trouble.words(&self.server);
                details(&self.server, &Standing::Failed { title, body: &body })
            }
        }
    }
}

/// A server whose identity isn't the one remembered, or isn't known yet.
pub(super) struct Trusting {
    api: Api,
    seen: Seen,
    offered: Offered,
    was: Option<Pin>,
    next: Next,
    /// This device has a sign-in for the server at this address, which waits for the answer.
    resuming: bool,
    busy: bool,
}

/// The boxes a code is typed in.
pub(super) struct Entering {
    pad: Pad,
    /// The server it is likely from, which the screen shows. All of them are asked.
    server: Option<String>,
    problem: Option<String>,
    busy: bool,
    /// The servers are being asked about the code.
    asking: Option<asking::Asking>,
}

/// Approving another device from this one.
pub(super) struct Approving {
    code: String,
    found: Option<PairingRequest>,
    /// What was typed of the PIN it shows.
    pin: String,
    /// The code made here, to type on the other device.
    made: Option<letting::Made>,
    /// The server wants the password again first.
    confirming: Option<letting::Confirming>,
    /// It is being chosen who such a code is for.
    whose: bool,
    /// Who the device can be signed in as: this person first. Empty until the server has said.
    accounts: Vec<Account>,
    chosen: usize,
    done: Option<bool>,
    problem: Option<String>,
    busy: bool,
}

impl Approving {
    fn new(code: String, problem: Option<String>) -> Self {
        Self {
            code,
            found: None,
            pin: String::new(),
            made: None,
            confirming: None,
            whose: false,
            accounts: Vec::new(),
            chosen: 0,
            done: None,
            problem,
            busy: false,
        }
    }

    /// Whom the server is asked to sign the device in as: `None` for the person who approves.
    fn whom(&self) -> Option<String> {
        self.accounts.get(self.chosen).filter(|_| self.chosen > 0).map(|account| account.id.clone())
    }

    fn names(&self) -> Vec<String> {
        let named = |(at, account): (usize, &Account)| {
            let name = account.display_name.as_deref().unwrap_or(&account.name);
            match account.role {
                _ if at == 0 => format!("{name} (you)"),
                AccountRole::Guest => format!("{name} (guest)"),
                _ => format!("{name} (kids)"),
            }
        };
        self.accounts.iter().enumerate().map(named).collect()
    }
}

/// The camera, while it is on the screen.
pub(super) struct Scanning {
    state: Starting,
    /// The last picture shown, and when something was last read from one.
    preview: Option<String>,
    looked: Option<Instant>,
    serial: u64,
    /// What is said of a code that was read and isn't one to follow.
    other: Option<String>,
    /// Opened to approve a device, not to add a server.
    approving: bool,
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
    /// Why, when it was last asked.
    trouble: Option<Trouble>,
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
    /// How each server draws its name, by its address, from those that proved who they are.
    pub(super) looks: HashMap<String, ServerName>,
    /// Servers that couldn't be taken off the list, for who is signed in there.
    staying: std::collections::HashSet<String>,
    camera: Option<Box<dyn Camera>>,
    sink: Option<CameraSink>,
    /// What is open over the sign-in screen or the list of servers.
    over: Option<Over>,
    /// The password or PIN that is typed can be read.
    shows_secret: bool,
    /// Since when servers are looked for, and what of it was said.
    looking: Option<Instant>,
    said_none: bool,
    /// The system doesn't let the app look for servers.
    denied: bool,
    /// The server of the list that was chosen last: the list opens on it.
    pub(super) chosen: Option<String>,
    /// When the kept sign-in was last noted as used.
    noted: Option<Instant>,
    said_found: std::collections::HashSet<String>,
    /// The profile that was picked, when it was asked for a code.
    picked: Option<Box<Picked>>,
    /// How many codes of an authenticator app were wrong, and whether a recovery code is typed instead.
    tries: u32,
    recovery: bool,
    /// How many sign-in codes typed here weren't taken, since the last that was.
    wrong_codes: u32,
    /// When a wrong code began to shake the boxes, and how far they are.
    shook: Option<Instant>,
    /// When something was last typed in the boxes of a code, and whether the caret was there when they were drawn.
    typed_at: Option<Instant>,
    caret_shown: bool,
    /// The boxes of a code were asked for from the list of servers.
    boxes_from_list: bool,
}

impl State {
    pub(super) fn new(folder: Option<&std::path::Path>) -> Self {
        Self { trusted: folder.map(Trusted::load).unwrap_or_default(), ..Self::default() }
    }

    /// The profile that was picked when a code was asked for, once.
    pub(super) fn take_picked(&mut self) -> Option<Box<Picked>> {
        self.picked.take()
    }

    /// The fingerprint of the server at an address, once it was trusted.
    pub(super) fn fingerprint<'a>(&'a self, book: &Book, server: Option<&str>) -> Option<&'a str> {
        let saved = book.list().iter().find(|saved| Some(saved.url.as_str()) == server)?;
        self.trusted.fingerprint(&saved.id)
    }

    /// The fingerprint of the server that is being signed in to, once it was trusted.
    fn print_of(&self, api: &Api) -> Option<String> {
        self.trusted.fingerprint(&api.identity()?.0).map(str::to_owned)
    }

    /// Whether a server of the list is being asked just now.
    pub(super) fn is_asked(&self, server: &str) -> bool {
        self.lost.get(server).is_some_and(|lost| lost.asking)
    }

    /// Whether a server of the list didn't answer when it was last asked.
    pub(super) fn is_down(&self, server: &str) -> bool {
        self.lost.get(server).is_some_and(|lost| lost.down)
    }

    /// Why the server didn't answer when it was last asked.
    pub(super) fn fault(&self, server: &str) -> Option<&Trouble> {
        self.lost.get(server).and_then(|lost| lost.trouble.as_ref())
    }

    /// The words of the way back over the list of servers, while there is one.
    /// Why a server wasn't taken off the list, when somebody tried.
    pub(super) fn stays(&self, server: &str) -> Option<String> {
        self.staying.contains(server).then(|| STAYS.to_owned())
    }

    pub(super) fn undo_words(&self) -> Option<String> {
        let undo = self.undo.as_ref()?;
        Some(match undo.removed.as_slice() {
            [one] => {
                format!("Removed {}", one.saved.shown())
            }
            many => format!("Removed {} servers", many.len()),
        })
    }
}

/// The picture for a server's badge: its logo when this device has it, or else WittyMediaServer's.
pub(super) fn badge_picture(artwork: &Artwork, server: Option<&str>) -> String {
    let own = server.and_then(|server| logo_peek(artwork, server));
    own.unwrap_or_else(|| crate::artwork::MARK.to_owned())
}

/// Where a server's logo is among the pictures, when this device has it.
pub(super) fn logo_peek(artwork: &Artwork, server: &str) -> Option<String> {
    let url = logo_url(server);
    artwork.pictures.contains(&url).then_some(url)
}

/// What came back to the screen from a thing that took time.
pub(super) enum Arrived {
    /// A server said what it is, or why it can't be used. It was asked at `asked`, and is at the address of `api`.
    Probed {
        asked: String,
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
    /// What was found about the server of a kept sign-in before its token is sent, and where it is now.
    Verified {
        kept: Kept,
        server: String,
        outcome: Outcome,
    },
    /// The same, asked again when the app came back to the front.
    Rechecked {
        kept: Kept,
        server: String,
        outcome: Outcome,
    },
    Redeemed {
        api: Api,
        result: Redeemed,
    },
    /// What one server said of a code that was typed.
    Asked {
        code: String,
        server: String,
        said: asking::Said,
    },
    Found {
        code: String,
        result: Result<PairingRequest, String>,
    },
    Answered {
        approved: bool,
        result: Answered,
    },
    /// Who another device can be signed in as.
    Accounts(Result<Vec<Account>, String>),
    /// A code to type on another device, or why there is none.
    Made(Result<witty_client_api::types::DeviceInvite, Answered>),
    /// Whether the password given again was right.
    Confirmed(Result<(), crate::ops::Why>),
    /// Which device used a code made here, if one did. `Err(true)` when the server doesn't know the code any more.
    CodeUsed {
        id: String,
        result: Result<Option<String>, bool>,
    },
    /// Whether the server at the address typed for one of the list is that one, and where it is.
    Edited {
        from: String,
        name: String,
        result: Result<String, String>,
    },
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
    /// The server has no picture of its own, or it isn't wanted.
    NoLogo {
        server: String,
    },
}

impl Client {
    // ---- reaching a server ------------------------------------------------------------------------------------

    /// Starts connecting to a server: asks what it is, checks it is the one remembered, then does `next`.
    pub(super) fn reach(&mut self, server: String, next: Next) {
        self.screen = Screen::Status(Box::new(Shown::new(server.clone(), Stage::Reaching, next.clone())));
        self.probe(server, next);
    }

    /// The server wasn't reached in any way: says so, with the way to try again.
    pub(super) fn reach_failed(&mut self, server: String, next: Next) {
        let mut shown = Shown::new(server, Stage::Reaching, next);
        (shown.busy, shown.due) = (false, None);
        shown.trouble(Trouble::Unreachable);
        self.screen = Screen::Status(Box::new(shown));
    }

    /// The identity the server of this address is kept with, when it has proved one.
    pub(super) fn known_as(&self, server: &str) -> Option<String> {
        self.book.list().iter().find(|saved| saved.url == server).map(|saved| saved.id.clone()).filter(|id| !id.is_empty())
    }

    /// The identities that are remembered.
    pub(super) fn connect_trusted(&self) -> Trusted {
        self.connect.trusted.clone()
    }

    fn probe(&mut self, server: String, next: Next) {
        self.work.start(move || {
            let (api, seen) = Api::reach(server.clone());
            Done::Connect(Box::new(Arrived::Probed { asked: server, api, seen, next }))
        });
    }

    /// The server's answer to what it is.
    fn probed(&mut self, asked: &str, api: Api, seen: Result<Seen, Trouble>, next: Next) {
        // The person went somewhere else while it was being asked.
        if !matches!(&self.screen, Screen::Status(shown) if shown.server == asked) {
            return;
        }
        let silent = matches!(seen, Err(Trouble::Unreachable | Trouble::Offline));
        if silent && self.away_rescue(asked, super::away::Why::Probe(next.clone())).is_ok() {
            return;
        }
        let Screen::Status(shown) = &mut self.screen else { return };
        // It sent the app to the same place over HTTPS: that is its address from here on.
        if asked != api.server() {
            api.server().clone_into(&mut shown.server);
            if address::normalise(&self.address).is_ok_and(|typed| typed == asked) {
                api.server().clone_into(&mut self.address);
            }
        }
        shown.busy = false;
        match seen {
            Err(trouble) => {
                shown.stage = Stage::Reaching;
                log::info!("{} can't be used yet: {trouble:?}", api.server());
                shown.due = trouble.is_temporary().then(|| shown.backoff.next(Instant::now()));
                shown.trouble(trouble);
            }
            Ok(seen) => {
                // After a trouble that passed, the steps start again, and so does their time.
                if matches!(shown.kind, Kind::Trouble(_)) {
                    (shown.elapsed, shown.copied) = (Elapsed::new(Instant::now()), false);
                }
                shown.backoff.reset();
                shown.due = None;
                shown.step(Stage::Identity);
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
                shown.trouble(Trouble::Said(words));
                return;
            }
        };
        match self.connect.trusted.check(&seen.id, &offered) {
            Verdict::Same => {
                self.proved_look(&api, &seen);
                let to = api.server().to_owned();
                let carried = self.server_moved(&seen.id, &to);
                // Its sign-in came along, and nobody typed another: that goes on.
                let typed = !self.name.trim().is_empty() || !self.password.is_empty();
                let next = if carried && next == Next::SignIn && !typed { Next::Resume(to) } else { next };
                self.go_on(api, next);
            }
            // The private connection it was reached by has proved which server it is.
            // Not when another server is known by this address: then a person looks at it first.
            Verdict::New if self.away_proves(api.server()) && self.known_as(api.server()).is_none_or(|id| id == seen.id) => {
                self.pin(&seen, &offered);
                self.proved_look(&api, &seen);
                self.go_on(api, next);
            }
            Verdict::New => {
                self.screen = Screen::Trust(Box::new(Trusting { api, seen, offered, was: None, next, resuming: false, busy: false }));
            }
            Verdict::Changed { was } => {
                let trusting = Trusting { api, seen, offered, was: Some(was), next, resuming: false, busy: false };
                self.screen = Screen::Trust(Box::new(trusting));
            }
        }
    }

    /// The server is the one to use: do what was asked of it.
    fn go_on(&mut self, api: Api, next: Next) {
        if let Screen::Status(shown) = &mut self.screen {
            shown.step(Stage::Entering);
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
            Next::Prove(code) => {
                let tv = self.tv;
                self.work.start(move || {
                    let mut api = api;
                    let result = api.prove(&code, tv);
                    Done::Connect(Box::new(Arrived::Redeemed { api, result }))
                });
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
        let (trusted, known) = (self.connect.trusted.clone(), self.known_as(&kept.server).unwrap_or_default());
        let (discovery, waker) = (self.discovery, self.waker.clone());
        self.work.start(move || {
            let (mut api, mut outcome) = verify(kept.server.clone(), &known, &trusted);
            // Nothing answers there: the server may have been given another address on this network.
            if matches!(outcome, Outcome::Silent(_))
                && let Some(url) = heard_at(&known, &kept.server, discovery, &waker)
            {
                let (there, found) = verify(url, &known, &trusted);
                // Anyone can announce an id: only one that proves it is the server is gone to.
                if matches!(found, Outcome::Fine) {
                    (api, outcome) = (there, found);
                }
            }
            Done::Connect(Box::new(Arrived::Verified { kept, server: api.server().to_owned(), outcome }))
        });
    }

    /// The app is at the front again: whatever answers at the server's address now has to prove it is still the server
    /// the sign-in is for.
    pub(super) fn recheck_server(&mut self) {
        if self.offline.is_some() {
            return;
        }
        let Some(server) = self.api.as_ref().map(|api| api.server().to_owned()) else { return };
        let Some(known) = self.known_as(&server) else { return };
        let Some(kept) = self.folder.as_deref().and_then(|folder| keep::load(folder, &server)) else { return };
        let trusted = self.connect.trusted.clone();
        self.work.start(move || {
            let (api, outcome) = verify(kept.server.clone(), &known, &trusted);
            Done::Connect(Box::new(Arrived::Rechecked { kept, server: api.server().to_owned(), outcome }))
        });
    }

    /// Only a server that isn't the one any more changes anything: silence is noticed by whatever asks next. The app
    /// lets go of the session, and goes on as it would have at a start.
    fn rechecked(&mut self, kept: Kept, server: String, outcome: Outcome, ask: &mut Ask) {
        if matches!(outcome, Outcome::Fine | Outcome::Silent(_))
            || self.api.as_ref().is_none_or(|api| api.server() != kept.server)
        {
            return;
        }
        self.api = None;
        self.reset_session();
        self.screen = Screen::Loading;
        self.downloads.set_account(Some(Who { server: kept.server.clone(), name: kept.name.clone() }), None);
        self.connect_finished(Arrived::Verified { kept, server, outcome }, ask);
    }

    // ---- what came back ----------------------------------------------------------------------------------------

    pub(super) fn connect_finished(&mut self, arrived: Arrived, ask: &mut Ask) {
        match arrived {
            Arrived::Probed { asked, api, seen, next } => self.probed(&asked, api, seen, next),
            Arrived::Identified { api, seen, offered, next } => self.identified(api, seen, offered, next),
            Arrived::Verified { mut kept, server, outcome } => match outcome {
                Outcome::Fine => {
                    // It is at the same place over HTTPS now, and what is kept for it is from here on.
                    if server != kept.server {
                        self.move_kept(&kept.server, &server);
                        self.address.clone_from(&server);
                        kept.server = server;
                        let who = Who { server: kept.server.clone(), name: kept.name.clone() };
                        self.downloads.set_account(Some(who), None);
                    }
                    self.ask_if_signed_in_now(kept);
                }
                Outcome::Silent(words) => {
                    let server = kept.server.clone();
                    if let Err(super::away::Why::Verify(_, words)) =
                        self.away_rescue(&server, super::away::Why::Verify(kept, words))
                    {
                        self.go_offline(words);
                    }
                }
                Outcome::Refused(words) => {
                    log::warn!("Not signing in to {}: {words}", kept.server);
                    self.go_offline(words);
                }
                Outcome::Ask { seen, offered, was, same } => {
                    let api = Api::new(kept.server.clone());
                    api.known(&seen.id, &seen.name);
                    // The sign-in is only for the server it was made for: another one is signed in to anew.
                    let next = if same { Next::Resume(kept.server) } else { Next::SignIn };
                    let trusting = Trusting { api, seen, offered, was, next, resuming: true, busy: false };
                    self.screen = Screen::Trust(Box::new(trusting));
                }
            },
            Arrived::Rechecked { kept, server, outcome } => self.rechecked(kept, server, outcome, ask),
            Arrived::Redeemed { api, result } => self.redeemed(api, result, ask),
            Arrived::Asked { code, server, said } => self.code_heard(&code, server, &said),
            Arrived::Found { code, result } => self.found(&code, result),
            Arrived::Answered { approved, result } => self.answered(approved, result),
            Arrived::Accounts(Ok(accounts)) => {
                if let Screen::Approve(approving) = &mut self.screen {
                    approving.accounts = accounts;
                }
            }
            // The device can still be signed in as the person who approves.
            Arrived::Accounts(Err(error)) => log::warn!("Whom this person looks after isn't known: {error}"),
            Arrived::Made(result) => self.made_code(result),
            Arrived::Confirmed(result) => self.confirmed(result),
            Arrived::CodeUsed { id, result } => self.code_used(&id, result, ask),
            Arrived::Edited { from, name, result } => self.edited(&from, &name, result, ask),
            Arrived::Listed { server, trouble } => {
                if let Some(lost) = self.connect.lost.get_mut(&server) {
                    lost.asking = false;
                    lost.tried = true;
                    lost.down = trouble.is_some();
                    lost.trouble = trouble;
                    lost.due = if lost.down { Some(lost.backoff.next(Instant::now())) } else { None };
                    if !lost.down {
                        lost.backoff.reset();
                    }
                }
            }
            Arrived::NoLogo { server } => self.artwork.remove(&logo_url(&server)),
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
        if matches!(result, Redeemed::Wrong | Redeemed::Used) {
            self.connect.shook = Some(Instant::now());
        }
        let words = match result {
            Redeemed::SignedIn => {
                self.finish(Done::SignedIn(Ok((api, SignIn::Done))), ask);
                self.connect.wrong_codes = 0;
                return self.signed_in_by(SIGNED_BY_CODE, ask);
            }
            Redeemed::Wrong => {
                self.connect.wrong_codes += 1;
                let tries = match self.connect.wrong_codes {
                    1 => String::new(),
                    wrong => format!(" That is {wrong} that didn't."),
                };
                format!("That code doesn't work.{tries} {}", asking::ASK_FOR_NEW)
            }
            Redeemed::Used => "That code was used already, or it ended just now. Ask for a new one: each works once, for ten minutes.".to_owned(),
            Redeemed::Lies => format!(
                "{} said it made this code and couldn't prove it. Nothing was given to it.",
                host_of(api.server())
            ),
            Redeemed::Slow => asking::SLOW_DOWN.to_owned(),
            Redeemed::Said(words) => words,
        };
        self.show_boxes(Some(api.server().to_owned()), Some(words));
    }

    /// Says how this device was signed in, once it is.
    pub(super) fn signed_in_by(&mut self, words: &str, ask: &mut Ask) {
        if self.api.is_none() {
            return;
        }
        ask.announce(words);
        // What is said of how the sign-in is kept matters more.
        if self.toast.is_none() {
            self.toast = Some((words.to_owned(), false, Instant::now() + TOAST));
        }
    }

    fn show_boxes(&mut self, server: Option<String>, problem: Option<String>) {
        self.connect.boxes_opened();
        let entering = Entering { pad: Pad::default(), server, problem, busy: false, asking: None };
        self.screen = Screen::Enter(Box::new(entering));
    }

    // ---- trusting a server ------------------------------------------------------------------------------------

    fn trust_pressed(&mut self) {
        let Screen::Trust(trusting) = std::mem::replace(&mut self.screen, Screen::Loading) else { return };
        let Trusting { api, seen, offered, next, resuming, .. } = *trusting;
        self.pin(&seen, &offered);
        if resuming && next == Next::SignIn {
            // Asked who it is again, then who's watching: nothing kept for the server that was here goes to this one.
            api.server().clone_into(&mut self.address);
            self.name.clear();
            self.password.clear();
            return self.sign_in();
        }
        self.proved_look(&api, &seen);
        self.screen = Screen::Status(Box::new(Shown::new(api.server().to_owned(), Stage::Entering, next.clone())));
        self.go_on(api, next);
    }

    /// Takes a server whose identity changed off this device altogether.
    fn forget_untrusted(&mut self) {
        let Screen::Trust(trusting) = &self.screen else { return };
        let (url, id) = (trusting.api.server().to_owned(), trusting.seen.id.clone());
        // The one kept for this address goes. What answers there may say it is another that is remembered, which stays.
        let mut list = self.book.list().iter();
        let saved = list.clone().find(|saved| saved.url == url).or_else(|| list.find(|saved| saved.id == id)).cloned();
        self.connect.trusted.forget(saved.as_ref().map_or(&id, |saved| &saved.id));
        if let Some(folder) = &self.folder {
            self.connect.trusted.save(folder);
        }
        if let Some(saved) = saved {
            self.forget_server(&saved);
        }
        self.choose_server();
    }

    // ---- typing and scanning a code ---------------------------------------------------------------------------

    /// The server a code is likely from: the address typed, the one the network showed, or the one used last.
    fn code_target(&self) -> Option<String> {
        address::normalise(&self.address)
            .ok()
            .or_else(|| self.found_servers().first().map(|found| found.url.clone()))
            .or_else(|| self.book.latest().map(|saved| saved.url.clone()))
    }

    fn open_enter(&mut self, problem: Option<String>) {
        // Back goes to where the boxes were asked from: the list of servers, or else the address form.
        match self.screen {
            Screen::Servers(_) => self.connect.boxes_from_list = true,
            Screen::Connect { .. } => self.connect.boxes_from_list = false,
            _ => {}
        }
        self.stop_camera();
        self.show_boxes(self.code_target(), problem);
    }

    fn pad_pressed(&mut self, name: &str, ask: &mut Ask) {
        let Screen::Enter(entering) = &mut self.screen else { return };
        if entering.busy {
            return;
        }
        entering.problem = None;
        self.connect.typed_at = Some(Instant::now());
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

    /// A keyboard's letter goes into the boxes wherever the highlight is. `false` when no code is being typed, or no
    /// code has that letter.
    pub(super) fn code_letter(&mut self, letter: char, ask: &mut Ask) -> bool {
        let Screen::Enter(entering) = &mut self.screen else { return false };
        if entering.busy || !entering.pad.push(letter) {
            return false;
        }
        entering.problem = None;
        self.connect.typed_at = Some(Instant::now());
        ask.announce(entering.pad.spoken());
        self.enter_if_full();
        true
    }

    /// The last letter makes the code ready, and it is sent at once.
    fn enter_if_full(&mut self) {
        let Screen::Enter(entering) = &mut self.screen else { return };
        if !entering.pad.full() || entering.busy {
            return;
        }
        let code = entering.pad.text().to_owned();
        self.ask_everywhere(code);
    }

    /// Acts on what was put in the field a server is added by, on the same ways and with the same questions as when it
    /// is scanned, pasted, opened or picked from the list. What isn't recognised does nothing.
    fn add_typed(&mut self, ask: &mut Ask) {
        let Screen::Servers(choosing) = &self.screen else { return };
        match crate::recognise::recognise(&choosing.typed) {
            Some(Recognised::Address(url)) => self.use_server(url),
            Some(Recognised::Code(link) | Recognised::Pairing(link)) => self.scanned(link),
            Some(Recognised::Invite(words)) => {
                if !self.away_invited(&words) {
                    self.away_offered(words, ask);
                }
            }
            Some(Recognised::File(path)) => self.inviting_open(Source::Path(path)),
            Some(Recognised::Refused(why)) => ask.announce(why.to_string()),
            None => {}
        }
    }

    /// Something was typed in the boxes, or the code to approve.
    pub(super) fn connect_typing(&mut self, field: NodeId, words: Option<&str>) -> bool {
        if let Screen::Servers(choosing) = &mut self.screen
            && field == NodeId::of(screens::ADD)
        {
            match words {
                Some(words) if choosing.typed.len() + words.len() <= crate::recognise::LONGEST => {
                    choosing.typed.extend(words.chars().filter(|char| !char.is_control()));
                }
                Some(_) => {}
                None => drop(choosing.typed.pop()),
            }
            return true;
        }
        if let Some(Over::Edit(editing)) = &mut self.connect.over {
            let Some(value) = editing.field(field) else { return false };
            match words {
                Some(words) => value.push_str(words),
                None => drop(value.pop()),
            }
            return true;
        }
        // A link that is pasted where a code or an address goes is followed.
        let takes_links = [reaching::BOXES, ADDRESS, reaching::APPROVE_CODE].map(NodeId::of);
        if takes_links.contains(&field) && words.is_some_and(|words| self.link_typed(words)) {
            return true;
        }
        if let Some(taken) = self.code_typing(field, words) {
            return taken;
        }
        if let Screen::Approve(approving) = &mut self.screen
            && approving.confirming.is_some()
        {
            let Some(value) = approving.confirm_field(field) else { return false };
            match words {
                Some(words) => value.push_str(words),
                None => drop(value.pop()),
            }
            return true;
        }
        match &mut self.screen {
            Screen::Enter(entering) if field == NodeId::of(reaching::BOXES) && !entering.busy => {
                entering.problem = None;
                self.connect.typed_at = Some(Instant::now());
                match words {
                    Some(words) => {
                        if entering.pad.paste(words) == 0 && words.chars().any(char::is_alphanumeric) {
                            entering.problem = Some(NO_SUCH_LETTER.into());
                        }
                    }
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
        self.show_approve(code.unwrap_or_default(), None);
        if has {
            self.find_device();
        }
    }

    /// The screen that approves another device, which asks the server who that device can be signed in as.
    fn show_approve(&mut self, code: String, problem: Option<String>) {
        self.screen = Screen::Approve(Box::new(Approving::new(code, problem)));
        if let Some(api) = self.api.clone() {
            self.work.start(move || Done::Connect(Box::new(Arrived::Accounts(api.looks_after()))));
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
        let (code, whom) = (approving.code.clone(), approving.whom().filter(|_| approve));
        self.work.start(move || {
            let result = api.answer_code(&request.id, &code, pin, approve, whom);
            Done::Connect(Box::new(Arrived::Answered { approved: approve, result }))
        });
    }

    /// Makes a code to type on the other device.
    fn make_code(&mut self) {
        let (Screen::Approve(approving), Some(api)) = (&mut self.screen, self.api.clone()) else { return };
        if approving.busy {
            return;
        }
        approving.problem = None;
        // Whoever looks after others says first who it is for.
        if approving.accounts.len() > 1 && !std::mem::replace(&mut approving.whose, true) {
            return;
        }
        approving.busy = true;
        let whom = approving.whom();
        self.work.start(move || Done::Connect(Box::new(Arrived::Made(api.make_code(whom)))));
    }

    fn answered(&mut self, approved: bool, result: Answered) {
        let Screen::Approve(approving) = &mut self.screen else { return };
        approving.busy = false;
        if result != Answered::Confirm {
            // The PIN is another one by the time it's typed again.
            approving.pin.clear();
        }
        match result {
            Answered::Done => approving.done = Some(approved),
            Answered::Confirm => approving.ask_password(letting::Then::Answer(approved)),
            Answered::Said(words) => approving.problem = Some(words),
        }
    }

    // ---- the code of a profile that signs in with two factors ---------------------------------------------------

    /// The profile that was picked signs in with a code as well. This device may be signed in as another one, which it
    /// stays until the code is right: so what was picked is kept, to ask for the same again.
    pub(super) fn wants_code(&mut self, api: Api, wrong: bool, picked: Box<Picked>) {
        if !picked.switching {
            self.name.clone_from(&picked.profiles[picked.at].name);
        }
        self.password.clear();
        self.code.clear();
        self.connect.picked = Some(picked);
        let problem = self.connect.tried(wrong);
        self.screen = Screen::Code { api, problem, busy: false };
    }

    /// The server didn't take the sign-in for another reason than the code.
    pub(super) fn code_failed(&mut self, words: String, picked: Box<Picked>) {
        if let Screen::Code { problem, busy, .. } = &mut self.screen {
            (*busy, *problem) = (false, Some(words));
            self.connect.picked = Some(picked);
        }
    }

    // ---- the camera ------------------------------------------------------------------------------------------

    /// Gives the app the camera this system has. `make` is given where the camera tells the app what happens.
    pub fn set_camera(&mut self, make: impl FnOnce(CameraSink) -> Box<dyn Camera>) {
        crate::connect::camera::HANDED_OVER.store(true, std::sync::atomic::Ordering::Relaxed);
        let sink = CameraSink::new(&self.waker);
        self.connect.camera = Some(make(sink.clone()));
        self.connect.sink = Some(sink);
    }

    pub(super) fn can_scan(&self) -> bool {
        self.connect.camera.is_some() && !self.tv
    }

    pub(super) fn open_scan(&mut self) {
        let state = if self.connect.camera.is_some() {
            Starting::Asking
        } else {
            Starting::Unavailable("This device has no camera the app can use. Type the code instead.".to_owned())
        };
        let approving = matches!(self.screen, Screen::Approve(_));
        let scanning = Scanning { state, preview: None, looked: None, serial: 0, other: None, approving };
        self.screen = Screen::Scan(Box::new(scanning));
        if let Some(camera) = &mut self.connect.camera {
            camera.start();
        }
    }

    pub(super) fn stop_camera(&mut self) {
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
                    let text = scan::read(&frame);
                    if text.as_deref().is_some_and(|text| self.away_scanned(text)) {
                        ask.refresh();
                        return;
                    }
                    // The screen is taken hold of again: the look above had all of the app.
                    let Screen::Scan(scanning) = &mut self.screen else { return };
                    if text.as_deref().is_some_and(|text| witty_away::looks_like(text) && self.api.is_none()) {
                        self.stop_camera();
                        self.away_invited(&text.unwrap_or_default());
                        return;
                    }
                    match text.map(|text| scan::parse_code(&text)) {
                        Some(Some(link)) => self.scanned(link),
                        // Said once: the camera sees the same code in every picture.
                        Some(None) if scanning.other.as_deref() != Some(NOT_OURS) => {
                            scanning.other = Some(NOT_OURS.to_owned());
                            ask.announce(NOT_OURS);
                        }
                        _ => {}
                    }
                }
            }
            ask.refresh();
        }
    }

    /// A QR code was read. Signed in, it is a device to approve; not, it is a server to connect to.
    pub(super) fn scanned(&mut self, link: Link) {
        self.stop_camera();
        if let Some(api) = &self.api {
            if link.server.as_deref().is_none_or(|server| server == api.server()) {
                return self.open_approve(Some(link.code));
            }
            let approving = match &self.screen {
                Screen::Approve(_) => true,
                Screen::Scan(scanning) => scanning.approving,
                _ => false,
            };
            if approving {
                let words = "That code is for another server than the one you are signed in to.".to_owned();
                return self.show_approve(String::new(), Some(words));
            }
            // Anywhere else it adds that server, with the same trust question as any new one.
            self.name.clear();
            self.password.clear();
            self.connect.chosen.clone_from(&link.server);
        }
        let Some(server) = link.server else {
            // A code alone doesn't say which server it is from: all of them are asked, as for one that is typed.
            self.open_enter(None);
            if let Screen::Enter(entering) = &mut self.screen {
                entering.pad.paste(&link.code);
            }
            return self.enter_if_full();
        };
        self.address.clone_from(&server);
        self.reach(server, Next::Prove(link.code));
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
                let trouble = Api::reach(server.clone()).1.err();
                Done::Connect(Box::new(Arrived::Listed { server, trouble }))
            });
        }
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
            let picture = std::fs::read(file).ok().and_then(|bytes| decode_logo(&bytes, 128));
            Done::Connect(Box::new(Arrived::Logo { server, picture }))
        });
    }

    /// The server's own mark is a picture: it is fetched when it has changed from the one kept, and kept for each server
    /// apart, so the next start shows it before the server has answered.
    /// `own`: whether the owner's picture is wanted. When WittyMediaServer's logo was chosen, a kept one makes way.
    pub(super) fn fetch_logo(&mut self, own: bool) {
        let (Some(api), Some(folder)) = (self.api.clone(), self.folder.clone()) else { return };
        let server = api.server().to_owned();
        // The one that was kept shows until the server has another.
        self.logo_wanted(&server);
        self.work.start(move || {
            let at = keep::server_folder(&folder, &server);
            let tag_file = at.join("logo.tag");
            let have = std::fs::read_to_string(&tag_file).ok().filter(|tag| !tag.is_empty());
            let answer = if own { api.logo(have.as_deref()) } else { Ok(Logo::None) };
            let picture = match answer {
                Ok(Logo::New(bytes, tag)) => {
                    let picture = decode_logo(&bytes, 128);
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
                    return Done::Connect(Box::new(Arrived::NoLogo { server }));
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
        let folder = self.folder.clone();
        let may_go = |saved: &Saved| folder.as_deref().is_none_or(|folder| keep::may_go(folder, &saved.url));
        let (servers, staying): (Vec<Saved>, Vec<Saved>) = servers.into_iter().partition(may_go);
        for saved in &staying {
            self.book.restore(saved.clone());
        }
        self.connect.staying = staying.into_iter().map(|saved| saved.url).collect();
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
            let going: Vec<(&str, &str)> =
                removed.iter().map(|removed| (removed.saved.url.as_str(), removed.saved.id.as_str())).collect();
            // If the app stops before the way back closes, the removal stands at the next start.
            if let Ok(bytes) = serde_json::to_vec(&going)
                && let Err(error) = std::fs::write(folder.join(PENDING), bytes)
            {
                log::warn!("What is being removed wasn't noted: {error}");
            }
        }
        let long = if crate::device::assisted() { UNDO_FOR_ASSISTED } else { UNDO_FOR };
        self.connect.undo = Some(Undo { removed, until: Instant::now() + long });
    }

    /// The removal can't be taken back any more: what was kept for those servers goes.
    pub(super) fn finish_removal(&mut self) {
        let Some(undo) = self.connect.undo.take() else { return };
        for removed in undo.removed {
            self.forget_server(&removed.saved);
            self.connect.lost.remove(&removed.saved.url);
            if let Some(kept) = removed.kept {
                self.tell_forgotten(kept, removed.saved.id);
            }
        }
        if let Some(folder) = &self.folder {
            drop(std::fs::remove_file(folder.join(PENDING)));
        }
    }

    /// Command or Control with Z, on the list of servers. `false` when there is nothing to take back there.
    pub(super) fn undo_key(&mut self, ask: &mut Ask) -> bool {
        if !matches!(self.screen, Screen::Servers(_)) || self.connect.undo.is_none() {
            return false;
        }
        self.undo_removal();
        ask.refresh();
        true
    }

    /// Puts the servers that were just taken off back, with their sign-ins.
    fn undo_removal(&mut self) {
        let Some(undo) = self.connect.undo.take() else { return };
        for removed in undo.removed {
            let (url, id) = (removed.saved.url.clone(), removed.saved.id.clone());
            self.book.restore(removed.saved);
            // Another server was signed in to at this address meanwhile: the old sign-in isn't for that one.
            if self.known_as(&url).unwrap_or_default() != id {
                continue;
            }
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
        if let Ok(going) = serde_json::from_slice::<Vec<(String, String)>>(&bytes) {
            for (url, id) in going {
                let kept = keep::load(&folder, &url);
                self.downloads.forget_server(&url);
                self.away_forget(&url);
                keep::forget_server(&folder, &url);
                if let Some(kept) = kept {
                    self.tell_forgotten(kept, id);
                }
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
        if self.over_pressed(name, ask) || self.code_pressed(name, ask) {
            return true;
        }
        match name {
            screens::RETRY if on_status => self.retry_now(),
            reaching::TRUST => self.trust_pressed(),
            reaching::FORGET => self.forget_untrusted(),
            reaching::ENTER_CODE => self.open_enter(None),
            reaching::SCAN => self.open_scan(),
            pairing_screen::AGAIN => self.new_code(),
            pairing_screen::PASSWORD => self.screen = Screen::Connect { problem: None, busy: false },
            reaching::SECURE => self.try_secure(),
            reaching::COPY => self.copy_details(ask),
            reaching::CHECK => self.open_diagnostics(crate::diagnostics::Page::Check),
            reaching::LOGS => self.open_logs_folder(),
            screens::ADD | screens::ADD_GO => self.add_typed(ask),
            reaching::BROWSER => self.open_in_browser(ask),
            screens::GET_SERVER => {
                if let Err(why) = witty_shell::system::open_link(screens::SERVER_PAGE) {
                    log::warn!("The browser couldn't be opened: {why}");
                    ask.announce("The browser couldn't be opened");
                }
            }
            screens::KEYS => self.keys_sheet = true,
            screens::LEGAL_HIDE | screens::LEGAL_SHOW => {
                let mut prefs = self.prefs.clone();
                prefs.legal_folded = (name == screens::LEGAL_HIDE).then_some(true);
                self.keep_prefs(prefs, ask);
            }
            reaching::BOXES | reaching::EDIT_NAME | reaching::EDIT_ADDRESS => {}
            reaching::EDIT_SAVE => self.save_edited(ask),
            reaching::PASTE => self.paste_code(ask),
            reaching::APPROVE_FIND => self.find_device(),
            reaching::APPROVE_YES => self.answer_device(true),
            reaching::APPROVE_NO => self.answer_device(false),
            reaching::APPROVE_MAKE => self.make_code(),
            reaching::APPROVE_PASSWORD | reaching::APPROVE_TWO | reaching::APPROVE_CONFIRM => self.confirm_letting(),
            reaching::APPROVE_PIN => {}
            reaching::CONTINUE => drop(self.connect_back()),
            screens::UNDO_REMOVE => self.undo_removal(),
            _ if name.starts_with(reaching::APPROVE_WHO) => {
                if let (Screen::Approve(approving), Some(at)) =
                    (&mut self.screen, screens::numbered_by(name, reaching::APPROVE_WHO))
                    && at < approving.accounts.len()
                {
                    approving.chosen = at;
                }
            }
            _ if name.starts_with(reaching::PAD) => self.pad_pressed(name, ask),
            _ => return false,
        }
        true
    }

    /// The same server over HTTPS, instead of plain HTTP that would leave the home network.
    fn try_secure(&mut self) {
        let Screen::Status(shown) = &self.screen else { return };
        let Some(secure) = address::secured(&shown.server) else { return };
        let next = shown.next.clone();
        self.address.clone_from(&secure);
        self.reach(secure, next);
    }

    /// Puts what happened on the clipboard, and says so only when it is there.
    fn copy_details(&mut self, ask: &mut Ask) {
        let Screen::Status(shown) = &mut self.screen else { return };
        match crate::diagnostics::outside::get().copy(&shown.details()) {
            Ok(()) => {
                shown.copied = true;
                ask.announce("Copied");
            }
            Err(why) => {
                log::warn!("The clipboard wouldn't take the words: {why}");
                ask.announce("It couldn't be copied");
            }
        }
    }

    /// Opens the server's own page in the browser, where setting it up or finishing an update is done.
    fn open_in_browser(&mut self, ask: &mut Ask) {
        let Screen::Status(shown) = &self.screen else { return };
        if let Err(why) = witty_shell::system::open_link(&shown.server) {
            log::warn!("The browser couldn't be opened: {why}");
            ask.announce("The browser couldn't be opened");
        }
    }

    /// Whether whoever is looking asked for less motion.
    fn stands_still(&self) -> bool {
        self.viewport.as_ref().is_none_or(|viewport| viewport.comfort.reduce_motion)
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
        if self.connect.over.take().is_some() {
            return true;
        }
        // From the password to what it was asked for.
        if let Screen::Approve(approving) = &mut self.screen
            && approving.confirming.take().is_some()
        {
            (approving.busy, approving.problem) = (false, None);
            return true;
        }
        // From who a code is for, to the code.
        if let Screen::Approve(approving) = &mut self.screen
            && approving.made.is_none()
            && std::mem::take(&mut approving.whose)
        {
            return true;
        }
        self.leave_letting();
        let from_trust = matches!(self.screen, Screen::Trust(_));
        match &self.screen {
            Screen::Status(_) | Screen::Trust(_) | Screen::Enter(_) | Screen::Scan(_) | Screen::Approve(_) => {}
            _ => return false,
        }
        self.stop_camera();
        if matches!(self.screen, Screen::Scan(_)) && self.away_scan_left() {
            return true;
        }
        if self.api.is_some() {
            self.settle();
        } else if (from_trust && !self.book.list().is_empty())
            || (matches!(self.screen, Screen::Enter(_)) && self.connect.boxes_from_list)
        {
            self.choose_server();
        } else {
            self.screen = Screen::Connect { problem: None, busy: false };
        }
        true
    }

    /// A kept sign-in ends when it hasn't been used for long, so its use is noted now and then while the app is open.
    fn note_use(&mut self, now: Instant) {
        let (Some(api), Some(folder)) = (&self.api, &self.folder) else {
            self.connect.noted = None;
            return;
        };
        if self.connect.noted.is_none_or(|noted| now.duration_since(noted) >= NOTE_EVERY) {
            self.connect.noted = Some(now);
            keep::used(folder, api.server());
        }
    }

    /// The camera, the lost servers and the way back are looked after in the window's own time.
    pub(super) fn connect_wake(&mut self, ask: &mut Ask) {
        self.camera_heard(ask);
        self.shaking(ask);
        self.boxes_wake(ask);
        self.letting_wake(ask);
        self.listing();
        self.say_found(ask);
        let now = Instant::now();
        self.note_use(now);
        if self.connect.undo.as_ref().is_some_and(|undo| undo.until <= now) {
            self.finish_removal();
            ask.refresh();
        }
        // A server that isn't ready is asked again by itself, at the moment its wait ends.
        let still = self.stands_still();
        let Screen::Status(shown) = &mut self.screen else { return };
        // The time on the screen is another one once a second, and only then is it drawn again.
        if matches!(shown.kind, Kind::Steps(_)) {
            if !still {
                ask.refresh();
            }
            let slow = shown.elapsed.slow();
            if shown.elapsed.tick(now) {
                ask.refresh();
                if !slow && shown.elapsed.slow() {
                    ask.announce(reaching::SLOW);
                }
            }
        }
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
            Screen::Status(shown) if matches!(shown.kind, Kind::Steps(_)) => {
                Some(if self.stands_still() { shown.elapsed.due() } else { Instant::now() + reaching::TURN })
            }
            Screen::Status(shown) if !shown.busy => shown.due,
            Screen::Servers(_) => {
                let turns = !self.stands_still() && self.connect.lost.values().any(|lost| lost.asking);
                let turn = turns.then(|| Instant::now() + reaching::TURN);
                self.connect.looked_at().into_iter().chain(turn).min()
            }
            _ => None,
        };
        let lost = matches!(self.screen, Screen::Servers(_))
            .then(|| {
                self.connect.lost.values().filter(|lost| !lost.asking && lost.down).filter_map(|lost| lost.due).min()
            })
            .flatten();
        status
            .into_iter()
            .chain(lost)
            .chain(self.boxes_alarm())
            .chain(self.letting_alarm())
            .chain(self.connect.shakes())
            .chain(self.connect.undo.as_ref().map(|undo| undo.until))
            .min()
    }

    /// What is on the screen for connecting.
    pub(super) fn connect_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let scene = self.connect_screen(viewport, text);
        reaching::fits(viewport, before, scene)
    }

    fn connect_screen(&mut self, viewport: &Viewport, text: &mut Text) -> Scene {
        let comfort = viewport.comfort;
        let server = match &self.screen {
            Screen::Status(shown) => Some(shown.server.clone()),
            Screen::Trust(trusting) => Some(trusting.api.server().to_owned()),
            Screen::Enter(entering) => entering.server.clone(),
            _ => None,
        };
        if let Some(server) = &server {
            self.logo_wanted(server);
        }
        let mut face = self.face_of(server.as_deref().unwrap_or_default());
        let name = face.name.clone();
        match &self.screen {
            Screen::Status(shown) => {
                let server = shown.server.as_str();
                let brand = &face;
                let updated = format!("{name} was just updated");
                let mut words;
                let lost;
                let from_away = self.away_says(server);
                let steps = reaching::Steps {
                    first: shown.next.first_step(),
                    stage: shown.stage,
                    last: shown.next.last_step(),
                    server,
                    secure: from_away.is_some() || server.starts_with("https://"),
                    failed: matches!(shown.kind, Kind::Trouble(_)),
                    turn: (!comfort.reduce_motion).then(|| reaching::turn(shown.elapsed.since())),
                };
                let (clock, spoken) = (shown.elapsed.words(), shown.elapsed.spoken());
                let what = match &shown.kind {
                    Kind::Steps(_) => reaching::What::Steps {
                        from_away,
                        elapsed: (&clock, &spoken),
                        slow: shown.elapsed.slow(),
                    },
                    Kind::Trouble(trouble) => {
                        words = trouble.words(server);
                        let waits = matches!(trouble, Trouble::Updating | Trouble::UpdateWaiting);
                        // Both are finished in a browser, which a phone opens from the code.
                        let setup = matches!(trouble, Trouble::SetupNeeded { .. } | Trouble::UpdateWaiting);
                        let again = match trouble {
                            Trouble::AppTooOld
                            | Trouble::NotAServer
                            | Trouble::PublicPlain
                            | Trouble::Elsewhere(_)
                            | Trouble::Certificate(_) => None,
                            _ if waits => Some("Check now"),
                            _ => Some("Try again"),
                        };
                        if *trouble == Trouble::UpdateWaiting {
                            words.0 = &updated;
                        }
                        // One that was used before is only out of sight.
                        let known = self.book.list().iter().find(|saved| saved.url == server);
                        lost = known.filter(|_| *trouble == Trouble::Unreachable).map(|saved| {
                            let when = Some(Book::reached(saved, now())).filter(|when| !when.is_empty());
                            let when = when.map(|when| format!(" {when}.")).unwrap_or_default();
                            (
                                format!("Lost contact with {}", saved.shown()),
                                format!("Nothing answers at {server}.{when} Check that the server is on, and that this device is on its network. It opens by itself as soon as it answers."),
                            )
                        });
                        let (title, body) =
                            lost.as_ref().map_or((words.0, words.1.as_str()), |(title, body)| (title.as_str(), body.as_str()));
                        reaching::What::Trouble(reaching::Trouble {
                            title,
                            body,
                            code: setup.then_some(server),
                            browser: setup && witty_shell::system::can_open(),
                            again,
                            secure: *trouble == Trouble::PublicPlain,
                            by_itself: shown.due.is_some(),
                            busy: shown.busy,
                            no_steps: matches!(trouble, Trouble::SetupNeeded { .. }),
                            can_show_logs: self.folder.is_some()
                                && crate::diagnostics::outside::get().can_show_folder(),
                        })
                    }
                };
                let copy = crate::diagnostics::outside::get()
                    .can_copy()
                    .then_some(if shown.copied { "Copied" } else { "Copy details" });
                let view = reaching::Status { brand, steps, what, copy };
                screens::own(&comfort, &self.theme, text, |theme, text| reaching::status(viewport, theme, text, &view))
            }
            Screen::Trust(trusting) => {
                let was = trusting.was.as_ref().map(|pin| pin.fingerprint.as_str());
                // It isn't trusted yet: its name is said plainly, and its colours and mark aren't shown as if it were.
                if !trusting.seen.name.is_empty() {
                    face = Face::new(trusting.seen.name.clone(), None, None, &self.page_theme);
                }
                let view = reaching::Trust {
                    brand: &face,
                    server: trusting.api.server(),
                    fingerprint: &trusting.offered.fingerprint,
                    was,
                    resuming: trusting.resuming,
                    busy: trusting.busy,
                };
                screens::own(&comfort, &self.theme, text, |theme, text| reaching::trust(viewport, theme, text, &view))
            }
            Screen::Enter(entering) => {
                let aside = self.connect.aside(comfort.reduce_motion);
                let boxes = entering.pad.boxes();
                let spoken = entering.pad.spoken();
                let view = reaching::Enter {
                    brand: &face,
                    fingerprint: self.connect.fingerprint(&self.book, server.as_deref()),
                    boxes: &boxes,
                    spoken: &spoken,
                    aside,
                    caret: self.connect.caret(comfort.reduce_motion),
                    problem: entering.problem.as_deref(),
                    busy: entering.busy,
                };
                screens::own(&comfort, &self.theme, text, |theme, text| reaching::enter(viewport, theme, text, &view))
            }
            Screen::Approve(approving) => {
                let step = match (&approving.done, &approving.found) {
                    _ if approving.confirming.is_some() => Step::Confirm {
                        password: approving.confirming.as_ref().map_or("", |confirming| &confirming.password),
                        secrecy: self.connect.secrecy(),
                        code: approving.confirming.as_ref().and_then(|confirming| confirming.code.as_deref()),
                    },
                    _ if approving.made.is_some() => approving.made.as_ref().map_or(Step::Whose, |made| Step::Made {
                        code: &made.code,
                        minutes: made.minutes,
                        used_by: made.used_by.as_deref(),
                        over: made.over,
                    }),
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
                    (None, None) if approving.whose => Step::Whose,
                    (None, None) => Step::Code { value: &approving.code },
                };
                let view = reaching::Approve {
                    step,
                    whom: &approving.names(),
                    chosen: approving.chosen,
                    problem: approving.problem.as_deref(),
                    busy: approving.busy,
                };
                screens::own(&comfort, &self.theme, text, |theme, text| reaching::approve(viewport, theme, text, &view))
            }
            Screen::Scan(scanning) => {
                let state = match &scanning.state {
                    Starting::Asking => ScanState::Starting,
                    Starting::Looking => ScanState::Looking,
                    Starting::Unavailable(why) => ScanState::Unavailable(why),
                };
                let view = reaching::Scan { preview: scanning.preview.as_deref(), state, other: scanning.other.as_deref() };
                screens::own(&comfort, &self.theme, text, |theme, text| reaching::scan(viewport, theme, text, &view))
            }
            _ => unreachable!("only the screens of connecting come here"),
        }
    }

    /// How a server looks on the screens of connecting: as it was called here, or as it says itself, or where it is.
    pub(super) fn face_of(&self, server: &str) -> Face {
        let saved = self.book.list().iter().find(|saved| saved.url == server);
        let look = self.connect.looks.get(server).or_else(|| saved?.look.as_ref());
        let name = match saved {
            Some(saved) => saved.shown(),
            None => {
                let own = look.map(|look| look.name.trim()).filter(|name| !name.is_empty());
                own.map_or_else(|| host_of(server), str::to_owned)
            }
        };
        Face::new(name, look, logo_peek(&self.artwork, server), &self.page_theme)
    }

    /// The server a sign-in screen is about, once this device knows it, with the fingerprint it was trusted with.
    pub(super) fn signing(&mut self) -> Option<(Face, Option<String>, servers::Reach)> {
        let (server, print) = match &self.screen {
            Screen::Connect { .. } => {
                let typed = address::normalise(&self.address).ok()?;
                if !self.connect.looks.contains_key(&typed) && !self.book.list().iter().any(|saved| saved.url == typed) {
                    return None;
                }
                let print = self.connect.fingerprint(&self.book, Some(typed.as_str())).map(str::to_owned);
                (typed, print)
            }
            Screen::Who { api, .. } => (api.server().to_owned(), self.connect.print_of(api)),
            Screen::Secret(asking) => (asking.api.server().to_owned(), self.connect.print_of(&asking.api)),
            _ => return None,
        };
        self.logo_wanted(&server);
        Some((self.face_of(&server), print, self.reach_now(&server)))
    }

    /// The server's name as it draws it, from the server itself: the sign-in screens and the list show it from here on.
    pub(super) fn looks_like(&mut self, server: &str, look: &ServerName) {
        self.connect.looks.insert(server.to_owned(), look.clone());
        if self.book.looks(server, look)
            && let Some(folder) = &self.folder
        {
            self.book.save(folder);
        }
    }

    /// The same, from what a server said of itself before the sign-in. Only one that proved who it is is taken at its word.
    fn proved_look(&mut self, api: &Api, seen: &Seen) {
        if let Some(look) = &seen.look {
            self.looks_like(api.server(), look);
        }
    }
}
