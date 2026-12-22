//! Versions, and what follows from one: its channel, the words people see, which of two is newer, and the numbers each
//! store asks for. docs/RUST-REBUILD.md, "Versions and channels". Pure and without dependencies, because `build.rs`
//! compiles this file too, so the app and its packages can't work them out differently.

use std::cmp::Ordering;
use std::fmt;

/// The most builds one channel can have in a day: the Android and Windows numbers keep two digits for it.
pub const MAX_BUILD: u32 = 99;
/// Dated versions count their days from 1 January of this year.
const FIRST_YEAR: u32 = 2026;
/// The Windows major number is the year less 2000, and stops at 255.
const LAST_YEAR: u32 = 2255;
/// The most an `alpha.N` or `beta.N` can be.
const MAX_PRERELEASE: u32 = 39;

/// Where a build comes from, the least steady first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel {
    Nightly,
    Testing,
    Alpha,
    Beta,
    Stable,
}

impl Channel {
    /// Nightly and testing builds are versioned by date, and are work in progress and never releases.
    pub fn dated(self) -> bool {
        matches!(self, Self::Nightly | Self::Testing)
    }

    /// Whether someone following this channel is offered builds of `offered`: nightly and testing only their own, the
    /// others their own or a steadier one.
    pub fn accepts(self, offered: Self) -> bool {
        if self.dated() { offered == self } else { offered >= self }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Nightly => "nightly",
            Self::Testing => "testing",
            Self::Alpha => "alpha",
            Self::Beta => "beta",
            Self::Stable => "stable",
        }
    }
}

/// What follows `x.y.z`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// `-alpha` is 0, `-alpha.3` is 3.
    Alpha(u32),
    Beta(u32),
    Stable,
}

impl Stage {
    /// Two digits that rise from each stage to the next.
    fn number(self) -> u32 {
        match self {
            Self::Alpha(n) => n,
            Self::Beta(n) => MAX_PRERELEASE + 1 + n,
            Self::Stable => 99,
        }
    }
}

/// A version of the app. Only [`Version::parse`] makes one from text, and keeps every part in the range the store
/// numbers can hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    /// `0.10.0`, `0.10.0-alpha`, `0.10.0-beta.2`.
    Release { major: u32, minor: u32, patch: u32, stage: Stage },
    /// `2026.12.22-testing.1`: the UTC date, and that day's build.
    Dated { year: u32, month: u32, day: u32, channel: Channel, build: u32 },
}

/// Digits with no sign and no leading zero.
fn number(text: &str) -> Option<u32> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits || (text.len() > 1 && text.starts_with('0')) {
        return None;
    }
    text.parse().ok()
}

