//! What the app does with the diagnostics: opening their screen over wherever it was, reading the log, running the connection
//! check, copying and sharing, and what is sent to the server when the person agreed. What each page holds is
//! `diagnostics::pages`; the words of the log, the check and the reports are `diagnostics` itself.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::diagnostics::pages::{self, Cx};
use crate::diagnostics::{self, Choices, Do, Page as DiagPage, View, What, crash, logfile, outside, reports};
use crate::settings::{self, Act, Press};
use crate::settings_screens::{self, Show};

/// The diagnostics screen, and the screen it is over, which Back goes to.
pub(super) struct Looking {
    view: View,
    under: Screen,
}

/// What the diagnostics keep in the app between screens.
pub(super) struct Diag {
    choices: Choices,
    /// How many times the running check changed: a screen that is showing it draws again when this moves.
    ticks: Arc<AtomicU32>,
}

impl Diag {
    pub(super) fn new(folder: Option<&std::path::Path>) -> Self {
        let choices = Choices::load(folder);
        reports::set_agreed(choices.send_reports == Some(true));
        Self { choices, ticks: Arc::new(AtomicU32::new(0)) }
    }
}

/// How much of the log goes in a part sent to the server: under what the server keeps of one report.
const PART: usize = 3_800;

impl Client {
    /// Opens the help and diagnostics over what is on the screen, at a page. Other screens (the connect screen, a failed page)
    /// call this to offer the way in.
    pub(crate) fn open_diagnostics(&mut self, page: DiagPage) {
        if let Screen::Diagnostics(looking) = &mut self.screen {
            looking.view.go(page);
        } else {
            let under = std::mem::replace(&mut self.screen, Screen::Loading);
            // A television has nobody beside it to open them for.
            let mut view = View::new(page);
            view.details = self.tv;
            self.screen = Screen::Diagnostics(Box::new(Looking { view, under }));
        }
        self.diag_load();
    }

    /// A route that is the diagnostics. `true` when it was.
    pub(super) fn diagnostics_route(&mut self, to: &str) -> bool {
        let page = match to {
            "native:diagnostics" | "/diagnostics" | "native:help" => DiagPage::Home,
            "native:log" => DiagPage::Log,
            "native:connection-check" => DiagPage::Check,
            _ => return false,
        };
        if !matches!(
            self.screen,
            Screen::Connect { .. }
                | Screen::Servers(_)
                | Screen::Status(_)
                | Screen::Page
                | Screen::Failed
                | Screen::Diagnostics(_)
                | Screen::Preferences(_)
        ) {
            return true;
        }
        self.open_diagnostics(page);
        true
    }

    /// Reads what the page that is open needs.
    fn diag_load(&mut self) {
        let folder = self.folder.clone();
        let Screen::Diagnostics(looking) = &mut self.screen else { return };
        let view = &mut looking.view;
        let page = view.page.clone();
        let check = view.check.is_none();
        match page {
            DiagPage::Log => view.read_log(folder.as_deref()),
            DiagPage::Crash(id) => {
                view.crash_text = folder.as_deref().and_then(|folder| crash::read(folder, &id));
            }
            DiagPage::Check if check => self.diag_check(),
            _ => {}
        }
    }

    /// Runs the connection check, against the server this device is signed in to, or the address on the connect screen, or the
    /// one used last.
    fn diag_check(&mut self) {
        // The server a failed connection screen is about comes first: it may not be anywhere else yet.
        let failing = match &self.screen {
            Screen::Diagnostics(looking) => match &looking.under {
                Screen::Status(shown) => Some(shown.server.clone()),
                _ => None,
            },
            _ => None,
        };
        let server =
            failing.or_else(|| self.current_server()).or_else(|| self.book.latest().map(|saved| saved.url.clone()));
        // The sign-in in use is only for the server it is with.
        let sign_in = self.api.as_ref().filter(|api| server.as_deref() == Some(api.server())).and_then(|api| {
            Some(diagnostics::check::SignIn {
                name: api.name()?.to_owned(),
                token: api.token()?.clone(),
                known: self.known_as(api.server()).unwrap_or_default(),
                trusted: self.connect_trusted(),
            })
        });
        let Screen::Diagnostics(looking) = &mut self.screen else { return };
        let Some(server) = server else {
            looking.view.say("There's no server address to check yet. Type one on the connect screen first.", true);
            return;
        };
        looking.view.check =
            Some(diagnostics::check::spawn(server, sign_in, self.waker.clone(), self.diag.ticks.clone()));
        looking.view.check_seen = self.diag.ticks.load(Ordering::Relaxed);
        looking.view.note = None;
    }

