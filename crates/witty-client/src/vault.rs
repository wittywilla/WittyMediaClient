//! Where the secret of a sign-in is kept: the system's secret store (the Keychain, the Credential Manager, the Secret
//! Service) where the app has one, and a file only its owner can read where it hasn't. The sign-in's token never goes in
//! the file that names the account: that file says who, and this says how to prove it.
//!
//! The app's own folder is the only place the system store is used for. A client given another folder (a test, or a
//! development copy with `WITTY_DATA`) keeps what it holds in that folder, so running a test never touches what a person
//! has in their Keychain.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::keep;

/// The name the system store files the app's secrets under.
#[cfg(not(any(target_os = "android", target_os = "tvos")))]
const SERVICE: &str = "WittyMediaClient";
const FILE: &str = "secret";

pub struct Vault {
    folder: PathBuf,
    system: bool,
}

impl Vault {
    pub fn open(folder: &Path) -> Self {
        Self { folder: folder.to_path_buf(), system: uses_system(folder) }
    }

    /// The secret kept for a server, if there is one.
    pub fn get(&self, server: &str) -> Option<String> {
        if self.system
            && let Some(found) = system::get(server)
        {
            return Some(found);
        }
        // What was written when the system had no store, or when it wasn't answering.
        let bytes = std::fs::read(self.file(server)).ok()?;
        String::from_utf8(bytes).ok().filter(|secret| !secret.is_empty())
    }

    /// Keeps a secret. In the system's store when it takes it; otherwise in the folder.
    pub fn set(&self, server: &str, secret: &str) {
        if self.system && system::set(server, secret) {
            // It is in one place only.
            drop(std::fs::remove_file(self.file(server)));
            return;
        }
        if let Err(error) = self.write(server, secret) {
            log::warn!("The sign-in's secret wasn't kept: {error}");
        }
    }

    pub fn remove(&self, server: &str) {
        if self.system {
            system::remove(server);
        }
        match std::fs::remove_file(self.file(server)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => log::warn!("The sign-in's secret wasn't deleted: {error}"),
        }
    }

    fn file(&self, server: &str) -> PathBuf {
        keep::server_folder(&self.folder, server).join(FILE)
    }

    fn write(&self, server: &str, secret: &str) -> std::io::Result<()> {
        let file = self.file(server);
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // Written whole beside it, then moved over, so a stop half way leaves the old one.
        let part = file.with_extension("part");
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut open = options.open(&part)?;
        open.write_all(secret.as_bytes())?;
        open.sync_all()?;
        std::fs::rename(part, file)
    }
}

/// Whether the system's store is what this folder's secrets go to: it is the app's own folder, and the system has one.
fn uses_system(folder: &Path) -> bool {
    #[cfg(any(target_os = "android", target_os = "tvos"))]
    {
        let _ = folder;
        false
    }
    #[cfg(not(any(target_os = "android", target_os = "tvos")))]
    {
        std::env::var_os("WITTY_DATA").is_none() && keep::folder().as_deref() == Some(folder)
    }
}

#[cfg(not(any(target_os = "android", target_os = "tvos")))]
mod system {
    use super::SERVICE;

    #[cfg(not(target_os = "ios"))]
    use keyring::Entry;
    #[cfg(target_os = "ios")]
    use keyring_core::Entry;

    fn entry(server: &str) -> Option<Entry> {
        #[cfg(target_os = "ios")]
        keychain()?;
        Entry::new(SERVICE, server).map_err(|error| log::warn!("The system's secret store isn't there: {error}")).ok()
    }

    /// Names the iPhone's Keychain as the store, once.
    #[cfg(target_os = "ios")]
    fn keychain() -> Option<()> {
        static SET: std::sync::LazyLock<bool> =
            std::sync::LazyLock::new(|| match apple_native_keyring_store::protected::Store::new() {
                Ok(store) => {
                    keyring_core::set_default_store(store);
                    true
                }
                Err(error) => {
                    log::warn!("The Keychain isn't there: {error}");
                    false
                }
            });
        SET.then_some(())
    }

    pub fn get(server: &str) -> Option<String> {
        entry(server)?.get_password().ok()
    }

    pub fn set(server: &str, secret: &str) -> bool {
        let Some(entry) = entry(server) else { return false };
        entry
            .set_password(secret)
            .map_err(|error| log::warn!("The system's secret store didn't keep it: {error}"))
            .is_ok()
    }

    pub fn remove(server: &str) {
        if let Some(entry) = entry(server) {
            // Nothing there is as good as deleted.
            drop(entry.delete_credential());
        }
    }
}

#[cfg(any(target_os = "android", target_os = "tvos"))]
mod system {
    pub fn get(_: &str) -> Option<String> {
        None
    }
    pub fn set(_: &str, _: &str) -> bool {
        false
    }
    pub fn remove(_: &str) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_kept_per_server_and_only_its_owner_reads_it() {
        let folder = std::env::temp_dir().join(format!("witty-vault-test-{}", std::process::id()));
        let vault = Vault::open(&folder);
        assert!(!vault.system, "a folder that isn't the app's own never uses the system's store");
        vault.set("http://a", "made-up-secret");
        vault.set("http://b", "another");
        assert_eq!(vault.get("http://a").as_deref(), Some("made-up-secret"));
        assert_eq!(vault.get("http://b").as_deref(), Some("another"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(vault.file("http://a")).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "others can read it");
        }
        vault.set("http://a", "newer");
        assert_eq!(vault.get("http://a").as_deref(), Some("newer"));
        vault.remove("http://a");
        assert_eq!(vault.get("http://a"), None);
        assert_eq!(vault.get("http://b").as_deref(), Some("another"));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