fn days_in_month(year: u32, month: u32) -> u32 {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// How many days after 1 January of [`FIRST_YEAR`] a date is.
fn day_index(year: u32, month: u32, day: u32) -> u32 {
    let years: u32 = (FIRST_YEAR..year).map(|y| 337 + days_in_month(y, 2)).sum();
    let months: u32 = (1..month).map(|m| days_in_month(year, m)).sum();
    years + months + day - 1
}

impl Version {
    pub fn parse(text: &str) -> Result<Self, String> {
        Self::read(text).ok_or_else(|| {
            format!(
                "\"{text}\" isn't a version: use x.y.z, x.y.z-alpha[.n], x.y.z-beta[.n], YYYY.M.D-testing.n or \
                 YYYY.M.D-nightly.n (no leading zeros)"
            )
        })
    }

    fn read(text: &str) -> Option<Self> {
        let (core, suffix) = match text.split_once('-') {
            Some((core, suffix)) => (core, Some(suffix)),
            None => (text, None),
        };
        let mut parts = core.split('.').map(number);
        let (first, second, third) = (parts.next()??, parts.next()??, parts.next()??);
        if parts.next().is_some() {
            return None;
        }
        let (word, n) = match suffix {
            None => ("", None),
            Some(suffix) => match suffix.split_once('.') {
                Some((word, n)) => (word, Some(number(n).filter(|n| *n > 0)?)),
                None => (suffix, None),
            },
        };
        let channel = match word {
            "nightly" => Some(Channel::Nightly),
            "testing" => Some(Channel::Testing),
            _ => None,
        };
        if let Some(channel) = channel {
            let (year, month, day, build) = (first, second, third, n?);
            let real = (FIRST_YEAR..=LAST_YEAR).contains(&year)
                && (1..=12).contains(&month)
                && (1..=days_in_month(year, month)).contains(&day)
                && build <= MAX_BUILD;
            return real.then_some(Self::Dated { year, month, day, channel, build });
        }
        let (major, minor, patch) = (first, second, third);
        let stage = match (word, n) {
            ("", None) if suffix.is_none() => Stage::Stable,
            ("alpha", n) if n.unwrap_or(0) <= MAX_PRERELEASE => Stage::Alpha(n.unwrap_or(0)),
            ("beta", n) if n.unwrap_or(0) <= MAX_PRERELEASE => Stage::Beta(n.unwrap_or(0)),
            _ => return None,
        };
        // Apple's first number takes major 98 at most; a year here would be a date without its channel.
        (major <= 98 && minor <= 99 && patch <= 99).then_some(Self::Release { major, minor, patch, stage })
    }

    pub fn channel(self) -> Channel {
        match self {
            Self::Release { stage: Stage::Alpha(_), .. } => Channel::Alpha,
            Self::Release { stage: Stage::Beta(_), .. } => Channel::Beta,
            Self::Release { stage: Stage::Stable, .. } => Channel::Stable,
            Self::Dated { channel, .. } => channel,
        }
    }

    /// What it's called: `Testing 2026.12.22.1`, or a release's own number.
    pub fn name(self) -> String {
        match self {
            Self::Release { .. } => self.to_string(),
            Self::Dated { year, month, day, channel, build } => {
                let word = if channel == Channel::Nightly { "Nightly" } else { "Testing" };
                format!("{word} {year}.{month}.{day}.{build}")
            }
        }
    }

    /// What people are shown: a dated build always says it's work in progress.
    pub fn shown(self) -> String {
        if self.channel().dated() { format!("{} (in-progress build)", self.name()) } else { self.name() }
    }

    /// Which is later. `None` when they can't be compared: a dated version against a numbered one, or nightly against
    /// testing.
    pub fn order(self, other: Self) -> Option<Ordering> {
        match (self, other) {
            (
                Self::Release { major, minor, patch, stage },
                Self::Release { major: major2, minor: minor2, patch: patch2, stage: stage2 },
            ) => Some((major, minor, patch, stage).cmp(&(major2, minor2, patch2, stage2))),
            (
                Self::Dated { year, month, day, channel, build },
                Self::Dated { year: year2, month: month2, day: day2, channel: channel2, build: build2 },
            ) if channel == channel2 => Some((year, month, day, build).cmp(&(year2, month2, day2, build2))),
            _ => None,
        }
    }

    pub fn numbers(self) -> Numbers {
        match self {
            Self::Release { major, minor, patch, stage } => {
                let stage = stage.number();
                Numbers {
                    android_code: ((major * 10_000 + minor * 100 + patch) * 100) + stage,
                    apple_short: format!("{major}.{minor}.{patch}"),
                    // 100 more than the major and minor need, to be past the build counters of the apps before.
                    apple_build: format!("{}.{patch}.{stage}", (major + 1) * 100 + minor),
                    msi: format!("{major}.{minor}.{}", patch * 100 + stage),
                }
            }
            Self::Dated { year, month, day, build, .. } => {
                let days = day_index(year, month, day);
                Numbers {
                    android_code: days * 100 + build,
                    apple_short: format!("{year}.{month}.{day}"),
                    apple_build: format!("{}.{}.{build}", days / 100 + 1, days % 100),
                    msi: format!("{}.{month}.{}", year - 2000, day * 100 + build),
                }
            }
        }
    }
}

/// The version as files, tags and requests have it.
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Release { major, minor, patch, stage } => {
                write!(f, "{major}.{minor}.{patch}")?;
                match stage {
                    Stage::Stable => Ok(()),
                    Stage::Alpha(0) => f.write_str("-alpha"),
                    Stage::Beta(0) => f.write_str("-beta"),
                    Stage::Alpha(n) => write!(f, "-alpha.{n}"),
                    Stage::Beta(n) => write!(f, "-beta.{n}"),
                }
            }
            Self::Dated { year, month, day, channel, build } => {
                write!(f, "{year}.{month}.{day}-{}.{build}", channel.word())
            }
        }
    }
}

