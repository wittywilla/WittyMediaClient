//! This build's version, as `build.rs` worked it out ([`crate::version`]).

/// As requests and reports send it: `0.10.0-alpha`, `2026.12.22-testing.1`.
pub const VERSION: &str = env!("WITTY_APP_VERSION");
/// As people see it: `0.10.0-alpha`, `Testing 2026.12.22.1 (in-progress build)`.
pub const SHOWN: &str = env!("WITTY_APP_VERSION_SHOWN");
/// The release it works towards, such as `0.10`. Not its version.
pub const RELEASE_LINE: &str = env!("WITTY_APP_RELEASE_LINE");
/// How the app names itself to a server.
pub const USER_AGENT: &str = concat!("WittyMediaClient/", env!("WITTY_APP_VERSION"));

/// How far along a version is, in one word. `None` for one that is finished.
pub fn stage(version: &str) -> Option<&'static str> {
    let version = version.to_ascii_lowercase();
    [("nightly", "NIGHTLY"), ("testing", "TESTING"), ("alpha", "ALPHA"), ("beta", "BETA")]
        .into_iter()
        .find_map(|(part, word)| version.contains(part).then_some(word))
}

#[cfg(test)]
mod tests {
    use super::stage;

    #[test]
    fn a_version_says_how_far_along_it_is() {
        assert_eq!(stage("0.10.0-alpha"), Some("ALPHA"));
        assert_eq!(stage("2026.12.22-testing.1"), Some("TESTING"));
        assert_eq!(stage("1.0.0"), None);
    }
}
