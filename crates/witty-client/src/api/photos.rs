//! Photos: one with what its file says, the picture of one at a size, and the photo module's own person routes for the
//! timeline, albums, folders and places. The photos beside one are the server's to name
//! (`getItemNeighbours`); where the server has no such route, they are the ones beside it in its library's timeline.
//! Those, deleting a photo's file and turning it are written by hand until the pinned contract has them.

use std::collections::BTreeMap;

use bytes::Bytes;
use serde_json::{Value, json};
use ureq::http::Request;
use witty_client_api::types::{GetPictureQuery, Item};

use super::{Api, encode};
use crate::photo::{Scope, Shown};
use crate::roll::{Album, Detail, Filter, Folder, Month, Place, Roll, Shot, month_of};

const ROUTES: &str = "/api/v2/modules/wittyphotos";
/// The most photos of a month that one answer has.
const EACH: usize = 200;
/// More pages of a month than this aren't asked for.
const MOST_PAGES: usize = 100;

fn read_as<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|error| {
        log::warn!("Photos that can't be read: {error}");
        "The server's answer can't be read. The server or this app may need an update.".to_owned()
    })
}

fn asks(library: &str, filter: &Filter) -> String {
    let word = |text: &str| encode(text).replace('/', "%2F");
    let library = word(library);
    match filter {
        Filter::All => format!("library={library}"),
        Filter::Favorites => format!("library={library}&favorites=1"),
        Filter::Album(id) => format!("library={library}&album={id}"),
        Filter::Folder(folder) => format!("library={library}&folder={}", word(folder)),
    }
}

impl Api {
    /// A photo, what its file says of it, and the photos on either side of it when the server names them.
    pub fn photo(&self, id: &str, scope: Scope, beside: bool) -> Result<Shown, String> {
        let item = self.call(async |client| client.get_item(id).await)?;
        let detail = self.photo_detail(id).ok();
        let around = if beside { self.neighbours(id, scope) } else { Ok(Neighbours::default()) };
        // No such route (or nothing for this photo): the timeline is stepped through instead.
        let roll =
            matches!(around, Err(404)).then(|| self.roll_around(&item.library_id, id, detail.as_ref()?)).flatten();
        let Neighbours { previous, next } = around.unwrap_or_default();
        Ok(Shown { item, previous, next, detail, roll: roll.map(Box::new) })
    }

    /// The photos before and after one, or the status the server refused with (0 when there was none).
    fn neighbours(&self, id: &str, scope: Scope) -> Result<Neighbours, i32> {
        let path = format!("/api/v2/items/{}/neighbours?in={}", encode(id), scope.word());
        let bytes = self.exchange_raw(Request::get(path), Bytes::new()).map_err(|failed| failed.status)?;
        read_as(&bytes).map_err(|_| 0)
    }

    /// Deletes a photo's own file. Only for an administrator: nothing is asked of the server for anyone else, or when
    /// it isn't known who this is.
    pub fn delete_photo_file(&self, id: &str) -> Result<(), String> {
        if !self.admin() {
            return Err("Only an administrator can delete a photo.".into());
        }
        let path = format!("/api/v2/photos/{}/file", encode(id));
        self.exchange(Request::builder().method("DELETE").uri(path), Bytes::new()).map(drop)
    }

    /// Turns a photo by so many degrees clockwise, and says how it is turned now. Only for an administrator.
    pub fn rotate_photo(&self, id: &str, degrees: i32) -> Result<i32, String> {
        #[derive(serde::Deserialize)]
        struct Turned {
            rotation: i32,
        }
        if !self.admin() {
            return Err("Only an administrator can turn a photo.".into());
        }
        let path = format!("/api/v2/photos/{}/rotate", encode(id));
        read_as::<Turned>(&self.send_json("POST", &path, &json!({"degrees": degrees}))?).map(|turned| turned.rotation)
    }

    /// The part of a library's timeline a photo is in.
    fn roll_around(&self, library: &str, id: &str, detail: &Detail) -> Option<Roll> {
        let months = self.photo_months(library, &Filter::All).ok()?;
        let near = month_of(detail.taken_at);
        // The server's own clock says which month a photo near midnight is in.
        let mut tries: Vec<usize> = (0..months.len()).collect();
        tries.sort_by_key(|at| (months[*at].ym - near).abs());
        for at in tries.into_iter().take(3) {
            let shots = self.photo_month(library, &Filter::All, months[at].ym).ok()?;
            if shots.iter().any(|shot| shot.id.to_string() == id) {
                let loaded = BTreeMap::from([(at, shots)]);
                return Some(Roll {
                    library: library.to_owned(),
                    filter: Filter::All,
                    months,
                    loaded,
                    ..Roll::default()
                });
            }
        }
        None
    }