/// Whether `offered` is an update for someone with `installed` who follows the channel it came from.
pub fn is_newer(installed: Version, offered: Version) -> bool {
    installed.channel().accepts(offered.channel()) && installed.order(offered) == Some(Ordering::Less)
}

/// Which of the versions on offer to offer, if any: the latest that `following` accepts and is later than `installed`.
/// Someone moving between dated and numbered channels is offered nothing, as the two can't be compared.
pub fn offer(installed: Version, following: Channel, offered: &[Version]) -> Option<Version> {
    offered
        .iter()
        .copied()
        .filter(|version| following.accepts(version.channel()))
        .filter(|version| installed.order(*version) == Some(Ordering::Less))
        // Everything left can be compared: it is all of the installed version's kind, and of one dated channel.
        .max_by(|a, b| a.order(*b).unwrap_or(Ordering::Equal))
}

/// The numbers the stores and installers ask for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Numbers {
    /// Android's `versionCode`.
    pub android_code: u32,
    /// Apple's `CFBundleShortVersionString`.
    pub apple_short: String,
    /// Apple's `CFBundleVersion`.
    pub apple_build: String,
    /// A Windows installer's `ProductVersion`.
    pub msi: String,
}

/// One build: its version, and the release it works towards, such as `0.10`, which is never shown as its version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    pub version: Version,
    pub line: String,
}

impl Build {
    /// What `WITTY_VERSION` and `WITTY_RELEASE_LINE` say (empty counts as unset), with Cargo's version for the rest.
    pub fn resolve(version: Option<&str>, line: Option<&str>, cargo: &str) -> Result<Self, String> {
        let set = |value: Option<&str>| value.filter(|value| !value.is_empty()).map(str::to_owned);
        let version = Version::parse(&set(version).unwrap_or_else(|| cargo.to_owned()))?;
        let line_of = |version: Version| match version {
            Version::Release { major, minor, .. } => Some(format!("{major}.{minor}")),
            Version::Dated { .. } => None,
        };
        let asked = set(line);
        if let Some(asked) = &asked {
            let good = asked.split_once('.').is_some_and(|(a, b)| number(a).is_some() && number(b).is_some());
            if !good {
                return Err(format!("\"{asked}\" isn't a release line: use major.minor, such as 0.10"));
            }
        }
        let line = match (line_of(version), asked) {
            (Some(own), Some(asked)) if own != asked => {
                return Err(format!("{version} is of the {own} line, not {asked}"));
            }
            (Some(own), _) => own,
            (None, Some(asked)) => asked,
            (None, None) => line_of(Version::parse(cargo)?)
                .ok_or_else(|| "Cargo.toml's version has to be a numbered one".to_owned())?,
        };
        Ok(Self { version, line })
    }

