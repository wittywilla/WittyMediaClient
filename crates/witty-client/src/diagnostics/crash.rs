//! Crash reports: when the app panics, a report is written in the app's own folder before it goes, and the next start finds
//! it. On a computer a small helper process also watches for the crashes a panic hook can't see (a memory fault, a signal)
//! and writes a minidump; see `native`. An iPhone, Apple TV or Vision Pro allows no helper: see `signals`.
//!
//! A report is a text file, `crash-<time>.txt` in `crashes/`, that says what happened, where, the app's facts and the last
//! lines of the log, with the secrets out. Once it was sent to the server it becomes `crash-<time>.sent.txt`.

use std::fs;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};

use super::redact::redact;
use super::{clock, facts, iso, logfile, now_ms};

pub const FOLDER: &str = "crashes";
/// How many reports are kept. Older ones are deleted.
pub const KEPT: usize = 10;
/// How many lines of the log go in a report.
const LOG_LINES: usize = 40;

#[cfg(all(any(windows, target_os = "macos", target_os = "linux"), not(vega)))]
pub mod native;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", all(test, target_os = "macos")))]
pub mod signals;

pub fn folder_of(app: &Path) -> PathBuf {
    app.join(FOLDER)
}

/// A report that was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crash {
    /// The file's name, which names it.
    pub id: String,
    pub when_ms: u64,
    /// What happened, in a line.
    pub what: String,
    pub sent: bool,
}

/// Whether a name is one of ours and can't lead anywhere else.
fn ours(id: &str) -> bool {
    id.starts_with("crash-") && id.ends_with(".txt") && !id.contains(['/', '\\']) && !id.contains("..")
}

/// The reports there are, newest first.
pub fn list(app: &Path) -> Vec<Crash> {
    let Ok(entries) = fs::read_dir(folder_of(app)) else { return Vec::new() };
    let mut found: Vec<Crash> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.to_owned();
            if !ours(&id) {
                return None;
            }
            let sent = id.ends_with(".sent.txt");
            let when_ms = id.strip_prefix("crash-")?.split('.').next()?.parse().ok()?;
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            let what = text
                .lines()
                .find_map(|line| line.strip_prefix("What: "))
                .unwrap_or("The app stopped unexpectedly")
                .to_owned();
            Some(Crash { id, when_ms, what, sent })
        })
        .collect();
    found.sort_by_key(|crash| std::cmp::Reverse(crash.when_ms));
    found
}

pub fn read(app: &Path, id: &str) -> Option<String> {
    if !ours(id) {
        return None;
    }
    // Written redacted, and redacted again: a file may have been put there by something else.
    fs::read_to_string(folder_of(app).join(id)).ok().map(|text| redact(&text))
}

pub fn delete(app: &Path, id: &str) {
    if ours(id) {
        let _ = fs::remove_file(folder_of(app).join(id));
    }
}

pub fn delete_all(app: &Path) {
    for crash in list(app) {
        delete(app, &crash.id);
    }
    // The dumps of crashes the panic hook couldn't see go too.
    if let Ok(entries) = fs::read_dir(folder_of(app)) {
        for entry in entries.filter_map(Result::ok) {
            if entry.file_name().to_str().is_some_and(|name| name.starts_with("native-")) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Marks a report as sent: it stays to be read, but is no longer waiting.
pub fn mark_sent(app: &Path, id: &str) {
    if ours(id) && !id.ends_with(".sent.txt") {
        let folder = folder_of(app);
        let _ = fs::rename(folder.join(id), folder.join(id.replace(".txt", ".sent.txt")));
    }
}

/// Writes a report, and tidies so that only the newest few stay. `what` is the one line that says what happened.
pub fn write(app: &Path, what: &str, detail: &str) -> Option<PathBuf> {
    let folder = folder_of(app);
    fs::create_dir_all(&folder).ok()?;
    let when = now_ms();
    let mut lines = vec!["WittyMediaClient crash report".to_owned(), format!("When: {} ({})", clock(when), iso(when))];
    lines.extend(facts());
    lines.push(format!("What: {what}"));
    lines.push(String::new());
    lines.push(detail.to_owned());
    lines.push(String::new());
    lines.push("The last lines of the log:".to_owned());
    lines.extend(logfile::tail(&logfile::folder_of(app), LOG_LINES));
    lines.push(String::new());
    lines.push("No keys or tokens are in this report.".to_owned());
    let path = folder.join(format!("crash-{when}.txt"));
    fs::write(&path, redact(&lines.join("\n"))).ok()?;
    for old in list(app).into_iter().skip(KEPT) {
        delete(app, &old.id);
    }
    Some(path)
}

/// What a panic says, in a line, and where.
fn panic_words(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .map(|said| (*said).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "something that isn't words".to_owned());
    match info.location() {
        Some(at) => format!("{message} at {}:{}", at.file(), at.line()),
        None => message,
    }
}

/// From now on a panic writes a report before the app goes on. What the hook did before still runs after it.
pub fn install_hook(app: PathBuf) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let said = panic_words(info);
        let detail = format!(
            "Thread: {}\nBacktrace:\n{}",
            thread.name().unwrap_or("a thread with no name"),
            std::backtrace::Backtrace::force_capture()
        );
        write(&app, &said, &detail);
        #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
        signals::panicked();
        log::warn!("The app panicked: {said}");
        before(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("witty-crash-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_report_says_what_happened_without_secrets_and_is_found_again() {
        let app = scratch("write");
        let path = write(&app, "it broke at made_up.rs:3", "Thread: main\nsent token=abc123").unwrap();
        assert!(path.exists());
        let found = list(&app);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].what, "it broke at made_up.rs:3");
        assert!(!found[0].sent);
        let text = read(&app, &found[0].id).unwrap();
        assert!(text.contains("token=hidden") && !text.contains("abc123"), "{text}");
        assert_eq!(list(&app).iter().filter(|crash| !crash.sent).count(), 1);
        mark_sent(&app, &found[0].id);
        assert!(list(&app).iter().all(|crash| crash.sent));
        assert!(list(&app)[0].sent);
        delete_all(&app);
        assert!(list(&app).is_empty());
        let _ = fs::remove_dir_all(&app);
    }

    #[test]
    fn only_a_reports_own_name_can_be_read_or_deleted() {
        let app = scratch("names");
        assert_eq!(read(&app, "../device.json"), None);
        assert_eq!(read(&app, "crash-1/../../x.txt"), None);
        assert!(!ours("sign-in.json"));
    }

    #[test]
    fn only_the_newest_reports_are_kept() {
        let app = scratch("kept");
        fs::create_dir_all(folder_of(&app)).unwrap();
        for number in 1..=15_u64 {
            fs::write(folder_of(&app).join(format!("crash-{number}.txt")), "What: old\n").unwrap();
        }
        write(&app, "new", "").unwrap();
        assert_eq!(list(&app).len(), KEPT);
        assert_eq!(list(&app)[0].what, "new");
        let _ = fs::remove_dir_all(&app);
    }
}
