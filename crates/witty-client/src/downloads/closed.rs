//! Downloads with no window: Android's scheduled job (`FetchJob.java`) calls this in a process of its own, only while
//! the app's isn't there, so that nothing else writes the list. The system chooses the moment, and waits for Wi-Fi when
//! that was asked for.

use std::path::Path;

use witty_client_api::Secret;
use witty_shell::Waker;

use super::{Downloads, Who, store};
use crate::api::Api;
use crate::app::{Outcome, verify};
use crate::connect::trust::Trusted;
use crate::keep;
use crate::servers::Book;

/// Carries on with what every saved server this device is signed in to is owed. It blocks until nothing is left that
/// can be done now.
pub fn run(folder: &Path) {
    // The system already holds the job until the connection is one that may be used.
    let downloads = Downloads::with_connection(Some(folder.to_owned()), &Waker::new(|| {}), || false);
    downloads.without_window();
    for saved in Book::load(folder).list() {
        if !concerns(folder, &saved.url) {
            continue;
        }
        let Some(kept) = keep::load(folder, &saved.url) else { continue };
        // As for notices: a server is sent nothing until it has proved to be the one that was trusted.
        let (api, outcome) = verify(kept.server.clone(), &saved.id, &Trusted::load(folder));
        if !matches!(outcome, Outcome::Fine) || api.server() != kept.server {
            continue;
        }
        let mut api = Api::resume(kept.server.clone(), kept.name.clone(), Secret::new(kept.token));
        if api.me().is_err() {
            continue;
        }
        downloads.set_account(Some(Who { server: kept.server, name: kept.name }), Some(api.clone()));
        downloads.refresh(&api);
        downloads.wait_idle();
        downloads.set_account(None, None);
    }
}

/// Whether anything kept, or any show being kept up with, is this server's.
fn concerns(folder: &Path, server: &str) -> bool {
    let index = store::load(folder);
    index.items.iter().any(|item| item.server == server) || index.series.iter().any(|series| series.server == server)
}
