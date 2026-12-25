//! The sign-in kept between starts: the server's address and the account's name in one small file in the app's own data
//! folder, and the session's token in the secret store (see `vault`). See "Staying signed in" in docs/RUST-REBUILD.md.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::vault::{Put, Vault};

const FILE: &str = "sign-in.json";
const FOLDER: &str = "WittyMediaClient";
/// How long a sign-in is kept that isn't used.
const KEPT_FOR: u64 = 90 * 24 * 60 * 60 * 1000;
/// The first of January 2026. A device without a clock of its own starts long before this, until it has asked for the time.
const CLOCK_SET: u64 = 1_767_225_600_000;

#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Kept {
    pub server: String,
    pub name: String,
    pub token: String,
    /// Known to be a grown-up's: a child's or a guest's isn't let go of here without the server.
    pub grown_up: bool,
}

/// What the file says: who it is for. The token is not in it.
#[derive(Serialize, Deserialize)]
struct Named {
    server: String,
    name: String,
    #[serde(default)]
    grown_up: bool,
    /// When it was last used, in milliseconds since 1970.
    #[serde(default)]
    used: u64,
}

impl Named {
    /// Whether it went unused for too long. A child's or a guest's stays, as nobody lets go of it here: the server does. A
    /// time from a clock that wasn't set says nothing.
    fn is_over(&self, now: u64) -> bool {
        self.grown_up && self.used >= CLOCK_SET && now.saturating_sub(self.used) >= KEPT_FOR
    }
}

fn now() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |time| u64::try_from(time.as_millis()).unwrap_or(0))
}

/// The app's own folder for what it keeps, or none if the system has nowhere to say. `WITTY_DATA` names another, for
/// tests and development.
#[cfg(not(any(target_os = "android", vega)))]
pub fn folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("WITTY_DATA").filter(|folder| !folder.is_empty()) {
        return Some(folder.into());
    }
    let home = || std::env::var_os("HOME").filter(|home| !home.is_empty()).map(PathBuf::from);
    let found = if cfg!(target_os = "tvos") {
        // A real Apple TV lets an app write only here and in tmp, and may empty it: what must stay is kept in
        // NSUserDefaults too (`tv`).
        home().map(|home| home.join("Library/Caches"))
    } else if cfg!(target_vendor = "apple") {
        home().map(|home| home.join("Library/Application Support"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        // Android has its own folder, which the app is given. This is for Linux and FreeBSD.
        std::env::var_os("XDG_DATA_HOME")
            .filter(|folder| !folder.is_empty())
            .map(PathBuf::from)
            .or_else(|| home().map(|home| home.join(".local/share")))
    };
    let found = found.filter(|folder| folder.is_absolute()).map(|folder| folder.join(FOLDER));
    #[cfg(target_os = "tvos")]
    if let Some(folder) = &found {
        tv::start(folder);
    }
    found
}

/// Copies what has to outlive the Apple TV's caches into NSUserDefaults. Does nothing elsewhere, or for a folder that
/// isn't the app's own.
pub fn mirror(folder: &Path) {
    #[cfg(target_os = "tvos")]
    tv::mirror(folder);
    #[cfg(not(target_os = "tvos"))]
    let _ = folder;
}

/// Where what is kept for one server lives: a folder of its own, named by the server's address.
pub fn server_folder(folder: &Path, server: &str) -> PathBuf {
    // FNV-1a: the same name for the same address in every run, and nothing a person typed in a path.
    let hash = server
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    folder.join("servers").join(format!("{hash:016x}"))
}

fn named(folder: &Path, server: &str) -> Option<Named> {
    let bytes = std::fs::read(server_folder(folder, server).join(FILE)).ok()?;
    serde_json::from_slice(&bytes).map_err(|error| log::warn!("The kept sign-in can't be read: {error}")).ok()
}

/// Who a sign-in is kept for on this server, without reading its token.
pub fn kept_name(folder: &Path, server: &str) -> Option<String> {
    named(folder, server).filter(|named| !named.is_over(now())).map(|named| named.name)
}

/// What was kept for this server, if anything readable was, and its token is still there. One that wasn't used for 90 days
/// is forgotten.
pub fn load(folder: &Path, server: &str) -> Option<Kept> {
    let named = named(folder, server)?;
    if named.is_over(now()) {
        log::info!("The sign-in kept for {server} wasn't used for 90 days");
        forget(folder, server);
        return None;
    }
    let token = Vault::open(folder).get(&named.server)?;
    Some(Kept { server: named.server, name: named.name, token, grown_up: named.grown_up })
}

/// Whether what is kept can't be read yet: an iPhone or an iPad that wasn't unlocked since it started keeps its
/// files and its secrets shut.
pub fn shut(folder: &Path, server: Option<&str>) -> bool {
    let apple = cfg!(any(target_os = "ios", target_os = "visionos", target_os = "tvos"));
    let closed = |file: &Path| {
        std::fs::File::open(file).is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied)
    };
    apple && closed(&folder.join(crate::servers::FILE)) || server.is_some_and(|server| Vault::open(folder).shut(server))
}

