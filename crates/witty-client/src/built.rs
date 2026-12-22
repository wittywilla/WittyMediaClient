//! This build's version, as `build.rs` worked it out ([`crate::version`]).

/// As requests and reports send it: `0.10.0-alpha`, `2026.12.22-testing.1`.
pub const VERSION: &str = env!("WITTY_APP_VERSION");
/// As people see it: `0.10.0-alpha`, `Testing 2026.12.22.1 (in-progress build)`.
pub const SHOWN: &str = env!("WITTY_APP_VERSION_SHOWN");
/// The release it works towards, such as `0.10`. Not its version.
pub const RELEASE_LINE: &str = env!("WITTY_APP_RELEASE_LINE");
/// How the app names itself to a server.
pub const USER_AGENT: &str = concat!("WittyMediaClient/", env!("WITTY_APP_VERSION"));
