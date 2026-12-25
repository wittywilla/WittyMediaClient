//! Looking for a newer version of the app, on a computer. It is only ever offered: the app downloads and installs
//! nothing, so the person gets it from the release's own page, in their browser. Anything that can't be read plainly
//! offers nothing.

use crate::version::Version;

const PROJECT: &str = "wittywilla/WittyMediaClient";

/// The page of a version's release. Made from the version alone: nothing a server says is opened.
pub fn page(version: Version) -> String {
    format!("https://github.com/{PROJECT}/releases/tag/v{version}")
}

#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
pub use computer::ask;

#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
mod computer {
    use std::time::Duration;

    use serde::Deserialize;

    use super::PROJECT;
    use crate::version::{self, Version};

    /// The most of the list that is read.
    const MOST: u64 = 8 * 1024 * 1024;

    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
        draft: bool,
    }

    /// The release to offer to `installed`, from GitHub's list. A draft isn't published, and a tag that isn't exactly
    /// `v` and a version isn't a release of the app.
    fn newest(installed: Version, listed: &[u8]) -> Option<Version> {
        let releases: Vec<Release> = serde_json::from_slice(listed).ok()?;
        let offered: Vec<Version> = releases
            .into_iter()
            .filter(|release| !release.draft)
            .filter_map(|release| {
                let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
                (release.tag_name == format!("v{version}")).then_some(version)
            })
            .collect();
        version::offer(installed, installed.channel(), &offered)
    }

    /// Asks GitHub, over HTTPS alone. It takes as long as the network does, so not on the window's thread.
    pub fn ask() -> Option<Version> {
        let installed = Version::parse(crate::built::VERSION).ok()?;
        #[expect(deprecated, reason = "the replacement needs CMake for every target")]
        let tls = rustls::crypto::ring::default_provider();
        // Only the first call can set it, and they'd all set the same one.
        let _ = tls.install_default();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(ureq::Proxy::try_from_env())
            .https_only(true)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(20)))
            .user_agent(crate::built::USER_AGENT)
            .build()
            .into();
        let listed = agent
            .get(format!("https://api.github.com/repos/{PROJECT}/releases?per_page=30"))
            .header("accept", "application/vnd.github+json")
            .call()
            .and_then(|mut answer| answer.body_mut().with_config().limit(MOST).read_to_vec());
        match listed {
            Ok(listed) => newest(installed, &listed),
            Err(error) => {
                log::info!("Whether there is a newer version couldn't be asked: {error}");
                None
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn offered(installed: &str, listed: &str) -> Option<String> {
            newest(Version::parse(installed).unwrap(), listed.as_bytes()).map(|version| version.to_string())
        }

        #[test]
        fn the_latest_published_release_of_a_steady_enough_channel_is_offered() {
            let listed = r#"[{"tag_name":"v0.10.0","draft":false},{"tag_name":"v0.10.1-beta","draft":false},
                {"tag_name":"v0.11.0","draft":true},{"tag_name":"v0.7.0","draft":false},
                {"tag_name":"other/v9.0.0","draft":false},{"tag_name":"v9.0","draft":false}]"#;
            assert_eq!(offered("0.10.0-alpha", listed), Some("0.10.1-beta".into()));
            assert_eq!(offered("0.9.0", listed), Some("0.10.0".into()));
            assert_eq!(offered("0.10.0", listed), None);
            assert_eq!(offered("2026.12.22-testing.1", listed), None);
        }

        #[test]
        fn a_list_that_cannot_be_read_offers_nothing() {
            for listed in ["", "{}", r#"{"message":"rate limit"}"#, r#"[{"tag_name":"v1.0.0"}]"#, "<html>"] {
                assert_eq!(offered("0.10.0", listed), None, "{listed}");
            }
        }
    }
}
