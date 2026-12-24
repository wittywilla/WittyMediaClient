//! What there is to tell, asked for without a window: a device's part calls this from its background task.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use witty_client_api::Secret;

use super::system::{self, Action, Button, Notice};
use super::{Note, Shows, over, outbox};
use crate::api::Api;
use crate::app::{Outcome, verify};
use crate::connect::trust::Trusted;
use crate::here::Here;
use crate::keep;
use crate::servers::Book;

/// How long all of it may take. A server that hasn't answered by then is asked next time.
const LIMIT: Duration = Duration::from_secs(20);

/// The unread notices of every saved server this device is signed in to, when it was asked to show them. A server is
/// sent nothing until it has proved to be the one that was trusted; one that changed, moved or is new is left for the
/// app. What a profile may not see, the server leaves out.
pub fn fetch(app_data_dir: &Path) -> Vec<Notice> {
    ask(app_data_dir).into_iter().flat_map(|found| found.notices.into_iter().map(|(_, notice)| notice)).collect()
}

/// Asks, then shows what is new, takes away what is gone and counts. It blocks, and needs no window.
pub fn check(folder: &Path) {
    let found = ask(folder);
    if found.is_empty() {
        return;
    }
    let mut unread = 0;
    for one in found {
        unread += one.unread;
        let shown = outbox::shown(folder, &one.server, &one.profile);
        for old in &shown {
            if !one.notices.iter().any(|(_, notice)| notice.id == old.id) {
                system::withdraw(old.id);
                outbox::gone(folder, &one.server, &one.profile, old.id);
            }
        }
        for (whose, notice) in one.notices {
            if !shown.iter().any(|old| old.id == whose.id && old.said == whose.said) {
                outbox::posted(folder, whose);
                system::post(&notice);
            }
        }
    }
    system::badge(unread);
}

/// What one server said.
struct Found {
    server: String,
    profile: String,
    unread: i64,
    notices: Vec<(outbox::Whose, Notice)>,
}

fn ask(folder: &Path) -> Vec<Found> {
    outbox::set_folder(folder);
    if !Shows::load(&Here::load(folder)).server {
        return Vec::new();
    }
    let (tell, heard) = mpsc::channel();
    let mut asked = 0;
    for saved in Book::load(folder).list() {
        let Some(kept) = keep::load(folder, &saved.url) else { continue };
        let (folder, id, tell) = (folder.to_owned(), saved.id.clone(), tell.clone());
        let started = std::thread::Builder::new().name("witty-notes".into()).spawn(move || {
            let _ = tell.send(one(&folder, &id, kept));
        });
        asked += usize::from(started.is_ok());
    }
    let (until, mut out) = (Instant::now() + LIMIT, Vec::new());
    for _ in 0..asked {
        let Ok(found) = heard.recv_timeout(until.saturating_duration_since(Instant::now())) else { break };
        out.extend(found);
    }
    out
}

/// What is kept of one that was shown.
pub fn whose(note: &Note, server: &str, profile: &str) -> outbox::Whose {
    let mut said = DefaultHasher::new();
    (&note.title, &note.body, note.count).hash(&mut said);
    outbox::Whose {
        id: note.id,
        server: server.to_owned(),
        profile: profile.to_owned(),
        said: said.finish(),
        did: outbox::Did::default(),
    }
}

fn one(folder: &Path, server_id: &str, kept: keep::Kept) -> Option<Found> {
    let (api, outcome) = verify(kept.server.clone(), &Trusted::load(folder));
    if !matches!(outcome, Outcome::Fine(None)) || api.server() != kept.server {
        return None;
    }
    let mut api = Api::resume(kept.server.clone(), kept.name, Secret::new(kept.token));
    api.me().ok()?;
    let profile = api.account().unwrap_or_default().to_owned();
    api.note_waiting(folder);
    // All the unread ones: what the app saw last isn't moved on from here.
    let changes = api.note_changes(None).ok()??;
    let notices = changes
        .notifications
        .into_iter()
        .filter(|note| !note.read && note.show != "list" && !over(note.expires_at.as_deref()))
        .map(|note| (whose(&note, &kept.server, &profile), notice(&note, server_id, &profile)))
        .collect();
    Some(Found { server: kept.server, profile, unread: changes.unread, notices })
}

/// One of the server's as every device shows it.
pub fn notice(note: &Note, server: &str, profile: &str) -> Notice {
    Notice {
        id: note.id,
        category: note.kind.clone(),
        title: note.title.clone(),
        body: note.body.clone().unwrap_or_default(),
        route: Some(note.page().unwrap_or("/notifications").to_owned()),
        actions: buttons(note),
        urgent: note.urgent,
        sound: note.show.is_empty() || note.show == "alert",
        lock_title: note.lock_title.clone(),
        count: note.count,
        expires: note.expires_at.clone(),
        server: server.to_owned(),
        profile: profile.to_owned(),
        ..Notice::default()
    }
}

/// The server's actions, or what a server without them lets be worked out.
pub fn buttons(note: &Note) -> Vec<Button> {
    let button = |action, label: &str, item| Button { action, label: label.to_owned(), item };
    if note.actions.is_empty() {
        let main = match super::cards::actions(&note.kind, note.page()) {
            Some(Action::Play) => {
                let item = note.page().and_then(|page| page.strip_prefix("/item/")).map(str::to_owned);
                button(Action::Play, "Play", item)
            }
            Some(Action::Accept) => button(Action::Accept, "Accept", None),
            _ => button(Action::Open, "Open", None),
        };
        return vec![main, button(Action::Later, "Later", None)];
    }
    let known = note.actions.iter().filter_map(|offer| {
        let (action, words) = match offer.action.as_str() {
            "open" => (Action::Open, "Open"),
            "accept" => (Action::Accept, "Accept"),
            "play" => (Action::Play, "Play"),
            "later" => (Action::Later, "Later"),
            "dismiss" => (Action::Dismiss, "Dismiss"),
            _ => return None,
        };
        let words = if offer.label.is_empty() { words } else { &offer.label };
        Some(button(action, words, offer.item.clone()))
    });
    known.take(3).collect()
}
