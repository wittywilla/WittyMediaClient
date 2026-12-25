//! Invitations, in the app: a file that was opened, waiting to be let in, the code this device shows, making and taking
//! back invitations, and setting up a television. Each has its part of the connection helper, which runs only while its
//! page is on the screen. What a person has to say yes to is decided in `crate::away::{opening, showing, giving}`.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use witty_client_api::types::P2pInvitation;

use super::*;
use crate::api::Answered;
use crate::away::giving::{self, Code, Giving, Step};
use crate::away::helper::{Answer, Gift, Heard, Helper};
use crate::away::invite_pages::{Line, Made, Opened as Page};
use crate::away::making;
use crate::away::opening::{self, Entry, Offer, Pass, Said, Used};
use crate::away::showing::{self, Showing, Taken};
use crate::screens::face::Face;
use crate::settings::Item;

/// How often the list is asked for while its page is open: somebody may stand there with a number.
const LOOK: Duration = Duration::from_secs(10);

/// Where an invitation's file is.
pub(in crate::app) enum Source {
    Path(PathBuf),
    /// One the system handed over without a path.
    Handed(String),
    Bytes(Vec<u8>),
}

/// A file as it was read, with its bytes.
pub(in crate::app) enum Read {
    Locked(Arc<wittyrelay_file::Locked>, Vec<u8>),
    Open(Box<wittyrelay_file::Contents>, Vec<u8>),
    /// A locked one that was opened, with the password that did it.
    Unlocked(Box<wittyrelay_file::Contents>, String),
}

