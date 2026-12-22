//! Letting another device in from this one: the password given again on the spot when the server wants it, and the code made
//! here, which is watched until a device used it and taken back when nobody is looking at it any more.

use witty_client_api::types::DeviceInvite;

use super::*;
use crate::ops::Why;

/// How often the server is asked whether a device used the code made here.
const ASK_EVERY: Duration = Duration::from_secs(3);
/// How long such a code works.
const LASTS: Duration = Duration::from_secs(10 * 60);

/// A code made here, to type on another device.
pub(in crate::app) struct Made {
    pub(super) id: String,
    pub(super) code: String,
    until: Instant,
    /// `None` while the server is being asked, and once the code is over.
    next_ask: Option<Instant>,
    pub(super) used_by: Option<String>,
    /// It ran out with no device.
    pub(super) over: bool,
    /// The minutes that are on the screen.
    pub(super) minutes: u64,
}

impl Made {
    fn new(invite: DeviceInvite, now: Instant) -> Self {
        let minutes = LASTS.as_secs() / 60;
        Self {
            id: invite.id,
            code: invite.code,
            until: now + LASTS,
            next_ask: Some(now + ASK_EVERY),
            used_by: None,
            over: false,
            minutes,
        }
    }

    /// Nobody has used it, and somebody still could.
    fn open(&self) -> bool {
        self.used_by.is_none() && !self.over
    }

    /// What the server said of it. Only its own word that the code is gone ends it here.
    fn heard(&mut self, answer: Result<Option<String>, bool>, now: Instant) {
        self.next_ask = None;
        match answer {
            Ok(Some(device)) => self.used_by = Some(device),
            Err(true) => self.over = true,
            Ok(None) | Err(false) => self.next_ask = Some(now + ASK_EVERY),
        }
    }
}

/// What is done once the password was right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Then {
    Answer(bool),
    Make,
}

/// The password that the server wants again before it lets a device in.
pub(in crate::app) struct Confirming {
    pub(super) password: String,
    /// The code of an authenticator app, once the server said that it wants one too.
    pub(super) code: Option<String>,
    then: Then,
}

impl Approving {
    /// The server wants to know that it is still the same person.
    pub(super) fn ask_password(&mut self, then: Then) {
        self.problem = None;
        self.confirming = Some(Confirming { password: String::new(), code: None, then });
    }

    /// A field of the password's page. Nothing is typed in it while it is being checked.
    pub(super) fn confirm_field(&mut self, field: NodeId) -> Option<&mut String> {
        let confirming = self.confirming.as_mut().filter(|_| !self.busy)?;
        match field {
            _ if field == NodeId::of(reaching::APPROVE_PASSWORD) => Some(&mut confirming.password),
            _ if field == NodeId::of(reaching::APPROVE_TWO) => confirming.code.as_mut(),
            _ => None,
        }
    }
}

impl Client {
    /// Gives the server the password that was typed.
    pub(super) fn confirm_letting(&mut self) {
        let (Screen::Approve(approving), Some(api)) = (&mut self.screen, self.api.clone()) else { return };
        let Some(confirming) = approving.confirming.as_ref().filter(|_| !approving.busy) else { return };
        if confirming.password.is_empty() {
            approving.problem = Some("Type your password.".into());
            return;
        }
        let (password, code) = (Secret::new(confirming.password.clone()), confirming.code.clone().unwrap_or_default());
        (approving.busy, approving.problem) = (true, None);
        self.work.start(move || {
            Done::Connect(Box::new(Arrived::Confirmed(api.confirm(password.expose(), &code))))
        });
    }

    /// Whether the password was right. Then what was asked for goes on by itself.
    pub(super) fn confirmed(&mut self, result: Result<(), Why>) {
        let Screen::Approve(approving) = &mut self.screen else { return };
        let Some(confirming) = &mut approving.confirming else { return };
        approving.busy = false;
        match result {
            Ok(()) => {
                let then = confirming.then;
                approving.confirming = None;
                match then {
                    Then::Answer(approve) => self.answer_device(approve),
                    Then::Make => self.make_code(),
                }
            }
            Err(why) if why.code_needed && confirming.code.is_none() => confirming.code = Some(String::new()),
            Err(why) => {
                // What was wrong is typed anew.
                match &mut confirming.code {
                    Some(code) => code.clear(),
                    None => confirming.password.clear(),
                }
                approving.problem = Some(why.words);
            }
        }
    }