    /// The lines the packaging scripts read with `.`, so every value is quoted for a shell.
    pub fn env_file(&self) -> String {
        let numbers = self.version.numbers();
        [
            ("APP_VERSION", self.version.to_string()),
            ("APP_VERSION_SHOWN", self.version.shown()),
            ("APP_RELEASE_LINE", self.line.clone()),
            ("ANDROID_VERSION_CODE", numbers.android_code.to_string()),
            ("APPLE_SHORT_VERSION", numbers.apple_short),
            ("APPLE_BUNDLE_VERSION", numbers.apple_build),
            ("MSI_PRODUCT_VERSION", numbers.msi),
        ]
        .map(|(name, value)| format!("{name}='{value}'\n"))
        .concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap_or_else(|why| panic!("{why}"))
    }

    #[test]
    fn both_kinds_are_read_and_written_the_same() {
        for text in [
            "0.10.0",
            "0.10.0-alpha",
            "0.10.0-alpha.39",
            "0.10.0-beta",
            "0.10.0-beta.2",
            "98.99.99",
            "2026.12.22-testing.1",
            "2027.1.5-nightly.99",
            "2028.2.29-testing.3",
        ] {
            assert_eq!(v(text).to_string(), text);
        }
    }

    #[test]
    fn malformed_versions_are_refused() {
        for text in [
            "",
            "0.10",
            "0.10.0.1",
            "v0.10.0",
            "0.10.0 ",
            "0.010.0",
            "0.+1.0",
            "0.10.0-",
            "0.10.0-rc.1",
            "0.10.0-alpha.0",
            "0.10.0-alpha.40",
            "0.10.0-alpha.1.2",
            "0.10.0+5",
            "99.0.0",
            "0.100.0",
            "0.0.100",
            "4294967296.0.0",
            "2026.12.22",
            "2026.12.22-testing",
            "2026.12.22-testing.0",
            "2026.12.22-testing.01",
            "2026.12.22-testing.100",
            "2026.01.5-testing.1",
            "2026.1.05-testing.1",
            "2026.13.1-testing.1",
            "2026.0.1-testing.1",
            "2026.4.31-nightly.1",
            "2027.2.29-nightly.1",
            "2025.12.31-nightly.1",
            "2256.1.1-nightly.1",
            "0.10.0-nightly.1",
            "2026.12.22-alpha.1",
            "2026.12.22-Testing.1",
        ] {
            assert!(Version::parse(text).is_err(), "{text:?} was accepted");
        }
    }

    #[test]
    fn channels_and_the_words_people_see() {
        assert_eq!(v("0.10.0").channel(), Channel::Stable);
        assert_eq!(v("0.10.0-beta.1").channel(), Channel::Beta);
        assert_eq!(v("0.10.0-alpha").channel(), Channel::Alpha);
        assert_eq!(v("2026.12.22-testing.1").channel(), Channel::Testing);
        assert_eq!(v("2026.12.22-nightly.2").channel(), Channel::Nightly);
        assert_eq!(v("2026.12.22-testing.1").shown(), "Testing 2026.12.22.1 (in-progress build)");
        assert_eq!(v("2026.12.22-nightly.2").shown(), "Nightly 2026.12.22.2 (in-progress build)");
        assert_eq!(v("2027.1.5-testing.1").name(), "Testing 2027.1.5.1");
        assert_eq!(v("0.10.0-alpha").shown(), "0.10.0-alpha");
    }

    /// Each is later than the one before it.
    const RELEASES: [&str; 9] = [
        "0.9.5",
        "0.10.0-alpha",
        "0.10.0-alpha.1",
        "0.10.0-beta",
        "0.10.0-beta.1",
        "0.10.0",
        "0.10.1-alpha",
        "0.11.0",
        "1.0.0",
    ];
    const DATED: [&str; 7] = [
        "2026.9.30-testing.2",
        "2026.10.1-testing.1",
        "2026.12.31-testing.1",
        "2026.12.31-testing.2",
        "2026.12.31-testing.10",
        "2027.1.1-testing.1",
        "2028.3.1-testing.1",
    ];