    /// The pages' words and the places they can go, as the screen has them.
    fn diag_items(&self) -> Option<Vec<settings::Item>> {
        let Screen::Diagnostics(looking) = &self.screen else { return None };
        let view = &looking.view;
        let found = self.folder.as_deref().map(crash::list).unwrap_or_default();
        let outside = outside::get();
        let cx = Cx {
            choices: self.diag.choices,
            signed_in: self.api.is_some(),
            can_copy: outside.can_copy(),
            can_share: outside.can_share(),
            can_folder: outside.can_show_folder(),
            crashes: &found,
            has_folder: self.folder.is_some(),
            hands: match self.viewport.as_ref().map(form_for) {
                Some(FormFactor::Tv) => pages::Hands::Remote,
                Some(FormFactor::Phone | FormFactor::Tablet) => pages::Hands::Touch,
                _ => pages::Hands::Keys,
            },
            details: view.details,
            help_at: self.current_server().map(|server| format!("{}/help", server.trim_end_matches('/'))),
        };
        let report =
            view.check.as_ref().map(|shared| shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone());
        let items = pages::items(
            &view.page,
            &cx,
            &view.lines,
            view.connecting_only,
            report.as_ref(),
            view.crash_text.as_deref(),
        );
        Some(items)
    }

    /// A button of the diagnostics screen. `true` when it was one.
    pub(super) fn diagnosing(&mut self, name: &str, ask: &mut Ask) -> bool {
        if !matches!(self.screen, Screen::Diagnostics(_)) {
            return false;
        }
        if name == settings_screens::BACK {
            self.back();
            ask.refresh();
            return true;
        }
        let Some(at) = settings_screens::which(name) else { return false };
        let Some(items) = self.diag_items() else { return false };
        if let Some(Act::Press(Press::Diagnostics(what))) = settings::acts_of(&items).get(at).cloned() {
            self.diagnose(what, ask);
            ask.refresh();
        }
        true
    }

    /// Does what a button of the diagnostics asked.
    pub(super) fn diagnose(&mut self, what: Do, ask: &mut Ask) {
        if what == Do::ThisApp {
            let under = matches!(self.screen, Screen::Diagnostics(_))
                .then(|| Box::new(std::mem::replace(&mut self.screen, Screen::Loading)));
            self.go(super::system::ROUTE);
            self.own_under = under;
            return;
        }
        if !matches!(self.screen, Screen::Diagnostics(_)) {
            if let Do::Show(page) = what {
                self.open_diagnostics(page);
            }
            return;
        }
        if what == Do::ChooseServer {
            return self.choose_server();
        }
        let said = match what {
            Do::ChooseServer => None,
            Do::Details(shown) => {
                if let Screen::Diagnostics(looking) = &mut self.screen {
                    looking.view.details = shown;
                }
                None
            }
            Do::Show(page) => {
                if let Screen::Diagnostics(looking) = &mut self.screen {
                    looking.view.go(page);
                }
                self.diag_load();
                None
            }
            Do::ThisApp => None,
            Do::Refresh => {
                self.diag_load();
                Some(("Read again.".to_owned(), false))
            }
            Do::Connecting(only) => {
                if let Screen::Diagnostics(looking) = &mut self.screen {
                    looking.view.connecting_only = only;
                }
                self.diag_load();
                None
            }
            Do::CheckAgain => {
                if let Screen::Diagnostics(looking) = &mut self.screen {
                    looking.view.check = None;
                }
                self.diag_check();
                None
            }
            Do::Copy(what) => Some(self.diag_copy(&what)),
            Do::Share(what) => Some(self.diag_share(&what)),
            Do::OpenFolder => Some(self.diag_open_folder()),
            Do::OpenHelp(url) => {
                ask.open_link(url);
                None
            }
            Do::SendReports(on) => {
                self.diag.choices.send_reports = Some(on);
                self.diag.choices.save(self.folder.as_deref());
                reports::set_agreed(on);
                if on {
                    self.send_waiting_crashes();
                }
                Some((
                    if on { "Error reports are on." } else { "Error reports are off. Nothing is sent." }.to_owned(),
                    false,
                ))
            }
            Do::SendLog => Some(self.diag_send_log()),
            Do::SendCrash(id) => Some(self.diag_send_crash(&id)),
            Do::DeleteCrash(id) => {
                if let Some(folder) = &self.folder {
                    crash::delete(folder, &id);
                }
                if let Screen::Diagnostics(looking) = &mut self.screen {
                    looking.view.back();
                }
                Some(("Deleted.".to_owned(), false))
            }
            Do::DeleteCrashes => {
                if let Some(folder) = &self.folder {
                    crash::delete_all(folder);
                }
                Some(("Deleted.".to_owned(), false))
            }
        };
        if let (Some((words, bad)), Screen::Diagnostics(looking)) = (said, &mut self.screen) {
            ask.announce(words.clone());
            looking.view.say(words, bad);
        }
    }

