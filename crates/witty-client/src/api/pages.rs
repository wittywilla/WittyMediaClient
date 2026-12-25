//! The last good copy of each page, on the disk, shown when the server doesn't answer. It is the person's own, and goes
//! when they sign out or another profile takes over.

use std::path::{Path, PathBuf};

use bytes::Bytes;

use super::{Api, Window};
use crate::keep;
use crate::router::Target;

const FOLDER: &str = "pages";
/// How many are kept. The oldest go.
const MOST: usize = 80;

/// The file of a page, in the folder of its server and named by who sees it, what it is about, and for which kind of window.
fn file(folder: &Path, server: &str, account: &str, target: &Target, window: Window) -> PathBuf {
    let Target { page, params, query } = target;
    let named = format!("{account}\n{page}\n{params:?} {query:?}\n{:?} {}", window.form, window.views);
    // The same way a server's folder gets its name.
    let name = keep::server_folder(Path::new(""), &named);
    keep::server_folder(folder, server).join(FOLDER).join(name.file_name().unwrap_or_default()).with_extension("json")
}

/// Removes every page kept, of every server.
pub fn forget(folder: &Path) {
    let Ok(servers) = std::fs::read_dir(folder.join("servers")) else { return };
    for server in servers.flatten() {
        if let Err(error) = std::fs::remove_dir_all(server.path().join(FOLDER))
            && error.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("The pages kept weren't deleted: {error}");
        }
    }
}

fn save(file: &Path, page: &[u8]) {
    let Some(folder) = file.parent() else { return };
    // The same page again costs nothing.
    if std::fs::read(file).is_ok_and(|kept| kept == page) {
        return;
    }
    // Whole, or not at all: a page cut short would be shown as broken.
    let half = file.with_extension("new");
    let done = std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&half, page))
        .and_then(|()| std::fs::rename(&half, file));
    if let Err(error) = done {
        log::info!("A page wasn't kept: {error}");
        return;
    }
    let Ok(all) = std::fs::read_dir(folder) else { return };
    let mut all: Vec<_> =
        all.flatten().filter_map(|one| Some((one.metadata().ok()?.modified().ok()?, one.path()))).collect();
    if all.len() > MOST {
        all.sort();
        for (_, old) in &all[..all.len() - MOST] {
            let _ = std::fs::remove_file(old);
        }
    }
}

impl Api {
    /// A page, and whether it is the copy kept here because the server didn't answer. A server that answers no is taken at
    /// its word: what someone may no longer see isn't shown from here either.
    pub fn screen_or_kept(
        &self,
        folder: Option<&Path>,
        target: &Target,
        window: Window,
    ) -> Result<(Bytes, bool), String> {
        let file =
            folder.zip(self.account()).map(|(folder, account)| file(folder, self.server(), account, target, window));
        match self.try_screen(target, window) {
            Ok(page) => {
                if let Some(file) = &file {
                    save(file, &page);
                }
                Ok((page, false))
            }
            Err(failed) if failed.status == 0 => match file.and_then(|file| std::fs::read(file).ok()) {
                Some(page) => Ok((page.into(), true)),
                None => Err(failed.words),
            },
            Err(failed) => {
                if matches!(failed.status, 401 | 403 | 404)
                    && let Some(file) = &file
                {
                    let _ = std::fs::remove_file(file);
                }
                Err(failed.words)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_goes_when_someone_signs_out() {
        let folder = std::env::temp_dir().join(format!("witty-pages-out-{}", std::process::id()));
        let page = keep::server_folder(&folder, "http://one.test").join(FOLDER).join("a.json");
        save(&page, b"{}");
        assert_eq!(std::fs::read(&page).unwrap(), b"{}");
        forget(&folder);
        assert!(!page.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn no_more_pages_than_the_most_are_kept() {
        let folder = std::env::temp_dir().join(format!("witty-pages-most-{}", std::process::id()));
        for at in 0..MOST + 5 {
            save(&folder.join(format!("{at}.json")), b"{}");
        }
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), MOST);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