    pub(super) fn made_code(&mut self, result: Result<DeviceInvite, Answered>) {
        let Screen::Approve(approving) = &mut self.screen else {
            // The person left while it was being made: nobody is to use it.
            if let (Ok(invite), Some(api)) = (result, self.api.clone()) {
                self.take_back(api, invite.id);
            }
            return;
        };
        approving.busy = false;
        match result {
            Ok(invite) => approving.made = Some(Made::new(invite, Instant::now())),
            Err(Answered::Confirm) => approving.ask_password(Then::Make),
            Err(Answered::Said(words)) => approving.problem = Some(words),
            Err(Answered::Done) => {}
        }
    }

    fn take_back(&self, api: Api, invite: String) {
        self.work.start(move || {
            api.cancel_code(&invite);
            Done::Saved
        });
    }

    /// The screen of a code is left: a code that nobody used can't be used any more.
    pub(super) fn leave_letting(&mut self) {
        let (Screen::Approve(approving), Some(api)) = (&mut self.screen, self.api.clone()) else { return };
        if let Some(made) = approving.made.take().filter(Made::open) {
            self.take_back(api, made.id);
        }
    }

    /// Whether a device used the code made here is asked while the code is on the screen.
    pub(super) fn letting_wake(&mut self, ask: &mut Ask) {
        let (Screen::Approve(approving), Some(api)) = (&mut self.screen, self.api.clone()) else { return };
        let Some(made) = approving.made.as_mut().filter(|made| made.open()) else { return };
        let now = Instant::now();
        let left = made.until.saturating_duration_since(now).as_secs().div_ceil(60);
        if std::mem::replace(&mut made.minutes, left) != left {
            ask.refresh();
        }
        if left == 0 {
            made.over = true;
            return;
        }
        if made.next_ask.is_none_or(|due| now < due) {
            return;
        }
        made.next_ask = None;
        let id = made.id.clone();
        self.work.start(move || {
            let result = api.code_used(&id);
            Done::Connect(Box::new(Arrived::CodeUsed { id, result }))
        });
    }

    pub(super) fn code_used(&mut self, id: &str, result: Result<Option<String>, bool>, ask: &mut Ask) {
        let Screen::Approve(approving) = &mut self.screen else { return };
        let Some(made) = approving.made.as_mut().filter(|made| made.id == id) else { return };
        made.heard(result, Instant::now());
        if let Some(device) = &made.used_by {
            ask.announce(format!("A code signed {device} in"));
        }
    }

    pub(super) fn letting_alarm(&self) -> Option<Instant> {
        let Screen::Approve(approving) = &self.screen else { return None };
        approving.made.as_ref().filter(|made| made.open())?.next_ask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made() -> Made {
        let invite = DeviceInvite { id: "id".into(), code: "ABCDE-FGHJK".into(), expires_at: String::new() };
        Made::new(invite, Instant::now())
    }

    #[test]
    fn a_code_is_over_only_when_the_server_says_so_or_a_device_used_it() {
        let now = Instant::now();
        let mut silent = made();
        silent.heard(Err(false), now);
        assert!(silent.open() && silent.next_ask.is_some(), "no answer says nothing of the code");
        silent.heard(Ok(None), now);
        assert!(silent.open());
        silent.heard(Err(true), now);
        assert!(silent.over && silent.next_ask.is_none());
        let mut used = made();
        used.heard(Ok(Some("Living room TV".into())), now);
        assert!(!used.open() && !used.over);
    }

    #[test]
    fn the_password_is_typed_in_its_own_field_and_the_code_only_once_it_is_wanted() {
        let mut approving = Approving::new(String::new(), None);
        let (password, two) = (NodeId::of(reaching::APPROVE_PASSWORD), NodeId::of(reaching::APPROVE_TWO));
        assert!(approving.confirm_field(password).is_none(), "nobody asked for one");
        approving.ask_password(Then::Make);
        approving.confirm_field(password).unwrap().push('a');
        assert!(approving.confirm_field(two).is_none());
        approving.confirming.as_mut().unwrap().code = Some(String::new());
        assert!(approving.confirm_field(two).is_some());
        approving.busy = true;
        assert!(approving.confirm_field(password).is_none());
    }
}
