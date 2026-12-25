//! The person's games, for a host that stands them somewhere as things to pick up: the headset's consoles. Every call
//! blocks, so it is asked from a thread of the host's own.

use std::time::Duration;

use serde_json::Value;

use crate::api::{Api, encode};

const USUAL: Duration = Duration::from_secs(20);
const KIND: &str = "game";
/// As many as are asked for at a time (the ones played last come first), and in all.
const PAGE: usize = 200;
const MOST: usize = 4000;

/// One game of the library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShelfGame {
    pub id: String,
    pub title: String,
    /// What it came on, in the module's words: `cartridge`, `disc`, `tape` and so on.
    pub form: String,
    /// The path of the cover in the module's list, empty where it has none.
    pub poster: String,
}

/// Asks the games module what the person has.
#[derive(Clone)]
pub struct Shelf {
    api: Api,
}

impl Shelf {
    pub(crate) fn new(api: Api) -> Self {
        Self { api }
    }

    fn base(&self) -> Result<String, String> {
        let (module, _) = self.api.player_of(KIND)?.ok_or("Nothing plays games on this server.")?;
        Ok(format!("/api/v2/modules/{}", encode(&module)))
    }

    fn get(&self, path: &str) -> Result<Vec<u8>, String> {
        let answer = self.api.games_call(USUAL, "GET", path, None);
        answer.map(|bytes| bytes.to_vec()).map_err(|refused| refused.words)
    }

    pub fn games(&self) -> Result<Vec<ShelfGame>, String> {
        let base = self.base()?;
        let (mut games, mut offset) = (Vec::new(), 0);
        loop {
            let path = format!("{base}/games?sort=played&limit={PAGE}&offset={offset}");
            let answer: Value = serde_json::from_slice(&self.get(&path)?).map_err(|error| error.to_string())?;
            let page = answer["items"].as_array().map_or(0, Vec::len);
            games.extend(read(&answer));
            offset += page;
            let total = answer["total"].as_u64().unwrap_or(0);
            if page == 0 || offset as u64 >= total || games.len() >= MOST {
                return Ok(games);
            }
        }
    }

    /// The cover in the module's list, for a game with no picture of the person's own.
    pub fn poster(&self, path: &str) -> Option<Vec<u8>> {
        // Only the server's own paths: the session's token goes with the request.
        if !path.starts_with("/api/") {
            return None;
        }
        self.get(path).ok().filter(|bytes| !bytes.is_empty())
    }

    /// The person's own picture of a game for one role (`media`, `boxfront`, `boxback`, `boxspine`, `logo`). `None`
    /// where there is none, and the host draws its own.
    pub fn art(&self, id: &str, role: &str) -> Option<Vec<u8>> {
        let path = format!("{}/games/{}/own-art/{role}", self.base().ok()?, encode(id));
        self.get(&path).ok().filter(|bytes| !bytes.is_empty())
    }
}

fn read(answer: &Value) -> Vec<ShelfGame> {
    let words = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let of = |row: &Value| {
        let id = match &row["id"] {
            Value::String(id) if !id.is_empty() => id.clone(),
            Value::Number(id) => id.to_string(),
            _ => return None,
        };
        Some(ShelfGame { id, title: words(&row["title"]), form: words(&row["form"]), poster: words(&row["poster"]) })
    };
    answer["items"].as_array().into_iter().flatten().filter_map(of).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_games_list_is_read_with_what_each_came_on() {
        let answer = json!({"items": [{"id": 7, "title": "Star Tide", "form": "cartridge", "poster": "/api/v2/pictures/p1"}, {"title": "No name"}]});
        let games = read(&answer);
        assert_eq!(
            games,
            [ShelfGame {
                id: "7".into(),
                title: "Star Tide".into(),
                form: "cartridge".into(),
                poster: "/api/v2/pictures/p1".into()
            }]
        );
    }
}
