//! The photos beside a photo, and the picture of one at a size. The neighbours are a hand-written call, shaped as
//! a source (an item in, the items around it out) so that the server's `neighbours` source can take its place:
//! `GET /api/v2/items/{id}/neighbours?in=library|album` answers `{previous?: Item, next?: Item}`.

use serde_json::Value;
use witty_client_api::types::{GetPictureQuery, Item};

use super::{Api, encode};
use crate::photo::{Scope, Shown};

impl Api {
    /// A photo, and the photos on either side of it in its library or album.
    pub fn photo(&self, id: &str, scope: Scope) -> Result<Shown, String> {
        let item = self.call(async |client| client.get_item(id).await)?;
        let bytes = self.read(&format!("/api/v2/items/{}/neighbours?in={}", encode(id), scope.word()))?;
        let around: Value = serde_json::from_slice(&bytes).map_err(|error| {
            log::warn!("Neighbours that can't be read: {error}");
            "The server's answer can't be read. The server or this app may need an update.".to_owned()
        })?;
        let one = |name: &str| around.get(name).and_then(|item| serde_json::from_value::<Item>(item.clone()).ok());
        Ok(Shown { item, previous: one("previous"), next: one("next") })
    }

    /// Where a photo's picture is at a size, as an address of this server for [`Api::fetch`].
    pub fn photo_url(&self, item: &Item, width: i32, height: i32) -> Option<String> {
        let pictures = item.pictures.as_ref()?;
        let id = pictures.poster.as_deref().or(pictures.backdrop.as_deref()).or(pictures.thumbnail.as_deref())?;
        self.call(async |client| client.get_picture_path(id, &GetPictureQuery { w: Some(width), h: Some(height), strict: None })).ok()
    }
}
