//! What a server has of the things not every server has. One that says so has the rest left out of the app, instead of
//! being offered and then refused; one that says nothing is taken to have everything, and answers for itself.

use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Features(Option<BTreeSet<String>>);

/// The rows of the settings menu that stand for something a server may lack, and its name there.
const ROWS: [(&str, &str); 14] = [
    ("yourYear", "yourYear"),
    ("shareLinks", "shareLinks"),
    ("gameSettings", "games"),
    ("controllers", "games"),
    ("gaming", "games"),
    ("gamePcs", "gamePcs"),
    ("remoteControl", "remote"),
    ("watchParty", "watchParties"),
    ("moduleSettings", "modules"),
    ("moduleStore", "modules"),
    ("liveTv", "liveTv"),
    ("libraryTranscoding", "libraryTranscoding"),
    ("remote", "remoteAccess"),
    ("wittyRigs", "wittyRigs"),
];

impl Features {
    /// Reads `features`, a list of names, from what `GET /api/v2/server` answers.
    pub fn read(server: &[u8]) -> Self {
        #[derive(serde::Deserialize)]
        struct Told {
            features: Option<BTreeSet<String>>,
        }
        Self(serde_json::from_slice::<Told>(server).ok().and_then(|told| told.features))
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.as_ref().is_none_or(|names| names.contains(name))
    }

    pub fn has_row(&self, row: &str) -> bool {
        ROWS.iter().find(|(id, _)| *id == row).is_none_or(|(_, name)| self.has(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_that_says_nothing_has_everything_and_one_that_does_has_only_that() {
        assert!(Features::read(b"{}").has("games"));
        let some = Features::read(br#"{"features": ["liveTv"]}"#);
        assert!(some.has_row("liveTv") && !some.has_row("gaming") && some.has_row("password"));
    }
}
