//! The app's own log file: small, size-capped, written away from the window's thread, with the secrets taken out of every
//! line before it is written and no more than a set number of lines a minute.
//!
//! `client.log` in the app's data folder is written to until it is [`MOST`] big, and then it becomes `client.1.log`, which
//! was `client.2.log`: [`FILES`] files, so the log never takes more than about six megabytes however long the app runs.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::redact::redact;

/// The folder the logs are in, under the app's own.
pub const FOLDER: &str = "logs";
/// The log being written.
pub const FILE: &str = "client.log";
/// How big one file may get.
pub const MOST: u64 = 2 * 1024 * 1024;
/// How many files are kept, the one being written included.
pub const FILES: usize = 3;
/// The most lines written in a minute. What comes after is counted and said once.
pub const LINES_A_MINUTE: u32 = 120;
/// The longest a line of the log is, in bytes. A longer one is cut.
const LONGEST: usize = 4000;

/// Where the logs are kept for an app folder.
pub fn folder_of(app: &Path) -> PathBuf {
    app.join(FOLDER)
}

fn name(number: usize) -> String {
    if number == 0 { FILE.to_owned() } else { format!("client.{number}.log") }
}

/// A file that is written to, and passed on when it is full. Lines are never split between two files: each write is one.
pub struct Rotating {
    folder: PathBuf,
    most: u64,
    file: Option<File>,
    size: u64,
}

impl Rotating {
    pub fn new(folder: PathBuf, most: u64) -> Self {
        Self { folder, most, file: None, size: 0 }
    }

    fn open(&mut self) -> io::Result<&mut File> {
        if self.file.is_none() {
            fs::create_dir_all(&self.folder)?;
            let mut options = OpenOptions::new();
            options.create(true).append(true);
            // The log may say what the person was doing: it is for them.
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            let file = options.open(self.folder.join(FILE))?;
            self.size = file.metadata().map_or(0, |found| found.len());
            self.file = Some(file);
        }
        self.file.as_mut().ok_or_else(|| io::Error::other("no log file"))
    }

    fn pass_on(&mut self) {
        self.file = None;
        let _ = fs::remove_file(self.folder.join(name(FILES - 1)));
        for number in (0..FILES - 1).rev() {
            let _ = fs::rename(self.folder.join(name(number)), self.folder.join(name(number + 1)));
        }
        self.size = 0;
    }
}

impl Write for Rotating {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.open()?;
        if self.size > 0 && self.size + bytes.len() as u64 > self.most {
            self.pass_on();
        }
        let file = self.open()?;
        file.write_all(bytes)?;
        self.size += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        match &mut self.file {
            Some(file) => file.flush(),
            None => Ok(()),
        }
    }
}

/// Lets so many lines through a minute, and counts the rest.
pub struct Pace {
    inner: Mutex<Window>,
    most: u32,
}

struct Window {
    /// When the minute being counted began, once a line has asked.
    since: Option<Instant>,
    seen: u32,
    left_out: u32,
}

/// What a line that asks to be written is told.
#[derive(Debug, PartialEq, Eq)]
pub enum Let {
    Write,
    /// Written, and first: this many were left out in the minute before.
    WriteAfter(u32),
    Skip,
}

impl Pace {
    pub const fn new(most: u32) -> Self {
        Self { inner: Mutex::new(Window { since: None, seen: 0, left_out: 0 }), most }
    }

    pub fn ask(&self, now: Instant) -> Let {
        let mut window = self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if window.since.is_none_or(|since| now.duration_since(since) >= Duration::from_secs(60)) {
            let left_out = std::mem::take(&mut window.left_out);
            *window = Window { since: Some(now), seen: 1, left_out: 0 };
            return if left_out > 0 { Let::WriteAfter(left_out) } else { Let::Write };
        }
        if window.seen < self.most {
            window.seen += 1;
            return Let::Write;
        }
        window.left_out += 1;
        Let::Skip
    }
}

/// The last `count` lines of the log, newest last, reading back through the files that are kept as far as it takes.
pub fn tail(folder: &Path, count: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    // Newest file first, and each file's lines are put in front of what is already there.
    for number in 0..FILES {
        let Some(found) = last_lines(&folder.join(name(number)), count - lines.len().min(count)) else { continue };
        lines.splice(0..0, found);
        if lines.len() >= count {
            break;
        }
    }
    let from = lines.len().saturating_sub(count);
    lines.split_off(from)
}

