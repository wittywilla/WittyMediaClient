//! Signing out from the settings, choosing another server and deleting everything on this device. A child's profile that
//! is kept on its device may do none of these: a parent switches it to another profile with their PIN. Until the server
//! has said that this one may leave, it stays.

use witty_shell::Ask;

use super::{Client, Done, Screen};
use crate::api::{Api, Left};

/// What happens once the profile may leave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// Back to signing in to the same server.
    Out,
    /// Back to signing in, to another server.
    Other,
    /// The list of servers, with the sign-in kept.
    List,
    /// Everything this app keeps here is deleted.
    Wipe,
}

/// Whether this device can let go of the profile without asking: only where nobody is signed in, or a grown-up is.
fn free(api: Option<&Api>) -> bool {
    api.is_none_or(Api::grown_up)
}

/// The words when the profile stays.
fn stays(answer: &Result<Left, String>) -> Option<String> {
    match answer {
        Ok(Left::Done) => None,
        Ok(Left::PinNeeded) => {
            Some("Leaving this profile takes the parents' PIN.".into())
        }
        Err(problem) => Some(format!("The server has to say that this profile may leave. {problem}")),
    }
}

impl Client {
    pub(super) fn ask_to_leave(&mut self, then: Then, ask: &mut Ask) {
        if free(self.api.as_ref()) {
            return self.leave_now(then, ask);
        }
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || {
            let answer = if then == Then::List {
                let kept = |limits: witty_client_api::types::Limits| limits.kept_on_device == Some(true);
                let limits = api.limits().map_err(|failed| failed.words);
                limits.map(|limits| if kept(limits) { Left::PinNeeded } else { Left::Done })
            } else {
                api.sign_out()
            };
            Done::Left(answer, then)
        });
    }

    /// The server said whether the profile may leave.
    pub(super) fn left_settings(&mut self, answer: Result<Left, String>, then: Then, ask: &mut Ask) {
        let Some(words) = stays(&answer) else { return self.leave_now(then, ask) };
        if let Screen::Preferences(view) = &mut self.screen {
            if matches!(answer, Ok(Left::PinNeeded)) {
                view.ask_pin(then);
            } else {
                view.told(&words, true);
            }
            ask.announce(words);
        } else {
            self.say(words, true, ask);
        }
        ask.refresh();
    }

    /// The server ended the sign-in, for the parents' PIN: it isn't told again.
    pub(super) fn let_go_by_pin(&mut self, then: Then, ask: &mut Ask) {
        if then == Then::Wipe {
            self.wipe(ask);
        } else {
            self.leave(false, None);
            if then != Then::Out {
                self.address.clear();
                self.name.clear();
            }
            if then == Then::List {
                self.choose_server();
            }
        }
        ask.refresh();
    }

    fn leave_now(&mut self, then: Then, ask: &mut Ask) {
        match then {
            Then::Out => self.sign_out(),
            Then::Other => {
                self.sign_out();
                self.address.clear();
                self.name.clear();
            }
            Then::List => self.choose_server(),
            Then::Wipe => self.wipe(ask),
        }
        ask.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_stays_until_the_server_lets_it_go() {
        assert_eq!(stays(&Ok(Left::Done)), None);
        assert!(stays(&Ok(Left::PinNeeded)).is_some_and(|words| words.contains("PIN")));
        assert!(stays(&Err("It didn't answer.".into())).is_some_and(|words| words.ends_with("It didn't answer.")));
    }

    #[test]
    fn who_is_signed_in_has_to_be_known_to_leave_without_asking() {
        assert!(free(None));
        // Nobody has said yet whose account this is.
        let unknown = Api::new("http://127.0.0.1:1".into());
        assert!(!free(Some(&unknown)));
    }
}
