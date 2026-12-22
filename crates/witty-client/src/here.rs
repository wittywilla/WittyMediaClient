//! Settings that belong to this device: a module's `scope: "device"` rows, such as how a guide looks on one television.
//! They are kept in `device.json` in the app's own data folder, next to the sign-in, for only the owner to read, and
//! they are never sent to the server.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use serde_json::Value;

const FILE: &str = "device.json";

/// Each module's values, by the name of the row.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Here(BTreeMap<String, BTreeMap<String, Value>>);

impl Here {
    /// What was kept, or nothing if there is nothing readable.
    pub fn load(folder: &Path) -> Self {
        let Ok(bytes) = std::fs::read(folder.join(FILE)) else { return Self::default() };
        match serde_json::from_slice(&bytes) {
            Ok(kept) => Self(kept),
            Err(error) => {
                log::warn!("The settings kept on this device can't be read: {error}");
                Self::default()
            }
        }
    }

    pub fn get(&self, module: &str, key: &str) -> Option<&Value> {
        self.0.get(module)?.get(key)
    }

    /// Sets a value, and keeps all of them.
    pub fn set(&mut self, folder: Option<&Path>, module: &str, key: &str, value: Value) {
        self.0.entry(module.to_owned()).or_default().insert(key.to_owned(), value);
        // With nowhere to keep it, it lasts until the app closes.
        if let Some(Err(error)) = folder.map(|folder| self.write(folder)) {
            log::warn!("A setting wasn't kept on this device: {error}");
        }
    }

    fn write(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        // Written whole beside it, then moved over, so a stop half way leaves the old one.
        let part = folder.join(format!("{FILE}.part"));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&part)?;
        file.write_all(&serde_json::to_vec(&self.0)?)?;
        file.sync_all()?;
        std::fs::rename(part, folder.join(FILE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_kept_for_the_owner_only_and_come_back() {
        let folder = std::env::temp_dir().join(format!("witty-here-test-{}", std::process::id()));
        let mut here = Here::load(&folder);
        assert_eq!(here.get("guide", "tint"), None);
        here.set(Some(&folder), "guide", "tint", Value::from("#336699"));
        here.set(Some(&folder), "guide", "rows", Value::from(6));
        let again = Here::load(&folder);
        assert_eq!(again.get("guide", "tint"), Some(&Value::from("#336699")));
        assert_eq!(again.get("guide", "rows"), Some(&Value::from(6)));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(folder.join(FILE)).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "others can read it");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
}
