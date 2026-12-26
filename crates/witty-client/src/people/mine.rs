//! What the account that is signed in here may do, as `GET /me/limits` tells it. It fails closed: what the server didn't
//! say, or what can't be read, isn't allowed.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;
use witty_client_api::types::{ChannelLimit, LimitFeature, Limits};

/// Every feature by the name the server has for it.
const FEATURES: [(&str, LimitFeature); 11] = [
    ("games", LimitFeature::Games),
    ("recordings", LimitFeature::Recordings),
    ("downloads", LimitFeature::Downloads),
    ("sharing", LimitFeature::Sharing),
    ("comments", LimitFeature::Comments),
    ("watchParties", LimitFeature::WatchParties),
    ("remoteControl", LimitFeature::RemoteControl),
    ("away", LimitFeature::Away),
    ("editProfile", LimitFeature::EditProfile),
    ("editLayout", LimitFeature::EditLayout),
    ("activity", LimitFeature::Activity),
];

/// The default is what is known before the server has answered: nothing is allowed.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mine {
    /// Without these the answer says nothing, and isn't one.
    features: BTreeMap<String, Value>,
    /// The parents have a PIN, so more time can be given with it.
    #[serde(default)]
    pub parents_pin_set: bool,
    /// What was asked for in more time today, if anything.
    #[serde(default)]
    pub time_asked: Option<Asked>,
    /// Whether titles may be asked for from this profile. Missing, or anything but true, is no.
    #[serde(rename = "mayAskForTitles", default)]
    may_ask_for_titles: Option<bool>,
    /// Leaving this profile takes that PIN. `None`: the server didn't say, which counts as yes.
    #[serde(default)]
    pin_to_leave: Option<bool>,
}

/// A request for more time, as the server keeps it for the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Asked {
    pub minutes: i32,
    /// The minutes given: `None` while nobody has answered, 0 for no.
    #[serde(default)]
    pub given: Option<i32>,
}

impl Mine {
    pub fn read(answer: &[u8]) -> Option<Self> {
        serde_json::from_slice(answer)
            .map_err(|error| log::warn!("What this profile may do can't be read: {error}"))
            .ok()
    }

    /// As the server answers it for someone who has games.
    #[cfg(test)]
    pub(crate) fn with_games() -> Self {
        Self { features: [("games".to_owned(), Value::Bool(true))].into(), ..Self::default() }
    }

    pub fn may(&self, feature: &str) -> bool {
        self.features.get(feature).and_then(Value::as_bool) == Some(true)
    }

    /// Whether a child may ask a parent for a title. Unknown is not.
    pub fn may_ask_for_titles(&self) -> bool {
        self.may_ask_for_titles == Some(true)
    }

    pub fn pin_to_leave(&self) -> bool {
        self.pin_to_leave != Some(false)
    }

