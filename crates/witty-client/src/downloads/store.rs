//! What is kept about the downloads, between starts: one small file beside the files themselves, in the app's own data
//! folder. A download's bytes are only ever in a file named by this app, never by the server.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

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
}

/// Every download of every account that used this device, and what each account may do.
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Index {
    pub items: Vec<Download>,
    /// Whether the account may keep downloads, as the server last said: `server\naccount`. What isn't here is allowed.
    #[serde(default)]
    pub allowed: BTreeMap<String, bool>,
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

/// The place the downloads live in.
pub fn folder(data: &Path) -> PathBuf {
    data.join(FOLDER)
}

pub fn load(data: &Path) -> Index {
    let Ok(bytes) = std::fs::read(folder(data).join(INDEX)) else { return Index::default() };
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
    let folder = folder(data);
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

/// A file extension the server named, if it is only letters and digits and short enough to be one.
pub fn extension(named: &str) -> Option<String> {
    let named = named.trim_start_matches('.').to_ascii_lowercase();
    (!named.is_empty() && named.len() <= 5 && named.bytes().all(|byte| byte.is_ascii_alphanumeric())).then_some(named)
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
    fn only_plain_extensions_are_taken_from_a_server() {
        assert_eq!(extension("MP4").as_deref(), Some("mp4"));
        assert_eq!(extension(".mkv").as_deref(), Some("mkv"));
        for bad in ["", "../x", "mp4/../..", "toolongname", "a b"] {
            assert_eq!(extension(bad), None, "{bad}");
        }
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
