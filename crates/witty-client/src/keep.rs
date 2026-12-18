//! The sign-in kept between starts: the server's address, the account's name and the session's token, in one small file in
//! the app's own data folder. See "Staying signed in" in docs/RUST-REBUILD.md for why it's not in a secret store.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE: &str = "sign-in.json";
const FOLDER: &str = "WittyMediaClient";

#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Kept {
    pub server: String,
    pub name: String,
    pub token: String,
}

/// The app's own folder for what it keeps, or none if the system has nowhere to say. `WITTY_DATA` names another, for
/// tests and development.
#[cfg(not(target_os = "android"))]
pub fn folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("WITTY_DATA").filter(|folder| !folder.is_empty()) {
        return Some(folder.into());
    }
    let home = || std::env::var_os("HOME").filter(|home| !home.is_empty()).map(PathBuf::from);
    let found = if cfg!(target_vendor = "apple") {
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
    found.filter(|folder| folder.is_absolute()).map(|folder| folder.join(FOLDER))
}

/// What was kept, if anything readable was.
pub fn load(folder: &Path) -> Option<Kept> {
    let bytes = std::fs::read(folder.join(FILE)).ok()?;
    serde_json::from_slice(&bytes).map_err(|error| log::warn!("The kept sign-in can't be read: {error}")).ok()
}

/// Keeps it, for only its owner to read where the system has owners.
pub fn save(folder: &Path, kept: &Kept) {
    if let Err(error) = write(folder, kept) {
        log::warn!("The sign-in wasn't kept: {error}");
    }
}

fn write(folder: &Path, kept: &Kept) -> std::io::Result<()> {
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

/// The profile this device last signed in as, and on which server. Signing out leaves it: it's where "Who's watching?"
/// starts.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Last {
    pub server: String,
    pub name: String,
}

pub fn last(folder: &Path) -> Option<Last> {
    serde_json::from_slice(&std::fs::read(folder.join(LAST)).ok()?).ok()
}

pub fn remember(folder: &Path, last: &Last) {
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        std::fs::write(folder.join(LAST), serde_json::to_vec(last)?)
    };
    if let Err(error) = write() {
        log::warn!("The profile wasn't remembered: {error}");
    }
}

/// Forgets it.
pub fn forget(folder: &Path) {
    match std::fs::remove_file(folder.join(FILE)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => log::warn!("The kept sign-in wasn't deleted: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_and_forgets() {
        let folder = std::env::temp_dir().join(format!("witty-keep-test-{}", std::process::id()));
        let kept = Kept { server: "http://made-up".into(), name: "Sam".into(), token: "made-up-token".into() };
        save(&folder, &kept);
        assert_eq!(load(&folder), Some(kept));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(folder.join(FILE)).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "others can read it");
        }
        forget(&folder);
        assert_eq!(load(&folder), None);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
