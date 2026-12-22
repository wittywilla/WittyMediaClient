//! The sign-in kept between starts: the server's address and the account's name in one small file in the app's own data
//! folder, and the session's token in the secret store (see `vault`). See "Staying signed in" in docs/RUST-REBUILD.md.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::vault::Vault;

const FILE: &str = "sign-in.json";
const FOLDER: &str = "WittyMediaClient";

#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Kept {
    pub server: String,
    pub name: String,
    pub token: String,
}

/// What the file says: who it is for. The token is not in it.
#[derive(Serialize, Deserialize)]
struct Named {
    server: String,
    name: String,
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

/// Where what is kept for one server lives: a folder of its own, named by the server's address.
pub fn server_folder(folder: &Path, server: &str) -> PathBuf {
    // FNV-1a: the same name for the same address in every run, and nothing a person typed in a path.
    let hash = server
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    folder.join("servers").join(format!("{hash:016x}"))
}

/// What was kept for this server, if anything readable was, and its token is still there.
pub fn load(folder: &Path, server: &str) -> Option<Kept> {
    let bytes = std::fs::read(server_folder(folder, server).join(FILE)).ok()?;
    let named: Named =
        serde_json::from_slice(&bytes).map_err(|error| log::warn!("The kept sign-in can't be read: {error}")).ok()?;
    let token = Vault::open(folder).get(&named.server)?;
    Some(Kept { server: named.server, name: named.name, token })
}

/// Keeps it: the token in the secret store, and who it is for in a file for only its owner to read where the system has
/// owners.
pub fn save(folder: &Path, kept: &Kept) {
    Vault::open(folder).set(&kept.server, &kept.token);
    let named = Named { server: kept.server.clone(), name: kept.name.clone() };
    if let Err(error) = write(&server_folder(folder, &kept.server), &named) {
        log::warn!("The sign-in wasn't kept: {error}");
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
}

/// Forgets the sign-in kept for a server.
pub fn forget(folder: &Path, server: &str) {
    Vault::open(folder).remove(server);
    match std::fs::remove_file(server_folder(folder, server).join(FILE)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => log::warn!("The kept sign-in wasn't deleted: {error}"),
    }
}

/// Forgets everything kept for a server: its sign-in and its last profile.
pub fn forget_server(folder: &Path, server: &str) {
    Vault::open(folder).remove(server);
    if let Err(error) = std::fs::remove_dir_all(server_folder(folder, server))
        && error.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("What was kept for a server wasn't deleted: {error}");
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
