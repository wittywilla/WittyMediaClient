//! Commands from a page: what is sent to `POST /api/v2/commands/{op}` and what the server's Answer asks the app to do.
//!
//! The Answer type is WittyScreens'. The WittyScreens this app is built with doesn't have it yet, so it is written
//! here, once, from the rules the web app follows (what a command answers: errors, set, replace, refresh, go, close,
//! message and tone), and goes when WittyScreens has it. The app carries no table of ops: every action of kind
//! `command` goes to the server, which knows them (a module's as `<module>:<op>`).

use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// What a command answers. Every part is optional; nothing is a command with nothing more to say.
#[derive(Debug, Default, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Answer {
    /// Words for the controls that are wrong, by the control's key. They stop everything else.
    pub errors: BTreeMap<String, String>,
    /// Values for the page's controls.
    pub set: Map<String, Value>,
    /// Nodes to put in place of the ones with the same ID.
    pub replace: Vec<Value>,
    /// `true` for the whole page, or the IDs of the sections to ask for again.
    pub refresh: Value,
    /// Asks for the same again every so many seconds, for what takes a while to be done, and for how many seconds.
    #[serde(rename = "refreshSec")]
    pub refresh_sec: i64,
    #[serde(rename = "refreshForSec")]
    pub refresh_for_sec: i64,
    /// Where to go on to.
    pub go: Option<witty_screens::Action>,
    /// Closes what the command was run from.
    pub close: bool,
    /// Words to tell the person.
    pub message: String,
    /// info, success, warning or error.
    pub tone: String,
}

/// One thing an Answer asks for. They are carried out in this order, and errors stop the rest.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Errors(Vec<(String, String)>),
    Set(Map<String, Value>),
    Replace(Vec<witty_screens::Node>),
    /// The whole page, or only these sections of it.
    Refresh(Option<Vec<String>>),
    Go(Box<witty_screens::Action>),
    Close,
    Say(String, Tone),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Success,
    Warning,
    Error,
}

impl Answer {
    /// What a reply says: nothing at all is an Answer with nothing in it.
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        if bytes.iter().all(u8::is_ascii_whitespace) {
            return Ok(Self::default());
        }
        serde_json::from_slice(bytes).map_err(|error| {
            log::warn!("An answer to a command that can't be read: {error}");
            "The server's answer can't be read. The server or this app may need an update.".to_owned()
        })
    }

    /// What it says of reading the page's sections again for a while, as the page takes it.
    pub fn rereads(&self) -> witty_screens::Answer {
        witty_screens::Answer {
            refresh: Some(self.refresh.clone()).filter(|refresh| !refresh.is_null()),
            refresh_sec: self.refresh_sec,
            refresh_for_sec: self.refresh_for_sec,
            ..witty_screens::Answer::default()
        }
    }

    /// What it asks for, in the order it is carried out.
    pub fn steps(&self) -> Vec<Step> {
        if !self.errors.is_empty() {
            return vec![Step::Errors(self.errors.iter().map(|(key, words)| (key.clone(), words.clone())).collect())];
        }
        let mut steps = Vec::new();
        if !self.set.is_empty() {
            steps.push(Step::Set(self.set.clone()));
        }
        if !self.replace.is_empty() {
            let nodes = self.replace.iter().filter_map(|node| serde_json::from_value(node.clone()).ok()).collect();
            steps.push(Step::Replace(nodes));
        }
        if self.refresh == Value::Bool(true) || self.refresh.as_array().is_some_and(|sections| !sections.is_empty()) {
            let sections = self
                .refresh
                .as_array()
                .map(|sections| sections.iter().filter_map(|section| section.as_str().map(str::to_owned)).collect());
            steps.push(Step::Refresh(sections));
        }
        if let Some(go) = &self.go {
            steps.push(Step::Go(Box::new(go.clone())));
        }
        if self.close {
            steps.push(Step::Close);
        }
        if !self.message.trim().is_empty() {
            let tone = match self.tone.as_str() {
                "success" => Tone::Success,
                "warning" => Tone::Warning,
                "error" => Tone::Error,
                _ => Tone::Info,
            };
            steps.push(Step::Say(self.message.clone(), tone));
        }
        steps
    }
}