pub(in crate::app) enum Arrived {
    /// The file with this number was read or opened, or why not. `true` when another password may do.
    Read(u64, Result<Read, (String, bool)>),
    /// A file was chosen.
    Chosen(Result<Vec<u8>, String>),
    List(Result<Vec<P2pInvitation>, String>),
    Made(Result<Box<Made>, String>),
    /// An invitation was taken back, or somebody answered, and what is said of it.
    Done(Result<&'static str, String>),
    /// What was made for the television with this number.
    ForTv(u64, Result<Gift, String>),
    /// The locked file that a phone handed this television was opened, or wasn't.
    Handed(Arc<()>, Result<showing::Offered, String>),
    /// What the server said to that television's code.
    Asked(u64, Result<(), String>),
}

struct Shows {
    /// None once it ended.
    helper: Option<Helper>,
    key: Key,
    state: Showing,
}

/// A server is shown an invitation. Nothing of it is kept before the server has said yes.
struct Asking {
    helper: Helper,
    key: Key,
    pass: Pass,
    /// The address the server will go by here.
    address: String,
    entry: Entry,
    until: Instant,
}

struct Gives {
    helper: Helper,
    state: Giving,
    proof: Proof,
    number: u64,
}

struct File {
    page: Page,
    locked: Option<Arc<wittyrelay_file::Locked>>,
    /// The file itself, for a television.
    bytes: Vec<u8>,
    /// What opened it, where it is locked. Empty otherwise.
    password: String,
    number: u64,
}

impl File {
    /// What a television is handed of it: nothing before it was read, or opened with its password.
    fn gift(self) -> Option<Gift> {
        matches!(self.page, Page::Offer { .. }).then(|| Gift {
            file: STANDARD.encode(&self.bytes),
            password: self.password,
            ..Gift::default()
        })
    }
}

#[derive(Default)]
pub(super) struct Inviting {
    file: Option<File>,
    asking: Option<Asking>,
    shows: Option<Shows>,
    gives: Option<Gives>,
    /// The person's own file, for the television that is being set up.
    own: Option<Gift>,
    /// What the camera read from a television.
    read: Option<Code>,
    list: Option<Vec<P2pInvitation>>,
    listed: Option<Instant>,
    hidden: bool,
    /// Counts files and televisions, so that an answer for one that is over isn't taken for the next.
    count: u64,
}

/// The line of the page that this is.
pub(super) fn line_of(view: &mut View, line: Line) -> &mut String {
    match line {
        Line::Unlock => &mut view.file_password,
        Line::Name => &mut view.form.name,
        Line::Own => &mut view.form.own,
        Line::Number => &mut view.number,
    }
}

fn read(source: Source) -> Result<Read, (String, bool)> {
    use std::io::Read as _;
    let bytes = match source {
        Source::Bytes(bytes) => Ok(bytes),
        Source::Handed(url) => witty_player::handed_bytes(&url, wittyrelay_file::MOST as u64 + 1),
        Source::Path(path) => std::fs::File::open(path).and_then(|file| {
            let mut bytes = Vec::new();
            // One byte over the limit is enough to know that it is no invitation.
            file.take(wittyrelay_file::MOST as u64 + 1).read_to_end(&mut bytes).map(|_| bytes)
        }),
    };
    let bytes = bytes.map_err(|error| (format!("That file can't be read: {error}"), false))?;
    match wittyrelay_file::open(&bytes) {
        Ok(wittyrelay_file::Opened::Locked(locked)) => Ok(Read::Locked(Arc::new(locked), bytes)),
        Ok(wittyrelay_file::Opened::Open(contents)) => Ok(Read::Open(contents, bytes)),
        Err(bad) => Err((bad.to_string(), false)),
    }
}

/// Makes what a television is handed: an invitation of its own, or where Away from home is off a code to sign in with at
/// the server's address.
fn gift(api: &Api, enabled: bool, proof: &Proof, name: String) -> Result<Gift, String> {
    if enabled {
        let body = making::for_tv(proof.user_id.clone(), &proof.password, &proof.two_factor_code);
        let made = api.make_invitation_file(&body).map_err(|failed| failed.words)?;
        return Ok(Gift { file: made.file.expose().to_owned(), ..Gift::default() });
    }
    let address = api.server().to_owned();
    if !address::at_home(&address) || away::only_away(&address) {
        return Err(
            "The TV can't use this server's address. Turn on Away from home on the server, then try again.".into()
        );
    }
    let mut made = api.make_code(proof.user_id.clone());
    if made == Err(Answered::Confirm) {
        if proof.password.is_empty() {
            return Err("The server wants your password first. Choose who the TV signs in as again.".into());
        }
        api.confirm(&proof.password, &proof.two_factor_code).map_err(|why| why.words)?;
        made = api.make_code(proof.user_id.clone());
    }
    match made {
        Ok(invite) => Ok(Gift { address, code: invite.code, server: name, ..Gift::default() }),
        Err(Answered::Said(words)) => Err(words),
        Err(_) => Err("The server made no code for the TV. Try again.".into()),
    }
}

impl Inviting {
    /// What the page that is open holds, its title, and the button that has the focus first where that isn't the first.
    pub(super) fn page(&self, view: &View, cx: &Cx<'_>) -> (Vec<Item>, &'static str, Option<Asked>) {
        use crate::away::showing::Now;
        let (shows, gives) = (self.shows.as_ref().map(|one| &one.state), self.gives.as_ref().map(|one| &one.state));
        let file = self.file.as_ref().map(|file| &file.page);
        let mut starts = invite_pages::starts_on(shows, gives, file);
        if view.what == For::Invite {
            starts = self.list.as_deref().and_then(|list| invite_pages::starts_on_waiting(view, list));
        }
        // What asks something is a page of its own: a press meant for what was there before must not answer it.
        let title = match view.what {
            For::Code => match shows.map(|showing| &showing.now) {
                Some(Now::Compare { .. }) => "Is it the same on your phone?",
                Some(Now::Offer { said: None, .. }) => "Connect to this server?",
                Some(Now::Offer { .. }) => "Setting up this device",
                Some(Now::Over) => "The code has ended",
                _ => pages::title(view),
            },
            For::Give => match gives.map(|giving| &giving.step) {
                Some(Step::Compare { .. }) => "Is it the same on the TV?",
                Some(Step::Looking) => "Finding the TV",
                Some(Step::Done) => "The TV is ready",
                Some(Step::Failed(_)) => "The TV isn't set up",
                Some(_) => "Setting up the TV",
                None => pages::title(view),
            },
            For::File => match file {
                Some(Page::Offer { .. }) => "Connect to this server?",
                Some(Page::Refused(_)) => "This file can't be used",
                _ => pages::title(view),
            },
            For::Asking => match self.asking.as_ref().map(|asking| &asking.entry) {
                Some(Entry::Waiting(_)) => "Waiting to be let in",
                Some(Entry::Failed { .. }) => "Not connected",
                _ => pages::title(view),
            },
            For::Invite if view.made.is_some() => "Your invitation",
            _ => pages::title(view),
        };
        let items = match view.what {
            For::Settings => pages::settings(view, cx),
            // Drawn as steps, all of these: `screens::reaching::from_away`.
            For::Reaching | For::Joining => Vec::new(),
            For::Code => shows.map(invite_pages::code).unwrap_or_default(),
            For::File => file.map(|file| invite_pages::opened(file, view, cx)).unwrap_or_default(),
            For::Asking => {
                self.asking.as_ref().map(|one| invite_pages::asking(&one.entry, &one.pass.from)).unwrap_or_default()
            }
            For::Invite => invite_pages::invite(view, cx, self.list.as_deref()),
            For::Give => invite_pages::give(gives, view, cx, self.own.is_some()),
        };
        (items, title, starts)
    }
}

impl Client {
    fn inviting_on(&self) -> Option<For> {
        if let Screen::Away(over) = &self.screen { Some(over.view.what) } else { None }
    }

    /// Lets go of what has no page on the screen any more: a device is found only while it shows its code, and nothing is
    /// asked of a server that nobody waits for.
    pub(super) fn inviting_tidy(&mut self) {
        let (on, scans) = (self.inviting_on(), matches!(self.screen, Screen::Scan(_)));
        if !scans {
            self.away.scanning = None;
        }
        let scanning = self.away.scanning.is_some();
        let state = &mut self.away.inviting;
        let found = state.shows.is_some() || state.gives.is_some();
        state.file.take_if(|_| on != Some(For::File));
        state.asking.take_if(|_| on != Some(For::Asking));
        state.shows.take_if(|_| on != Some(For::Code));
        if on != Some(For::Give) {
            if let Some(gives) = state.gives.take() {
                gives.helper.stop();
            }
            if !scanning {
                (state.own, state.read) = (None, None);
            }
        }
        if on != Some(For::Invite) {
            state.list = None;
            if state.listed.take().is_some() {
                crate::picker::tidy(self.folder.as_deref());
            }
        }
        if found && state.shows.is_none() && state.gives.is_none() {
            crate::system::nearby(false);
        }
    }

