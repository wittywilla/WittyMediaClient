//! The password that is given again, for what the server only does for somebody who has just typed it. It is made of what
//! was typed in the app's own dialog, goes with one request to the server that asked, and is dropped with it: it is
//! never logged, kept, or sent a second time.
//!
//! The server has two ways. A module's command takes it in `params.confirm` and a module's route in two headers, each
//! for that request alone (`WM4062` when it is missing). The server's own commands want the session confirmed first
//! (`confirm_needed`, then `POST /api/v2/me/confirm`), and are then sent as they were.

use serde_json::{Map, Value};
use ureq::http::HeaderValue;
use witty_client_api::Secret;

/// The parameter of a command that it goes in.
pub const CONFIRM: &str = "confirm";
/// A module's command or route wants the password, and none came or it lacked the code.
pub const NEEDED: &str = "WM4062";

const PASSWORD: &str = "x-wms-confirm-password";
const CODE: &str = "x-wms-confirm-code";

/// What was typed, for one request. It can't be copied, and printing it shows nothing.
#[derive(Debug)]
pub struct Given {
    password: Secret,
    code: Option<Secret>,
}

impl Given {
    pub fn new(password: String, code: &str) -> Self {
        let code = Some(code.trim()).filter(|code| !code.is_empty()).map(Secret::new);
        Self { password: Secret::new(password), code }
    }

    /// Takes what a page's own question put in a command's parameters out of them, so it isn't kept with the command.
    pub fn taken(params: &mut Map<String, Value>) -> Option<Self> {
        params.get(CONFIRM)?.get("password")?;
        let Some(Value::Object(mut typed)) = params.remove(CONFIRM) else { return None };
        let mut text = |name: &str| match typed.remove(name) {
            Some(Value::String(text)) => Some(text),
            _ => None,
        };
        let password = text("password")?;
        Some(Self::new(password, &text("code").unwrap_or_default()))
    }

    pub fn password(&self) -> &str {
        self.password.expose()
    }

    pub fn code(&self) -> &str {
        self.code.as_ref().map_or("", Secret::expose)
    }

    /// As a module's command takes it.
    pub fn param(&self) -> Value {
        let mut typed = Map::from_iter([("password".to_owned(), Value::from(self.password()))]);
        if let Some(code) = &self.code {
            typed.insert("code".into(), code.expose().into());
        }
        Value::Object(typed)
    }

    /// As a module's route takes it: the bytes of what was typed. `None` when it can't be in a header, which no
    /// password that could be typed is.
    pub fn headers(&self) -> Option<Vec<(&'static str, HeaderValue)>> {
        let value = |text: &str| {
            let mut value = HeaderValue::from_bytes(text.as_bytes()).ok()?;
            value.set_sensitive(true);
            Some(value)
        };
        let mut all = vec![(PASSWORD, value(self.password())?)];
        if let Some(code) = &self.code {
            all.push((CODE, value(code.expose())?));
        }
        Some(all)
    }
}

/// How the server takes the password for a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// With the command, for it alone.
    Beside,
    /// Before it, for this device's session.
    Session,
}

impl Way {
    /// A module's command is `<module>:<op>`.
    pub fn of(op: &str) -> Self {
        if op.contains(':') { Self::Beside } else { Self::Session }
    }

    /// What a refusal of something that was sent without a password asks for. `None` when it is about something else.
    pub fn asked(status: i32, code: &str) -> Option<Self> {
        match (status, code) {
            (403, NEEDED) => Some(Self::Beside),
            (403, "confirm_needed") => Some(Self::Session),
            _ => None,
        }
    }
}

/// Why what was typed wasn't taken. The person may type it again; nothing is sent again by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    pub words: String,
    /// The account signs in with a code too, which goes with the password.
    pub code: bool,
}

