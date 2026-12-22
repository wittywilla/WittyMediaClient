//! The picture of what plays, as a file for the system's card about it, which takes no bytes.

use std::path::{Path, PathBuf};

const NAMES: [&str; 2] = ["now-playing-1.img", "now-playing-2.img"];

/// Puts the picture in the app's folder, under a name that isn't the last one's: systems keep a picture by its name.
pub fn put(folder: &Path, last: Option<&Path>, bytes: &[u8]) -> Option<PathBuf> {
    let name = NAMES.iter().find(|name| last.is_none_or(|last| !last.ends_with(name)))?;
    let path = folder.join(name);
    std::fs::write(&path, bytes).map_err(|error| log::info!("No picture for the system: {error}")).ok()?;
    Some(path)
}
