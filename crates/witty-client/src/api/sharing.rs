//! Share links: an address that opens photos and videos without signing in, until it ends or is taken back. The server
//! makes them, says who may (the Sharing permission of a profile), and keeps only a hash of each link's secret: the
//! address is known when it is made and never again.

use bytes::Bytes;
use serde_json::json;
use ureq::http::Request;
use witty_client_api::types::LimitFeature;

use super::{Api, encode};
use crate::roll::Filter;

/// The most photos one link may have.
const MOST: usize = 2000;

/// What a link is of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// One photo or video.
    One(String),
    /// The photos of an album as they are now.
    Album { library: String, album: i64, name: String },
    /// Photos that were chosen.
    Chosen { photos: Vec<i64>, name: String },
}

/// A link that was made, as the person who made it sees it.
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Share {
    pub id: String,
    pub title: String,
    pub allow_download: bool,
    /// When it ends, as RFC 3339. A link with none goes on until it is taken back.
    pub expires_at: Option<String>,
    pub views: u64,
    /// The secret in its address: only in the answer that made it.
    pub token: Option<String>,
}

fn read<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|error| {
        log::warn!("Share links that can't be read: {error}");
        "The server's answer can't be read. The server or this app may need an update.".to_owned()
    })
}

impl Api {
    /// Whether this profile may share: its limits do not turn it off. Limits that can't be had allow nothing.
    fn may_share(&self) -> Result<(), String> {
        let limits = self.limits().map_err(|failed| failed.words)?;
        if limits.off.is_some_and(|off| off.contains(&LimitFeature::Sharing)) {
            return Err("This profile may not share links.".into());
        }
        Ok(())
    }

    /// The links this person made that still work.
    pub fn share_links(&self) -> Result<Vec<Share>, String> {
        self.may_share()?;
        read(&self.read("/api/v2/shares")?)
    }

    /// Makes a link that works for this many days (0: until it is taken back), and gives its address.
    pub fn share_link(&self, what: &What, days: u32, download: bool) -> Result<String, String> {
        self.may_share()?;
        let mut body = match what {
            What::One(item) => json!({"kind": "item", "id": item}),
            What::Album { library, album, name } => {
                let filter = Filter::Album(*album);
                let mut photos = Vec::new();
                for month in self.photo_months(library, &filter)? {
                    photos.extend(self.photo_month(library, &filter, month.ym)?.into_iter().map(|shot| shot.id));
                }
                set(&photos, name)?
            }
            What::Chosen { photos, name } => set(photos, name)?,
        };
        body["days"] = days.into();
        body["allowDownload"] = download.into();
        let made: Share = read(&self.send_json("POST", "/api/v2/shares", &body)?)?;
        let token = made.token.filter(|token| !token.is_empty()).ok_or("The server didn't say the link's address.")?;
        Ok(format!("{}/s/{}", self.server().trim_end_matches('/'), encode(&token)))
    }

    /// Takes a link back: nobody can open it any more.
    pub fn unshare(&self, id: &str) -> Result<(), String> {
        let request = Request::builder().method("DELETE").uri(format!("/api/v2/shares/{}", encode(id)));
        self.exchange(request, Bytes::new()).map(drop)
    }
}

fn set(photos: &[i64], name: &str) -> Result<serde_json::Value, String> {
    if photos.is_empty() {
        return Err("There are no photos to share.".into());
    }
    if photos.len() > MOST {
        return Err(format!("One link has at most {MOST} photos."));
    }
    let ids: Vec<String> = photos.iter().map(i64::to_string).collect();
    Ok(json!({"kind": "photos", "ids": ids, "title": name}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_shares_when_the_limits_cant_be_had() {
        let mock = witty_mock_server::Mock::start("127.0.0.1:0", None).unwrap();
        let api = Api::resume(mock.url(), "A person".to_owned(), witty_client_api::Secret::new("made-up-token"));
        drop(mock);
        assert!(api.share_links().is_err());
        assert!(api.share_link(&What::One("1".into()), 7, false).is_err());
    }

    #[test]
    fn a_set_has_photos_and_not_too_many() {
        assert!(set(&[], "Made up").is_err());
        assert!(set(&vec![1; MOST + 1], "Made up").is_err());
        assert_eq!(set(&[4, 5], "Made up").unwrap()["ids"], json!(["4", "5"]));
    }
}