/// A command that is waiting to be sent: asked first when its action says to.
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    pub op: String,
    pub item: String,
    pub section: String,
    pub params: Map<String, Value>,
    pub confirm: String,
    /// The page it was pressed on.
    pub screen: String,
    /// The control whose change it sends, and the form it saves, by their nodes on the page.
    pub control: Option<String>,
    pub form: Option<String>,
}

impl Pending {
    /// A command as a scene names it, from the page `screen`. `None` when its params aren't an object.
    pub fn of((op, item, section): (&str, &str, &str), (params, confirm): (&str, &str), screen: &str) -> Option<Self> {
        let params = match params.is_empty() {
            true => Map::new(),
            false => serde_json::from_str(params).ok()?,
        };
        Some(Self {
            op: op.to_owned(),
            item: item.to_owned(),
            section: section.to_owned(),
            params,
            confirm: confirm.to_owned(),
            screen: screen.to_owned(),
            control: None,
            form: None,
        })
    }

    /// What is posted with the password that was just typed, for this one request.
    pub fn request_with(&self, given: &crate::given::Given) -> witty_client_api::types::CommandRequest {
        let mut request = self.request(false);
        request.params.get_or_insert_default().insert(crate::given::CONFIRM.into(), given.param());
        request
    }

    /// What is posted. A question that was asked and answered yes rides in `params.confirm`.
    pub fn request(&self, confirmed: bool) -> witty_client_api::types::CommandRequest {
        let mut params = self.params.clone();
        if confirmed {
            params.insert("confirm".into(), Value::Bool(true));
        }
        witty_client_api::types::CommandRequest {
            screen: self.screen.clone(),
            section: (!self.section.is_empty()).then(|| self.section.clone()),
            item: (!self.item.is_empty()).then(|| self.item.clone()),
            params: (!params.is_empty()).then_some(params),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_an_answer_with_nothing_to_do() {
        assert!(Answer::read(b"").unwrap().steps().is_empty());
        assert!(Answer::read(b"{}").unwrap().steps().is_empty());
    }

    #[test]
    fn errors_stop_everything_else_and_the_rest_come_in_order() {
        let both = Answer::read(br#"{"errors":{"name":"Give it a name."},"refresh":true,"message":"Done"}"#).unwrap();
        assert_eq!(both.steps(), [Step::Errors(vec![("name".into(), "Give it a name.".into())])]);
        let all = Answer::read(
            br#"{"message":"Saved","tone":"success","go":{"type":"navigate","to":"/x"},"refresh":["a"],"close":true}"#,
        )
        .unwrap();
        let kinds: Vec<_> = all
            .steps()
            .iter()
            .map(|step| match step {
                Step::Refresh(Some(_)) => "refresh",
                Step::Go(_) => "go",
                Step::Close => "close",
                Step::Say(_, Tone::Success) => "say",
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, ["refresh", "go", "close", "say"]);
    }

    #[test]
    fn an_answer_that_is_not_one_is_said_plainly() {
        assert!(Answer::read(b"[1,2]").is_err());
    }

    #[test]
    fn a_command_is_posted_with_where_it_was_pressed_and_a_yes_that_was_asked() {
        let pending = Pending::of(("watched.set", "104", "featured"), (r#"{"all":true}"#, "Mark it?"), "home").unwrap();
        let sent = pending.request(true);
        assert_eq!(
            (sent.screen.as_str(), sent.section.as_deref(), sent.item.as_deref()),
            ("home", Some("featured"), Some("104"))
        );
        let params = sent.params.unwrap();
        assert_eq!((params["all"].clone(), params["confirm"].clone()), (Value::Bool(true), Value::Bool(true)));
        let given = crate::given::Given::new("made up".into(), "");
        let with = pending.request_with(&given).params.unwrap();
        assert_eq!((&with["all"], &with["confirm"]), (&Value::Bool(true), &serde_json::json!({"password": "made up"})));
        assert!(!format!("{pending:?}").contains("made up"), "it isn't kept with the command");
        let bare = Pending::of(("library.rescan", "", ""), ("", ""), "home").unwrap().request(false);
        assert!(bare.section.is_none() && bare.item.is_none() && bare.params.is_none());
    }
}