    /// The words a button copies or shares.
    fn diag_text(&self, what: &What) -> Option<String> {
        let Screen::Diagnostics(looking) = &self.screen else { return None };
        match what {
            What::Log => {
                let mut text = diagnostics::facts();
                text.push(String::new());
                text.extend(looking.view.lines.iter().cloned());
                Some(diagnostics::redact::redact(&text.join("\n")))
            }
            What::Check => looking
                .view
                .check
                .as_ref()
                .map(|shared| shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).text()),
            What::Info => Some(diagnostics::info(self.folder.as_deref())),
            What::Crash(id) => self.folder.as_deref().and_then(|folder| crash::read(folder, id)),
        }
    }

    pub(super) fn diag_open_folder(&self) -> (String, bool) {
        match &self.folder {
            Some(folder) => match outside::get().show_folder(&logfile::folder_of(folder)) {
                Ok(()) => ("Opened the logs folder.".to_owned(), false),
                Err(why) => (format!("The logs folder couldn't be opened: {why}"), true),
            },
            None => ("This device has nowhere to keep logs.".to_owned(), true),
        }
    }

    pub(super) fn diag_copy(&self, what: &What) -> (String, bool) {
        let Some(text) = self.diag_text(what) else { return ("There is nothing to copy yet.".into(), true) };
        match outside::get().copy(&text) {
            Ok(()) => ("Copied.".into(), false),
            Err(why) => (format!("Copying didn't work: {why}"), true),
        }
    }

    /// Hands the words to the share sheet where the system has one. Elsewhere they are saved in the app's own folder, which
    /// the file manager then shows: the app never writes in the person's own folders.
    fn diag_share(&self, what: &What) -> (String, bool) {
        let Some(text) = self.diag_text(what) else { return ("There is nothing to share yet.".into(), true) };
        let title = match what {
            What::Log => "WittyMediaClient log",
            What::Check => "WittyMediaClient connection check",
            What::Info => "WittyMediaClient diagnostic info",
            What::Crash(_) => "WittyMediaClient crash report",
        };
        let outside = outside::get();
        if outside.can_share() {
            return match outside.share(title, &text) {
                Ok(()) => ("Shared.".into(), false),
                Err(why) => (format!("Sharing didn't work: {why}"), true),
            };
        }
        let Some(folder) = &self.folder else { return ("This device has nowhere to save it.".into(), true) };
        let folder = diagnostics::exports(folder);
        let saved =
            std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(folder.join(format!("{title}.txt")), &text));
        match saved {
            Ok(()) => {
                let _ = outside.show_folder(&folder);
                (format!("Saved as {title}.txt in {}", folder.display()), false)
            }
            Err(why) => (format!("It couldn't be saved: {why}"), true),
        }
    }

    /// Sends the last of the log, redacted, in parts.
    fn diag_send_log(&mut self) -> (String, bool) {
        if !reports::ready() {
            return ("Turn on error reports, and sign in to a server, first.".into(), true);
        }
        let Screen::Diagnostics(looking) = &self.screen else { return (String::new(), false) };
        let mut parts: Vec<String> = vec![String::new()];
        for line in &looking.view.lines {
            if parts.last().is_some_and(|part| part.len() + line.len() > PART) {
                parts.push(String::new());
            }
            if let Some(part) = parts.last_mut() {
                part.push_str(line);
                part.push('\n');
            }
        }
        let count = parts.len();
        for (number, part) in parts.iter().enumerate() {
            reports::send_text("log", "info", &format!("App log, part {} of {count}", number + 1), part);
        }
        (format!("Sent the log to the server in {count} part{}.", if count == 1 { "" } else { "s" }), false)
    }

    fn diag_send_crash(&mut self, id: &str) -> (String, bool) {
        if !reports::ready() {
            return ("Turn on error reports, and sign in to a server, first.".into(), true);
        }
        let Some(folder) = self.folder.clone() else { return (String::new(), false) };
        let Some(text) = crash::read(&folder, id) else { return ("That report is gone.".into(), true) };
        let what = text.lines().find_map(|line| line.strip_prefix("What: ")).unwrap_or("The app stopped unexpectedly");
        reports::send_text("crash", "error", what, &text);
        crash::mark_sent(&folder, id);
        if let Screen::Diagnostics(looking) = &mut self.screen {
            looking.view.back();
        }
        ("Sent to the server.".into(), false)
    }

    /// Reports from an earlier run that haven't gone anywhere, now that the person agreed and a server is there.
    fn send_waiting_crashes(&mut self) {
        let Some(folder) = self.folder.clone() else { return };
        if !reports::ready() {
            return;
        }
        for waiting in crash::list(&folder).into_iter().filter(|crash| !crash.sent) {
            if let Some(text) = crash::read(&folder, &waiting.id) {
                reports::send_text("crash", "error", &waiting.what, &text);
                crash::mark_sent(&folder, &waiting.id);
            }
        }
    }

    /// A server was signed in to, or the sign-in ended: where reports go.
    pub(super) fn diag_signed_in(&mut self, api: Option<&Api>) {
        reports::set_server(api.cloned());
        if api.is_some() && self.diag.choices.send_reports == Some(true) {
            self.send_waiting_crashes();
        }
    }

    /// Back from the diagnostics: a page, or the screen they were opened over.
    pub(super) fn diag_back(&mut self) -> bool {
        let Screen::Diagnostics(looking) = &mut self.screen else { return false };
        if looking.view.back() {
            self.diag_load();
            return true;
        }
        let Screen::Diagnostics(looking) = std::mem::replace(&mut self.screen, Screen::Loading) else { return false };
        self.screen = looking.under;
        true
    }

    /// The running check changed: draw it again.
    pub(super) fn diag_wake(&mut self, ask: &mut Ask) {
        let ticks = self.diag.ticks.load(Ordering::Relaxed);
        if let Screen::Diagnostics(looking) = &mut self.screen
            && looking.view.check_seen != ticks
        {
            looking.view.check_seen = ticks;
            ask.refresh();
        }
    }

    pub(super) fn diagnostics_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let Some(items) = self.diag_items() else { unreachable!("only asked for while the diagnostics are open") };
        let running = self.diag_running();
        let Screen::Diagnostics(looking) = &mut self.screen else { unreachable!("checked above") };
        let view = &mut looking.view;
        let fresh = std::mem::take(&mut view.fresh);
        if let Some(before) = before
            && !fresh
            && before.id == NodeId::of(view.page.title())
        {
            view.scrolled = before.scrollers.first().map(|list| list.offset);
        }
        let show = Show {
            title: view.page.title(),
            items: &items,
            note: view.note.as_ref(),
            busy: running,
            scrolled: view.scrolled,
            fresh,
            names: &self.page_theme,
            over: "",
            leaving: "Back",
        };
        screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            settings_screens::page(viewport, theme, text, &show)
        })
    }

    /// Whether a check is still going.
    fn diag_running(&self) -> bool {
        let Screen::Diagnostics(looking) = &self.screen else { return false };
        looking
            .view
            .check
            .as_ref()
            .is_some_and(|shared| !shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).done)
    }
}