    pub(super) fn inviting_alarm(&self) -> Option<Instant> {
        let state = &self.away.inviting;
        let on = self.inviting_on();
        let left = (state.file.is_some() && on != Some(For::File))
            || (state.asking.is_some() && on != Some(For::Asking))
            || (state.shows.is_some() && on != Some(For::Code))
            || (state.gives.is_some() && on != Some(For::Give))
            || (state.listed.is_some() && on != Some(For::Invite));
        let asking = state.asking.as_ref().filter(|asking| asking.entry == Entry::Reaching).map(|asking| asking.until);
        let list = state.listed.filter(|_| on == Some(For::Invite) && !state.hidden).map(|at| at + LOOK);
        left.then(Instant::now).into_iter().chain(asking).chain(list).min()
    }

    /// The app was put away or is there again. A television that nobody looks at isn't found by anyone.
    pub(super) fn inviting_shown(&mut self, shown: bool) {
        self.away.inviting.hidden = !shown;
        if self.tv && self.inviting_on() == Some(For::Code) {
            if shown {
                self.inviting_show_code();
            } else {
                self.away.inviting.shows = None;
                crate::system::nearby(false);
            }
        }
    }

    pub(super) fn inviting_wake(&mut self, ask: &mut Ask) {
        self.inviting_tidy();
        while let Some(heard) = self.away.inviting.asking.as_ref().and_then(|asking| asking.helper.heard()) {
            self.inviting_answered(heard, ask);
            ask.refresh();
        }
        while let Some(heard) = self.away.inviting.shows.as_ref().and_then(|shows| shows.helper.as_ref()?.heard()) {
            self.inviting_told(heard, ask);
            ask.refresh();
        }
        while let Some(heard) = self.away.inviting.gives.as_ref().and_then(|gives| gives.helper.heard()) {
            self.inviting_gives(heard, ask);
            ask.refresh();
        }
        let now = Instant::now();
        if let Some(asking) = &mut self.away.inviting.asking
            && asking.entry == Entry::Reaching
            && asking.until <= now
        {
            let words = away::refusal("unreachable");
            ask.announce(words.clone());
            asking.entry = Entry::Failed { words, again: true };
            ask.refresh();
        }
        let due = self.away.inviting.listed.is_some_and(|at| at + LOOK <= now) && !self.away.inviting.hidden;
        // Not while something on the page is about to be decided: its buttons stay where they are.
        let still = matches!(&self.screen, Screen::Away(over) if over.view.what == For::Invite
            && !over.view.busy && over.view.ending.is_none() && over.view.answering.is_none());
        if due {
            self.away.inviting.listed = Some(now);
            if still {
                self.inviting_list();
            }
        }
    }

    /// The servers this device has used, to compare one in an invitation with.
    fn inviting_used(&self) -> Vec<Used> {
        let one = |saved: &servers::Saved| Used {
            name: saved.shown(),
            id: self.away_known(&saved.url).map(|known| known.server_id).filter(|id| !id.is_empty()),
        };
        self.book.list().iter().map(one).collect()
    }

    /// The address a server will go by here: its own at home, the one it has here already, or a name made of its ID. It
    /// never takes the place of another server, whatever an invitation says. `None` when there is none it can have.
    fn inviting_place(&self, server: &str, home: Option<String>) -> Option<String> {
        let free = |url: &String| {
            self.away_known(url).is_none_or(|known| known.server_id.is_empty() || known.server_id == server)
        };
        let same = |url: &String| self.away_known(url).is_some_and(|known| known.server_id == server);
        let used = self.book.list().iter().map(|saved| saved.url.clone()).find(same);
        home.filter(free).or(used).or_else(|| Some(away::address_of(server)).filter(free))
    }

    // ---- A file, and being let in -------------------------------------------------------------------------------------

    /// An invitation's file was opened, dropped or chosen. It is only read: nothing in it is contacted.
    pub(in crate::app) fn inviting_open(&mut self, source: Source) {
        let state = &mut self.away.inviting;
        state.count += 1;
        let number = state.count;
        state.file =
            Some(File { page: Page::Reading, locked: None, bytes: Vec::new(), password: String::new(), number });
        self.away_open(For::File);
        self.away_work(move |_| super::Arrived::Inviting(Arrived::Read(number, read(source))));
    }