/// Keeps it: the token in the secret store, and who it is for in a file for only its owner to read where the system has
/// owners. Says where the token went.
pub fn save(folder: &Path, kept: &Kept) -> Put {
    let put = Vault::open(folder).set(&kept.server, &kept.token);
    let named = Named { server: kept.server.clone(), name: kept.name.clone(), grown_up: kept.grown_up, used: now() };
    if let Err(error) = write(&server_folder(folder, &kept.server), &named) {
        log::warn!("The sign-in wasn't kept: {error}");
        return Put::Lost;
    }
    mirror(folder);
    put
}

/// Notes that the sign-in kept for a server is in use now.
pub fn used(folder: &Path, server: &str) {
    let Some(named) = named(folder, server) else { return };
    if let Err(error) = write(&server_folder(folder, server), &Named { used: now(), ..named }) {
        log::warn!("The use of the sign-in wasn't noted: {error}");
    }
}

fn write(folder: &Path, kept: &Named) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    // Written whole beside it, then moved over, so a stop half way leaves the old one.
    let part = folder.join(format!("{FILE}.part"));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&part)?;
    file.write_all(&serde_json::to_vec(kept)?)?;
    file.sync_all()?;
    std::fs::rename(part, folder.join(FILE))
}

const LAST: &str = "last-profile.json";
/// The server's own mark, and the tag that says which version of it this is.
pub const LOGO: [&str; 2] = ["logo", "logo.tag"];

/// The profile this device last signed in as on a server. Signing out leaves it: it's where "Who's watching?"
/// starts.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Last {
    pub server: String,
    pub name: String,
}

pub fn last(folder: &Path, server: &str) -> Option<Last> {
    serde_json::from_slice(&std::fs::read(server_folder(folder, server).join(LAST)).ok()?).ok()
}

pub fn remember(folder: &Path, last: &Last) {
    let at = server_folder(folder, &last.server);
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(&at)?;
        std::fs::write(at.join(LAST), serde_json::to_vec(last)?)
    };
    if let Err(error) = write() {
        log::warn!("The profile wasn't remembered: {error}");
    }
    mirror(folder);
}

/// Forgets the sign-in kept for a server.
pub fn forget(folder: &Path, server: &str) {
    Vault::open(folder).remove(server);
    match std::fs::remove_file(server_folder(folder, server).join(FILE)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => log::warn!("The kept sign-in wasn't deleted: {error}"),
    }
    mirror(folder);
}

/// Forgets everything kept for a server: its sign-in and its last profile.
pub fn forget_server(folder: &Path, server: &str) {
    Vault::open(folder).remove(server);
    if let Err(error) = std::fs::remove_dir_all(server_folder(folder, server))
        && error.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("What was kept for a server wasn't deleted: {error}");
    }
    mirror(folder);
}

/// Whether a sign-in made at one address may be used at another of the same server. Never from HTTPS to plain HTTP: a server
/// that proves who it is there may be one that passes the question on, and it would be given the sign-in to read.
pub fn may_carry(from: &str, to: &str) -> bool {
    to.starts_with("https://") || !from.starts_with("https://")
}

/// The server at `from` is at `to` now: what was kept for it goes there. Whether a sign-in went along.
pub fn move_server(folder: &Path, from: &str, to: &str) -> bool {
    let kept = load(folder, from).filter(|_| may_carry(from, to));
    let last = last(folder, from);
    let (old, new) = (server_folder(folder, from), server_folder(folder, to));
    if let Err(error) = std::fs::create_dir_all(&new) {
        log::warn!("What was kept for a server that moved can't be moved: {error}");
        return false;
    }
    for name in LOGO {
        // A server without a logo has none to move.
        let _ = std::fs::rename(old.join(name), new.join(name));
    }
    if let Some(last) = last {
        remember(folder, &Last { server: to.to_owned(), ..last });
    }
    let carried = kept.is_some();
    if let Some(kept) = kept {
        let _ = save(folder, &Kept { server: to.to_owned(), ..kept });
    }
    forget_server(folder, from);
    carried
}

