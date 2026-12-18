//! What the app asks of the server to keep a title on this device: the generated offline calls (`getOfflineSizes`,
//! `keepOffline`, `getOfflineFile`, `renewOffline`), and `get_item` for a title's words and place.
//!
//! A copy that is not made yet answers `making` or `queued`; the app doesn't poll for it. It asks again when the live
//! stream says `offline`, and once at each sign-in (see `Downloads::offline_changed`).

use std::collections::BTreeMap;

use witty_client_api::types::{KeepOffline, LimitFeature, OfflineState, RenewOffline};

use crate::api::{Api, Failed};

/// The sizes a title can be kept at, and what the server says about keeping it.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub title: String,
    /// `film`, `episode`, `track`...
    pub kind: String,
    pub runtime_ms: Option<i64>,
    /// Whether it has a picture. A song hasn't.
    pub has_video: bool,
    /// Where this account got to, so that the copy starts there.
    pub position_ms: i64,
    pub options: Vec<Choice>,
}

/// One size.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub quality: String,
    pub label: String,
    pub bytes: Option<u64>,
}

/// The file to fetch.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    /// An address of the server's, whole.
    pub url: String,
    pub bytes: Option<u64>,
    /// When the server's licence for the copy ends, in seconds since 1970.
    pub expires_at: Option<u64>,
    /// The sign-in, for the one address that is the server's own.
    pub auth: Option<String>,
}

/// What the server answered to asking for a copy.
#[derive(Debug, Clone, PartialEq)]
pub enum Prepared {
    Ready(Source),
    /// Being made (`progress` 0 to 1), or waiting for its turn (`position`, 1 for next).
    Making {
        progress: Option<f64>,
        position: Option<i32>,
        queued: bool,
    },
}

/// What the server says of copies that were kept.
#[derive(Default)]
pub struct Renewal {
    pub items: BTreeMap<String, Renewed>,
}

pub struct Renewed {
    pub expires_at: Option<u64>,
    /// The server no longer lets this account keep it: a new limit, or the title was taken away.
    pub revoked: bool,
}

/// Seconds since 1970 of an RFC 3339 time such as `2030-01-01T00:00:00Z`, `...+02:00` or with a fraction of a second.
pub fn epoch_secs(text: &str) -> Option<u64> {
    let (date, time) = text.split_once(['T', 't', ' '])?;
    let mut date = date.split('-');
    let (year, month, day): (i64, i64, i64) =
        (date.next()?.parse().ok()?, date.next()?.parse().ok()?, date.next()?.parse().ok()?);
    let at = time.find(['Z', 'z', '+', '-']).unwrap_or(time.len());
    let (clock, zone) = time.split_at(at);
    let mut clock = clock.split(':');
    let hours: i64 = clock.next()?.parse().ok()?;
    let minutes: i64 = clock.next().unwrap_or("0").parse().ok()?;
    let seconds: i64 = clock.next().unwrap_or("0").split('.').next()?.parse().ok()?;
    let offset = match zone.as_bytes().first() {
        Some(sign @ (b'+' | b'-')) => {
            let (h, m) = zone[1..].split_once(':').unwrap_or((&zone[1..], "0"));
            let shift = h.parse::<i64>().ok()? * 3600 + m.parse::<i64>().ok()? * 60;
            if *sign == b'+' { shift } else { -shift }
        }
        _ => 0,
    };
    // Days from the civil date (the proleptic Gregorian calendar).
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_year = year - era * 400;
    let of_month = (month + 9) % 12;
    let of_day = (153 * of_month + 2) / 5 + day - 1;
    let of_era = of_year * 365 + of_year / 4 - of_year / 100 + of_day;
    let days = era * 146_097 + of_era - 719_468;
    u64::try_from(days * 86_400 + hours * 3600 + minutes * 60 + seconds - offset).ok()
}

/// Whether a failure is the server saying it has no such call.
fn missing(failed: &Failed) -> bool {
    matches!(failed.status, 404 | 501)
}

impl Api {
    /// The sizes a title can be kept at.
    pub fn offer(&self, item: &str) -> Result<Offer, String> {
        let sizes = self.call(async |client| client.get_offline_sizes(item).await)?;
        let found = self.call(async |client| client.get_item(item).await).ok();
        let kind = found.as_ref().map_or("", |found| found.kind.as_str());
        Ok(Offer {
            title: found.as_ref().map_or_else(|| format!("Title {item}"), |found| found.title.clone()),
            has_video: !matches!(kind, "track"),
            kind: kind.to_owned(),
            runtime_ms: found.as_ref().and_then(|found| found.runtime_ms),
            position_ms: found
                .as_ref()
                .and_then(|found| found.progress.as_ref())
                .map_or(0, |progress| progress.position_ms),
            options: sizes
                .sizes
                .into_iter()
                .map(|size| Choice {
                    quality: size.quality,
                    label: size.label,
                    bytes: u64::try_from(size.bytes).ok().filter(|bytes| *bytes > 0),
                })
                .collect(),
        })
    }

    /// Asks for a copy at a size: where to fetch it from if it is ready, and how far it is if it isn't.
    pub fn source(&self, item: &str, quality: &str) -> Result<Prepared, String> {
        let body = KeepOffline { quality: quality.to_owned() };
        let copy = self.call(async |client| client.keep_offline(item, &body).await)?;
        match copy.state {
            OfflineState::Ready => {
                let url =
                    copy.url.ok_or_else(|| "The server said the copy is ready, but not where it is.".to_owned())?;
                Ok(Prepared::Ready(Source {
                    url: self.same_server(&url)?,
                    bytes: copy.bytes.and_then(|bytes| u64::try_from(bytes).ok()),
                    expires_at: copy.licence_ends_at.as_deref().and_then(epoch_secs),
                    auth: self.token().map(|token| format!("Bearer {}", token.expose())),
                }))
            }
            OfflineState::Making | OfflineState::Queued | OfflineState::Unknown => Ok(Prepared::Making {
                progress: copy.progress,
                position: copy.position,
                queued: copy.state != OfflineState::Making,
            }),
        }
    }

    /// An address that is the signed-in server's, whole. A page of one server can't send the sign-in to another.
    fn same_server(&self, url: &str) -> Result<String, String> {
        if url.starts_with("http://") || url.starts_with("https://") {
            return if url.starts_with(&format!("{}/", self.server())) {
                Ok(url.to_owned())
            } else {
                Err("The server pointed somewhere else for the file, so it wasn't fetched.".into())
            };
        }
        Ok(self.url(url))
    }

    /// Asks the server whether the copies still stand, and until when.
    pub fn renew(&self, items: &[String]) -> Result<Renewal, String> {
        let body = RenewOffline { items: items.to_vec() };
        let answer = self.call(async |client| client.renew_offline(&body).await)?;
        Ok(Renewal {
            items: answer
                .items
                .into_iter()
                .map(|one| {
                    let expires_at = one.licence_ends_at.as_deref().and_then(epoch_secs);
                    (one.item_id, Renewed { expires_at, revoked: one.revoked })
                })
                .collect(),
        })
    }

    /// Whether this profile may keep downloads: its limits do not turn the feature off. Not saying is yes.
    pub fn downloads_allowed(&self) -> Result<bool, String> {
        match self.limits() {
            Ok(limits) => Ok(!limits.off.is_some_and(|off| off.contains(&LimitFeature::Downloads))),
            Err(failed) if missing(&failed) => Ok(true),
            Err(failed) => Err(failed.words),
        }
    }
}