    /// A number with dots as its parts, to compare as the stores do.
    fn parts(text: &str) -> Vec<u32> {
        text.split('.').map(|part| part.parse().unwrap()).collect()
    }

    #[test]
    fn every_number_rises_with_the_version() {
        for list in [&RELEASES[..], &DATED[..]] {
            for pair in list.windows(2) {
                let (old, new) = (v(pair[0]), v(pair[1]));
                assert_eq!(old.order(new), Some(Ordering::Less), "{pair:?}");
                let (old, new) = (old.numbers(), new.numbers());
                assert!(old.android_code < new.android_code, "{pair:?}");
                assert!(parts(&old.apple_build) < parts(&new.apple_build), "{pair:?}");
                assert!(parts(&old.msi) < parts(&new.msi), "{pair:?}");
            }
        }
    }

    #[test]
    fn worked_examples() {
        let numbers = |text| {
            let n = v(text).numbers();
            (n.android_code, n.apple_short, n.apple_build, n.msi)
        };
        let is = |code, short: &str, build: &str, msi: &str| (code, short.into(), build.into(), msi.into());
        assert_eq!(numbers("0.10.0-alpha"), is(100_000, "0.10.0", "110.0.0", "0.10.0"));
        assert_eq!(numbers("1.2.3"), is(1_020_399, "1.2.3", "202.3.99", "1.2.399"));
        assert_eq!(numbers("2026.12.22-testing.1"), is(35_501, "2026.12.22", "4.55.1", "26.12.2201"));
        assert_eq!(numbers("2027.1.5-nightly.2"), is(36_902, "2027.1.5", "4.69.2", "27.1.502"));
        assert_eq!(numbers("2026.1.1-nightly.1"), is(1, "2026.1.1", "1.0.1", "26.1.101"));
    }

    #[test]
    fn the_last_versions_fit_what_the_stores_allow() {
        for text in ["2255.12.31-testing.99", "98.99.99"] {
            let n = v(text).numbers();
            // Google Play's largest, Apple's 4, 2 and 2 digits, and Windows Installer's 255, 255 and 65535.
            assert!(n.android_code <= 2_100_000_000, "{text}");
            let apple = parts(&n.apple_build);
            assert!(apple[0] <= 9999 && apple[1] <= 99 && apple[2] <= 99, "{text}: {apple:?}");
            let msi = parts(&n.msi);
            assert!(msi[0] <= 255 && msi[1] <= 255 && msi[2] <= 65_535, "{text}: {msi:?}");
        }
    }

    #[test]
    fn days_are_counted_across_months_and_leap_years() {
        assert_eq!(day_index(2026, 1, 1), 0);
        assert_eq!(day_index(2027, 1, 1), 365);
        assert_eq!(day_index(2028, 3, 1) - day_index(2028, 2, 28), 2);
        assert_eq!(day_index(2029, 1, 1), 365 + 365 + 366);
    }

    #[test]
    fn nothing_is_compared_or_offered_across_kinds_or_dated_channels() {
        let testing = v("2026.12.22-testing.1");
        for other in ["2027.1.1-nightly.1", "98.0.0", "0.10.0-alpha"] {
            assert_eq!(testing.order(v(other)), None, "{other}");
            assert!(!is_newer(testing, v(other)), "{other}");
            assert!(!is_newer(v(other), testing), "{other}");
        }
    }

    #[test]
    fn a_numbered_channel_takes_its_own_or_a_steadier_one() {
        assert!(is_newer(v("0.10.0-alpha"), v("0.10.0-alpha.1")));
        assert!(is_newer(v("0.10.0-alpha"), v("0.10.0-beta")));
        assert!(is_newer(v("0.10.0-alpha"), v("0.10.0")));
        assert!(is_newer(v("0.10.0-beta"), v("0.10.0")));
        assert!(!is_newer(v("0.10.0"), v("0.11.0-beta")));
        assert!(!is_newer(v("0.10.0"), v("0.11.0-alpha")));
        assert!(!is_newer(v("0.10.0-beta"), v("0.11.0-alpha")));
        assert!(!is_newer(v("0.10.0"), v("0.10.0")));
        assert!(!is_newer(v("0.10.0"), v("0.9.5")));
        assert!(is_newer(v("2026.12.31-nightly.1"), v("2027.1.1-nightly.1")));
        assert!(is_newer(v("2026.12.22-testing.1"), v("2026.12.22-testing.10")));
        assert!(!is_newer(v("2026.12.22-testing.10"), v("2026.12.22-testing.2")));
    }