    fn inviting_unlock(&mut self) {
        let Screen::Away(over) = &self.screen else { return };
        let password = over.view.file_password.clone();
        let Some(file) = &mut self.away.inviting.file else { return };
        let (Some(locked), Page::Locked { wrong, working }) = (file.locked.clone(), &mut file.page) else { return };
        if *working || password.is_empty() {
            return;
        }
        (*wrong, *working) = (None, true);
        let number = file.number;
        self.away_work(move |_| {
            let opened = locked.unlock(&password).map(|contents| Read::Unlocked(Box::new(contents), password));
            let again = |bad: wittyrelay_file::Bad| (bad.to_string(), bad == wittyrelay_file::Bad::Password);
            super::Arrived::Inviting(Arrived::Read(number, opened.map_err(again)))
        });
    }

    fn inviting_read(&mut self, number: u64, read: Result<Read, (String, bool)>, ask: &mut Ask) {
        let used = self.inviting_used();
        let Some(file) = self.away.inviting.file.as_mut().filter(|file| file.number == number) else { return };
        let offered = |contents: Box<wittyrelay_file::Contents>| match Offer::new(*contents, &used) {
            Ok(offer) => Page::Offer { offer: Box::new(offer) },
            Err(words) => Page::Refused(words),
        };
        file.page = match read {
            Ok(Read::Locked(locked, bytes)) => {
                (file.locked, file.bytes) = (Some(locked), bytes);
                Page::Locked { wrong: None, working: false }
            }
            Ok(Read::Open(contents, bytes)) => {
                file.bytes = bytes;
                offered(contents)
            }
            Ok(Read::Unlocked(contents, password)) => {
                (file.locked, file.password) = (None, password);
                offered(contents)
            }
            Err((words, true)) => Page::Locked { wrong: Some(words), working: false },
            Err((words, false)) => Page::Refused(words),
        };
        if matches!(file.page, Page::Refused(_)) {
            (file.locked, file.bytes, file.password) = (None, Vec::new(), String::new());
        }
        match &file.page {
            Page::Refused(words) | Page::Locked { wrong: Some(words), .. } => ask.announce(words.clone()),
            _ => {}
        }
        if !matches!(file.page, Page::Locked { .. })
            && let Screen::Away(over) = &mut self.screen
        {
            over.view.file_password.clear();
        }
    }

    /// The person said yes to the file that is open.
    fn inviting_accept(&mut self) {
        if self.api.is_some() || !matches!(&self.away.inviting.file, Some(File { page: Page::Offer { .. }, .. })) {
            return;
        }
        if let Some(File { page: Page::Offer { offer, .. }, .. }) = self.away.inviting.file.take()
            && let Some(pass) = offer.accept()
        {
            self.inviting_ask(pass, None);
        }
    }

    /// Shows a server an invitation. `home` is its address at home, where the invitation has one.
    fn inviting_ask(&mut self, pass: Pass, home: Option<String>) {
        let made =
            self.inviting_place(&pass.server, home).ok_or_else(|| "That invitation can't be used here.".to_owned());
        match made.and_then(|address| new_key().map(|key| (address, key))) {
            Ok((address, key)) => {
                let waker = self.waker.clone();
                let helper = Helper::enter(&key, &pass.server, &pass.addrs, move || waker.wake());
                let until = Instant::now() + PATIENCE;
                self.away.inviting.asking = Some(Asking { helper, key, pass, address, entry: Entry::Reaching, until });
                self.away_open(For::Asking);
            }
            Err(words) => {
                self.away_put_away();
                self.screen = Screen::Connect { problem: Some(words), busy: false };
            }
        }
    }

    fn inviting_answered(&mut self, heard: Heard, ask: &mut Ask) {
        let platform = device::platform(self.tv);
        let Some(asking) = &mut self.away.inviting.asking else { return };
        let failed = |words: &str| Entry::Failed { words: words.into(), again: true };
        let entry = match heard {
            Heard::Ready {} => return asking.helper.enrol(&asking.pass.secret, device::name(), platform),
            Heard::Enrol(answer) => match opening::answered(answer) {
                Said::In { code, addrs } => return self.inviting_in(code, addrs),
                Said::Entry(entry) => entry,
            },
            Heard::Error { fatal: true, .. } => {
                failed("This device couldn't start the connection. Close the app, then open it again.")
            }
            Heard::Over if !matches!(asking.entry, Entry::Failed { .. }) => failed("The connection ended. Try again."),
            _ => return,
        };
        if asking.entry == entry {
            return;
        }
        match &entry {
            Entry::Waiting(number) => {
                let number: Vec<String> = number.chars().map(String::from).collect();
                ask.announce(format!("Read this number to {}: {}", asking.pass.from, number.join(" ")));
            }
            Entry::Failed { words, .. } => ask.announce(words.clone()),
            Entry::Reaching => {}
        }
        asking.entry = entry;
    }

    /// The server let this device in. Only now are the key and the way to the server kept, and it signs in with the code
    /// it was given, over the connection that proves the server's ID.
    fn inviting_in(&mut self, code: String, addrs: Vec<String>) {
        let Some(Asking { helper, key, pass, address, .. }) = self.away.inviting.asking.take() else { return };
        drop(helper);
        let addrs = if addrs.is_empty() { pass.addrs } else { addrs };
        self.inviting_redeem(address, key, pass.server, addrs, code);
    }

