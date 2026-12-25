//! A child asks a parent for one title, and sees what became of it. The server answers in its own words; what can't be
//! read, or a state from a newer server, is not shown as anything but unknown.

use serde::Deserialize;

/// waiting: nobody has answered. yes: it can be opened now. no: not now. ended: nobody answered in time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Waiting,
    Yes,
    No,
    Ended,
    /// A word from a newer server.
    #[serde(other)]
    Unknown,
}

/// One request for a title, as `GET /me/title-requests` keeps it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub id: String,
    pub words: String,
    pub state: State,
    /// The title a parent gave, while the state is yes.
    #[serde(default)]
    pub item_id: Option<String>,
    /// Whether that is for one viewing, to be started within a day.
    #[serde(default)]
    pub once: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct Requests {
    pub requests: Vec<Request>,
}

/// The words a child may ask with: one to 200 letters, as the server checks them.
pub fn words_fit(words: &str) -> bool {
    let length = words.trim().chars().count();
    (1..=200).contains(&length)
}

/// The body of `POST /me/title-requests`. The title is sent only when the app knows one.
pub fn ask_body(words: &str, item_id: Option<&str>) -> serde_json::Value {
    let mut body = serde_json::json!({ "words": words.trim() });
    if let Some(item_id) = item_id.filter(|id| !id.is_empty() && id.len() <= 40) {
        body["itemId"] = serde_json::Value::String(item_id.to_owned());
    }
    body
}

/// The requests that can be read. A request whose state is unknown is kept out of the list.
pub fn read(answer: &[u8]) -> Option<Vec<Request>> {
    let all: Requests = serde_json::from_slice(answer)
        .map_err(|error| log::warn!("The title requests can't be read: {error}"))
        .ok()?;
    Some(all.requests.into_iter().filter(|one| one.state != State::Unknown).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_read_in_the_servers_words() {
        let answer = br#"{"requests":[{"id":"7","words":"Heat","askedAt":"x","endsAt":"y","state":"yes","itemId":"12","once":true,"until":"z"}]}"#;
        let list = read(answer).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].state, State::Yes);
        assert_eq!(list[0].item_id.as_deref(), Some("12"));
        assert_eq!(list[0].once, Some(true));
    }

    #[test]
    fn a_state_from_a_newer_server_is_left_out() {
        let answer = br#"{"requests":[{"id":"1","words":"A","askedAt":"x","endsAt":"y","state":"maybe"},{"id":"2","words":"B","askedAt":"x","endsAt":"y","state":"waiting"}]}"#;
        let list = read(answer).unwrap();
        assert_eq!(list.iter().map(|one| one.id.as_str()).collect::<Vec<_>>(), ["2"]);
    }

    #[test]
    fn an_answer_that_cannot_be_read_gives_nothing() {
        for answer in ["", "{}", r#"{"requests":"none"}"#, "<html>"] {
            assert_eq!(read(answer.as_bytes()), None, "{answer}");
        }
    }

    #[test]
    fn words_must_be_one_to_two_hundred_letters() {
        assert!(!words_fit(""));
        assert!(!words_fit("   "));
        assert!(words_fit(" Heat "));
        assert!(words_fit(&"a".repeat(200)));
        assert!(!words_fit(&"a".repeat(201)));
    }

    #[test]
    fn the_title_is_sent_only_when_it_is_a_real_id() {
        assert_eq!(ask_body(" Heat ", None), serde_json::json!({"words": "Heat"}));
        assert_eq!(ask_body("Heat", Some("")), serde_json::json!({"words": "Heat"}));
        assert_eq!(ask_body("Heat", Some(&"x".repeat(41))), serde_json::json!({"words": "Heat"}));
        assert_eq!(ask_body("Heat", Some("12")), serde_json::json!({"words": "Heat", "itemId": "12"}));
    }
}