    /// Where a photo's picture is at a size, as an address of this server for [`Api::fetch`].
    pub fn photo_url(&self, item: &Item, width: i32, height: i32) -> Option<String> {
        let pictures = item.pictures.as_ref()?;
        let id = pictures.poster.as_deref().or(pictures.backdrop.as_deref()).or(pictures.thumbnail.as_deref())?;
        self.call(async |client| {
            client.get_picture_path(id, &GetPictureQuery { w: Some(width), h: Some(height), strict: None })
        })
        .ok()
    }

    /// The small picture of a photo in a grid.
    pub fn tile_url(&self, id: i64, side: i32) -> Option<String> {
        let id = format!("{id}-poster");
        self.call(async |client| {
            client.get_picture_path(&id, &GetPictureQuery { w: Some(side), h: None, strict: None })
        })
        .ok()
    }

    /// What a library is called: empty when the server doesn't say.
    pub fn library_name(&self, id: &str) -> String {
        let found = self.read("/api/v2/modules/wittyphotos/libraries").ok();
        let all = found.and_then(|bytes| serde_json::from_slice::<Vec<Value>>(&bytes).ok()).unwrap_or_default();
        let named = |one: &Value| one.get("id").is_some_and(|own| own.to_string().trim_matches('"') == id);
        let name = all.iter().find(|one| named(one)).and_then(|one| one.get("name")?.as_str().map(str::to_owned));
        name.unwrap_or_default()
    }

    pub fn photo_detail(&self, id: &str) -> Result<Detail, String> {
        read_as(&self.read(&format!("{ROUTES}/photos/{}", encode(id)))?)
    }

    pub fn photo_months(&self, library: &str, filter: &Filter) -> Result<Vec<Month>, String> {
        read_as(&self.read(&format!("{ROUTES}/photos/months?{}", asks(library, filter)))?)
    }

    /// Every photo of a month.
    pub fn photo_month(&self, library: &str, filter: &Filter, ym: i64) -> Result<Vec<Shot>, String> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Page {
            photos: Vec<Shot>,
            #[serde(default)]
            next_cursor: String,
        }
        let (mut all, mut cursor) = (Vec::new(), String::new());
        for _ in 0..MOST_PAGES {
            let asked = asks(library, filter);
            let path = format!("{ROUTES}/photos?{asked}&ym={ym}&limit={EACH}&cursor={}", encode(&cursor));
            let page: Page = read_as(&self.read(&path)?)?;
            all.extend(page.photos);
            if page.next_cursor.is_empty() || page.next_cursor == cursor {
                break;
            }
            cursor = page.next_cursor;
        }
        Ok(all)
    }

    pub fn photo_folders(&self, library: &str) -> Result<Vec<Folder>, String> {
        read_as(&self.read(&format!("{ROUTES}/photos/folders?{}", asks(library, &Filter::All)))?)
    }

    pub fn photo_places(&self, library: &str) -> Result<Vec<Place>, String> {
        #[derive(serde::Deserialize)]
        struct Places {
            clusters: Vec<Place>,
        }
        read_as::<Places>(&self.read(&format!("{ROUTES}/photos/places?{}", asks(library, &Filter::All)))?)
            .map(|places| places.clusters)
    }

    pub fn photo_albums(&self, library: &str) -> Result<Vec<Album>, String> {
        read_as(&self.read(&format!("{ROUTES}/albums?{}", asks(library, &Filter::All)))?)
    }

    pub fn favorite_photo(&self, id: &str, on: bool) -> Result<(), String> {
        self.send_json("PUT", &format!("{ROUTES}/photos/{}/favorite", encode(id)), &json!({"on": on})).map(drop)
    }

    /// Makes an album, or changes the one that has an ID, and gives its ID back.
    pub fn keep_album(&self, album: &Album) -> Result<i64, String> {
        if album.id != 0 {
            let body = json!({"name": album.name, "description": album.description, "shared": album.shared});
            return self.send_json("PUT", &format!("{ROUTES}/albums/{}", album.id), &body).map(|_| album.id);
        }
        let library = album.library_id;
        let body = json!({"libraryId": library, "name": album.name, "description": album.description,
            "shared": album.shared});
        read_as::<Album>(&self.send_json("POST", &format!("{ROUTES}/albums"), &body)?).map(|made| made.id)
    }

    /// Deletes an album. The photos in it stay in the library.
    pub fn delete_album(&self, id: i64) -> Result<(), String> {
        let request = Request::builder().method("DELETE").uri(format!("{ROUTES}/albums/{id}"));
        self.exchange(request, Bytes::new()).map(drop)
    }

    /// Puts photos in an album, or takes them out.
    pub fn album_photos(&self, id: i64, photos: &[i64], add: bool) -> Result<(), String> {
        let method = if add { "POST" } else { "DELETE" };
        self.send_json(method, &format!("{ROUTES}/albums/{id}/items"), &json!({"ids": photos})).map(drop)
    }

    /// Writes a photo's own file into a folder of this device, never over another. The server gives it only to a
    /// profile that may download, and nothing is asked of anywhere but the server.
    pub fn save_photo(&self, id: &str, name: &str, folder: &std::path::Path) -> Result<std::path::PathBuf, String> {
        if !self.downloads_allowed()? {
            return Err("This profile may not download.".into());
        }
        let mut request = self.transfer_agent().get(self.url(&format!("{ROUTES}/photos/{}/original", encode(id))));
        if let Some(token) = self.token() {
            request = request.header("Authorization", format!("Bearer {}", token.expose()));
        }
        let answer = request.call().map_err(|error| {
            log::warn!("A photo's file didn't come: {error}");
            "The file couldn't be had from the server.".to_owned()
        })?;
        match answer.status().as_u16() {
            200 => {}
            403 => return Err("This profile may not download.".into()),
            _ => return Err("The server didn't give the file.".into()),
        }
        let unsaved = |error: std::io::Error| {
            log::warn!("A photo's file couldn't be saved: {error}");
            "The file couldn't be saved on this device.".to_owned()
        };
        // Written as it comes, so a long video isn't held in memory; a part of one never stays under its name.
        let part = crate::modview::save_file(folder, &format!("{id}.part"), &[]).map_err(unsaved)?;
        let written = std::fs::File::create(&part)
            .and_then(|mut file| std::io::copy(&mut answer.into_body().into_reader(), &mut file));
        let placed = written.and_then(|_| {
            let place = crate::modview::save_file(folder, &safe_name(name), &[])?;
            std::fs::rename(&part, &place).map(|()| place)
        });
        placed.map_err(|error| {
            _ = std::fs::remove_file(&part);
            unsaved(error)
        })
    }
}

