//! What lies beside an album (its booklet, notes to read, scans of its sleeve), as a row on the album's page.

use std::io::Read;

use serde_json::json;
use witty_client_api::types::{AlbumExtra, MusicExtraKind};
use witty_screens::{Document, Node, PropsExt};

use super::Api;

/// Where a row of the list leads, followed by `<album>/<name>`.
pub const ROUTE: &str = "native:album-extra/";
/// The largest file taken from beside an album.
const LARGEST: u64 = 512 * 1024 * 1024;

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
                let name = url::form_urlencoded::byte_serialize(file.name.as_bytes()).collect::<String>();
                let to = format!("{ROUTE}{item}/{}", name.replace('+', "%20"));
                let kind = match file.kind {
                    MusicExtraKind::Booklet => "Booklet",
                    MusicExtraKind::Text => "Notes",
                    MusicExtraKind::Picture => "Picture",
                    MusicExtraKind::Unknown => "File",
                };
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

    /// One of those files. The list is asked for again, as its addresses end after an hour.
    pub fn album_extra(&self, album: &str, name: &str) -> Result<(AlbumExtra, Vec<u8>), String> {
        let list = self.call(async |client| client.list_album_extras(album).await)?;
        let file = list.files.into_iter().find(|file| file.name == name).ok_or("That file isn't there any more.")?;
        let answer = self.transfer_agent().get(self.url(&file.url)).call().map_err(|error| {
            log::warn!("A file beside an album didn't come: {error}");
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
        Ok((file, bytes))
    }
}
