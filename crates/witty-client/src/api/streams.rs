//! What a module plays in the app's own player: opening it, its addresses, what is on, what comes next and how far it got.

use witty_client_api::types::{ModulePlay, ModulePlayProgress};

use super::*;

impl Api {
    /// Asks the module for something of its own. What comes back is a play action.
    pub fn module_play(&self, body: &ModulePlay) -> Result<Bytes, String> {
        self.call(async |client| client.open_module_play(body).await)
    }

    /// An empty POST to a playing's own address: fresh addresses, what comes next, what came before.
    pub fn play_ask(&self, path: &str) -> Result<Bytes, String> {
        self.exchange(ureq::http::Request::post(self.url(path)), Bytes::new())
    }

    pub fn play_path(&self, session: &str, what: PlayAsk) -> Result<String, String> {
        self.call(async |client| match what {
            PlayAsk::Next => client.next_module_play_path(session),
            PlayAsk::Previous => client.previous_module_play_path(session),
        })
    }

    pub fn play_report(&self, session: &str, body: &ModulePlayProgress) -> Result<(), String> {
        self.call(async |client| client.save_module_play_progress(session, body).await)
    }
}

/// Which way a playing goes on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlayAsk {
    Next,
    Previous,
}
