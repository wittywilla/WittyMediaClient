//! Deleting everything the app keeps on this device: sign-ins, downloads, choices, logs. Only what the app itself
//! writes is touched, by name: the folder it is in may be one somebody chose, with other things in it.

use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;

use crate::vault::Vault;

/// What the app writes at the top of its folder. A file that is written whole beside itself first has a `.part` too.
const FILES: [&str; 8] = [
    crate::vault::sealed::KEY,
    "servers.json",
    "trusted.json",
    "device.json",
    "playing.json",
    "viewing.json",
    "diagnostics.json",
    "removing.json",
];
const FOLDERS: [&str; 7] = ["servers", "downloads", "disc-sounds", "exports", "saved", "crashes", "logs"];

/// The servers that something is kept for, whether or not they are on the list.
pub fn servers(folder: &Path) -> Vec<String> {
    #[derive(Deserialize)]
    struct Named {
        server: String,
    }
    let Ok(entries) = std::fs::read_dir(folder.join("servers")) else { return Vec::new() };
    let mut found: Vec<String> = entries
        .flatten()
        .flat_map(|entry| ["sign-in.json", "last-profile.json"].map(|name| entry.path().join(name)))
        .filter_map(|file| serde_json::from_slice::<Named>(&std::fs::read(file).ok()?).ok())
        .map(|named| named.server)
        .collect();
    found.sort();
    found.dedup();
    found
}

/// Deletes all of it, the secrets first. `listed`: the servers the app knows of beside those it finds. What couldn't
/// be deleted is told by name, and the rest goes all the same.
pub fn wipe(folder: &Path, listed: &[String]) -> Result<(), Vec<String>> {
    let vault = Vault::open(folder);
    let found = servers(folder);
    for server in found.iter().chain(listed) {
        vault.remove(server);
    }
    let mut left = Vec::new();
    let mut gone = |name: &str, result: std::io::Result<()>| match result {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => {
            log::warn!("{name} couldn't be deleted: {error}");
            left.push(name.to_owned());
        }
    };
    for name in FILES {
        gone(name, std::fs::remove_file(folder.join(name)));
        gone(name, std::fs::remove_file(folder.join(format!("{name}.part"))));
    }
    crate::downloads::delete_elsewhere(folder);
    for name in FOLDERS {
        let path = folder.join(name);
        // A link is taken away itself: what it leads to isn't the app's.
        let link = std::fs::symlink_metadata(&path).is_ok_and(|about| about.file_type().is_symlink());
        gone(name, if link { std::fs::remove_file(&path) } else { std::fs::remove_dir_all(&path) });
    }
    crate::keep::mirror(folder);
    // A secret that is still there is the one thing that must be said.
    if found.iter().chain(listed).any(|server| vault.get(server).is_some()) {
        left.insert(0, "a sign-in".to_owned());
    }
    if left.is_empty() { Ok(()) } else { Err(left) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keep::{self, Kept};

    fn scratch(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("witty-wipe-test-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&folder));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn everything_the_app_keeps_goes_and_nothing_else() {
        let folder = scratch("all");
        let server = "http://10.0.0.2:9797";
        let kept = Kept { server: server.into(), name: "sam".into(), token: "a-made-up-token".into(), grown_up: true };
        keep::save(&folder, &kept);
        for name in FILES {
            std::fs::write(folder.join(name), b"{}").unwrap();
        }
        for name in FOLDERS {
            std::fs::create_dir_all(folder.join(name)).unwrap();
            std::fs::write(folder.join(name).join("one"), b"x").unwrap();
        }
        std::fs::write(folder.join("holiday.txt"), b"mine").unwrap();
        assert_eq!(servers(&folder), [server]);

        // Nobody told it of the server: it finds what is kept for one.
        assert_eq!(wipe(&folder, &[]), Ok(()));
        assert!(keep::load(&folder, server).is_none());
        let left: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|entry| entry.file_name()).collect();
        assert_eq!(left, ["holiday.txt"], "what isn't the app's stays");
        // There is nothing left, and that is no fault.
        assert_eq!(wipe(&folder, &[server.to_owned()]), Ok(()));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn what_a_link_leads_to_stays() {
        let (folder, other) = (scratch("link"), scratch("linked"));
        std::fs::write(other.join("film"), b"x").unwrap();
        std::os::unix::fs::symlink(&other, folder.join("downloads")).unwrap();
        assert_eq!(wipe(&folder, &[]), Ok(()));
        assert!(!folder.join("downloads").exists());
        assert!(other.join("film").exists());
        std::fs::remove_dir_all(folder).unwrap();
        std::fs::remove_dir_all(other).unwrap();
    }
}