/// The photos on either side of one.
#[derive(Default, serde::Deserialize)]
struct Neighbours {
    #[serde(default)]
    previous: Option<Item>,
    #[serde(default)]
    next: Option<Item>,
}

/// A name a file can have on every system: nothing of a path, and nothing Windows refuses.
fn safe_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String =
        last.chars().map(|c| if c.is_control() || ":*?\"<>|".contains(c) { '_' } else { c }).take(120).collect();
    match clean.trim().trim_end_matches('.') {
        "" | "." | ".." => "photo".to_owned(),
        clean => clean.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_files_name_never_leads_out_of_its_folder() {
        assert_eq!(safe_name("../../a:b.jpg"), "a_b.jpg");
        assert_eq!(safe_name("c\\.."), "photo");
        assert_eq!(safe_name("Beach 1.JPG"), "Beach 1.JPG");
    }

    #[test]
    fn a_profile_that_may_not_download_saves_nothing_and_neither_does_one_nothing_is_known_of() {
        let mock = witty_mock_server::Mock::start("127.0.0.1:0", None).unwrap();
        let token = witty_client_api::Secret::new("made-up-token");
        let api = Api::resume(mock.url(), "A person".to_owned(), token);
        let folder = std::env::temp_dir().join(format!("witty-photos-{}", std::process::id()));
        mock.downloads_off(true);
        assert!(api.save_photo("photo-1", "a.jpg", &folder).is_err());
        assert!(!folder.exists(), "nothing was written");
        drop(mock);
        assert!(api.save_photo("photo-1", "a.jpg", &folder).is_err());
        assert!(!folder.exists());
    }

    #[test]
    fn nobody_not_known_to_be_an_administrator_deletes_or_turns_a_photo() {
        let mock = witty_mock_server::Mock::start("127.0.0.1:0", None).unwrap();
        let api = Api::resume(mock.url(), "A person".to_owned(), witty_client_api::Secret::new("made-up-token"));
        assert!(api.delete_photo_file("photo-1").is_err());
        assert!(api.rotate_photo("photo-1", 90).is_err());
        assert!(!mock.seen().iter().any(|seen| seen.contains("/api/v2/photos/")), "{:?}", mock.seen());
    }

    #[test]
    fn a_question_names_the_library_and_what_is_kept_of_it() {
        assert_eq!(asks("4", &Filter::Folder("2020/a&b".into())), "library=4&folder=2020%2Fa%26b");
        assert_eq!(asks("4", &Filter::Album(9)), "library=4&album=9");
    }
}
