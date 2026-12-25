//! Making an invitation as a file: the choices, and the limits that go with them. The server holds to them too; here they
//! are kept so that nobody is offered what it refuses.

use witty_client_api::Secret;
use witty_client_api::types::{P2pFileLock, P2pInvitationFileNew};

/// How long a file may work, in hours.
pub const HOURS: [i32; 5] = [1, 24, 72, 168, 720];
/// For how many devices.
pub const USES: [i32; 6] = [1, 2, 3, 5, 10, 20];
/// The longest name for one, as the server has it.
pub const LONGEST_NAME: usize = 80;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lock {
    /// Six words that the server makes.
    #[default]
    Made,
    Own,
    Without,
}

pub struct Form {
    /// Who it is for, for the list.
    pub name: String,
    pub hours: i32,
    pub uses: i32,
    /// Somebody here lets each device in.
    pub asks: bool,
    lock: Lock,
    /// The person's own password for the file.
    pub own: String,
}

impl Default for Form {
    fn default() -> Self {
        Self { name: String::new(), hours: 24, uses: 1, asks: true, lock: Lock::Made, own: String::new() }
    }
}

pub fn long(hours: i32) -> String {
    match hours {
        1 => "one hour".into(),
        24 => "one day".into(),
        hours if hours < 24 => format!("{hours} hours"),
        hours => format!("{} days", hours / 24),
    }
}

pub fn devices(uses: i32) -> String {
    if uses == 1 { "one device".into() } else { format!("{uses} devices") }
}

impl Form {
    /// Whether the file has to be locked with words that the server makes: whoever has it can guess at a password unseen
    /// for as long as it works.
    pub fn needs_words(&self, administrator: bool) -> bool {
        administrator || self.hours > 24 || self.uses > 1 || !self.asks
    }

    /// The lock it gets, whatever was chosen before.
    pub fn lock(&self, administrator: bool) -> Lock {
        if self.needs_words(administrator) { Lock::Made } else { self.lock }
    }

    pub fn choose(&mut self, lock: Lock) {
        self.lock = lock;
        if lock != Lock::Own {
            self.own.clear();
        }
    }

    /// What is asked of the server, or what is wrong. A file for an administrator works once and always asks.
    pub fn request(
        &self,
        administrator: bool,
        user_id: Option<String>,
        password: &str,
        second: &str,
    ) -> Result<P2pInvitationFileNew, &'static str> {
        if administrator && password.is_empty() {
            return Err("Type your password first.");
        }
        let lock = self.lock(administrator);
        if lock == Lock::Own {
            let own = self.own.trim();
            if own.chars().count() < wittyrelay_file::SHORTEST {
                return Err("Use at least 12 characters, or let the server make one.");
            }
            if own.to_lowercase() == self.name.trim().to_lowercase() {
                return Err("Choose something that isn't a name.");
            }
        }
        let filled = |words: &str| (!words.is_empty()).then(|| words.to_owned());
        Ok(P2pInvitationFileNew {
            user_id,
            password: filled(password).map(Secret::new),
            two_factor_code: filled(second.trim()),
            name: filled(self.name.trim()),
            hours: Some(self.hours),
            uses: Some(if administrator { 1 } else { self.uses }),
            asks: Some(administrator || self.asks),
            lock: Some(match lock {
                Lock::Made => P2pFileLock::Made,
                Lock::Own => P2pFileLock::Own,
                Lock::Without => P2pFileLock::None,
            }),
            tv: None,
            file_password: (lock == Lock::Own).then(|| Secret::new(self.own.clone())),
        })
    }
}

/// The name a file is saved under: the server's, with nothing in it that leads to another place.
pub fn file_name(said: &str) -> String {
    let ending = format!(".{}", wittyrelay_file::ENDING);
    let stem = said.strip_suffix(&ending).unwrap_or(said);
    let plain: String = stem.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '-' }).collect();
    let plain: String = plain.trim_matches([' ', '-']).chars().take(60).collect();
    format!("{}{ending}", if plain.is_empty() { "Invitation" } else { &plain })
}

/// An invitation for a television that has just been compared. It is open, works once and for five minutes, and goes
/// nowhere but to that television.
pub fn for_tv(user_id: Option<String>, password: &str, second: &str) -> P2pInvitationFileNew {
    let filled = |words: &str| (!words.is_empty()).then(|| words.to_owned());
    P2pInvitationFileNew {
        user_id,
        password: filled(password).map(Secret::new),
        two_factor_code: filled(second.trim()),
        tv: Some(true),
        ..P2pInvitationFileNew::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(form: &Form, administrator: bool) -> P2pInvitationFileNew {
        form.request(administrator, None, if administrator { "made-up" } else { "" }, "").expect("a request")
    }

    #[test]
    fn it_starts_with_the_safe_choices() {
        let request = made(&Form::default(), false);
        assert_eq!((request.hours, request.uses, request.asks), (Some(24), Some(1), Some(true)));
        assert_eq!((request.lock, request.tv), (Some(P2pFileLock::Made), None));
    }

    #[test]
    fn a_file_that_is_worth_more_is_always_locked_with_made_words() {
        for lock in [Lock::Without, Lock::Own] {
            for (hours, uses, asks) in [(72, 1, true), (24, 2, true), (24, 1, false), (720, 20, false)] {
                let mut form = Form { hours, uses, asks, ..Form::default() };
                form.choose(lock);
                form.own = "a password of my own".into();
                let request = made(&form, false);
                assert_eq!(request.lock, Some(P2pFileLock::Made), "{hours} {uses} {asks}");
                assert!(request.file_password.is_none());
            }
        }
    }

    #[test]
    fn a_file_for_an_administrator_works_once_asks_is_locked_and_takes_the_password() {
        let mut form = Form { uses: 20, asks: false, ..Form::default() };
        form.choose(Lock::Without);
        assert!(form.request(true, None, "", "").is_err());
        let request = made(&form, true);
        assert_eq!((request.uses, request.asks, request.lock), (Some(1), Some(true), Some(P2pFileLock::Made)));
    }

    #[test]
    fn a_file_is_saved_under_a_name_and_not_at_a_place() {
        assert_eq!(file_name("Den for Kim.wittyrelay"), "Den for Kim.wittyrelay");
        assert_eq!(file_name("../../etc/x.sh"), "etc-x-sh.wittyrelay");
        assert_eq!(file_name("C:\\x"), "C--x.wittyrelay");
        assert_eq!(file_name(".."), "Invitation.wittyrelay");
    }

    #[test]
    fn a_password_of_ones_own_is_long_and_no_name() {
        let mut form = Form::default();
        form.choose(Lock::Own);
        form.own = "too short".into();
        assert!(form.request(false, None, "", "").is_err());
        (form.own, form.name) = ("Grandmother Kim".into(), "grandmother kim".into());
        assert!(form.request(false, None, "", "").is_err());
        form.own = "a password of my own".into();
        assert_eq!(made(&form, false).lock, Some(P2pFileLock::Own));
        // Another choice lets go of it.
        form.choose(Lock::Without);
        assert!(form.own.is_empty() && made(&form, false).file_password.is_none());
    }
}
