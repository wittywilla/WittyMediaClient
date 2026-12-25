//! Finding out what went wrong: the app's own log, a check of the way to the server, reports of crashes and errors, and
//! the help sheet. See "Diagnostics" in docs/RUST-REBUILD.md.
//!
//! Everything here is for the person who owns the device, and nothing leaves it unless they say so. The log is written in
//! the app's own folder with its secrets taken out (`redact`), crashes are written there too (`crash`), and what is sent to
//! the server they are signed in to is the same redacted words, only after they agreed (`reports`).
//!
//! The way in from other screens: [`connection_check`] runs the check and says where it stopped; the app opens the
//! diagnostics screen with `Client::open_diagnostics`, from Settings, a route (`native:diagnostics`) or the connect screen.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub mod check;
pub mod crash;
pub mod logfile;
pub mod outside;
pub mod pages;
pub mod redact;
pub mod reports;
mod trace;
pub mod view;

pub use outside::Outside;
pub use trace::{flush, init};
pub use view::View;

/// The lines of the log the screen shows.
pub const SHOWN_LINES: usize = 200;

/// Starts the diagnostics for the app that runs: the log, a report when the app panics, and on a computer the helper that
/// sees the crashes a panic can't. `folder` is the app's own data folder.
pub fn start(folder: Option<&Path>) {
    init(folder);
    if let Some(folder) = folder {
        crash::install_hook(folder.to_path_buf());
        #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
        crash::signals::start(folder);
        #[cfg(all(any(windows, target_os = "macos", target_os = "linux"), not(vega)))]
        crash::native::start(folder.to_path_buf());
    }
}

/// What a person has chosen about diagnostics, kept on this device in `diagnostics.json`.
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Choices {
    /// Whether errors and crashes may be sent to the server this device is signed in to. Not asked yet is `None`.
    #[serde(default)]
    pub send_reports: Option<bool>,
}

const CHOICES: &str = "diagnostics.json";

impl Choices {
    pub fn load(folder: Option<&Path>) -> Self {
        let Some(folder) = folder else { return Self::default() };
        std::fs::read(folder.join(CHOICES))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, folder: Option<&Path>) {
        let Some(folder) = folder else { return };
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(folder)?;
            let part = folder.join(format!("{CHOICES}.part"));
            std::fs::write(&part, serde_json::to_vec(self)?)?;
            std::fs::rename(part, folder.join(CHOICES))
        };
        if let Err(error) = write() {
            log::warn!("The choice about error reports wasn't kept: {error}");
        }
    }
}

/// A page of the diagnostics screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    /// This app's log.
    Log,
    Check,
    Crashes,
    /// One crash report, by its file's name.
    Crash(String),
    Reports,
    Help,
}

impl Page {
    pub fn title(&self) -> &'static str {
        match self {
            Self::Home => "Help and diagnostics",
            Self::Log => "This app's log",
            Self::Check => "Connection check",
            Self::Crashes => "Crash reports",
            Self::Crash(_) => "Crash report",
            Self::Reports => "Error reports",
            Self::Help => "How to use this app",
        }
    }
}

/// Which words a button copies or saves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// The log as it is shown.
    Log,
    /// The connection check's report.
    Check,
    /// The app, device and the last of the log: what to give someone who is helping.
    Info,
    Crash(String),
}

/// What a button on a diagnostics page does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    Show(Page),
    /// What this device does with the app: starting it, the tray, sound out of sight.
    ThisApp,
    /// Reads the log again.
    Refresh,
    /// Shows only what the connecting steps wrote, or everything.
    Connecting(bool),
    CheckAgain,
    /// Whether the check's page shows everything the report says.
    Details(bool),
    /// Goes to the list of servers, from a check that says this one can't be reached.
    ChooseServer,
    Copy(What),
    /// Shares it where the system does, and saves it in the app's own folder where it doesn't.
    Share(What),
    OpenFolder,
    /// Opens the server's help pages in the browser.
    OpenHelp(String),
    /// Whether errors and crashes may be sent to the server.
    SendReports(bool),
    /// Sends the log's last lines, redacted, to the server now.
    SendLog,
    SendCrash(String),
    DeleteCrash(String),
    DeleteCrashes,
}

/// The facts about this app and device that go at the top of every report.
pub fn facts() -> Vec<String> {
    let mut facts = vec![
        format!("App: WittyMediaClient {}", crate::built::SHOWN),
        format!("System: {} {}", std::env::consts::OS, std::env::consts::ARCH),
        format!("Device: {}", crate::device::name()),
    ];
    // An in-progress build's version doesn't say which release it is on the way to.
    if crate::built::SHOWN != crate::built::VERSION {
        facts.insert(1, format!("Working toward: {}", crate::built::RELEASE_LINE));
    }
    facts
}

/// The words someone gives to a person who is helping: the facts, and the last lines of the log, secrets out.
pub fn info(folder: Option<&Path>) -> String {
    let mut text = facts();
    text.push(format!(
        "Logs: {}",
        folder.map_or("not kept on this device".to_owned(), |folder| {
            logfile::folder_of(folder).display().to_string()
        })
    ));
    text.push("No keys or tokens are in this.".to_owned());
    text.push(String::new());
    text.push("The last lines of this app's log, newest last:".to_owned());
    if let Some(folder) = folder {
        text.extend(logfile::tail(&logfile::folder_of(folder), SHOWN_LINES));
    }
    redact::redact(&text.join("\n"))
}

/// Where a file to share or save goes: the app's own folder, never the person's.
pub fn exports(folder: &Path) -> PathBuf {
    folder.join("exports")
}

/// When, in milliseconds since 1970.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

/// A time as the server and a person read it: `2026-12-18 10:04:05 UTC`.
pub fn clock(ms: u64) -> String {
    let (days, rest) = (i64::try_from(ms / 86_400_000).unwrap_or(0), ms % 86_400_000);
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let (hour, minute, second) = (rest / 3_600_000, rest / 60_000 % 60, rest / 1000 % 60);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

/// The same time for the server's log: `2026-12-18T10:04:05Z`.
pub fn iso(ms: u64) -> String {
    clock(ms).trim_end_matches(" UTC").replace(' ', "T") + "Z"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_told_in_the_usual_way() {
        assert_eq!(clock(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(clock(1_781_777_045_000), "2026-06-18 10:04:05 UTC");
        assert_eq!(iso(1_781_777_045_000), "2026-06-18T10:04:05Z");
        // The day after a leap day.
        assert_eq!(clock(1_709_251_200_000), "2024-03-01 00:00:00 UTC");
    }

    #[test]
    fn the_choice_about_reports_is_kept_and_starts_unasked() {
        let folder = std::env::temp_dir().join(format!("witty-diag-choices-{}", std::process::id()));
        assert_eq!(Choices::load(Some(&folder)).send_reports, None);
        Choices { send_reports: Some(true) }.save(Some(&folder));
        assert_eq!(Choices::load(Some(&folder)).send_reports, Some(true));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_info_has_the_facts_and_none_of_the_secrets() {
        let folder = std::env::temp_dir().join(format!("witty-diag-info-{}", std::process::id()));
        std::fs::create_dir_all(logfile::folder_of(&folder)).unwrap();
        std::fs::write(logfile::folder_of(&folder).join(logfile::FILE), "a line\nsent token=abc123\n").unwrap();
        let said = info(Some(&folder));
        assert!(said.contains("App: WittyMediaClient"), "{said}");
        assert!(said.contains("a line"), "{said}");
        assert!(said.contains("token=hidden") && !said.contains("abc123"), "{said}");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
