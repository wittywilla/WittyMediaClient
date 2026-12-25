//! Titles kept on this device, to watch or hear with no server: the queue, the transfers and what is kept.
//!
//! See "Downloads and offline" in docs/RUST-REBUILD.md. In short:
//!
//! - **Files** are in `downloads/` inside the app's own data folder, named by this app (never by the server), beside an
//!   `index.json` that says what each is. Nothing is put in the person's own folders.
//! - **One transfer at a time**, on a thread that only exists while there is something to fetch: an idle app has no
//!   thread and no timer for downloads. A transfer holds one 64 KiB buffer, writes into `<file>.part` and goes on from
//!   where that ends with a `Range` request, so pausing, a cut connection and closing the app all cost nothing.
//! - **The window** is woken at most four times a second, and only while the Downloads screen is showing.
//! - **Licences:** the server may give a copy an end (`expiresAt`) and may take it back (`revoked`). Both are kept per copy
//!   and checked whenever the app is signed in again.

#[cfg(any(target_os = "ios", target_os = "visionos", all(test, target_os = "macos")))]
mod background;
mod remote;
pub mod screen;
mod store;
pub use store::delete_elsewhere;
mod transfer;
pub(crate) use remote::epoch_secs;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use witty_client_api::types::PlaybackFilter;
use witty_shell::Waker;

use crate::api::Api;
use crate::video::filters::Rules;
use remote::Prepared;
pub use remote::{Choice, Offer};
use store::{Download, Index, Preparing, State};
pub use store::{free_space, size_words};

/// How much must be left on the device after a download, so that it is never filled to the brim.
const MARGIN: u64 = 16 * 1024 * 1024;
/// The most a screen draws.
pub const MOST: usize = 64;
/// How often a progress is allowed to wake the window.
const WAKE_EVERY: Duration = Duration::from_millis(250);
/// The same while the Downloads screen is not showing: only a system's notice of the transfer wants to know.
const NOTICE_EVERY: Duration = Duration::from_secs(2);
/// How long to wait before asking again after a cut, each time.
#[cfg(not(test))]
const BACKOFF: [u64; 3] = [2, 5, 10];
#[cfg(test)]
const BACKOFF: [u64; 3] = [0, 0, 0];

/// Whose downloads these are.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Who {
    pub server: String,
    pub name: String,
}

/// What is known about a title when it is asked for.
#[derive(Clone, Debug)]
pub struct Spec {
    pub item: String,
    pub title: String,
    pub kind: String,
    pub audio_only: bool,
    pub runtime_ms: Option<i64>,
    pub quality: String,
    pub label: String,
    pub bytes: Option<u64>,
    pub position_ms: i64,
}

struct Inner {
    index: Index,
    who: Option<Who>,
    api: Option<Api>,
    /// Whether the thread that fetches is there.
    worker: bool,
    running: Option<(String, Arc<AtomicU8>)>,
    last_wake: Instant,
}

struct Shared {
    inner: Mutex<Inner>,
    waker: Waker,
    /// The Downloads screen is showing, so progress is worth a redraw.
    watching: AtomicBool,
    /// Something changed that the screen may show.
    changed: AtomicBool,
    data: Option<PathBuf>,
}

/// The downloads of this device. Cheap to copy: every copy is the same.
#[derive(Clone)]
pub struct Downloads {
    shared: Arc<Shared>,
}

/// What a screen shows of a download.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub line: String,
    /// 0 to 1, while there is a transfer to show.
    pub progress: Option<f64>,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Play,
    Pause,
    Resume,
    /// Stops fetching and lets go of what came.
    Cancel,
    Delete,
    /// A copy goes where other apps see it: saved on a computer, shared on a phone.
    Save,
}

impl Button {
    pub const fn words(self) -> &'static str {
        match self {
            Self::Play => "Play",
            Self::Pause => "Pause",
            Self::Resume => "Resume",
            Self::Cancel => "Cancel",
            Self::Delete => "Delete",
            Self::Save => "Save a copy",
        }
    }
}

/// All of it, for a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub rows: Vec<Row>,
    /// Bytes of this account's downloads that are on the device.
    pub used: u64,
    pub free: Option<u64>,
    /// Whether this account may keep downloads. The rows are empty when it may not.
    pub allowed: bool,
    /// Whether something is being fetched or waits for its turn.
    pub busy: bool,
}

