//! Which server and profile each posted notice came from, and those that were swiped away and the server hasn't heard
//! of yet. One small file in the app's folder: ids and the server's address, nothing secret.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

const FILE: &str = "notices.json";
/// How many posted ones are remembered.
const MOST: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Whose {
    pub id: i64,
    pub server: String,
    pub profile: String,
    /// Of what was said, to tell a changed one from one that was shown.
    #[serde(default)]
    pub said: u64,
    #[serde(default)]
    pub did: Did,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Did {
    #[default]
    Dismiss,
    Read,
    Later,
}

impl Whose {
    fn same(&self, other: &Self) -> bool {
        (self.id, &self.server, &self.profile) == (other.id, &other.server, &other.profile)
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    posted: Vec<Whose>,
    #[serde(default)]
    dismissed: Vec<Whose>,
}

static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Swiped away before anyone said where the app's folder is.
static EARLY: Mutex<Vec<(i64, Did)>> = Mutex::new(Vec::new());
/// One reads and writes the file at a time.
static FILE_LOCK: Mutex<()> = Mutex::new(());

pub fn set_folder(folder: &Path) {
    *FOLDER.lock().unwrap_or_else(PoisonError::into_inner) = Some(folder.to_owned());
    for (id, what) in std::mem::take(&mut *EARLY.lock().unwrap_or_else(PoisonError::into_inner)) {
        did(id, what);
    }
}

fn folder() -> Option<PathBuf> {
    let said = FOLDER.lock().unwrap_or_else(PoisonError::into_inner).clone();
    #[cfg(not(any(target_os = "android", vega)))]
    let said = said.or_else(crate::keep::folder);
    said
}

fn change(folder: &Path, with: impl FnOnce(&mut Kept)) {
    let _one = FILE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut kept: Kept = std::fs::read(folder.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    with(&mut kept);
    let part = folder.join(format!("{FILE}.part"));
    let written = std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&part, serde_json::to_vec(&kept).unwrap_or_default()))
        .and_then(|()| std::fs::rename(&part, folder.join(FILE)));
    if let Err(error) = written {
        log::warn!("The notices weren't kept: {error}");
    }
}

pub fn posted(folder: &Path, one: Whose) {
    change(folder, |kept| {
        kept.posted.retain(|other| !other.same(&one));
        kept.posted.push(one);
        let extra = kept.posted.len().saturating_sub(MOST);
        kept.posted.drain(..extra);
    });
}

pub(super) fn did(id: i64, what: Did) {
    let Some(folder) = folder() else {
        return EARLY.lock().unwrap_or_else(PoisonError::into_inner).push((id, what));
    };
    change(&folder, |kept| {
        let done: Vec<Whose> = kept.posted.iter().filter(|one| one.id == id).cloned().collect();
        kept.posted.retain(|one| one.id != id);
        kept.dismissed.extend(done.into_iter().map(|one| Whose { did: what, ..one }));
        let extra = kept.dismissed.len().saturating_sub(MOST);
        kept.dismissed.drain(..extra);
    });
}

fn read(folder: &Path) -> Kept {
    std::fs::read(folder.join(FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// What was shown for one profile.
pub fn shown(folder: &Path, server: &str, profile: &str) -> Vec<Whose> {
    read(folder).posted.into_iter().filter(|one| one.server == server && one.profile == profile).collect()
}

/// It was taken away.
pub fn gone(folder: &Path, server: &str, profile: &str, id: i64) {
    change(folder, |kept| {
        kept.posted.retain(|one| !(one.id == id && one.server == server && one.profile == profile));
    });
}

/// What the server still has to hear of, for one profile.
pub fn waiting(folder: &Path, server: &str, profile: &str) -> Vec<(i64, Did)> {
    let kept = read(folder).dismissed.into_iter();
    kept.filter(|one| one.server == server && one.profile == profile).map(|one| (one.id, one.did)).collect()
}

/// The server heard of one.
pub fn told(folder: &Path, server: &str, profile: &str, id: i64) {
    change(folder, |kept| {
        kept.dismissed.retain(|one| !(one.id == id && one.server == server && one.profile == profile));
    });
}
