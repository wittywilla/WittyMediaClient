//! What is kept about the downloads, between starts: one small file beside the files themselves, in the app's own data
//! folder. A download's bytes are only ever in a file named by this app, never by the server.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use witty_client_api::types::PlaybackFilter;

use crate::video::filters::Rules;

/// The folder inside the app's data folder that holds every downloaded file and the index.
const FOLDER: &str = "downloads";
const INDEX: &str = "index.json";

/// Where a download is.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(tag = "state", content = "why")]
pub enum State {
    /// Waiting for its turn, or for a server to ask.
    Queued,
    /// The server is making the copy, or has it waiting for its turn: it says so when it is ready (the `offline`
    /// event), and nothing asks before.
    Preparing,
    /// Coming now. Kept as `Queued` between starts.
    Downloading,
    Paused,
    Done,
    Failed(String),
}

/// One title kept, or on its way to being kept, for one account of one server.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Download {
    /// Names its file and the actions on it: made from the server, the account and the title.
    pub id: String,
    pub server: String,
    pub account: String,
    pub item: String,
    pub title: String,
    /// `film`, `episode`, `music` and so on, as the server said.
    pub kind: String,
    pub audio_only: bool,
    /// What was asked for (`original`, `high`...), and its words.
    pub quality: String,
    pub label: String,
    /// The file's name in the downloads folder, once the server has said what it is. Empty before.
    pub file: String,
    /// The whole file's length, once known.
    pub total: Option<u64>,
    pub done: u64,
    pub state: State,
    pub runtime_ms: Option<i64>,
    /// When it was asked for, and when the server's licence for it ends, in seconds since 1970.
    pub added_at: u64,
    pub expires_at: Option<u64>,
    /// Where this device last got to, and whether the server hasn't been told.
    pub position_ms: i64,
    pub unsynced: bool,
    /// How far the server is with making the copy, while it is: 0 to 1, and its place in the queue (1 for next).
    #[serde(default)]
    pub preparing: Option<Preparing>,
    /// The parts the title marks, for the profile's content filters. `None` until the server was asked.
    #[serde(default)]
    pub marks: Option<Vec<PlaybackFilter>>,
    /// The show it is an episode of, when it was kept as one of a show's.
    #[serde(default)]
    pub show: Option<String>,
    /// The account had watched it when it was asked for, so that alone doesn't remove it.
    #[serde(default)]
    pub was_watched: bool,
}

/// A show whose next episodes are kept.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Series {
    pub server: String,
    pub account: String,
    pub show: String,
    pub title: String,
    /// The size they are kept at.
    pub quality: String,
    pub label: String,
    /// Episodes the person deleted, which aren't fetched again.
    #[serde(default)]
    pub skipped: Vec<String>,
}

/// What the server said of a copy it is making.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Preparing {
    pub progress: Option<f64>,
    pub position: Option<i32>,
}

impl Download {
    pub fn expired(&self, now: u64) -> bool {
        self.expires_at.is_some_and(|end| end <= now)
    }

    /// Played past nearly the end.
    pub fn finished(&self) -> bool {
        finished(self.position_ms, self.runtime_ms)
    }
}

/// Whether a place is past nearly the end of a title.
pub fn finished(position_ms: i64, runtime_ms: Option<i64>) -> bool {
    runtime_ms.is_some_and(|all| position_ms > all / 100 * 92)
}

/// Every download of every account that used this device, and what each account may do.
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Index {
    pub items: Vec<Download>,
    /// Whether the account may keep downloads, as the server last said: `server\naccount`. What isn't here is allowed.
    #[serde(default)]
    pub allowed: BTreeMap<String, bool>,
    /// Each account's content filters, as the server last said, for playing copies without it.
    #[serde(default)]
    pub filters: BTreeMap<String, Rules>,
    /// This device fetches only on a connection that isn't counted.
    #[serde(default)]
    pub wifi_only: bool,
    /// Watched films and episodes are removed by themselves.
    #[serde(default)]
    pub remove_watched: bool,
    #[serde(default)]
    pub series: Vec<Series>,
}

pub fn account_key(server: &str, account: &str) -> String {
    format!("{server}\n{account}")
}

