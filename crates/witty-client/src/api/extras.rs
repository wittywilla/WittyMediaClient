//! What lies beside an album or a song (its booklet, notes to read, scans of its sleeve): a row on the album's page, and
//! the player's Read panel.

use std::io::Read;

use serde_json::json;
use witty_client_api::types::{AlbumExtra, GetSongExtraQuery, MusicExtraKind, MusicExtraText};
use witty_screens::{Document, Node, PropsExt};

use super::Api;
use witty_player::remote;

/// Where a row of the list leads, followed by `<album>/<name>`.
pub const ROUTE: &str = "native:album-extra/";
/// The same for a file beside a song, followed by `<song>/<name>`.
pub const SONG_ROUTE: &str = "native:song-extra/";
/// The largest file taken from beside an album.
const LARGEST: u64 = 512 * 1024 * 1024;

/// A file there is to read beside the song that plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beside {
    pub name: String,
    /// What it is, in a word for the list.
    pub kind: &'static str,
    /// Where opening it leads: [`SONG_ROUTE`] or [`ROUTE`], with the file's own id and name.
    pub to: String,
}

fn kind_words(kind: MusicExtraKind) -> &'static str {
    match kind {
        MusicExtraKind::Booklet => "Booklet",
        MusicExtraKind::Text => "Notes",
        MusicExtraKind::Picture => "Picture",
        MusicExtraKind::Unknown => "File",
    }
}

fn leads(route: &str, id: &str, name: &str) -> String {
    let name = url::form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>();
    format!("{route}{id}/{}", name.replace('+', "%20"))
}

/// The song's own files, and then the album's that aren't among them.
fn both(song: &str, own: Vec<(String, MusicExtraKind)>, album: &str, more: Vec<(String, MusicExtraKind)>) -> Vec<Beside> {
    let beside = |route: &str, id: &str, (name, kind): (String, MusicExtraKind)| {
        let to = leads(route, id, &name);
        Beside { name, kind: kind_words(kind), to }
    };
    let more: Vec<_> = more.into_iter().filter(|(name, _)| !own.iter().any(|(had, _)| had == name)).collect();
    let mut all: Vec<_> = own.into_iter().map(|file| beside(SONG_ROUTE, song, file)).collect();
    all.extend(more.into_iter().map(|file| beside(ROUTE, album, file)));
    all
}

/// Only a page that lists songs is asked about.
fn has_songs(node: &Node) -> bool {
    node.component == "Track"
        || node.props.text("kind") == "track"
        || node.children.iter().any(has_songs)
}

impl Api {
    /// Adds the row to an album's page, when the album has anything beside it. `item` is the title the page is about.
    pub fn add_album_extras(&self, item: &str, document: &mut Document) {
        if !has_songs(&document.root) {
            return;
        }
        // A page of songs that isn't an album's has none, and says so with an error.
        let Ok(list) = self.call(async |client| client.list_album_extras(item).await) else { return };
        if list.files.is_empty() {
            return;
        }
        let rows: Vec<_> = list
            .files
            .iter()
            .enumerate()
            .map(|(at, file)| {
                let to = leads(ROUTE, item, &file.name);
                let kind = kind_words(file.kind);
                json!({"type": "ListItem", "id": format!("app-album-extras-{at}"),
                    "props": {"title": file.name, "trailing": kind},
                    "action": {"type": "navigate", "to": to}})
            })
            .collect();
        let row = json!({"type": "List", "id": "app-album-extras", "props": {"title": "Booklet and extras"}, "children": rows});
        match serde_json::from_value(row) {
            Ok(node) => document.root.children.push(node),
            Err(error) => log::warn!("The album's extras can't be listed: {error}"),
        }
    }

    /// What there is to read beside a song: its own files and its album's. What can't be asked for is left out.
    pub fn beside_song(&self, song: &str, album: Option<&str>) -> Vec<Beside> {
        let own = self.call(async |client| client.list_song_extras(song).await).map(|list| list.files);
        let own = own.unwrap_or_else(|error| {
            log::info!("The song's extras can't be listed: {error}");
            Vec::new()
        });
        let more = album.and_then(|album| self.call(async |client| client.list_album_extras(album).await).ok());
        let own = own.into_iter().map(|file| (file.name, file.kind)).collect();
        let more = more.map_or_else(Vec::new, |list| list.files.into_iter().map(|file| (file.name, file.kind)).collect());
        both(song, own, album.unwrap_or_default(), more)
    }

    /// One of a song's files. Its notes come as words in an answer, the rest as they are.
    pub fn song_extra(&self, song: &str, name: &str) -> Result<(AlbumExtra, Vec<u8>), String> {
        let list = self.call(async |client| client.list_song_extras(song).await)?;
        let file = list.files.into_iter().find(|file| file.name == name).ok_or("That file isn't there any more.")?;
        let query = GetSongExtraQuery { name: file.name.clone() };
        let path = self.call(async |client| client.get_song_extra_path(song, &query))?;
        let token = self.token().ok_or("Sign in again to open this file.")?;
        let answer = remote::agent_as(token.expose()).get(self.url(&path)).call();
        let mut bytes = Self::fetched(answer)?;
        if matches!(file.kind, MusicExtraKind::Text) {
            let words: MusicExtraText =
                serde_json::from_slice(&bytes).map_err(|_| "The server's notes can't be read.".to_owned())?;
            bytes = words.text.into_bytes();
        }
        Ok((AlbumExtra { name: file.name, kind: file.kind, size: file.size, url: String::new() }, bytes))
    }

    /// One of those files. The list is asked for again, as its addresses end after an hour.
    pub fn album_extra(&self, album: &str, name: &str) -> Result<(AlbumExtra, Vec<u8>), String> {
        let list = self.call(async |client| client.list_album_extras(album).await)?;
        let file = list.files.into_iter().find(|file| file.name == name).ok_or("That file isn't there any more.")?;
        let answer = self.transfer_agent().get(self.url(&file.url)).call();
        let bytes = Self::fetched(answer)?;
        Ok((file, bytes))
    }

    /// The whole of an answer with a file, up to [`LARGEST`].
    fn fetched(answer: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Vec<u8>, String> {
        let answer = answer.map_err(|error| {
            log::warn!("A file beside the music didn't come: {error}");
            "The file couldn't be had from the server.".to_owned()
        })?;
        if !answer.status().is_success() {
            return Err(format!("The server wouldn't give the file ({}).", answer.status()));
        }
        let mut bytes = Vec::new();
        let read = answer.into_body().into_reader().take(LARGEST + 1).read_to_end(&mut bytes);
        read.map_err(|_| "The file broke off while it was loading.".to_owned())?;
        if bytes.len() as u64 > LARGEST {
            return Err("This file is too large to open on this device.".into());
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_albums_files_follow_the_songs_own_and_none_is_told_twice() {
        let file = |name: &str| (name.to_owned(), MusicExtraKind::Booklet);
        let all = both("7", vec![file("made up.pdf")], "3", vec![file("made up.pdf"), file("Scans/back one.jpg")]);
        let to: Vec<_> = all.iter().map(|file| file.to.as_str()).collect();
        assert_eq!(to, ["native:song-extra/7/made+up.pdf".replace('+', "%20"), format!("{ROUTE}3/Scans%2Fback%20one.jpg")]);
    }
}