/// The last lines of one file, read from its end: a log is never read whole.
fn last_lines(path: &Path, count: usize) -> Option<Vec<String>> {
    if count == 0 {
        return Some(Vec::new());
    }
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let want = (count as u64 * 400).min(length).min(1024 * 1024);
    file.seek(SeekFrom::Start(length - want)).ok()?;
    let mut bytes = Vec::with_capacity(want as usize);
    file.take(want).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<&str> = text.lines().collect();
    // What was read began part way through a line, unless it began at the start of the file.
    if want < length && !lines.is_empty() {
        lines.remove(0);
    }
    let from = lines.len().saturating_sub(count);
    Some(lines[from..].iter().map(|line| shorten(line)).collect())
}

fn shorten(line: &str) -> String {
    match line.char_indices().nth(LONGEST) {
        Some((cut, _)) => format!("{}…", &line[..cut]),
        None => line.to_owned(),
    }
}

/// What a line of the log is made of by the time it is written: the secrets out, one line, not too long.
pub fn tidy(line: &[u8]) -> String {
    let text = String::from_utf8_lossy(line);
    let mut said = redact(&text);
    if said.len() > LONGEST {
        let cut = (0..=LONGEST).rev().find(|at| said.is_char_boundary(*at)).unwrap_or(0);
        said.truncate(cut);
        said.push_str("…\n");
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of the files the log is in, newest first, with how big each is.
    fn files(folder: &Path) -> Vec<(PathBuf, u64)> {
        (0..FILES)
            .filter_map(|number| {
                let path = folder.join(name(number));
                let size = fs::metadata(&path).ok()?.len();
                Some((path, size))
            })
            .collect()
    }

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("witty-log-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_full_file_is_passed_on_and_only_so_many_are_kept() {
        let folder = scratch("rotate");
        let mut log = Rotating::new(folder.clone(), 100);
        for number in 0..30 {
            log.write_all(format!("line {number:02} {}\n", "x".repeat(20)).as_bytes()).unwrap();
        }
        let kept = files(&folder);
        assert_eq!(kept.len(), FILES, "{kept:?}");
        assert!(kept.iter().all(|(_, size)| *size <= 100), "{kept:?}");
        // The newest line is in the newest file, and the oldest kept ones are further back.
        let last = tail(&folder, 1);
        assert!(last[0].starts_with("line 29"), "{last:?}");
        let all = tail(&folder, 100);
        assert!(all.len() < 30 && all.len() >= 8, "{}", all.len());
        assert!(all.windows(2).all(|pair| pair[0] < pair[1]), "in order: {all:?}");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_tail_is_the_last_lines_and_a_half_line_at_the_cut_is_not_one() {
        let folder = scratch("tail");
        fs::create_dir_all(&folder).unwrap();
        let text: String = (0..2000).map(|number| format!("entry {number} {}\n", "y".repeat(50))).collect();
        fs::write(folder.join(FILE), text).unwrap();
        let lines = tail(&folder, 200);
        assert_eq!(lines.len(), 200);
        assert!(lines[0].starts_with("entry 1800 "), "{}", lines[0]);
        assert!(lines[199].starts_with("entry 1999 "));
        assert!(tail(&scratch("none"), 10).is_empty());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_busy_minute_lets_so_many_lines_through_and_says_how_many_it_left_out() {
        let pace = Pace::new(3);
        let start = Instant::now();
        assert_eq!(pace.ask(start), Let::Write);
        assert_eq!(pace.ask(start), Let::Write);
        assert_eq!(pace.ask(start), Let::Write);
        assert_eq!(pace.ask(start), Let::Skip);
        assert_eq!(pace.ask(start), Let::Skip);
        assert_eq!(pace.ask(start + Duration::from_secs(61)), Let::WriteAfter(2));
        assert_eq!(pace.ask(start + Duration::from_secs(62)), Let::Write);
    }

    #[test]
    fn a_line_is_written_without_its_secrets_and_not_too_long() {
        assert_eq!(tidy(b"signed in with token=abc123\n"), "signed in with token=hidden\n");
        let long = format!("{}\n", "é".repeat(9000));
        let said = tidy(long.as_bytes());
        assert!(said.len() < 4100 && said.ends_with("…\n"), "{}", said.len());
    }
}