/// A name for the download of a title by an account: the same title gives the same name, so asking twice is one file.
pub fn id_of(server: &str, account: &str, item: &str) -> String {
    // FNV-1a over what makes it, widened by a second pass so two titles are not likely to share a name.
    let mut hashes = [0xcbf2_9ce4_8422_2325_u64, 0x8422_2325_cbf2_9ce4];
    for (at, hash) in hashes.iter_mut().enumerate() {
        for byte in server.bytes().chain([0, at as u8]).chain(account.bytes()).chain([0]).chain(item.bytes()) {
            *hash ^= u64::from(byte);
            *hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{:016x}{:016x}", hashes[0], hashes[1])
}

/// The server at `from` is at `to` now: its downloads are named for that. The files to rename are returned, old name and
/// new. The one that is `running` keeps its name, as its file is being written.
pub fn move_server(index: &mut Index, from: &str, to: &str, running: Option<&str>) -> Vec<(String, String)> {
    let mut names = Vec::new();
    for item in index.items.iter_mut().filter(|item| item.server == from) {
        to.clone_into(&mut item.server);
        if running == Some(item.id.as_str()) {
            continue;
        }
        let id = id_of(to, &item.account, &item.item);
        let old = std::mem::replace(&mut item.id, id);
        if !item.file.is_empty() {
            let file = item.file.replace(&old, &item.id);
            names.push((std::mem::replace(&mut item.file, file.clone()), file));
        }
    }
    for series in index.series.iter_mut().filter(|series| series.server == from) {
        to.clone_into(&mut series.server);
    }
    let was = format!("{from}\n");
    let said: Vec<(String, bool)> = index
        .allowed
        .iter()
        .filter_map(|(key, allowed)| Some((account_key(to, key.strip_prefix(&was)?), *allowed)))
        .collect();
    index.allowed.retain(|key, _| !key.starts_with(&was));
    index.allowed.extend(said);
    let filters = std::mem::take(&mut index.filters);
    let moved = |key: String| key.strip_prefix(&was).map(|account| account_key(to, account)).unwrap_or(key);
    index.filters = filters.into_iter().map(|(key, rules)| (moved(key), rules)).collect();
    names
}

/// The place the downloaded files live in. On an iPhone or iPad the app's own keeps them in Documents, where the Files
/// app shows them; the list of them stays in the app's data.
pub fn folder(data: &Path) -> PathBuf {
    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    if crate::keep::folder().as_deref() == Some(data)
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join("Documents/Downloads");
    }
    data.join(FOLDER)
}

/// Makes that folder. What is in it can be fetched again, so it is left out of the iPhone's backups.
pub fn make(data: &Path) -> std::io::Result<PathBuf> {
    let folder = folder(data);
    std::fs::create_dir_all(&folder)?;
    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    leave_out_of_backup(&folder);
    Ok(folder)
}

#[cfg(any(target_os = "ios", target_os = "visionos"))]
fn leave_out_of_backup(folder: &Path) {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2::msg_send;
    use objc2_foundation::{NSString, NSURL};

    #[link(name = "Foundation", kind = "framework")]
    unsafe extern "C" {
        static NSURLIsExcludedFromBackupKey: &'static NSString;
    }

    let Some(path) = folder.to_str() else { return };
    let url = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(path), true);
    let Some(numbers) = AnyClass::get(c"NSNumber") else { return };
    // SAFETY: Foundation's own key, which takes a number that says yes; no error is asked for.
    let kept: Bool = unsafe {
        let yes: Retained<AnyObject> = msg_send![numbers, numberWithBool: true];
        let error: *mut *mut AnyObject = std::ptr::null_mut();
        msg_send![&*url, setResourceValue: &*yes, forKey: NSURLIsExcludedFromBackupKey, error: error]
    };
    if !kept.as_bool() {
        log::warn!("The downloads couldn't be left out of the backups");
    }
}