    #[test]
    fn the_offer_is_the_latest_of_the_channel_followed() {
        let list: Vec<Version> = [
            "0.11.0-alpha",
            "0.10.2",
            "0.10.3-beta",
            "2026.12.23-testing.2",
            "2026.12.23-testing.10",
            "2027.1.1-nightly.1",
        ]
        .map(v)
        .to_vec();
        let offered = |installed, following| offer(v(installed), following, &list).map(|v| v.to_string());
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(offered("0.10.0", Channel::Stable), some("0.10.2"));
        assert_eq!(offered("0.10.0", Channel::Beta), some("0.10.3-beta"));
        assert_eq!(offered("0.10.0", Channel::Alpha), some("0.11.0-alpha"));
        assert_eq!(offered("0.11.0", Channel::Stable), None);
        assert_eq!(offered("2026.12.22-testing.1", Channel::Testing), some("2026.12.23-testing.10"));
        assert_eq!(offered("2026.12.22-nightly.1", Channel::Nightly), some("2027.1.1-nightly.1"));
        // Changing kind of channel isn't an update.
        assert_eq!(offered("0.10.0", Channel::Testing), None);
        assert_eq!(offered("2026.12.22-testing.1", Channel::Stable), None);
        assert_eq!(offered("2026.12.22-testing.1", Channel::Nightly), None);
        assert_eq!(offer(v("0.10.0"), Channel::Stable, &[]), None);
    }

    #[test]
    fn a_build_takes_the_variables_or_cargos_version() {
        let build = |version, line| Build::resolve(version, line, "0.10.0-alpha");
        let got = |version, line| build(version, line).map(|b| (b.version.to_string(), b.line));
        let ok = |version: &str, line: &str| Ok((version.to_owned(), line.to_owned()));
        assert_eq!(got(None, None), ok("0.10.0-alpha", "0.10"));
        assert_eq!(got(Some(""), Some("")), ok("0.10.0-alpha", "0.10"));
        assert_eq!(got(Some("2026.12.22-testing.1"), None), ok("2026.12.22-testing.1", "0.10"));
        assert_eq!(got(Some("2026.12.22-testing.1"), Some("0.11")), ok("2026.12.22-testing.1", "0.11"));
        assert_eq!(got(Some("0.11.0-beta"), None), ok("0.11.0-beta", "0.11"));
        assert!(build(Some("2026.01.02-testing.1"), None).is_err());
        assert!(build(Some("2026.12.22-testing.1"), Some("0.10.0")).is_err());
        assert!(build(None, Some("0.11")).is_err());
    }

    #[test]
    fn the_scripts_lines_are_quoted() {
        let build = Build::resolve(Some("2026.12.22-testing.1"), None, "0.10.0-alpha").unwrap();
        assert_eq!(
            build.env_file(),
            "APP_VERSION='2026.12.22-testing.1'\n\
             APP_VERSION_SHOWN='Testing 2026.12.22.1 (in-progress build)'\n\
             APP_RELEASE_LINE='0.10'\n\
             ANDROID_VERSION_CODE='35501'\n\
             APPLE_SHORT_VERSION='2026.12.22'\n\
             APPLE_BUNDLE_VERSION='4.55.1'\n\
             MSI_PRODUCT_VERSION='26.12.2201'\n"
        );
    }
}