    /// The same as the limits an account has, for whatever goes by those.
    pub fn as_limits(&self) -> Limits {
        let off = FEATURES.iter().filter(|(name, _)| !self.may(name)).map(|(_, feature)| feature.clone()).collect();
        // `liveTv` says either kind of channel is allowed. Which one, where the server says; where it doesn't, both.
        let tv = self.may("liveTv");
        let kind = |name: &str| tv && self.features.get(name).is_none_or(|on| on.as_bool() == Some(true));
        Limits {
            off: Some(off),
            channels: Some(ChannelLimit { library: kind("libraryChannels"), tuner: kind("tunerChannels") }),
            kept_on_device: Some(self.pin_to_leave()),
            ..Limits::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_server_did_not_allow_is_off() {
        let mine = Mine::read(br#"{"limited":true,"role":"kids","features":{"games":true,"sharing":false,"away":"yes"}}"#).unwrap();
        assert!(mine.may("games"));
        for off in ["sharing", "away", "downloads", "liveTv", "somethingNew"] {
            assert!(!mine.may(off), "{off}");
        }
        assert!(mine.pin_to_leave(), "it didn't say that anybody may leave");
        assert!(!mine.parents_pin_set);
        let limits = mine.as_limits();
        let off = limits.off.unwrap();
        assert!(!off.contains(&LimitFeature::Games));
        assert!(off.contains(&LimitFeature::Sharing) && off.contains(&LimitFeature::Away));
        assert_eq!(limits.channels, Some(ChannelLimit { library: false, tuner: false }));
        assert_eq!(limits.kept_on_device, Some(true));
    }

    #[test]
    fn each_kind_of_channel_is_allowed_by_its_own_word_and_neither_without_live_tv() {
        let channels = |features: &str| {
            let answer = format!(r#"{{"features":{features}}}"#);
            Mine::read(answer.as_bytes()).unwrap().as_limits().channels.unwrap()
        };
        let both = ChannelLimit { library: true, tuner: true };
        assert_eq!(channels(r#"{"liveTv":true}"#), both, "a server that says no more allows both");
        assert_eq!(
            channels(r#"{"liveTv":true,"libraryChannels":true,"tunerChannels":false}"#),
            ChannelLimit { library: true, tuner: false }
        );
        assert_eq!(
            channels(r#"{"liveTv":true,"tunerChannels":"yes"}"#),
            ChannelLimit { library: true, tuner: false }
        );
        for none in [r#"{}"#, r#"{"tunerChannels":true}"#, r#"{"liveTv":false,"libraryChannels":true}"#] {
            assert_eq!(channels(none), ChannelLimit { library: false, tuner: false }, "{none}");
        }
    }

    #[test]
    fn asking_for_time_gives_none_and_allows_nothing_more() {
        let answer = br#"{"features":{"games":false},"timeAsked":{"minutes":30,"askedAt":"2030-01-01T18:00:00Z","given":60}}"#;
        let mine = Mine::read(answer).unwrap();
        assert_eq!(mine.time_asked, Some(Asked { minutes: 30, given: Some(60) }));
        assert!(!mine.may("games"));
        let waiting = Mine::read(br#"{"features":{},"timeAsked":{"minutes":30,"askedAt":"x"}}"#).unwrap();
        assert_eq!(waiting.time_asked, Some(Asked { minutes: 30, given: None }));
        assert_eq!(Mine::read(br#"{"features":{"games":true},"timeAsked":"soon"}"#), None, "unreadable allows nothing");
    }

    #[test]
    fn an_answer_that_says_nothing_allows_nothing() {
        for answer in ["", "{}", r#"{"limited":false}"#, r#"{"features":null}"#, "<html>"] {
            assert_eq!(Mine::read(answer.as_bytes()), None, "{answer}");
        }
        let unknown = Mine::default();
        assert!(FEATURES.iter().all(|(name, _)| !unknown.may(name)));
        assert!(unknown.pin_to_leave());
    }

    #[test]
    fn a_grown_up_without_limits_may_do_everything() {
        let features: BTreeMap<&str, bool> = FEATURES.iter().map(|(name, _)| (*name, true)).chain([("liveTv", true)]).collect();
        let answer = serde_json::json!({"limited": false, "features": features, "pinToLeave": false}).to_string();
        let limits = Mine::read(answer.as_bytes()).unwrap().as_limits();
        assert_eq!(limits.off, Some(Vec::new()));
        assert_eq!(limits.kept_on_device, Some(false));
    }

    #[test]
    fn titles_may_be_asked_for_only_when_the_server_says_so() {
        assert!(Mine::read(br#"{"features":{},"mayAskForTitles":true}"#).unwrap().may_ask_for_titles());
        for no in [r#"{"features":{}}"#, r#"{"features":{},"mayAskForTitles":false}"#, r#"{"features":{},"mayAskForTitles":"yes"}"#] {
            assert!(Mine::read(no.as_bytes()).is_none_or(|mine| !mine.may_ask_for_titles()), "{no}");
        }
        assert!(!Mine::default().may_ask_for_titles());
    }
}