    fn inviting_redeem(&mut self, address: String, key: Key, server_id: String, addrs: Vec<String>, code: String) {
        let before = self.away_known(&address).unwrap_or_default();
        let known = Known { server_id, addrs, on: true, relays: before.relays, port: before.port };
        self.away_keep_key(&address, &key);
        self.away_remember(&address, &known);
        self.address.clone_from(&address);
        self.away_put_away();
        self.away_start(&address, &key, &known, Why::Probe(Next::Redeem(code)));
        self.away_open(For::Joining);
    }

    fn inviting_again(&mut self) {
        let Some(asking) = self.away.inviting.asking.take() else { return };
        // The server never saw it, so it is as good as it was.
        if matches!(asking.entry, Entry::Failed { again: true, .. }) {
            let address = Some(asking.address);
            self.inviting_ask(asking.pass, address);
        }
    }

    /// An invite's link was scanned, typed or pasted. `false` when the words are something else.
    pub(in crate::app) fn away_invited(&mut self, words: &str) -> bool {
        if self.api.is_some() || !witty_away::looks_like(words) {
            return false;
        }
        self.screen = Screen::Connect { problem: None, busy: false };
        let Some(invite) = witty_away::invite(words) else {
            let words = "That invite can't be read. Ask for a new one.".to_owned();
            self.screen = Screen::Connect { problem: Some(words), busy: false };
            return true;
        };
        // The link is a way in, and has done its job.
        self.address.clear();
        let home = invite.home.as_ref().and_then(|(url, _)| address::normalise(url).ok());
        let from = "whoever sent you the invite".to_owned();
        let pass =
            Pass { server: invite.server, name: String::new(), from, addrs: invite.addrs, secret: invite.secret };
        self.inviting_ask(pass, home);
        true
    }

