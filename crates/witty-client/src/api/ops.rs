//! The calls of the settings screens: your own account, the server's name, its network. They're here, away from the
//! rest of the API, for what they have in common: the server may want the password again first.

use std::time::{Duration, Instant};

use witty_client_api::Secret;
use witty_client_api::types::{
    LibraryKind, MainChoice, NfoChoice, ReadOnlyChoice, ScanRequest, WatchChoice,
    Confirmation, PasswordChange, PortChange, RecoveryCodes, RecoveryCodesRequest, ResetLookQuery, TwoFactorCode,
};

use super::{Api, Failed};
use crate::libraries;
use crate::looks::Appearance;
use crate::ops::{Answer, Op, Refused, Why};
use crate::settings_home::ModuleHere;
use crate::video::filters::Rules;

/// How many times a restarted server is asked for, a second apart, before giving up on it.
const WAIT_FOR_SERVER: u32 = 90;
const LIMIT: Duration = Duration::from_secs(20);
/// The settings show no row until they know who is asking and what the modules add, so not for long: this each for the
/// account, and for everything about the modules together.
const MENUS: Duration = Duration::from_secs(10);

impl Api {
    /// Does one thing the settings screens ask. A server that wants the password again says so, and nothing was done.
    pub fn run(&self, op: &Op) -> Result<Answer, Refused> {
        let done = match op {
            Op::SignOutEverywhere => self.sign_out_others().map(|()| Answer::Done),
            Op::People(ask) => self.people(ask).map(Answer::People),
            Op::NoteChoices => self.note_choices().map(Answer::NoteChoices),
            Op::NoteMore => self.note_more().map(Answer::NoteMore),
            Op::PutNotes(device, value) => {
                self.put_notes(*device, value).and_then(|()| self.note_more()).map(Answer::NoteMore)
            }
            Op::SetNoteChoices(choices) => self.set_note_choices(choices).map(|()| Answer::Done),
            Op::Notes(ask) => self.change_notes(ask).map(Answer::Notes),
            Op::Style(ask) => self.style(ask).map(Answer::Style),
            Op::Library(ask) => self.shelves(ask).map(Answer::Library),
            Op::Me => self.attempt_within(MENUS, async |client| client.get_me().await).map(Answer::Me),
            Op::Modules => Ok(Answer::Modules(self.modules_here())),
            Op::TwoFactor => self.attempt(async |client| client.get_two_factor().await).map(Answer::TwoFactor),
            Op::StartTwoFactor => self.attempt(async |client| client.start_two_factor().await).map(Answer::Setup),
            Op::TurnOnTwoFactor(code) => {
                let body = TwoFactorCode { code: code.clone() };
                self.attempt(async |client| client.turn_on_two_factor(&body).await).map(Answer::Codes)
            }
            Op::TurnOffTwoFactor => {
                self.attempt(async |client| client.turn_off_two_factor().await).map(|()| Answer::Done)
            }
            Op::NewCodes { password, code } => self.new_codes(password, code).map(Answer::Codes),
            Op::ChangePassword { current, new } => {
                let body = PasswordChange { current: current.clone(), new: new.clone() };
                self.attempt(async |client| client.change_my_password(&body).await).map(|()| Answer::Done)
            }
            Op::Settings => {
                self.attempt(async |client| client.get_settings().await).map(|found| Answer::Settings(Box::new(found)))
            }
            Op::SaveSettings(change) => self
                .attempt(async |client| client.change_settings(change).await)
                .map(|kept| Answer::Settings(Box::new(kept))),
            Op::Network => self.attempt(async |client| client.get_network().await).map(Answer::Network),
            Op::Looks => self
                .attempt(async |client| {
                    let list = client.list_looks().await?;
                    Ok(Appearance { list, themes: client.list_themes().await?.themes })
                })
                .map(|there| Answer::Looks(Box::new(there))),
            // A server without them, or one that can't say just now, offers no choice rather than a made-up one.
            Op::Preferences => Ok(Answer::Preferences(
                self.preferences().ok().map(Box::new),
            )),
            Op::ChangePreferences(change) => self
                .attempt(async |client| client.change_my_preferences(change).await)
                .inspect(|kept| self.filters_are(Rules::of(&kept.content_filters)))
                .map(|kept| Answer::Preferences(Some(Box::new(kept)))),
            Op::ChooseLook(choice) => {
                self.attempt(async |client| client.choose_look(choice).await).map(|()| Answer::Done)
            }
            Op::Sample(trial) => {
                return self.sample(trial).map(|sample| Answer::Sample(Box::new(sample))).map_err(Refused::Words);
            }
            Op::ResetLook(scope) => self
                .attempt(async |client| {
                    client.reset_look(&ResetLookQuery { r#for: scope.whose, form_factor: scope.device }).await
                })
                .map(|()| Answer::Done),
            Op::ChangePort(port) => {
                let body = PortChange { port: *port };
                self.attempt(async |client| client.change_port(&body).await).map(Answer::Network)
            }
            Op::Restart => self.attempt(async |client| client.restart_server().await).map(|()| Answer::Done),
        };
        done.map_err(|failed: Failed| {
            if failed.status == 403 && failed.code == "confirm_needed" {
                Refused::Confirm
            } else {
                Refused::Words(failed.words)
            }
        })
    }

    /// New recovery codes. They are told once, and never logged or kept.
    fn new_codes(&self, password: &Secret, code: &Secret) -> Result<RecoveryCodes, Failed> {
        let body = RecoveryCodesRequest { password: Some(password.clone()), code: Some(code.expose().to_owned()) };
        self.attempt_within(LIMIT, async |client| client.renew_recovery_codes(&body).await)
    }

    /// Gives the server the password again (and a code, for an account that has them), for what it wants confirmed.
    pub fn confirm(&self, password: &str, code: &str) -> Result<(), Why> {
        let body = Confirmation {
            password: Secret::new(password),
            code: Some(code.trim().to_owned()).filter(|code| !code.is_empty()),
        };
        self.attempt(async |client| client.confirm_me(&body).await).map_err(|failed| Why {
            code_needed: failed.status == 401 && failed.code == "code_needed",
            words: failed.words,
        })
    }

    /// The same server and sign-in at another address.
    #[must_use]
    pub fn at(&self, server: String) -> Self {
        Self { server: server.into(), ..self.clone() }
    }

    /// Waits for a server that was told to restart, at either of the addresses it may come back at: the same one, or the
    /// one with the new port. `proves` says whether the server at an address proved it is the same one, with nothing of the
    /// sign-in sent to it. Slow, so it's for a thread of its own.
    pub fn restarted(&self, proves: impl Fn(&str) -> bool, addresses: &[String]) -> Result<Self, String> {
        for _ in 0..WAIT_FOR_SERVER {
            std::thread::sleep(Duration::from_secs(1));
            for address in addresses {
                let at = self.at(address.clone());
                // The sign-in has to hold there too: it's the same data, so it should.
                if proves(address) && at.call(async |client| client.get_me().await).is_ok() {
                    return Ok(at);
                }
            }
        }
        Err("The server didn't come back in a minute and a half. Check that it is on, then sign in again.".into())
    }
}

impl Api {
    /// The entries modules add to the menus. No answer, or one that can't be read, adds none.
    fn shelves(&self, ask: &libraries::Ask) -> Result<libraries::Told, Failed> {
        match ask {
            libraries::Ask::List => self
                .attempt(async |client| client.list_libraries().await)
                .map(|list| libraries::Told::List(list.libraries)),
            libraries::Ask::Folders { path, hidden } => {
                let query = libraries::query(path, *hidden);
                self.attempt(async |client| client.list_folder(&query).await)
                    .map(|listing| libraries::Told::Folders(Box::new(listing)))
            }
            libraries::Ask::Make(want) => self.make_library(want),
        }
    }

    /// Makes the library, sets what was chosen, and starts reading it. Once it is made, what fails after is told beside
    /// it and not instead of it, so that nobody makes it twice.
    fn make_library(&self, want: &libraries::Want) -> Result<libraries::Told, Failed> {
        let library = match &want.into {
            Some(into) => {
                let list = self.attempt(async |client| client.list_libraries().await)?;
                let name = list.libraries.into_iter().find(|library| library.id == *into).map(|library| library.name);
                let body = libraries::joining(want, name.unwrap_or_else(|| want.name.clone()));
                self.attempt(async |client| client.add_library_folders(&body).await)?
            }
            None => {
                let body = libraries::input(want);
                self.attempt(async |client| client.create_library(&body).await)?
            }
        };
        let id = library.id.clone();
        let mut wrong = None;
        if want.into.is_none() {
            // Read-only comes before the first scan, so nothing is written there in between.
            if want.read_only {
                let body = ReadOnlyChoice { read_only: true };
                wrong = self.attempt(async |client| client.set_library_read_only(&id, &body).await).err();
            }
            if wrong.is_none() && !want.folders.is_empty() {
                let body = WatchChoice { watch: want.watch };
                wrong = self.attempt(async |client| client.set_library_watch(&id, &body).await).err();
            }
            if wrong.is_none() && !want.nfo {
                let body = NfoChoice { r#use: false };
                wrong = self.attempt(async |client| client.set_library_nfo(&id, &body).await).err();
            }
            if wrong.is_none() && want.kind == LibraryKind::Commercials && !want.keep_out {
                let body = MainChoice { show: true };
                wrong = self.attempt(async |client| client.set_library_main(&id, &body).await).err();
            }
        }
        // A folder that was to be read-only and couldn't be made so is not read.
        if wrong.is_none() && !want.folders.is_empty() {
            let body = ScanRequest { mode: None };
            wrong = self.attempt(async |client| client.start_scan(&id, &body).await).err();
        }
        let wrong = wrong.map(|failed| format!("The library is there, but: {}", failed.words));
        Ok(libraries::Told::Made(Box::new(library), wrong))
    }

    fn module_menus(&self) -> Vec<witty_client_api::types::ModuleMenu> {
        self.attempt_within(MENUS, async |client| client.list_module_menus().await).map(|list| list.menus).unwrap_or_default()
    }

    /// The installed modules, with what each has for this person. Only administrators may list every module; everyone
    /// else learns of the ones that bring views or menu entries.
    fn modules_here(&self) -> Vec<ModuleHere> {
        let until = Instant::now() + MENUS;
        let menus = self.module_menus();
        let views = self.list_views_within(until.saturating_duration_since(Instant::now())).unwrap_or_default();
        let mut here: Vec<ModuleHere> = Vec::new();
        if self.admin() {
            let left = until.saturating_duration_since(Instant::now());
            let all = self.attempt_within(left, async |client| client.list_modules().await);
            for module in all.map(|list| list.modules).unwrap_or_default() {
                here.push(ModuleHere { id: module.id, name: module.name, summary: module.summary, ..ModuleHere::default() });
            }
        }
        let named = views.iter().map(|of| (of.module.as_str(), of.name.as_str()));
        for (id, name) in named.chain(menus.iter().map(|entry| (entry.module.as_str(), entry.label.as_str()))) {
            if !here.iter().any(|module| module.id == id) {
                let name = if name.is_empty() { id } else { name };
                here.push(ModuleHere { id: id.to_owned(), name: name.to_owned(), ..ModuleHere::default() });
            }
        }
        for module in &mut here {
            if let Some(of) = views.iter().find(|of| of.module == module.id) {
                let pages = of.views.iter().filter(|view| matches!(view.display.as_str(), "" | "page"));
                module.views = pages
                    .map(|view| (view.name.clone(), if view.title.is_empty() { view.name.clone() } else { view.title.clone() }))
                    .collect();
            }
            module.menus = menus.iter().filter(|entry| entry.module == module.id).cloned().collect();
            module.sets = crate::settings_home::asks_sets(module, self.admin()) && self.module_sets(&module.id, until);
        }
        here.sort_by_key(|module| module.name.to_lowercase());
        here
    }
}

#[cfg(test)]
mod menu_tests {
    use super::*;

    /// What a made-up server's answer about the modules' menus comes to.
    fn menus(status: &str, body: &str) -> usize {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let api = Api::new(format!("http://{}", listener.local_addr().unwrap()));
        let answer = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 2048];
            let read = stream.read(&mut request).unwrap_or(0);
            assert!(request[..read].starts_with(b"GET /api/v2/modules/menus "));
            let _ = stream.write_all(answer.as_bytes());
        });
        api.module_menus().len()
    }

    #[test]
    fn a_failed_or_malformed_answer_about_menus_adds_nothing() {
        let good = r#"{"menus":[{"module":"madeup","menu":"account","id":"mine","label":"Mine","admin":false,"run":{"page":"madeup"}}]}"#;
        assert_eq!(menus("200 OK", good), 1);
        assert_eq!(menus("503 Busy", good), 0);
        assert_eq!(menus("200 OK", "{\"menus\":[{\"module\":\"madeup\"}]}"), 0);
        // Without word of who it is for, an entry is not taken to be for everybody.
        assert_eq!(menus("200 OK", &good.replace("\"admin\":false,", "")), 0);
        assert_eq!(menus("200 OK", "not an answer"), 0);
    }
}
