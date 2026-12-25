//! What went wrong with a game, in words a person can act on. By what the module says it was, and then by its words.

use serde_json::Value;

use crate::api::games::Refused;

/// Said where a profile may not play, whoever finds it out first.
pub const GAMES_OFF: &str = "Games are turned off for this profile.";

/// What can be done about it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Problem {
    pub title: String,
    pub body: String,
    pub retry: bool,
    /// Starting with the default settings may help.
    pub defaults: bool,
    /// This person can put it right in the settings.
    pub settings: bool,
    /// The page where it is put right, when it isn't the settings' front.
    pub page: Option<String>,
}

impl Problem {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self { title: title.into(), body: body.into(), retry: false, defaults: false, settings: false, page: None }
    }

    pub fn again(self) -> Self {
        Self { retry: true, ..self }
    }

    pub fn off() -> Self {
        Self::new("Games are off", format!("{GAMES_OFF} Whoever looks after this server can turn them on."))
    }

    /// The game runs, and nothing gets its picture here.
    pub fn no_way(words: &str) -> Self {
        let body = format!(
            "{words} This is usually a firewall or a network that blocks the connection. Trying again may pick another way through."
        );
        Self::new("The game started, but its picture can’t reach this device", body.trim_start()).again()
    }

    /// The same on a TV, where nothing can be set up: a phone is where that is done.
    pub fn on_tv(mut self) -> Self {
        if !self.settings || self.page.is_some() {
            return self;
        }
        self.settings = false;
        if self.title.contains("BIOS") {
            self.body.push_str(" A BIOS file is a file copied from a console you own.");
        }
        self.body
            .push_str(" This TV can’t set that up. On your phone, open your server in the web browser, then Settings.");
        self.body = self.body.trim_start().to_owned();
        self
    }

    /// It ended by itself, twice.
    pub fn stops(words: &str) -> Self {
        let body = format!("{words} Starting it again goes back to its last save.");
        Self { defaults: true, ..Self::new("This game keeps stopping", body.trim_start()).again() }
    }

    pub fn of(refused: &Refused, admin: bool, console: &str) -> Self {
        let on = |key: &str| refused.body.get(key).and_then(Value::as_bool).unwrap_or(false);
        let words = refused.words.as_str();
        let console = if console.is_empty() { "this console’s" } else { console };
        if refused.status == 403 {
            return if words.is_empty() {
                Self::off()
            } else {
                Self::new("This profile can’t play games right now", words)
            };
        }
        if on("needCore") {
            return if admin {
                let body = "This server needs a core for this console: a free program that plays its games. It can be installed in Settings.";
                Self { settings: true, ..Self::new(format!("Nothing to play {console} games with yet"), body) }
            } else {
                Self::new(
                    format!("This server can’t play {console} games yet"),
                    "It needs a core for this console, which whoever runs this server can install in Settings.",
                )
            };
        }
        for (key, title) in [
            ("needEmulator", format!("{console} games need an emulator")),
            ("otherCore", "This game needs a different core".into()),
            ("needBios", format!("{console} games need a BIOS file")),
            ("needsGpu", "This game needs a graphics card".into()),
        ] {
            if on(key) {
                return Self { settings: admin && key != "needsGpu", ..Self::new(title, words) };
            }
        }
        if on("encrypted") {
            let more = "Only a copy that isn’t encrypted can be played. The file on the server is untouched.";
            return Self::new("This game file is encrypted", format!("{words} {more}").trim_start());
        }
        if on("rig") {
            return Self::new("This game plays on another computer", words).again();
        }
        let lower = words.to_lowercase();
        let has = |part: &str| lower.contains(part);
        if has("graphics card") {
            return Self::new("This game needs a graphics card", words);
        }
        if has("file is missing") {
            return Self::new(
                "This game’s file has gone",
                "It was moved or deleted after the library was last scanned. Put it back, or scan the library again.",
            );
        }
        if refused.status == 503 || has("at once") || has("busy") || has("too many") {
            let body = format!("{words} Wait for another game to finish, then try again.");
            return Self::new("The server is busy", body.trim_start()).again();
        }
        if refused.status == 0 {
            return Self::new("Can’t reach the server", words).again();
        }
        let body = if words.is_empty() { "The server didn’t say why." } else { words };
        Self { defaults: true, ..Self::new("This game didn’t start", body).again() }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn refused(status: u16, words: &str, body: Value) -> Refused {
        Refused { status, words: words.into(), body }
    }

    #[test]
    fn a_profile_that_may_not_play_is_told_so_and_offered_nothing() {
        for problem in [
            Problem::off(),
            Problem::of(&refused(403, "", json!({})), true, "Made up"),
            Problem::of(&refused(403, GAMES_OFF, json!({"needCore": true})), true, "Made up"),
        ] {
            assert!(!problem.retry && !problem.defaults, "{problem:?}");
            assert!(problem.body.contains("turned off"), "{problem:?}");
        }
    }

    #[test]
    fn what_is_missing_is_named() {
        let of = |body| Problem::of(&refused(422, "It needs a file.", body), false, "Made up");
        assert_eq!(of(json!({"needBios": true})).title, "Made up games need a BIOS file");
        assert!(of(json!({"needCore": true})).title.contains("can’t play Made up"));
        assert!(of(json!({})).defaults);
        assert!(Problem::of(&refused(503, "", json!({})), false, "").retry);
    }

    #[test]
    fn a_tv_sends_setting_up_to_the_phone() {
        let admin = |body| Problem::of(&refused(422, "It needs a file.", body), true, "Made up").on_tv();
        let problem = admin(json!({"needBios": true}));
        assert!(
            !problem.settings && problem.body.contains("On your phone") && problem.body.contains("console you own")
        );
        assert_eq!(Problem::off().on_tv(), Problem::off());
    }
}