/// Whether a server may be taken off this device: not while somebody is signed in who isn't known to be a grown-up, who
/// may be kept here by the parents' PIN.
pub fn may_go(folder: &Path, server: &str) -> bool {
    load(folder, server).is_none_or(|kept| kept.grown_up)
}

/// Apple TV: the app's small files (sign-ins' names, the server list, choices, limits) are also kept in
/// NSUserDefaults, and put back when the system has emptied the caches. Secrets are in the Keychain (`vault`);
/// downloads, pictures and logs are only caches.
#[cfg(target_os = "tvos")]
mod tv {
    use std::path::{Component, Path, PathBuf};
    use std::sync::Once;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{
        NSData, NSDictionary, NSMutableDictionary, NSNotification, NSNotificationCenter, NSString, NSUserDefaults,
    };

    const KEY: &str = "keptFiles";
    /// tvOS stops an app that keeps a megabyte in NSUserDefaults: well under that.
    const MOST: usize = 400 * 1024;
    const MOST_ONE: u64 = 64 * 1024;
    /// Folders of caches, never copied.
    const CACHES: [&str; 5] = ["downloads", "disc-sounds", "exports", "crashes", "logs"];

    /// Once per run: puts back what is missing, then copies again each time the app is left.
    pub fn start(folder: &Path) {
        static STARTED: Once = Once::new();
        STARTED.call_once(|| {
            restore(folder);
            for name in ["UIApplicationWillResignActiveNotification", "UIApplicationDidEnterBackgroundNotification"] {
                let folder: PathBuf = folder.to_owned();
                let block = RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| mirror(&folder));
                // SAFETY: the block takes the notification it is given and owns what it uses; no queue, so it runs
                // where the notification is posted.
                let token = unsafe {
                    NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                        Some(&NSString::from_str(name)),
                        None,
                        None,
                        &block,
                    )
                };
                // Heard for as long as the app runs.
                std::mem::forget(token);
            }
        });
    }

    fn kept() -> Option<Retained<NSDictionary<NSString, AnyObject>>> {
        NSUserDefaults::standardUserDefaults().dictionaryForKey(&NSString::from_str(KEY))
    }

    fn restore(folder: &Path) {
        let Some(kept) = kept() else { return };
        for name in kept.allKeys() {
            let Some(data) = kept.objectForKey(&name).and_then(|value| value.downcast::<NSData>().ok()) else {
                continue;
            };
            let name = PathBuf::from(name.to_string());
            if !name.components().all(|part| matches!(part, Component::Normal(_))) {
                continue;
            }
            let path = folder.join(name);
            if path.exists() {
                continue;
            }
            if let Err(error) = crate::vault::sealed::write(&path, &data.to_vec()) {
                log::warn!("A kept file couldn't be put back: {error}");
            }
        }
    }

    pub fn mirror(folder: &Path) {
        // A test's or a development folder isn't the app's.
        if super::folder().as_deref() != Some(folder) {
            return;
        }
        let mut found = Vec::new();
        gather(folder, Path::new(""), &mut found);
        found.sort();
        let all = NSMutableDictionary::<NSString, NSData>::new();
        let mut size = 0;
        for (length, name) in found {
            let Ok(bytes) = std::fs::read(folder.join(&name)) else { continue };
            size += length as usize + name.len();
            if size > MOST {
                log::warn!("There is too much to keep on this Apple TV; {name} may be lost");
                break;
            }
            all.insert(&*NSString::from_str(&name), &*NSData::with_bytes(&bytes));
        }
        // SAFETY: a dictionary of strings to data is a property list.
        unsafe { NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&all), &NSString::from_str(KEY)) };
    }

    /// The small JSON files under `folder`, with their lengths; the smallest come first when sorted.
    fn gather(folder: &Path, under: &Path, found: &mut Vec<(u64, String)>) {
        let Ok(entries) = std::fs::read_dir(folder.join(under)) else { return };
        for entry in entries.flatten() {
            let name = under.join(entry.file_name());
            let Ok(about) = entry.metadata() else { continue };
            if about.is_dir() {
                if !CACHES.iter().any(|cache| name == Path::new(cache)) {
                    gather(folder, &name, found);
                }
            } else if about.len() <= MOST_ONE && name.extension().is_some_and(|kind| kind == "json") {
                if let Some(name) = name.to_str() {
                    found.push((about.len(), name.to_owned()));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_stays_while_a_childs_sign_in_is_kept_for_it() {
        let folder = std::env::temp_dir().join(format!("witty-keep-child-test-{}", std::process::id()));
        let kept =
            |grown_up| Kept { server: "http://made-up".into(), name: "Leo".into(), token: "made-up".into(), grown_up };
        assert!(may_go(&folder, "http://made-up"), "nobody is signed in");
        save(&folder, &kept(false));
        assert!(!may_go(&folder, "http://made-up"));
        save(&folder, &kept(true));
        assert!(may_go(&folder, "http://made-up"));
        forget(&folder, "http://made-up");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_sign_in_that_is_not_used_for_90_days_is_forgotten() {
        let folder = std::env::temp_dir().join(format!("witty-keep-end-test-{}", std::process::id()));
        let server = "http://made-up";
        let kept = || Kept { server: server.into(), name: "Sam".into(), token: "made-up-token".into(), grown_up: true };
        save(&folder, &kept());
        let ago = |time: u64, grown_up: bool| {
            let old = Named { server: server.into(), name: "Sam".into(), grown_up, used: now() - time };
            write(&server_folder(&folder, server), &old).unwrap();
        };
        ago(KEPT_FOR - 60_000, true);
        assert_eq!(load(&folder, server), Some(kept()));
        ago(KEPT_FOR - 60_000, true);
        used(&folder, server);
        assert!(named(&folder, server).unwrap().used >= now() - 60_000, "its use was noted");
        // A child's stays, or waiting would be a way past the parents' PIN.
        ago(KEPT_FOR + 60_000, false);
        assert!(load(&folder, server).is_some());
        ago(KEPT_FOR + 60_000, true);
        assert_eq!(load(&folder, server), None);
        assert_eq!(Vault::open(&folder).get(server), None, "the token went with it");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_time_from_a_clock_that_was_not_set_ends_nothing() {
        let named = |used| Named { server: String::new(), name: String::new(), grown_up: true, used };
        assert!(!named(0).is_over(now()));
        assert!(!named(86_400_000).is_over(now()));
        assert!(named(CLOCK_SET).is_over(CLOCK_SET + KEPT_FOR));
        assert!(!named(CLOCK_SET).is_over(5), "a clock that went back");
    }

    #[test]
    fn a_sign_in_is_never_carried_from_https_to_plain_http() {
        assert!(may_carry("http://192.168.1.2:9797", "http://192.168.1.3:9797"));
        assert!(may_carry("http://mediabox:9797", "https://mediabox"));
        assert!(may_carry("https://media.example.com", "https://other.example.com"));
        assert!(!may_carry("https://media.example.com", "http://192.168.1.3:9797"));
    }

    #[test]
    fn what_is_kept_goes_with_a_server_that_moved() {
        let folder = std::env::temp_dir().join(format!("witty-move-test-{}", std::process::id()));
        let (old, new, plain) = ("http://made-up:1", "https://made-up:2", "http://made-up:3");
        save(&folder, &Kept { server: old.into(), name: "Sam".into(), token: "made-up-token".into(), grown_up: true });
        remember(&folder, &Last { server: old.into(), name: "Sam".into() });
        std::fs::write(server_folder(&folder, old).join("logo"), b"made up").unwrap();
        assert!(move_server(&folder, old, new));
        let there = load(&folder, new).unwrap();
        assert_eq!((there.server.as_str(), there.token.as_str()), (new, "made-up-token"));
        assert_eq!(last(&folder, new).map(|last| last.server).as_deref(), Some(new));
        assert!(server_folder(&folder, new).join("logo").exists());
        assert!(load(&folder, old).is_none() && !server_folder(&folder, old).exists());
        // Back to plain HTTP: who signed in last is known there, and the sign-in is gone.
        assert!(!move_server(&folder, new, plain));
        assert!(load(&folder, plain).is_none() && load(&folder, new).is_none());
        assert!(last(&folder, plain).is_some());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn keeps_and_forgets() {
        let folder = std::env::temp_dir().join(format!("witty-keep-test-{}", std::process::id()));
        let kept =
            Kept { server: "http://made-up".into(), name: "Sam".into(), token: "made-up-token".into(), grown_up: true };
        save(&folder, &kept);
        assert_eq!(load(&folder, "http://made-up"), Some(kept));
        // Another server's is its own.
        assert_eq!(load(&folder, "http://another"), None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode =
                std::fs::metadata(server_folder(&folder, "http://made-up").join(FILE)).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "others can read it");
        }
        forget(&folder, "http://made-up");
        assert_eq!(load(&folder, "http://made-up"), None);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
