//! What a server's page asks of the server beyond being drawn: a page with its filters, a file to go with a command, a
//! file to keep, how a section is shown, and the views someone saved of a library.

use std::time::Duration;

use bytes::Bytes;
use serde_json::{Map, Value};
use ureq::http::Request;
use witty_client_api::types::{
    EpisodeLayout, EpisodeLayoutChoice, GetMenuPersonalQuery, PersonalChange, PersonalFor, ResetMenuPersonalQuery,
    SaveMenuPersonalQuery, SavedView, SavedViewChange, SavedViewInput, SettingsChange, UpdateStatus,
    UploadForCommandQuery, UploadMade, ViewFilter,
};
use witty_screens::Personal;

use super::{Api, Window};
use crate::router::Target;

/// How long sending a file may take.
const SENDING: Duration = Duration::from_secs(60 * 60);

/// A filter as a saved view keeps it, from the values of a page's address. What a view can't keep is left out.
pub fn filter_of(query: &[(String, String)]) -> ViewFilter {
    let mut kept = Map::new();
    for (name, value) in query {
        let mut with = kept.clone();
        with.insert(name.clone(), value.as_str().into());
        // The type takes only the names it knows.
        if serde_json::from_value::<ViewFilter>(Value::Object(with.clone())).is_ok() {
            kept = with;
        }
    }
    serde_json::from_value(Value::Object(kept)).unwrap_or_default()
}

impl Api {
    /// A page as the server has it now, never a copy kept here.
    pub fn screen(&self, target: &Target, window: Window) -> Result<Bytes, String> {
        self.try_screen(target, window).map_err(|failed| failed.words)
    }

    /// Sends a file for a command: `action` is its page and the name the page gives it, `accept` the types it takes.
    /// What comes back is what the command names it by. The file goes as it is, so this is not a generated call.
    pub fn upload(&self, action: &str, accept: &[String], data: Vec<u8>) -> Result<String, String> {
        let query = UploadForCommandQuery { action: action.to_owned() };
        let path = self.call(async |client| client.upload_for_command_path(&query))?;
        let request = Request::builder().method("POST").uri(path).header("Content-Type", content_type(accept, &data));
        let sent =
            self.exchange_by(Some(SENDING), request, Bytes::from(data)).map_err(|failed| match failed.status {
                403 => "This page no longer offers that. Open it again.".to_owned(),
                413 => "That file is bigger than the server takes.".to_owned(),
                415 => "The server doesn't take that kind of file.".to_owned(),
                429 => "Too many files are waiting on the server. Try again in a little while.".to_owned(),
                404 | 501 => "This server can't take files yet. It may need an update.".to_owned(),
                _ => failed.words,
            })?;
        serde_json::from_slice::<UploadMade>(&sent.0)
            .map(|made| made.upload)
            .map_err(|_| "The server's answer can't be read.".to_owned())
    }

    /// Keeps how a section of a page is shown: as a grid or as a list.
    pub fn show_as(&self, page: &str, section: &str, view: &str) -> Result<(), String> {
        let mut personal = self.personal(page, PersonalFor::Me)?;
        personal.view.insert(section.to_owned(), view.to_owned());
        self.arrange(page, PersonalFor::Me, &personal)
    }

