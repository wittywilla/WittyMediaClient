//! Share links: an address that opens photos and videos without signing in, until it ends or is taken back. The server
//! makes them and says who may: adults and administrators whose limits leave sharing on, while the server has it on. A
//! link's secret is in the answer that makes it and never again, and is never logged.

use witty_client_api::Secret;
use witty_client_api::types::{LimitFeature, ListSharesQuery, NewShare, Role, Share, ShareKind};

use super::{Api, Failed, encode};
use crate::roll::Filter;

/// The most photos one link may have.
const MOST: usize = 2000;
/// The longest title a link may have, in letters.
const TITLE: usize = 200;
/// What a 403 says: the server keeps to itself which of the two it is.
const NOT_ALLOWED: &str = "Links can't be shared here: only grown-ups may, and only while sharing is on for this profile \
                           and this server.";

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

/// The address a person opens: the web app's page for a link, which is `/s/` and the secret and nothing else.
fn address(server: &str, secret: &str) -> String {
    format!("{}/s/{}", server.trim_end_matches('/'), encode(secret))
}

fn words(failed: Failed) -> String {
    if failed.status == 403 { NOT_ALLOWED.to_owned() } else { failed.words }
}

impl Api {
    /// Whether this person may share: a grown-up whose limits leave it on. What can't be had allows nothing.
    fn may_share(&self) -> Result<(), String> {
        let me = self.attempt(async |client| client.get_me().await).map_err(words)?;
        if !matches!(me.role, Role::Admin | Role::Adult) {
            return Err("Only grown-ups can share links.".into());
        }
        let limits = self.limits().map_err(words)?;
        if limits.off.is_some_and(|off| off.contains(&LimitFeature::Sharing)) {
            return Err("Sharing is off for this profile.".into());
        }
        Ok(())
    }

    /// The links this person made that still work, newest first.
    pub fn share_links(&self) -> Result<Vec<Share>, String> {
        self.may_share()?;
        let query = ListSharesQuery::default();
        self.attempt(async |client| client.list_shares(&query).await).map(|list| list.shares).map_err(words)
    }

    /// Makes a link that works for this many days (0: until it is taken back), and gives its address.
    pub fn share_link(&self, what: &What, days: i32, download: bool) -> Result<Secret, String> {
        self.may_share()?;
        if download && !self.downloads_allowed()? {
            return Err("This profile may not download, so its links can't either.".into());
        }
        let mut wanted = match what {
            What::One(item) => NewShare {
                kind: ShareKind::Item,
                item_ids: vec![item.clone()],
                title: None,
                days,
                allow_download: download,
            },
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
        (wanted.days, wanted.allow_download) = (days, download);
        let made = self.attempt(async |client| client.create_share(&wanted).await).map_err(words)?;
        Ok(Secret::new(address(self.server(), made.secret.expose())))
    }

    /// Takes a link back: nobody can open it any more. One that is gone already is as good.
    pub fn unshare(&self, id: &str) -> Result<(), String> {
        match self.attempt(async |client| client.end_share(id).await) {
            Err(failed) if failed.status != 404 => Err(words(failed)),
            _ => Ok(()),
        }
    }
}

fn set(photos: &[i64], name: &str) -> Result<NewShare, String> {
    if photos.is_empty() {
        return Err("There are no photos to share.".into());
    }
    if photos.len() > MOST {
        return Err(format!("One link has at most {MOST} photos."));
    }
    // One line, and not too long for the server.
    let title: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(TITLE).collect();
    Ok(NewShare {
        kind: ShareKind::Photos,
        item_ids: photos.iter().map(i64::to_string).collect(),
        title: Some(if title.is_empty() { "Photos".into() } else { title }),
        days: 0,
        allow_download: false,
    })
}

#[cfg(test)]
mod tests {
    use witty_mock_server::{KIDS, Mock, NAME};

    use super::*;

    fn api(mock: &Mock, name: &str, token: &str) -> Api {
        Api::resume(mock.url(), name.to_owned(), Secret::new(token))
    }

    fn posts(mock: &Mock) -> usize {
        mock.sent().iter().filter(|sent| sent.starts_with("POST /api/v2/shares")).count()
    }

    #[test]
    fn a_link_is_made_listed_and_taken_back() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let api = api(&mock, NAME, "made-up-token");
        let link = api.share_link(&What::Chosen { photos: vec![4, 5], name: "Made\nup".into() }, 7, true).unwrap();
        assert_eq!(link.expose(), format!("{}/s/made-up-secret-1", mock.url().trim_end_matches('/')));
        let links = api.share_links().unwrap();
        assert_eq!((links[0].title.as_deref(), links[0].items, links[0].allow_download), (Some("Made up"), 2, true));
        api.share_link(&What::One("photo-1".into()), 0, false).unwrap();
        api.unshare(&links[0].id).unwrap();
        api.unshare(&links[0].id).unwrap();
        assert_eq!(api.share_links().unwrap().len(), 1);
    }

    #[test]
    fn only_grown_ups_share_and_only_while_it_is_on() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let one = What::One("photo-1".into());
        let kid = api(&mock, KIDS, "made-up-token-for-kids");
        assert!(kid.share_links().is_err() && kid.share_link(&one, 7, false).is_err());
        let grown = api(&mock, NAME, "made-up-token");
        // The profile's own downloads limit counts for its links too.
        mock.downloads_off(true);
        assert!(grown.share_link(&one, 7, true).is_err());
        assert_eq!(posts(&mock), 0, "nothing was asked for");
        // The server has links turned off, which the limits say before anything is asked for.
        mock.sharing_off(true);
        assert_eq!(grown.share_link(&one, 7, false).unwrap_err(), "Sharing is off for this profile.");
        assert!(grown.share_links().is_err());
        assert_eq!(posts(&mock), 0, "nothing was asked for");
    }

    #[test]
    fn nobody_shares_when_the_server_cant_be_asked() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let api = api(&mock, NAME, "made-up-token");
        drop(mock);
        assert!(api.share_links().is_err());
        assert!(api.share_link(&What::One("1".into()), 7, false).is_err());
    }

    #[test]
    fn a_set_has_photos_and_not_too_many() {
        assert!(set(&[], "Made up").is_err());
        assert!(set(&vec![1; MOST + 1], "Made up").is_err());
        let made = set(&[4, 5], &"a".repeat(300)).unwrap();
        assert_eq!((made.item_ids, made.title.unwrap().len()), (vec!["4".to_owned(), "5".to_owned()], TITLE));
    }
}