impl Wrong {
    /// Reads a refusal of a request that had a password. `None` when it is the answer to the request itself.
    pub fn of(status: i32, code: &str, words: &str) -> Option<Self> {
        let (words, code) = match code {
            "WM2011" | "wrong_password" => ("That isn't your password. Type it again.", false),
            NEEDED | "code_needed" => ("Type the code from your authenticator app as well.", true),
            "code_wrong" => ("That code isn't right. Type your password and a new code.", true),
            "WM2013" | "too_many_tries" => ("Too many wrong tries. Wait a little and try again.", false),
            _ if status == 429 => (words, false),
            _ => return None,
        };
        Some(Self { words: words.to_owned(), code })
    }
}

/// A server for tests that gives these answers in turn, and keeps what it was sent.
#[cfg(test)]
pub(crate) mod trial {
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    pub fn serve(answers: Vec<(u16, String)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let heard = Arc::new(Mutex::new(Vec::new()));
        let kept = heard.clone();
        std::thread::spawn(move || {
            for (status, body) in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let (mut request, mut some) = (Vec::new(), [0; 4096]);
                loop {
                    let read = stream.read(&mut some).unwrap();
                    request.extend_from_slice(&some[..read]);
                    let text = String::from_utf8_lossy(&request).into_owned();
                    let Some((head, sent)) = text.split_once("\r\n\r\n") else { continue };
                    let length = head.lines().find_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse::<usize>().unwrap())
                    });
                    if read == 0 || sent.len() >= length.unwrap_or(0) {
                        kept.lock().unwrap().push(text);
                        break;
                    }
                }
                let kind = if status < 400 { "application/json" } else { "application/problem+json" };
                let length = body.len();
                write!(
                    stream,
                    "HTTP/1.1 {status} Said\r\ncontent-type: {kind}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
                )
                .unwrap();
            }
        });
        (address, heard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_was_typed_is_taken_out_of_the_parameters_and_never_printed() {
        let mut params =
            json!({"n": 4, "confirm": {"password": "hunter2", "code": " 123456 "}}).as_object().unwrap().clone();
        let given = Given::taken(&mut params).unwrap();
        assert_eq!(Value::Object(params), json!({"n": 4}));
        assert_eq!(given.param(), json!({"password": "hunter2", "code": "123456"}));
        let printed = format!("{given:?} {:?}", given.headers().unwrap());
        assert!(!printed.contains("hunter2") && !printed.contains("123456"), "{printed}");
        // A yes, and the word a form asks for, stay where they are.
        for other in [json!(true), json!("RESTORE")] {
            let mut params = Map::from_iter([(CONFIRM.to_owned(), other.clone())]);
            assert!(Given::taken(&mut params).is_none());
            assert_eq!(params[CONFIRM], other);
        }
    }

    #[test]
    fn a_header_has_the_bytes_that_were_typed_and_a_code_only_when_there_is_one() {
        let headers = Given::new("é€ ".into(), "  ").headers().unwrap();
        assert_eq!(headers.len(), 1);
        assert_eq!((headers[0].0, headers[0].1.as_bytes()), (PASSWORD, "é€ ".as_bytes()));
        assert_eq!(Given::new("p".into(), "12 ").headers().unwrap()[1].1.as_bytes(), b"12");
        assert!(Given::new("a\nb".into(), "").headers().is_none(), "nothing gets into the request's own lines");
    }

    #[test]
    fn a_refusal_asks_once_and_a_wrong_password_is_told_from_the_answer() {
        assert_eq!(Way::asked(403, "WM4062"), Some(Way::Beside));
        assert_eq!(Way::asked(403, "confirm_needed"), Some(Way::Session));
        assert_eq!(Way::asked(403, "not_offered"), None);
        assert!(!Wrong::of(403, "WM2011", "").unwrap().code);
        assert!(Wrong::of(403, "WM4062", "").unwrap().code);
        assert!(Wrong::of(429, "WM2013", "").is_some());
        assert_eq!(Wrong::of(404, "not_found", "Gone"), None);
        assert_eq!(Wrong::of(0, "", "The server didn't answer."), None);
    }
}