/// A copy that can be played.
#[derive(Clone, Debug)]
pub struct Local {
    pub item: String,
    pub title: String,
    pub url: String,
    pub position_ms: i64,
    pub runtime_ms: Option<i64>,
    pub audio_only: bool,
    /// The parts the title marks, once the server was asked.
    pub marks: Option<Vec<PlaybackFilter>>,
}

/// Seconds since 1970.
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

fn lock(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Downloads {
    /// `data` is the app's own data folder; without one nothing can be kept.
    pub fn new(data: Option<PathBuf>, waker: &Waker) -> Self {
        let index = data.as_deref().map(store::load).unwrap_or_default();
        let inner = Inner { index, who: None, api: None, worker: false, running: None, last_wake: Instant::now() };
        let shared = Shared {
            inner: Mutex::new(inner),
            waker: waker.clone(),
            watching: AtomicBool::new(false),
            changed: AtomicBool::new(false),
            data,
        };
        Self { shared: Arc::new(shared) }
    }

    /// Whose downloads are shown, and the server they can be fetched from, if it is there. With no server, what is
    /// fetching stops where it is and goes on when there is one.
    pub fn set_account(&self, who: Option<Who>, api: Option<Api>) {
        let mut inner = lock(&self.shared.inner);
        let same = inner.who == who && inner.api.is_some() == api.is_some();
        if !same && let Some((_, control)) = &inner.running {
            control.store(transfer::STOP, Ordering::Relaxed);
        }
        inner.who = who;
        inner.api = api;
        self.start_worker(&mut inner);
        self.shared.changed.store(true, Ordering::Relaxed);
    }

    /// Whether the Downloads screen is on, so progress is worth drawing.
    pub fn watching(&self, on: bool) {
        self.shared.watching.store(on, Ordering::Relaxed);
    }

    /// What is being fetched now, for a system's notice: its title (empty between two) and how far it is in
    /// hundredths, where its size is known. `None` when nothing is fetched: the thread that does it only exists then.
    pub fn current(&self) -> Option<(String, Option<u8>)> {
        let inner = lock(&self.shared.inner);
        if !inner.worker {
            return None;
        }
        let item = inner.running.as_ref().and_then(|(id, _)| inner.index.items.iter().find(|item| item.id == *id));
        Some(item.map_or_else(Default::default, |item| {
            let far = item.total.filter(|total| *total > 0).map(|total| (item.done.min(total) * 100 / total) as u8);
            (item.title.clone(), far)
        }))
    }

    /// Whether anything changed since the last time this was asked.
    pub fn take_changed(&self) -> bool {
        self.shared.changed.swap(false, Ordering::Relaxed)
    }

    /// Whether this account may keep downloads, as the server last said.
    pub fn allowed(&self) -> bool {
        let inner = lock(&self.shared.inner);
        allowed_of(&inner)
    }

    /// Everything for the Downloads screen.
    pub fn snapshot(&self) -> Snapshot {
        let inner = lock(&self.shared.inner);
        let free = self.shared.data.as_deref().and_then(|data| free_space(&store::folder(data)));
        let (Some(who), true) = (&inner.who, allowed_of(&inner)) else {
            return Snapshot { rows: Vec::new(), used: 0, free, allowed: allowed_of(&inner), busy: false };
        };
        let at = now();
        let online = inner.api.is_some();
        let mut mine: Vec<&Download> = inner.index.items.iter().filter(|item| self::mine(item, who)).collect();
        // What is still coming first, then what is here, the newest first in each.
        mine.sort_by_key(|item| (item.state == State::Done, std::cmp::Reverse(item.added_at)));
        let used = mine.iter().map(|item| item.done).sum();
        let busy = mine.iter().any(|item| matches!(item.state, State::Queued | State::Preparing | State::Downloading));
        let rows = mine.into_iter().take(MOST).map(|item| row(item, at, online)).collect();
        Snapshot { rows, used, free, allowed: true, busy }
    }

    /// Asks for a title to be kept. It goes to the end of the queue.
    pub fn add(&self, spec: Spec) -> Result<(), String> {
        let Some(data) = self.shared.data.clone() else {
            return Err("This device has nowhere to keep downloads.".into());
        };
        let mut inner = lock(&self.shared.inner);
        let Some(who) = inner.who.clone() else { return Err("Sign in to keep a title on this device.".into()) };
        if !allowed_of(&inner) {
            return Err("Downloads are turned off for this profile.".into());
        }
        let id = store::id_of(&who.server, &who.name, &spec.item);
        if let Some(have) = inner.index.items.iter_mut().find(|item| item.id == id) {
            // Asking again for what is there goes on with it, and a different size starts over.
            if have.quality == spec.quality && have.state != State::Done {
                if matches!(have.state, State::Paused | State::Failed(_)) {
                    have.state = State::Queued;
                }
                self.persist(&inner);
                self.start_worker(&mut inner);
                return Ok(());
            }
            if have.quality == spec.quality {
                return Err("It is on this device already.".into());
            }
            if inner.running.as_ref().is_some_and(|(running, _)| *running == id) {
                return Err("It is being kept at another size now. Cancel that first.".into());
            }
            self.forget_files(&inner, &id);
            inner.index.items.retain(|item| item.id != id);
        }
        if let Some(bytes) = spec.bytes
            && let Some(free) = free_space(&store::folder(&data))
            && free < bytes.saturating_add(MARGIN)
        {
            return Err(format!(
                "There isn't room for it: it needs {} and {} is free.",
                size_words(bytes),
                size_words(free)
            ));
        }
        let download = Download {
            id,
            server: who.server,
            account: who.name,
            item: spec.item,
            title: spec.title,
            kind: spec.kind,
            audio_only: spec.audio_only,
            quality: spec.quality,
            label: spec.label,
            file: String::new(),
            total: spec.bytes,
            done: 0,
            state: State::Queued,
            runtime_ms: spec.runtime_ms,
            added_at: now(),
            expires_at: None,
            preparing: None,
            marks: None,
            position_ms: spec.position_ms.max(0),
            unsynced: false,
        };
        inner.index.items.push(download);
        self.persist(&inner);
        self.start_worker(&mut inner);
        self.shared.changed.store(true, Ordering::Relaxed);
        Ok(())
    }

    pub fn pause(&self, id: &str) {
        let mut inner = lock(&self.shared.inner);
        if let Some((running, control)) = &inner.running
            && running == id
        {
            control.store(transfer::PAUSE, Ordering::Relaxed);
        }
        if let Some(item) = inner.index.items.iter_mut().find(|item| item.id == id)
            && matches!(item.state, State::Queued | State::Preparing | State::Downloading)
        {
            item.state = State::Paused;
        }
        self.persist(&inner);
        self.shared.changed.store(true, Ordering::Relaxed);
    }

    pub fn resume(&self, id: &str) {
        let mut inner = lock(&self.shared.inner);
        if let Some(item) = inner.index.items.iter_mut().find(|item| item.id == id)
            && matches!(item.state, State::Paused | State::Failed(_))
        {
            item.state = State::Queued;
            item.preparing = None;
        }
        self.persist(&inner);
        self.start_worker(&mut inner);
        self.shared.changed.store(true, Ordering::Relaxed);
    }

    /// Cancels what is coming, or deletes what is kept: the file and the line about it go.
    pub fn remove(&self, id: &str) {
        let mut inner = lock(&self.shared.inner);
        self.remove_in(&mut inner, id);
        self.shared.changed.store(true, Ordering::Relaxed);
    }

    fn remove_in(&self, inner: &mut Inner, id: &str) {
        // The transfer in hand tidies up after itself when it sees this.
        if let Some((running, control)) = &inner.running
            && running == id
        {
            control.store(transfer::CANCEL, Ordering::Relaxed);
            return;
        }
        self.forget_files(inner, id);
        inner.index.items.retain(|item| item.id != id);
        self.persist(inner);
    }

    /// Lets go of everything kept for a server, as forgetting it does.
    pub fn forget_server(&self, server: &str) {
        let mut inner = lock(&self.shared.inner);
        let ids: Vec<String> =
            inner.index.items.iter().filter(|item| item.server == server).map(|item| item.id.clone()).collect();
        for id in ids {
            self.remove_in(&mut inner, &id);
        }
        inner.index.allowed.retain(|key, _| !key.starts_with(&format!("{server}\n")));
        self.persist(&inner);
        self.shared.changed.store(true, Ordering::Relaxed);
    }

    /// The server at `from` is at `to` now, and so is what is kept from it.
    pub fn move_server(&self, from: &str, to: &str) {
        let mut inner = lock(&self.shared.inner);
        let running = inner.running.as_ref().map(|(id, _)| id.clone());
        let names = store::move_server(&mut inner.index, from, to, running.as_deref());
        if let Some(data) = &self.shared.data {
            let folder = store::folder(data);
            for (old, new) in names.iter().flat_map(|(old, new)| {
                [(old.clone(), new.clone()), (format!("{old}.part"), format!("{new}.part"))]
            }) {
                if let Err(error) = std::fs::rename(folder.join(&old), folder.join(&new))
                    && error.kind() != std::io::ErrorKind::NotFound
                {
                    log::warn!("{old} wasn't renamed: {error}");
                }
            }
        }
        self.persist(&inner);
        self.shared.changed.store(true, Ordering::Relaxed);
    }

    /// What a copy can be played from, or why it can't be.
    pub fn local(&self, id: &str) -> Result<Local, String> {
        let inner = lock(&self.shared.inner);
        let who = inner.who.as_ref().ok_or("Sign in to play what is kept on this device.")?;
        if !allowed_of(&inner) {
            return Err("Downloads are turned off for this profile.".into());
        }
        let item =
            inner.index.items.iter().find(|item| item.id == id && mine(item, who)).ok_or("It isn't here any more.")?;
        if item.expired(now()) {
            return Err("This copy has run out. Delete it, and keep it again while the server is there.".into());
        }
        if item.state != State::Done {
            return Err("It hasn't all come yet.".into());
        }
        let data = self.shared.data.as_deref().ok_or("This device has nowhere to keep downloads.")?;
        let path = store::folder(data).join(&item.file);
        if !path.is_file() {
            return Err("The file has gone from this device.".into());
        }
        // A file address wants a whole path.
        let path = std::path::absolute(&path).unwrap_or(path);
        let url = url::Url::from_file_path(&path).map_err(|()| "The file's place can't be told to the player.")?;
        // Past nearly the end, it begins again.
        let ended = item.runtime_ms.is_some_and(|all| item.position_ms > all / 100 * 92);
        Ok(Local {
            item: item.item.clone(),
            title: item.title.clone(),
            url: url.into(),
            position_ms: if ended { 0 } else { item.position_ms },
            runtime_ms: item.runtime_ms,
            audio_only: item.audio_only,
            marks: item.marks.clone(),
        })
    }

    /// The account's content filters, as the server last said.
    pub fn filters(&self) -> Rules {
        let inner = lock(&self.shared.inner);
        let key = inner.who.as_ref().map(|who| store::account_key(&who.server, &who.name));
        key.and_then(|key| inner.index.filters.get(&key).copied()).unwrap_or_default()
    }

    /// Keeps the filters this sign-in just read, for when the server isn't there.
    pub fn keep_filters(&self, api: &Api) {
        let rules = api.filters();
        let mut inner = lock(&self.shared.inner);
        let Some(who) = inner.who.as_ref().filter(|who| api.server() == who.server && api.name() == Some(&who.name))
        else {
            return;
        };
        let key = store::account_key(&who.server, &who.name);
        if rules != Rules::Unread && inner.index.filters.get(&key) != Some(&rules) {
            inner.index.filters.insert(key, rules);
            self.persist(&inner);
        }
    }

    /// Asks what the title of a copy marks, and keeps it. `now`: it is about to be played. Otherwise it is only asked
    /// where a filter needs it and asking, which starts the title, uses up no episode of the day's. Slow, so it's for a
    /// thread that waits.
    pub fn learn(&self, api: &Api, id: &str, now: bool) {
        let find = |inner: &Inner| {
            let found = inner.index.items.iter().find(|item| item.id == id && !item.audio_only && item.marks.is_none());
            found.map(|item| item.item.clone())
        };
        let Some(item) = find(&lock(&self.shared.inner)) else { return };
        if !now {
            let read = api.preferences().is_ok();
            if read && !api.filters().hides() || api.counts_episodes() {
                return;
            }
        }
        match api.marks(&item) {
            Ok(marks) => {
                let mut inner = lock(&self.shared.inner);
                if let Some(item) = inner.index.items.iter_mut().find(|item| item.id == id) {
                    item.marks = Some(marks);
                }
                self.persist(&inner);
            }
            Err(problem) => log::warn!("What {item} marks isn't known: {problem}"),
        }
    }

    /// Where a copy was left, in seconds. The server hasn't been told.
    pub fn played(&self, id: &str, seconds: f64) {
        let mut inner = lock(&self.shared.inner);
        if let Some(item) = inner.index.items.iter_mut().find(|item| item.id == id) {
            item.position_ms = (seconds * 1000.0) as i64;
            item.unsynced = true;
        }
        self.persist(&inner);
    }

    /// The server has been told where a copy was left.
    pub fn synced(&self, id: &str, seconds: f64) {
        let mut inner = lock(&self.shared.inner);
        if let Some(item) = inner.index.items.iter_mut().find(|item| item.id == id)
            && item.position_ms == (seconds * 1000.0) as i64
        {
            item.unsynced = false;
        }
        self.persist(&inner);
    }

    /// Everything that is owed to a server that is there: what this account may do, the licences, and where this device
    /// got to while it was away. For a thread that waits.
    pub fn refresh(&self, api: &Api) {
        let Some(who) = lock(&self.shared.inner).who.clone() else { return };
        self.offline_changed();
        if api.preferences().is_ok() {
            self.keep_filters(api);
        }
        let key = store::account_key(&who.server, &who.name);
        match api.downloads_allowed() {
            Ok(allowed) => {
                let mut inner = lock(&self.shared.inner);
                inner.index.allowed.insert(key, allowed);
                self.persist(&inner);
                self.shared.changed.store(true, Ordering::Relaxed);
            }
            Err(error) => log::info!("Whether downloads are allowed wasn't asked: {error}"),
        }
        let (kept, owed): (Vec<String>, Vec<(String, String, i64)>) = {
            let inner = lock(&self.shared.inner);
            let mine = inner.index.items.iter().filter(|item| mine(item, &who));
            let kept = mine.clone().filter(|item| item.state == State::Done).map(|item| item.item.clone()).collect();
            let owed = mine
                .filter(|item| item.unsynced)
                .map(|item| (item.id.clone(), item.item.clone(), item.position_ms))
                .collect();
            (kept, owed)
        };
        if !kept.is_empty() {
            match api.renew(&kept) {
                Ok(renewal) => self.renewed(&who, renewal),
                Err(error) => log::info!("The licenses weren't asked about: {error}"),
            }
        }
        for (id, item, position_ms) in owed {
            match api.progress(&item, position_ms as f64 / 1000.0, None) {
                Ok(()) => self.synced(&id, position_ms as f64 / 1000.0),
                Err(error) => log::info!("Where {item} was left wasn't sent: {error}"),
            }
        }
    }

    /// The server says copies were made or changed (the `offline` event), or a sign-in begins: whatever waited for the
    /// server to make it is asked for again. This is the only asking; nothing polls.
    pub fn offline_changed(&self) {
        let mut inner = lock(&self.shared.inner);
        let Some(who) = inner.who.clone() else { return };
        let mut any = false;
        for item in inner.index.items.iter_mut().filter(|item| mine(item, &who) && item.state == State::Preparing) {
            item.state = State::Queued;
            any = true;
        }
        if any {
            self.persist(&inner);
            self.start_worker(&mut inner);
            self.shared.changed.store(true, Ordering::Relaxed);
        }
    }

    fn renewed(&self, who: &Who, renewal: remote::Renewal) {
        let mut inner = lock(&self.shared.inner);
        let ids: Vec<String> =
            inner.index.items.iter().filter(|item| mine(item, who)).map(|item| item.id.clone()).collect();
        for id in ids {
            let Some(item) = inner.index.items.iter_mut().find(|item| item.id == id) else { continue };
            let Some(said) = renewal.items.get(&item.item) else { continue };
            if said.revoked {
                self.remove_in(&mut inner, &id);
            } else {
                item.expires_at = said.expires_at;
            }
        }
        self.persist(&inner);
        self.shared.changed.store(true, Ordering::Relaxed);
    }

    // The thread that fetches.

    /// Starts the thread, if there is something for it to do and a server to ask.
    fn start_worker(&self, inner: &mut Inner) {
        let (Some(who), true) = (&inner.who, inner.api.is_some() && !inner.worker) else { return };
        if !inner.index.items.iter().any(|item| item.state == State::Queued && mine(item, who)) {
            return;
        }
        inner.worker = true;
        let me = self.clone();
        if let Err(error) = std::thread::Builder::new().name("downloads".into()).spawn(move || me.fetch_all()) {
            log::warn!("Downloads can't start: {error}");
            inner.worker = false;
        }
    }

    fn fetch_all(&self) {
        loop {
            let (download, api, control) = {
                let mut inner = lock(&self.shared.inner);
                let (Some(who), Some(api)) = (inner.who.clone(), inner.api.clone()) else {
                    inner.worker = false;
                    return;
                };
                let Some(next) =
                    inner.index.items.iter().position(|item| item.state == State::Queued && mine(item, &who))
                else {
                    inner.worker = false;
                    return;
                };
                inner.index.items[next].state = State::Downloading;
                let control = Arc::new(AtomicU8::new(transfer::RUN));
                inner.running = Some((inner.index.items[next].id.clone(), control.clone()));
                (inner.index.items[next].clone(), api, control)
            };
            self.shared.changed.store(true, Ordering::Relaxed);
            self.shared.waker.wake();
            let ended = self.fetch(&download, &api, &control);
            let mut inner = lock(&self.shared.inner);
            inner.running = None;
            let id = download.id;
            match ended {
                Ended::Cancelled => {
                    self.forget_files(&inner, &id);
                    inner.index.items.retain(|item| item.id != id);
                }
                other => {
                    if let Some(item) = inner.index.items.iter_mut().find(|item| item.id == id) {
                        item.state = match other {
                            Ended::Done => State::Done,
                            Ended::Preparing(said) => {
                                item.preparing = Some(said);
                                State::Preparing
                            }
                            // Asked to go on again while it was stopping.
                            Ended::Paused if item.state == State::Queued => State::Queued,
                            Ended::Paused => State::Paused,
                            Ended::Stopped => State::Queued,
                            Ended::Failed(why) => State::Failed(why),
                            Ended::Cancelled => unreachable!("handled above"),
                        };
                    }
                }
            }
            self.persist(&inner);
            self.shared.changed.store(true, Ordering::Relaxed);
            self.shared.waker.wake();
        }
    }

    /// Fetches one title, asking again when the connection is cut.
    fn fetch(&self, download: &Download, api: &Api, control: &AtomicU8) -> Ended {
        let Some(data) = self.shared.data.clone() else { return Ended::Failed("There is nowhere to keep it.".into()) };
        let folder = match store::make(&data) {
            Ok(folder) => folder,
            Err(error) => return Ended::Failed(format!("The downloads folder can't be made: {error}")),
        };
        let agent = api.transfer_agent();
        let mut tries = 0;
        loop {
            if let Some(ended) = asked(control) {
                return ended;
            }
            let source = match api.source(&download.item, &download.quality) {
                Ok(Prepared::Ready(source)) => source,
                Ok(Prepared::Making { progress, position, .. }) => {
                    return Ended::Preparing(store::Preparing { progress, position });
                }
                Err(why) => return Ended::Failed(why),
            };
            // The file is named for what it turns out to be when it is all here: until then it is a part of `.bin`.
            let file = format!("{}.bin", download.id);
            let part = folder.join(format!("{file}.part"));
            let known = source.bytes.or(download.total);
            {
                let mut inner = lock(&self.shared.inner);
                let Some(item) = inner.index.items.iter_mut().find(|item| item.id == download.id) else {
                    return Ended::Cancelled;
                };
                item.preparing = None;
                item.file.clone_from(&file);
                item.total = known;
                if let Some(end) = source.expires_at {
                    item.expires_at = Some(end);
                }
                self.persist(&inner);
            }
            if let Some(known) = known {
                let have = std::fs::metadata(&part).map_or(0, |found| found.len());
                let needs = known.saturating_sub(have);
                if let Some(free) = free_space(&folder)
                    && free < needs.saturating_add(MARGIN)
                {
                    let words = format!(
                        "There isn't room for it: it needs {} more and {} is free.",
                        size_words(needs),
                        size_words(free)
                    );
                    return Ended::Failed(words);
                }
            }
            let auth = source.auth.as_deref();
            let mut progress = |done, total| self.progressed(&download.id, done, total);
            // On a phone the system fetches it, so that it goes on with the app put away.
            #[cfg(any(target_os = "ios", target_os = "visionos"))]
            let by_system = background::fetch(&source.url, &part, known, control, auth, &mut progress);
            #[cfg(not(any(target_os = "ios", target_os = "visionos")))]
            let by_system = None;
            let outcome = by_system.unwrap_or_else(|| {
                transfer::fetch(&agent, &source.url, &part, known, control, auth, &mut progress)
            });
            match outcome {
                transfer::Outcome::Done(kind) => {
                    // The kind of file is what the server said it is, and a player needs a name that says so too.
                    let extension = kind.as_deref().and_then(store::extension_of_type).unwrap_or("bin");
                    let named = format!("{}.{extension}", download.id);
                    let whole = folder.join(&named);
                    return match std::fs::rename(&part, &whole) {
                        Ok(()) => {
                            let size = std::fs::metadata(&whole).map_or(0, |found| found.len());
                            let mut inner = lock(&self.shared.inner);
                            if let Some(item) = inner.index.items.iter_mut().find(|item| item.id == download.id) {
                                (item.done, item.total) = (size, Some(size));
                                item.file = named;
                            }
                            drop(inner);
                            self.learn(api, &download.id, false);
                            Ended::Done
                        }
                        Err(error) => Ended::Failed(format!("The file can't be put in place: {error}")),
                    };
                }
                transfer::Outcome::Asked(code) => return code_to_ended(code),
                transfer::Outcome::Failed(why) => return Ended::Failed(why),
                transfer::Outcome::Retry(why) => {
                    log::info!("A download was cut ({why}); asking again");
                    if tries >= BACKOFF.len() {
                        return Ended::Failed(why);
                    }
                    let wait = Duration::from_secs(BACKOFF[tries]);
                    tries += 1;
                    let until = Instant::now() + wait;
                    while Instant::now() < until {
                        if let Some(ended) = asked(control) {
                            return ended;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }
            }
        }
    }

    fn progressed(&self, id: &str, done: u64, total: Option<u64>) {
        let mut inner = lock(&self.shared.inner);
        if let Some(item) = inner.index.items.iter_mut().find(|item| item.id == id) {
            item.done = done;
            if total.is_some() {
                item.total = total;
            }
        }
        self.shared.changed.store(true, Ordering::Relaxed);
        let every = if self.shared.watching.load(Ordering::Relaxed) { WAKE_EVERY } else { NOTICE_EVERY };
        if inner.last_wake.elapsed() >= every {
            inner.last_wake = Instant::now();
            self.shared.waker.wake();
        }
    }

    fn persist(&self, inner: &Inner) {
        if let Some(data) = &self.shared.data {
            store::save(data, &inner.index);
        }
    }

    /// Deletes the files of a download, kept or half there.
    fn forget_files(&self, inner: &Inner, id: &str) {
        let (Some(data), Some(item)) = (&self.shared.data, inner.index.items.iter().find(|item| item.id == id)) else {
            return;
        };
        if item.file.is_empty() {
            return;
        }
        let folder = store::folder(data);
        #[cfg(any(target_os = "ios", target_os = "visionos"))]
        for ending in background::BESIDE {
            let _ = std::fs::remove_file(folder.join(format!("{}.part{ending}", item.file)));
        }
        for name in [item.file.clone(), format!("{}.part", item.file)] {
            if let Err(error) = std::fs::remove_file(folder.join(&name))
                && error.kind() != std::io::ErrorKind::NotFound
            {
                log::warn!("{name} wasn't deleted: {error}");
            }
        }
    }
}

/// How the thread that fetches saw a download end.
enum Ended {
    Done,
    /// The server is making the copy.
    Preparing(store::Preparing),
    Paused,
    Cancelled,
    Stopped,
    Failed(String),
}

fn code_to_ended(code: u8) -> Ended {
    match code {
        transfer::PAUSE => Ended::Paused,
        transfer::CANCEL => Ended::Cancelled,
        _ => Ended::Stopped,
    }
}

fn asked(control: &AtomicU8) -> Option<Ended> {
    match control.load(Ordering::Relaxed) {
        transfer::RUN => None,
        code => Some(code_to_ended(code)),
    }
}

fn mine(item: &Download, who: &Who) -> bool {
    item.server == who.server && item.account == who.name
}

fn allowed_of(inner: &Inner) -> bool {
    inner
        .who
        .as_ref()
        .is_none_or(|who| inner.index.allowed.get(&store::account_key(&who.server, &who.name)).copied().unwrap_or(true))
}

/// Whether a kept file can be given to other apps here.
fn can_save() -> bool {
    cfg!(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd", any(target_os = "ios", target_os = "visionos")), not(vega)))
}

/// The file's name for someone else: the title, without what no system takes in a name, and the kind of file it is.
pub fn save_name(title: &str, file: &std::path::Path) -> String {
    let name: String =
        title.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let name = name.trim().trim_matches('.').chars().take(120).collect::<String>();
    let name = if name.is_empty() { "Song".to_owned() } else { name };
    match file.extension().and_then(|extension| extension.to_str()) {
        Some(extension) => format!("{name}.{extension}"),
        None => name,
    }
}

/// The words and buttons of a download.
fn row(item: &Download, at: u64, online: bool) -> Row {
    let percent = |item: &Download| item.total.filter(|total| *total > 0).map(|total| item.done as f64 / total as f64);
    let of = |item: &Download| match item.total {
        Some(total) => format!("{} of {}", size_words(item.done), size_words(total)),
        None => size_words(item.done),
    };
    let named = if item.label.is_empty() { String::new() } else { format!(" · {}", item.label) };
    let (line, progress, buttons) = match &item.state {
        State::Queued if !online => ("Waiting for the server".to_owned(), None, vec![Button::Pause, Button::Cancel]),
        State::Queued => ("Waiting for its turn".to_owned(), None, vec![Button::Pause, Button::Cancel]),
        State::Preparing => {
            let words = match item.preparing {
                Some(Preparing { position: Some(place), .. }) if place > 1 => {
                    format!("Waiting for the server to make it · {place} in line")
                }
                Some(Preparing { position: Some(_), .. }) => "Waiting for the server to make it · next".to_owned(),
                Some(Preparing { progress: Some(part), .. }) => {
                    format!("The server is making it · {:.0}%", part * 100.0)
                }
                _ => "The server is making it".to_owned(),
            };
            let progress = item.preparing.and_then(|said| said.progress);
            (words, progress, vec![Button::Pause, Button::Cancel])
        }
        State::Downloading => {
            let words = match percent(item) {
                Some(part) => format!("{:.0}% · {}", part * 100.0, of(item)),
                None => of(item),
            };
            (words, Some(percent(item).unwrap_or(0.0)), vec![Button::Pause, Button::Cancel])
        }
        State::Paused => {
            let words = match percent(item) {
                Some(part) => format!("Paused at {:.0}% · {}", part * 100.0, of(item)),
                None => format!("Paused · {}", of(item)),
            };
            (words, percent(item), vec![Button::Resume, Button::Cancel])
        }
        State::Failed(why) => (format!("Stopped: {why}"), percent(item), vec![Button::Resume, Button::Cancel]),
        State::Done if item.expired(at) => (format!("Expired{named}"), None, vec![Button::Delete]),
        State::Done => {
            let mut words = format!("{}{named}", size_words(item.done));
            if let Some(end) = item.expires_at {
                let days = end.saturating_sub(at).div_ceil(86_400);
                words.push_str(&match days {
                    0 | 1 => " · Expires today".to_owned(),
                    days => format!(" · Expires in {days} days"),
                });
            }
            if item.unsynced {
                words.push_str(" · Place not sent yet");
            }
            let buttons = if can_save() && item.audio_only {
                vec![Button::Play, Button::Save, Button::Delete]
            } else {
                vec![Button::Play, Button::Delete]
            };
            (words, None, buttons)
        }
    };
    // What is still coming says its size beside its progress.
    let line = if matches!(item.state, State::Done) { line } else { format!("{line}{named}") };
    Row { id: item.id.clone(), title: item.title.clone(), line, progress, buttons }
}

#[cfg(test)]
mod tests;