/// Deletes the downloaded files that aren't in the app's data folder, by name: the folder is one the person sees, and
/// may have put other things in.
pub fn delete_elsewhere(data: &Path) {
    let folder = folder(data);
    if folder == data.join(FOLDER) {
        return;
    }
    for item in load(data).items.iter().filter(|item| !item.file.is_empty()) {
        for name in [item.file.clone(), format!("{}.part", item.file)] {
            if let Err(error) = std::fs::remove_file(folder.join(&name))
                && error.kind() != std::io::ErrorKind::NotFound
            {
                log::warn!("{name} couldn't be deleted: {error}");
            }
        }
    }
    // Gone only if nothing else is in it.
    let _ = std::fs::remove_dir(folder);
}

pub fn load(data: &Path) -> Index {
    let Ok(bytes) = std::fs::read(data.join(FOLDER).join(INDEX)) else { return Index::default() };
    match serde_json::from_slice::<Index>(&bytes) {
        Ok(mut index) => {
            // A start cannot find a download in the middle of coming: it carries on from what is on disk.
            for item in &mut index.items {
                if item.state == State::Downloading {
                    item.state = State::Queued;
                }
            }
            index
        }
        Err(error) => {
            log::warn!("The list of downloads can't be read: {error}");
            Index::default()
        }
    }
}

/// Keeps the index, for only its owner to read where the system has owners.
pub fn save(data: &Path, index: &Index) {
    if let Err(error) = write(data, index) {
        log::warn!("The list of downloads wasn't kept: {error}");
    }
}

fn write(data: &Path, index: &Index) -> std::io::Result<()> {
    let folder = data.join(FOLDER);
    std::fs::create_dir_all(&folder)?;
    // Written whole beside it, then moved over, so a stop half way leaves the old one.
    let part = folder.join(format!("{INDEX}.part"));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&part)?;
    file.write_all(&serde_json::to_vec(index)?)?;
    file.sync_all()?;
    std::fs::rename(part, folder.join(INDEX))
}

/// The extension a kind of file has, for a server that only says what it is.
pub fn extension_of_type(mime: &str) -> Option<&'static str> {
    Some(match mime.split(';').next()?.trim() {
        "video/mp4" => "mp4",
        "video/x-matroska" | "video/matroska" => "mkv",
        "video/webm" => "webm",
        "video/quicktime" => "mov",
        "video/mp2t" => "ts",
        "audio/mpeg" => "mp3",
        "audio/mp4" | "audio/x-m4a" | "audio/aac" => "m4a",
        "audio/flac" | "audio/x-flac" => "flac",
        "audio/ogg" | "audio/opus" => "ogg",
        "audio/wav" | "audio/x-wav" => "wav",
        _ => return None,
    })
}

/// How many bytes can still be written where `folder` is, if the system says.
pub fn free_space(folder: &Path) -> Option<u64> {
    let mut at = folder;
    // The folder may not exist yet: ask about the nearest one that does.
    while !at.exists() {
        at = at.parent()?;
    }
    free_in(at)
}

#[cfg(unix)]
fn free_in(at: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(at.as_os_str().as_bytes()).ok()?;
    let mut found = std::mem::MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: `path` is a C string that outlives the call, and `found` is a whole `statvfs` for it to fill.
    let said = unsafe { libc::statvfs(path.as_ptr(), found.as_mut_ptr()) };
    if said != 0 {
        return None;
    }
    // SAFETY: the call said it filled it.
    let found = unsafe { found.assume_init() };
    #[allow(clippy::unnecessary_cast, reason = "the fields' widths differ between systems")]
    Some((found.f_bavail as u64).saturating_mul(found.f_frsize as u64))
}

#[cfg(windows)]
fn free_in(at: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(directory: *const u16, available: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    }
    let path: Vec<u16> = at.as_os_str().encode_wide().chain([0]).collect();
    let mut available = 0_u64;
    // SAFETY: `path` ends in a zero and outlives the call; the others are numbers to fill, or null, as the call allows.
    let said =
        unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut available, std::ptr::null_mut(), std::ptr::null_mut()) };
    (said != 0).then_some(available)
}

#[cfg(not(any(unix, windows)))]
fn free_in(_: &Path) -> Option<u64> {
    None
}

