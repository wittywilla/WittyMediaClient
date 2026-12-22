//! The switches the server's modules have, in somebody's limits (`/accounts/{id}/module-switches`): what of each module
//! is off for them. It fails closed as the limits do: what couldn't be read isn't shown as on, and nothing of it is sent.
//! A switch stops being new once it is named in what is saved, so only what was on the screen is named.

use std::cell::Cell;
use std::collections::BTreeSet;

use serde::Deserialize;

/// The most the server takes in one call.
pub const MOST_AT_ONCE: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Switch {
    pub id: String,
    pub label: String,
    /// Without this it can't be told whether they may, so the answer isn't one.
    pub off: bool,
    #[serde(default)]
    pub new: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Module {
    pub module: String,
    pub name: String,
    pub enabled: bool,
    pub switches: Vec<Switch>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Answer {
    pub modules: Vec<Module>,
}

/// The switches of one account while they are looked at and changed.
#[derive(Clone, Debug)]
pub struct Set {
    pub modules: Vec<Module>,
    /// The ids that are turned the other way from what was read.
    turned: BTreeSet<String>,
    /// Whether they have been on the screen.
    shown: Cell<bool>,
}

impl Set {
    pub fn new(answer: Answer) -> Self {
        Self { modules: answer.modules, turned: BTreeSet::new(), shown: Cell::new(false) }
    }

    /// They are on the screen now.
    pub fn show(&self) {
        self.shown.set(true);
    }

    pub fn off(&self, switch: &Switch) -> bool {
        switch.off != self.turned.contains(&switch.id)
    }

    /// Turns one. Those of a module that is off on the server stay as they are.
    pub fn turn(&mut self, id: &str) {
        let works = self.modules.iter().any(|module| module.enabled && module.switches.iter().any(|one| one.id == id));
        if works && !self.turned.remove(id) {
            self.turned.insert(id.to_owned());
        }
    }

    pub fn changed(&self) -> bool {
        !self.turned.is_empty()
    }

    pub fn undo(&mut self) {
        self.turned.clear();
    }

    /// What Save sends: every switch that was on the screen, when one was changed or is still new. `None`: nothing.
    pub fn to_send(&self) -> Option<Vec<(String, bool)>> {
        let all = || self.modules.iter().flat_map(|module| &module.switches);
        let wanted = self.shown.get() && (self.changed() || all().any(|one| one.new));
        let sent: Vec<(String, bool)> = all().map(|one| (one.id.clone(), self.off(one))).collect();
        (wanted && !sent.is_empty()).then_some(sent)
    }
}

/// What the server's refusal means, in words. `None`: its own.
pub fn refusal(status: u16, code: &str) -> Option<&'static str> {
    match status {
        // The password asked for again is asked for by the settings, not said here.
        403 if code == "confirm_needed" => None,
        403 => Some("Only a grown-up who looks after this profile can change what its modules may do."),
        404 => Some("That profile isn't there, or isn't one you look after."),
        409 => Some("An administrator's account has no switches to turn off."),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set() -> Set {
        let answer = serde_json::from_value(serde_json::json!({
            "modules": [
                {"module": "a", "name": "A", "enabled": true, "switches": [
                    {"id": "a:one", "label": "One", "off": false, "new": false},
                    {"id": "a:two", "label": "Two", "off": true, "new": false},
                ]},
                {"module": "b", "name": "B", "enabled": false, "switches": [
                    {"id": "b:one", "label": "Three", "off": true, "new": false},
                ]},
            ],
            "gone": [],
        }))
        .unwrap();
        Set::new(answer)
    }

    #[test]
    fn nothing_is_sent_that_was_not_on_the_screen() {
        let mut set = set();
        set.turn("a:one");
        assert_eq!(set.to_send(), None);
        set.show();
        let sent = set.to_send().unwrap();
        assert_eq!(sent, [("a:one".into(), true), ("a:two".into(), true), ("b:one".into(), true)]);
    }

    #[test]
    fn a_module_that_is_off_stays_as_it_is_and_nothing_unchanged_is_sent() {
        let mut set = set();
        set.show();
        assert_eq!(set.to_send(), None);
        set.turn("b:one");
        set.turn("nobody");
        assert!(!set.changed());
        set.modules[0].switches[0].new = true;
        assert_eq!(set.to_send().map(|sent| sent.len()), Some(3), "what is new is named, so it stops being new");
    }

    #[test]
    fn a_switch_that_does_not_say_whether_it_is_off_is_no_answer() {
        let answer = serde_json::json!({"modules": [{"module": "a", "name": "A", "enabled": true,
            "switches": [{"id": "a:one", "label": "One"}]}]});
        assert!(serde_json::from_value::<Answer>(answer).is_err());
    }
}