    /// Being let in is drawn as steps while the server is reached. `None` when that isn't what is on the screen.
    pub(super) fn inviting_steps(&self, viewport: &Viewport, text: &mut Text) -> Option<Scene> {
        let asking = self.away.inviting.asking.as_ref().filter(|asking| asking.entry == Entry::Reaching)?;
        if self.inviting_on() != Some(For::Asking) {
            return None;
        }
        let name = if asking.pass.name.is_empty() { "Your server".to_owned() } else { asking.pass.name.clone() };
        let brand = Face::new(name, None, None, &self.page_theme);
        let view = reaching::FromAway { brand: &brand, way: Way::Finding, failed: None };
        Some(screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            reaching::from_away(viewport, theme, text, &view)
        }))
    }

    // ---- This device shows a code -------------------------------------------------------------------------------------

    fn inviting_show_code(&mut self) {
        // The one before ends first: two would be found at once.
        self.away.inviting.shows = None;
        self.away_open(For::Code);
        let mut state = Showing::default();
        let key = match new_key() {
            Ok(key) => key,
            Err(words) => {
                (state.now, state.problem) = (showing::Now::Over, words);
                Key { text: String::new(), id: String::new() }
            }
        };
        let waker = self.waker.clone();
        let helper = (!key.text.is_empty()).then(|| {
            crate::system::nearby(true);
            Helper::join(&key, device::name(), device::platform(self.tv), move || waker.wake())
        });
        self.away.inviting.shows = Some(Shows { helper, key, state });
    }

    fn inviting_told(&mut self, heard: Heard, ask: &mut Ask) {
        let used = self.inviting_used();
        let Some(shows) = &mut self.away.inviting.shows else { return };
        let spelled = |words: &str| {
            let letters: Vec<String> = words.chars().filter(char::is_ascii_alphanumeric).map(String::from).collect();
            letters.join(" ")
        };
        let new = matches!(heard, Heard::Code { .. });
        let next = shows.state.heard(heard, &used);
        match &shows.state.now {
            showing::Now::Code if new => {
                ask.announce(format!("The code is {}", spelled(&shows.state.code)));
            }
            showing::Now::Compare { picture, digits } => {
                ask.announce(format!("Does your phone show {}, {}?", crate::words::tr(picture), spelled(digits)));
            }
            _ if !shows.state.problem.is_empty() => ask.announce(shows.state.problem.clone()),
            _ => {}
        }
        if matches!(shows.state.now, showing::Now::Over) && matches!(next, showing::Next::Nothing) {
            shows.helper = None;
        }
        match next {
            showing::Next::Nothing => {}
            showing::Next::Refuse => {
                if let Some(helper) = &shows.helper {
                    helper.answer(false);
                }
            }
            showing::Next::Open(locking) => self.away_work(move |_| {
                let mark = locking.mark.clone();
                super::Arrived::Inviting(Arrived::Handed(mark, locking.open()))
            }),
            showing::Next::Go(taken) => {
                self.away.inviting.shows = None;
                crate::system::nearby(false);
                match taken {
                    Taken::File(pass) => self.inviting_ask(pass, None),
                    Taken::Home { address, code } => {
                        self.away_put_away();
                        self.address.clone_from(&address);
                        self.reach(address, Next::Prove(code));
                    }
                }
            }
            showing::Next::Joined(answer) => self.inviting_joined(answer, ask),
        }
    }

    fn inviting_handed(&mut self, mark: &Arc<()>, offered: Result<showing::Offered, String>, ask: &mut Ask) {
        let Some(shows) = &mut self.away.inviting.shows else { return };
        if let showing::Next::Refuse = shows.state.opened(mark, offered) {
            if let Some(helper) = &shows.helper {
                helper.answer(false);
            }
            ask.announce(shows.state.problem.clone());
        }
    }

    /// A server took the code that was typed there.
    fn inviting_joined(&mut self, answer: Answer, ask: &mut Ask) {
        let place = answer.ok && !answer.code.is_empty() && witty_away::server_id(&answer.server_id).is_some();
        let place = place.then(|| self.inviting_place(&answer.server_id, None)).flatten();
        let Some(shows) = &mut self.away.inviting.shows else { return };
        shows.helper = None;
        let Some(address) = place else {
            shows.state.problem = showing::refused(&answer);
            return ask.announce(shows.state.problem.clone());
        };
        let key = shows.key.clone();
        self.away.inviting.shows = None;
        crate::system::nearby(false);
        self.inviting_redeem(address, key, answer.server_id, answer.addrs, answer.code);
    }

    // ---- Setting up a television --------------------------------------------------------------------------------------

    /// The camera read something: a television's code is taken here, and nowhere else. `false` when it isn't one.
    pub(in crate::app) fn away_scanned(&mut self, read: &str) -> bool {
        let Some(code) = Code::scanned(read) else { return false };
        if self.api.is_none() && self.away.inviting.own.is_none() {
            return false;
        }
        self.stop_camera();
        match self.away.scanning.take() {
            Some(over) => self.screen = Screen::Away(over),
            None => {
                self.settle();
                self.away_do(Asked::SetUpTv);
            }
        }
        if let Screen::Away(over) = &mut self.screen {
            over.view.code = code.code().to_owned();
            over.view.note = None;
        }
        self.away.inviting.read = Some(code);
        true
    }

    /// Back from the camera that was opened for a television's code: to that screen. `false` when it wasn't.
    pub(in crate::app) fn away_scan_left(&mut self) -> bool {
        let Some(over) = self.away.scanning.take() else { return false };
        self.screen = Screen::Away(over);
        true
    }

    fn inviting_find(&mut self) {
        let Screen::Away(over) = &self.screen else { return };
        let typed = over.view.code.clone();
        if over.view.what != For::Give || typed.chars().count() != pages::CODE {
            return;
        }
        let own = self.away.inviting.own.is_some();
        let enabled = self.away.info.as_ref().is_some_and(|info| info.enabled);
        if !own && (self.api.is_none() || self.away.info.is_none()) {
            return;
        }
        let Some(proof) = self.away_proof(Some(typed.clone())) else { return };
        // What was scanned also says where the television is, as long as its code wasn't changed since.
        let scanned = self.away.inviting.read.take().filter(|read| read.code() == typed);
        let code = scanned.unwrap_or(Code::Typed(typed));
        let waker = self.waker.clone();
        crate::system::nearby(true);
        let helper = Helper::give(&code, move || waker.wake());
        self.away.inviting.count += 1;
        let number = self.away.inviting.count;
        let state = Giving::new(enabled && !own);
        self.away.inviting.gives = Some(Gives { helper, state, proof, number });
    }

    fn inviting_gives(&mut self, heard: Heard, ask: &mut Ask) {
        let Some(gives) = &mut self.away.inviting.gives else { return };
        let next = gives.state.heard(heard);
        match &gives.state.step {
            Step::Compare { picture, digits } => {
                let digits: Vec<String> = digits.chars().map(String::from).collect();
                let words = (crate::words::tr(picture), digits.join(" "));
                ask.announce(format!("Does {} show {}, {}?", gives.state.name, words.0, words.1));
            }
            Step::Handed => ask.announce("Now choose Connect on the TV."),
            Step::Done => ask.announce(format!("{} is set up.", gives.state.name)),
            Step::Failed(words) => ask.announce(words.clone()),
            _ => {}
        }
        if gives.state.over() {
            crate::system::nearby(false);
        }
        self.inviting_next(next);
    }

    fn inviting_next(&mut self, next: giving::Next) {
        let enabled = self.away.info.as_ref().is_some_and(|info| info.enabled);
        let own = self.away.inviting.own.clone();
        let name = self.api.as_ref().map(|api| self.face_of(api.server()).name).unwrap_or_default();
        let Some(gives) = &self.away.inviting.gives else { return };
        let (number, proof) = (gives.number, gives.proof.clone());
        let missing = || "Sign in again, then set up the TV.".to_owned();
        match (next, own) {
            (giving::Next::Nothing, _) => {}
            (giving::Next::Make, Some(gift)) => self.inviting_made(number, Ok(gift)),
            (giving::Next::Make, None) => self.away_work(move |api| {
                let made = api.ok_or_else(missing).and_then(|api| gift(api, enabled, &proof, name));
                super::Arrived::Inviting(Arrived::ForTv(number, made))
            }),
            (giving::Next::Ask, _) => self.away_work(move |api| {
                let asked = api.ok_or_else(missing);
                let asked = asked.and_then(|api| api.join_from_away(&proof).map(drop).map_err(|failed| failed.words));
                super::Arrived::Inviting(Arrived::Asked(number, asked))
            }),
        }
    }

    fn inviting_made(&mut self, number: u64, made: Result<Gift, String>) {
        let Some(gives) = self.away.inviting.gives.as_mut().filter(|gives| gives.number == number) else { return };
        gives.proof = Proof::default();
        match gives.state.made(made) {
            Some(gift) => {
                gives.helper.hand(&gift);
                // A password is held only until it is handed over.
                if !gift.password.is_empty() {
                    gives.state.spent = true;
                    self.away.inviting.own = None;
                }
            }
            None => gives.helper.stop(),
        }
    }

    // ---- Inviting somebody --------------------------------------------------------------------------------------------

    fn inviting_list(&mut self) {
        self.away.inviting.listed = Some(Instant::now());
        self.away_ask(|api| super::Arrived::Inviting(Arrived::List(api.invitations().map_err(|failed| failed.words))));
    }

    fn inviting_file(&mut self) {
        let Screen::Away(over) = &self.screen else { return };
        let form = &over.view.form;
        let administrator = self.api.as_ref().is_some_and(Api::admin) && over.view.whose == 0;
        let Some(proof) = self.away_proof(None) else { return };
        let body = form.request(administrator, proof.user_id, &proof.password, &proof.two_factor_code);
        let body = match body {
            Ok(body) => body,
            Err(words) => {
                if let Screen::Away(over) = &mut self.screen {
                    over.view.busy = false;
                    over.view.note = Some(Note { words: words.into(), bad: true });
                }
                return;
            }
        };
        let own = form.lock(administrator) == making::Lock::Own;
        self.away_ask(move |api| {
            let made = api.make_invitation_file(&body).map_err(|failed| failed.words);
            let made = made.and_then(|made| {
                let file =
                    STANDARD.decode(made.file.expose()).map_err(|_| "The server's file can't be read.".to_owned())?;
                Ok(Box::new(Made {
                    file_name: making::file_name(&made.file_name),
                    file,
                    password: made.file_password.map(|password| password.expose().to_owned()),
                    own,
                    until: made.until,
                    saved: false,
                }))
            });
            super::Arrived::Inviting(Arrived::Made(made))
        });
    }

    fn inviting_save(&mut self) {
        let folder = self.folder.clone();
        let Screen::Away(over) = &mut self.screen else { return };
        let Some(made) = &mut over.view.made else { return };
        match crate::picker::save(folder.as_deref(), &made.file_name, &made.file) {
            Ok(saved) => {
                made.saved |= saved;
                over.view.leaving &= !saved;
                over.view.note = saved.then(|| Note { words: "Saved".into(), bad: false });
            }
            Err(words) => over.view.note = Some(Note { words, bad: true }),
        }
    }

    pub(super) fn inviting_arrived(&mut self, arrived: Arrived, ask: &mut Ask) {
        match arrived {
            Arrived::Read(number, read) => self.inviting_read(number, read, ask),
            Arrived::Chosen(Ok(bytes)) => self.inviting_open(Source::Bytes(bytes)),
            Arrived::Chosen(Err(words)) => self.away_say(&words, true, ask),
            Arrived::List(Ok(list)) => {
                if self.away.inviting.listed.is_some() {
                    self.away.inviting.list = Some(list);
                }
            }
            Arrived::List(Err(words)) => {
                log::info!("No list of invitations: {words}");
                if self.away.inviting.listed.is_some() && self.away.inviting.list.is_none() {
                    self.away_say(&words, true, ask);
                }
            }
            Arrived::Made(Ok(made)) => {
                if let Screen::Away(over) = &mut self.screen
                    && over.view.what == For::Invite
                {
                    let view = &mut over.view;
                    (view.password, view.second) = (String::new(), String::new());
                    view.form.own.clear();
                    (view.made, view.leaving, view.fresh) = (Some(*made), false, true);
                    ask.announce("The file is ready");
                }
            }
            Arrived::Done(Ok(words)) => {
                if let Screen::Away(over) = &mut self.screen {
                    let view = &mut over.view;
                    (view.ending, view.answering) = (None, None);
                    view.number.clear();
                }
                self.away_say(words, false, ask);
                self.inviting_list();
                self.away_lists();
            }
            Arrived::Made(Err(words)) | Arrived::Done(Err(words)) => self.away_say(&words, true, ask),
            Arrived::ForTv(number, made) => self.inviting_made(number, made),
            Arrived::Handed(mark, offered) => self.inviting_handed(&mark, offered, ask),
            Arrived::Asked(number, asked) => {
                if let Some(gives) = self.away.inviting.gives.as_mut().filter(|gives| gives.number == number) {
                    gives.proof = Proof::default();
                    gives.state.asked(asked);
                }
            }
        }
    }

    /// Enter in one of the lines.
    pub(super) fn inviting_entered(&mut self, line: Line) {
        match line {
            Line::Unlock => self.inviting_unlock(),
            Line::Own => self.away_do(Asked::MakeFile),
            Line::Number => {
                if matches!(&self.screen, Screen::Away(over) if over.view.number.len() == 6) {
                    self.away_do(Asked::LetIn);
                }
            }
            Line::Name => {}
        }
    }

    /// Asks the server for something about an invitation, and says `words` once it is done.
    fn inviting_tell(
        &self,
        words: &'static str,
        ask: impl FnOnce(&Api) -> Result<(), crate::api::Failed> + Send + 'static,
    ) {
        self.away_ask(move |api| {
            super::Arrived::Inviting(Arrived::Done(ask(api).map(|()| words).map_err(|failed| failed.words)))
        });
    }

    pub(super) fn inviting_do(&mut self, what: Asked) {
        // The pages that belong to no other are opened over whatever is there.
        match what {
            Asked::ShowCode => return self.inviting_show_code(),
            Asked::OpenFile => return self.inviting_choose(),
            Asked::InvitePage => {
                crate::picker::tidy(self.folder.as_deref());
                self.away_open(For::Invite);
                self.away_learn();
                self.away_lists();
                return self.inviting_list();
            }
            Asked::SetUpTv | Asked::GiveFile => {
                let state = &mut self.away.inviting;
                if what == Asked::GiveFile {
                    state.own = state.file.take().and_then(File::gift);
                }
                state.read = None;
                if let Some(gives) = state.gives.take() {
                    gives.helper.stop();
                }
                self.away_open(For::Give);
                self.away_learn();
                return self.away_lists();
            }
            _ => {}
        }
        let Screen::Away(over) = &mut self.screen else { return };
        let view = &mut over.view;
        match what {
            Asked::Leave => drop(self.away_back()),
            Asked::LeaveFile => {
                (view.made, view.leaving, view.fresh) = (None, false, true);
                crate::picker::tidy(self.folder.as_deref());
                self.inviting_list();
            }
            Asked::Unlock => self.inviting_unlock(),
            Asked::Accept => self.inviting_accept(),
            Asked::Again => self.inviting_again(),
            Asked::Answer(ok) => {
                if let Some(shows) = &mut self.away.inviting.shows
                    && let (Some(ok), Some(helper)) = (shows.state.answer(ok), &shows.helper)
                {
                    helper.answer(ok);
                }
            }
            Asked::Hours(hours) => view.form.hours = hours,
            Asked::Uses(uses) => view.form.uses = uses,
            Asked::Asks(asks) => view.form.asks = asks,
            Asked::Lock(lock) => view.form.choose(lock),
            Asked::MakeFile => self.inviting_file(),
            Asked::SaveFile => self.inviting_save(),
            Asked::Answering(who) => {
                view.number.clear();
                view.answering = who;
            }
            Asked::LetIn => {
                let number = view.number.clone();
                match view.answering.clone().filter(|_| number.len() == 6) {
                    Some((one, device)) => {
                        self.inviting_tell("It is in", move |api| api.answer_waiting(&one, device, Some(number)));
                    }
                    None => view.busy = false,
                }
            }
            Asked::TurnAway(one, device) => {
                self.inviting_tell("Turned away", move |api| api.answer_waiting(&one, device, None));
            }
            Asked::Ending(ending) => view.ending = ending,
            Asked::End { id, devices } => {
                self.inviting_tell("Taken back", move |api| api.end_invitation(&id, devices));
            }
            Asked::EndAll => self.inviting_tell("All taken back", Api::end_invitations),
            Asked::Find => self.inviting_find(),
            Asked::Same(same) => {
                let Some(gives) = &mut self.away.inviting.gives else { return };
                let next = gives.state.compared(same);
                if !same {
                    gives.helper.stop();
                }
                self.inviting_next(next);
            }
            _ => {}
        }
    }

    fn inviting_choose(&mut self) {
        let (tell, waker, turn) = (self.work.sender(), self.waker.clone(), self.away.turn);
        crate::picker::invitation(Box::new(move |chosen| {
            let chosen = match chosen {
                Ok(None) => return,
                Ok(Some(bytes)) => Ok(bytes),
                Err(words) => Err(words),
            };
            let arrived = Box::new(super::Arrived::Inviting(Arrived::Chosen(chosen)));
            if tell.send(Done::Away(turn, arrived)).is_ok() {
                waker.wake();
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::away::opening::tests::{file, key, opened};

    #[test]
    fn a_television_is_handed_only_a_file_that_is_open_to_this_phone() {
        let held = |page| File { page, locked: None, bytes: vec![1, 2, 3], password: "made up".into(), number: 1 };
        assert!(held(Page::Reading).gift().is_none());
        assert!(held(Page::Locked { wrong: None, working: false }).gift().is_none());
        assert!(held(Page::Refused("No.".into())).gift().is_none());
        let offer = Box::new(opened(&file(&key(1), None), &[]).ok().expect("an offer"));
        let gift = held(Page::Offer { offer }).gift().expect("a gift");
        assert_eq!((gift.file.as_str(), gift.password.as_str()), ("AQID", "made up"));
    }
}
