//! Where the secret of a sign-in is kept: the system's secret store (the Keychain, the Credential Manager, the Secret
//! Service) where the app has one, and a sealed file (`sealed`) where it hasn't or it won't take it. The sign-in's token never goes in
//! the file that names the account: that file says who, and this says how to prove it.
//!
//! The app's own folder is the only place the system store is used for. A client given another folder (a test, or a
//! development copy with `WITTY_DATA`) keeps what it holds in that folder, so running a test never touches what a person
//! has in their Keychain.

use std::path::{Path, PathBuf};

use crate::keep;

pub mod sealed;

/// The name the system store files the app's secrets under.
#[cfg(not(any(target_os = "android", vega)))]
const SERVICE: &str = "WittyMediaClient";
const FILE: &str = "secret";

/// Where a secret went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    /// In the system's store, or in the sealed file where there is no store.
    Kept,
    /// In the sealed file, because the system's store wouldn't take it.
    Beside(Why),
    /// Nowhere: it takes signing in again after the app stops.
    Lost,
}

/// Why the system's store wouldn't take a secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It is locked, or whoever was asked said no.
    Locked,
    /// This copy of the app isn't signed, which Apple's store asks for.
    Unsigned,
    Other,
}

impl Put {
    /// What a person is told, when there is something to tell.
    pub const fn words(self) -> Option<&'static str> {
        Some(match self {
            Self::Kept | Self::Beside(Why::Other) => return None,
            Self::Beside(Why::Locked) => {
                "This device's keychain is locked, so your sign-in is kept in the app's own sealed file. Unlock the keychain and sign in again to keep it there."
            }
            Self::Beside(Why::Unsigned) => {
                "This copy of the app isn't signed, so it can't use the keychain. Your sign-in is kept in the app's own sealed file."
            }
            Self::Lost => {
                "This device couldn't keep your sign-in. You will have to sign in again the next time the app starts."
            }
        })
    }
}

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
        sealed::open(&self.folder, server, &std::fs::read(self.file(server)).ok()?)
    }

    /// Whether the system's store is shut for now: on an iPhone or an iPad before the first unlock after a restart.
    /// Nothing read from it then isn't the same as nothing kept.
    pub fn shut(&self, server: &str) -> bool {
        self.system && system::shut(server)
    }

    /// Keeps a secret. In the system's store when it takes it; otherwise sealed in the folder.
    pub fn set(&self, server: &str, secret: &str) -> Put {
        let refused = match self.system.then(|| system::set(server, secret)) {
            Some(Ok(())) => {
                // It is in one place only.
                drop(std::fs::remove_file(self.file(server)));
                return Put::Kept;
            }
            Some(Err(why)) => Some(why),
            None => None,
        };
        match sealed::seal(&self.folder, server, secret).and_then(|sealed| sealed::write(&self.file(server), &sealed)) {
            Ok(()) => refused.map_or(Put::Kept, Put::Beside),
            Err(error) => {
                log::warn!("The sign-in's secret wasn't kept: {error}");
                Put::Lost
            }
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
}

/// Whether the system's store is what this folder's secrets go to: it is the app's own folder, and the system has one.
fn uses_system(folder: &Path) -> bool {
    #[cfg(any(target_os = "android", vega))]
    {
        let _ = folder;
        false
    }
    #[cfg(not(any(target_os = "android", vega)))]
    {
        std::env::var_os("WITTY_DATA").is_none() && keep::folder().as_deref() == Some(folder)
    }
}

#[cfg(not(any(target_os = "android", vega)))]
mod system {
    use super::{SERVICE, Why};

    #[cfg(not(any(target_os = "ios", target_os = "visionos", target_os = "tvos")))]
    use keyring::{Entry, Error, Result};
    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    use keyring_core::{Entry, Error, Result};

    /// `errSecMissingEntitlement`: what an app that isn't signed gets from Apple's store.
    const UNSIGNED: &str = "-34018";
    /// `errSecInteractionNotAllowed` and `errSecAuthFailed`: the store is locked, or somebody said no.
    const LOCKED: [&str; 2] = ["-25308", "-25293"];

    fn why(error: &Error) -> Why {
        let words = format!("{error} {error:?}");
        match error {
            _ if words.contains(UNSIGNED) || words.contains("entitlement") => Why::Unsigned,
            _ if LOCKED.iter().any(|code| words.contains(code)) => Why::Locked,
            Error::NoStorageAccess(_) => Why::Locked,
            _ => Why::Other,
        }
    }

    #[cfg(not(any(target_os = "ios", target_os = "visionos", target_os = "tvos")))]
    fn open(server: &str) -> Result<Entry> {
        Entry::new(SERVICE, server)
    }

    /// The app's own part of the Keychain, on this device only, readable once the device was unlocked after its start:
    /// the app is woken for downloads and notices while the screen is locked.
    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    fn open(server: &str) -> Result<Entry> {
        use keyring_core::api::CredentialStoreApi;
        let store = apple_native_keyring_store::protected::Store::new()?;
        let after = std::collections::HashMap::from([("access-policy", "after-first-unlock-this-device-only")]);
        store.build(SERVICE, server, Some(&after))
    }

    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    pub fn shut(server: &str) -> bool {
        entry(server).is_ok_and(|entry| entry.get_password().is_err_and(|error| why(&error) == Why::Locked))
    }

    /// Elsewhere the app only runs while somebody is signed in to the computer, so there is nothing to wait for.
    #[cfg(not(any(target_os = "ios", target_os = "visionos", target_os = "tvos")))]
    pub fn shut(_: &str) -> bool {
        false
    }

    fn entry(server: &str) -> Result<Entry> {
        open(server).inspect_err(|error| log::warn!("The system's secret store isn't there: {error}"))
    }

    pub fn get(server: &str) -> Option<String> {
        entry(server).ok()?.get_password().ok()
    }

    /// Where no store runs at all, as on a small Linux desktop, that isn't a thing to tell anybody.
    pub fn set(server: &str, secret: &str) -> std::result::Result<(), Why> {
        let entry = entry(server).map_err(|_| Why::Other)?;
        entry.set_password(secret).map_err(|error| {
            log::warn!("The system's secret store didn't keep it: {error}");
            why(&error)
        })
    }

    pub fn remove(server: &str) {
        if let Ok(entry) = entry(server) {
            // Nothing there is as good as deleted.
            drop(entry.delete_credential());
        }
    }
}

#[cfg(any(target_os = "android", vega))]
mod system {
    pub fn get(_: &str) -> Option<String> {
        None
    }
    pub fn set(_: &str, _: &str) -> Result<(), super::Why> {
        Err(super::Why::Other)
    }
    pub fn remove(_: &str) {}
    pub fn shut(_: &str) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_kept_per_server_and_only_its_owner_reads_it() {
        let folder = std::env::temp_dir().join(format!("witty-vault-test-{}", std::process::id()));
        let vault = Vault::open(&folder);
        assert!(!vault.system, "a folder that isn't the app's own never uses the system's store");
        assert_eq!(vault.set("http://a", "made-up-secret"), Put::Kept);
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