/// Sizes in words: `812 KB`, `1.4 GB`.
pub fn size_words(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if value >= 100.0 || unit == 0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloads_go_with_a_server_that_moved() {
        let (from, to) = ("http://made-up:1", "http://made-up:2");
        let mut item = made(&id_of(from, "Sam", "101"), State::Done);
        (item.server, item.account, item.item) = (from.into(), "Sam".into(), "101".into());
        item.file = format!("{}.mp4", item.id);
        let mut other = made("other", State::Done);
        other.server = "http://another".into();
        let old = item.file.clone();
        let mut index = Index { items: vec![item, other.clone()], ..Index::default() };
        index.allowed.insert(account_key(from, "Sam"), false);
        let names = move_server(&mut index, from, to, None);
        let id = id_of(to, "Sam", "101");
        assert_eq!(names, [(old, format!("{id}.mp4"))]);
        let moved = &index.items[0];
        assert_eq!((moved.id.as_str(), moved.server.as_str(), moved.file.as_str()), (&*id, to, &*format!("{id}.mp4")));
        assert_eq!(index.items[1], other);
        assert_eq!(index.allowed, BTreeMap::from([(account_key(to, "Sam"), false)]));
        // One that is being written now keeps the name of its file.
        assert!(move_server(&mut index, to, from, Some(&id)).is_empty());
        assert_eq!((index.items[0].id.as_str(), index.items[0].server.as_str()), (&*id, from));
    }

    fn made(id: &str, state: State) -> Download {
        Download {
            id: id.into(),
            server: "http://made-up".into(),
            account: "Sam".into(),
            item: "101".into(),
            title: "Film 1".into(),
            kind: "film".into(),
            audio_only: false,
            quality: "original".into(),
            label: "Original".into(),
            file: String::new(),
            total: Some(10),
            done: 4,
            state,
            runtime_ms: Some(20_000),
            added_at: 1,
            expires_at: None,
            position_ms: 0,
            unsynced: false,
            preparing: None,
            marks: None,
            show: None,
            was_watched: false,
        }
    }

    #[test]
    fn the_index_comes_back_and_what_was_coming_is_queued_again() {
        let folder = std::env::temp_dir().join(format!("witty-downloads-store-{}", std::process::id()));
        let mut index = Index::default();
        index.items.push(made("a", State::Downloading));
        index.items.push(made("b", State::Failed("No space".into())));
        index.items.push(made("c", State::Done));
        index.allowed.insert(account_key("http://made-up", "Kit"), false);
        save(&folder, &index);
        let again = load(&folder);
        assert_eq!(again.items[0].state, State::Queued);
        assert_eq!(again.items[1].state, State::Failed("No space".into()));
        assert_eq!(again.items[2].state, State::Done);
        assert_eq!(again.allowed.get(&account_key("http://made-up", "Kit")), Some(&false));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(super::folder(&folder).join(INDEX)).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "others can read it");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_title_of_one_account_has_one_name_and_no_other_shares_it() {
        let name = id_of("http://made-up", "Sam", "101");
        assert_eq!(name, id_of("http://made-up", "Sam", "101"));
        assert_ne!(name, id_of("http://made-up", "Kim", "101"));
        assert_ne!(name, id_of("http://made-up", "Sam", "102"));
        assert_ne!(name, id_of("http://other", "Sam", "101"));
        assert!(name.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }

    #[test]
    fn a_file_is_named_for_the_kind_the_server_says_and_for_nothing_else() {
        assert_eq!(extension_of_type("video/mp4; codecs=x"), Some("mp4"));
        assert_eq!(extension_of_type("application/x-nothing"), None);
    }

    #[test]
    fn sizes_are_said_in_words() {
        assert_eq!(size_words(0), "0 B");
        assert_eq!(size_words(812_000), "812 KB");
        assert_eq!(size_words(1_400_000_000), "1.4 GB");
        assert_eq!(size_words(250_000_000), "250 MB");
    }

    #[test]
    fn the_free_space_of_a_folder_that_isnt_made_yet_is_its_nearest_parents() {
        let folder = std::env::temp_dir().join("witty-not-made-yet").join("deeper");
        assert!(free_space(&folder).is_some_and(|free| free > 0));
    }
}