    /// How the menu is arranged for this person, or for everyone.
    pub fn menu_personal(&self, scope: PersonalFor) -> Result<Personal, String> {
        let query = GetMenuPersonalQuery { r#for: scope, form_factor: None };
        let path = self.call(async |client| client.get_menu_personal_path(&query))?;
        serde_json::from_slice(&self.read(&path)?).map_err(|error| {
            log::warn!("A menu's arrangement that can't be read: {error}");
            "The server's answer can't be read. The server or this app may need an update.".to_owned()
        })
    }

    pub fn arrange_menu(&self, scope: PersonalFor, personal: &Personal) -> Result<(), String> {
        let Ok(Value::Object(personal)) = serde_json::to_value(personal) else {
            return Err("This arrangement can't be sent.".into());
        };
        let (query, body) = (SaveMenuPersonalQuery { r#for: scope, form_factor: None }, PersonalChange { personal });
        self.call(async |client| client.save_menu_personal(&query, &body).await)
    }

    /// The libraries this person can see, by their ID and name. None when they can't be had: the menu can still be
    /// arranged.
    pub fn libraries(&self) -> Vec<(String, String)> {
        match self.call(async |client| client.list_libraries().await) {
            Ok(list) => list.libraries.into_iter().map(|library| (library.id, library.name)).collect(),
            Err(problem) => {
                log::warn!("The libraries weren't had: {problem}");
                Vec::new()
            }
        }
    }

    pub fn put_menu_back(&self, scope: PersonalFor) -> Result<(), String> {
        let query = ResetMenuPersonalQuery { r#for: scope, form_factor: None };
        self.call(async |client| client.reset_menu_personal(&query).await)
    }

    /// Whether there is a newer version of the server, and whether it can be installed from here.
    pub fn newer(&self) -> Result<UpdateStatus, String> {
        self.call(async |client| client.get_update().await)
    }

    pub fn update_server(&self) -> Result<(), String> {
        self.call(async |client| client.apply_update().await).map(drop)
    }

    /// How the episodes of a show are listed for everybody who has no view of their own. None: the server's usual way.
    pub fn list_episodes(&self, show: &str, layout: Option<EpisodeLayout>) -> Result<(), String> {
        match layout {
            Some(layout) => {
                self.call(async |client| client.set_show_episode_layout(show, &EpisodeLayoutChoice { layout }).await)
            }
            None => self.call(async |client| client.reset_show_episode_layout(show).await),
        }
    }

    /// How the episodes of every show are listed that has no way of its own.
    pub fn list_all_episodes(&self, layout: EpisodeLayout) -> Result<(), String> {
        let change = SettingsChange { episode_layout: Some(layout), ..SettingsChange::default() };
        self.call(async |client| client.change_settings(&change).await).map(drop)
    }

    pub fn saved_views(&self) -> Result<Vec<SavedView>, String> {
        self.call(async |client| client.list_saved_views().await).map(|list| list.views)
    }

    pub fn save_view(&self, view: &SavedViewInput) -> Result<SavedView, String> {
        self.call(async |client| client.save_view(view).await)
    }

    pub fn change_view(&self, id: &str, change: &SavedViewChange) -> Result<SavedView, String> {
        self.call(async |client| client.change_saved_view(id, change).await)
    }

    pub fn delete_view(&self, id: &str) -> Result<(), String> {
        self.call(async |client| client.delete_saved_view(id).await)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_keeps_what_it_knows_and_leaves_out_the_rest() {
        let query = [("genre", "Made up"), ("tab", "all"), ("sort", "year")].map(|(a, b)| (a.to_owned(), b.to_owned()));
        let filter = filter_of(&query);
        assert_eq!((filter.genre.as_deref(), filter.sort.as_deref()), (Some("Made up"), Some("year")));
    }
}

/// What a chosen file is said to be: the server takes only the types the page named. Told from the file's first
/// bytes; else the first whole type the page takes.
fn content_type<'a>(accept: &'a [String], data: &[u8]) -> &'a str {
    let known = match data {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [b'P', b'K', 3, 4, ..] => Some("application/zip"),
        _ => None,
    };
    let takes = || accept.iter().map(String::as_str);
    let wanted = |known: &str| {
        takes().any(|each| {
            each == known || each == "*/*" || each.strip_suffix('*').is_some_and(|of| known.starts_with(of))
        })
    };
    known
        .filter(|known| wanted(known))
        .or_else(|| takes().find(|each| each.contains('/') && !each.contains('*')))
        .unwrap_or("application/octet-stream")
}
