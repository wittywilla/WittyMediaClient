//! What is kept for a server, when the server moves and when it is let go of: a server that proves the identity of one that
//! is remembered at another address is that server, and a server that is taken off this device is told so.

use super::*;

impl Client {
    /// The server at `to` proved it is the one with this id. When that one is remembered at another address, its entry,
    /// its sign-in and its downloads go along to this one. Whether a sign-in did.
    pub(super) fn server_moved(&mut self, id: &str, to: &str) -> bool {
        let Some(from) = self.book.elsewhere(id, to).map(|saved| saved.url.clone()) else { return false };
        log::info!("The server at {from} is at {to} now");
        self.move_kept(&from, to)
    }

    /// Everything kept for the server at `from` is for `to` from now on.
    pub(in crate::app) fn move_kept(&mut self, from: &str, to: &str) -> bool {
        // What another server left at that address isn't for the one that is there now.
        if from != to
            && self.known_as(from) != self.known_as(to)
            && let Some(folder) = &self.folder
        {
            keep::forget_server(folder, to);
        }
        self.book.moved(from, to);
        self.downloads.move_server(from, to);
        self.connect.lost.remove(from);
        self.connect.logos.remove(to);
        if let Some(last) = self.last.as_mut().filter(|last| last.server == from) {
            to.clone_into(&mut last.server);
        }
        let Some(folder) = &self.folder else { return false };
        self.book.save(folder);
        keep::move_server(folder, from, to)
    }

    /// Tells a server that a sign-in this device had is over, so that nobody can use it and the device goes from the
    /// server's own list. Only a server that proves it is the one the sign-in is for is given it. One that can't be
    /// reached isn't told: the sign-in is gone from here either way.
    pub(in crate::app) fn tell_forgotten(&self, kept: Kept, known: String) {
        let trusted = self.connect.trusted.clone();
        self.work.start(move || {
            let (api, outcome) = verify(kept.server.clone(), &known, &trusted);
            if !matches!(outcome, Outcome::Fine) || !keep::may_carry(&kept.server, api.server()) {
                log::info!("{} wasn't told that this device forgot it", kept.server);
                return Done::Saved;
            }
            let api = Api::resume(api.server().to_owned(), kept.name, Secret::new(kept.token));
            match api.sign_out() {
                Ok(Left::Done) => log::info!("{} ended this device's sign-in", kept.server),
                Ok(Left::PinNeeded) => log::info!("{} keeps this profile on its device", kept.server),
                Err(error) => log::info!("{} didn't end this device's sign-in: {error}", kept.server),
            }
            Done::Saved
        });
    }
}
