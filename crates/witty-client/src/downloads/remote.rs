//! What the app asks of the server to keep a title on this device: the generated offline calls (`getOfflineSizes`,
//! `keepOffline`, `getOfflineFile`, `renewOffline`), and `get_item` for a title's words and place.
//!
//! A copy that is not made yet answers `making` or `queued`; the app doesn't poll for it. It asks again when the live
//! stream says `offline`, and once at each sign-in (see `Downloads::offline_changed`).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use witty_client_api::types::{Item, ItemKind, KeepOffline, LimitFeature, ListItemsQuery, OfflineState, RenewOffline};
use witty_screens::{Document, Node};

use super::{NEXT, Spec};
use crate::api::Api;

/// What can be kept of a title: one, a season's or an album's titles, or a choice among a show's.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub title: String,
    pub kind: String,
    /// The sizes on offer. For a show, what to keep instead: `quality` names it.
    pub options: Vec<Choice>,
    /// What is kept when a size is chosen.
    pub parts: Vec<Part>,
    /// The show and its title, when its next episodes are to be kept from now on.
    pub series: Option<(String, String)>,
}

/// One title that can be kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub item: String,
    pub title: String,
    /// `film`, `episode`, `track`...
    pub kind: String,
    pub runtime_ms: Option<i64>,
    /// Whether it has a picture. A song hasn't.
    pub has_video: bool,
    /// Where this account got to, so that the copy starts there.
    pub position_ms: i64,
    pub watched: bool,
    pub sizes: Vec<Choice>,
}

impl Part {
    pub fn spec(&self, choice: &Choice, show: Option<String>) -> Spec {
        Spec {
            item: self.item.clone(),
            title: self.title.clone(),
            kind: self.kind.clone(),
            audio_only: !self.has_video,
            runtime_ms: self.runtime_ms,
            quality: choice.quality.clone(),
            label: choice.label.clone(),
            bytes: choice.bytes,
            position_ms: self.position_ms,
            show,
            watched: self.watched,
        }
    }
}

/// A title inside another, such as an episode of a season.
#[derive(Clone, Debug, PartialEq)]
pub struct Child {
    pub item: String,
    pub title: String,
    pub kind: String,
    pub runtime_ms: Option<i64>,
    pub position_ms: i64,
    pub watched: bool,
}

impl Child {
    fn of(item: &Item, title: String) -> Self {
        Self {
            item: item.id.clone(),
            title,
            kind: item.kind.as_str().to_owned(),
            runtime_ms: item.runtime_ms,
            position_ms: item.progress.as_ref().map_or(0, |progress| progress.position_ms),
            watched: item.progress.as_ref().is_some_and(|progress| progress.watched),
        }
    }
}

/// The next ones to keep: the first `most` after the last that was watched.
pub fn upcoming(episodes: &[Child], most: usize) -> impl Iterator<Item = &Child> {
    let after = episodes.iter().rposition(|episode| episode.watched).map_or(0, |at| at + 1);
    episodes[after..].iter().take(most)
}

/// The sizes every part has, each with what all of them together take.
pub fn shared_sizes(parts: &[Part]) -> Vec<Choice> {
    let Some((first, rest)) = parts.split_first() else { return Vec::new() };
    let one = |choice: &Choice| {
        let mut bytes = choice.bytes;
        for part in rest {
            let found = part.sizes.iter().find(|size| size.quality == choice.quality)?;
            bytes = bytes.zip(found.bytes).map(|(a, b)| a.saturating_add(b));
        }
        Some(Choice { bytes, ..choice.clone() })
    };
    first.sizes.iter().filter_map(one).collect()
}

/// An episode as the list of what is kept names it.
fn episode_title(show: &str, season: Option<i32>, item: &Item) -> String {
    match (season, item.index) {
        (Some(season), Some(episode)) => format!("{show} · S{season} E{episode} · {}", item.title),
        _ => format!("{show} · {}", item.title),
    }
}

/// Adds Download to the header of a show's or an album's page, where the server offers none.
pub fn add_download_button(document: &mut Document) {
    fn walk(node: &mut Node) {
        if node.component == "DetailHeader" {
            let kind = node.props.get("kind").and_then(Value::as_str).unwrap_or_default();
            let item = node.props.get("itemId").and_then(Value::as_str).map(str::to_owned);
            if matches!(kind, "show" | "season" | "album")
                && let Some(item) = item
                && let Some(Value::Array(actions)) = node.props.get_mut("actions")
                && !actions.iter().any(|action| action["id"] == "download")
            {
                actions.push(json!({"id": "download", "label": "Download", "icon": "download",
                    "action": {"type": "native", "to": "download", "params": {"item": item}}}));
            }
        }
        node.children.iter_mut().for_each(walk);
    }
    walk(&mut document.root);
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

impl Api {
    /// What can be kept of a title. `next:` and a show's id asks for its next episodes.
    pub fn offer(&self, asked: &str) -> Result<Offer, String> {
        if let Some(show) = asked.strip_prefix("next:") {
            return self.next_offer(show);
        }
        let found = self.call(async |client| client.get_item(asked).await).ok();
        match found.as_ref().map(|found| &found.kind) {
            Some(ItemKind::Show) => self.show_offer(found.as_ref().map_or("", |found| &found.title), asked),
            Some(ItemKind::Season | ItemKind::Album) => {
                let found = found.ok_or("The server said nothing of this title.")?;
                self.group_offer(&found)
            }
            _ => {
                let title = found.as_ref().map_or_else(|| format!("Title {asked}"), |found| found.title.clone());
                let child = match &found {
                    Some(found) => Child::of(found, title.clone()),
                    None => Child {
                        item: asked.to_owned(),
                        title: title.clone(),
                        kind: String::new(),
                        runtime_ms: None,
                        position_ms: 0,
                        watched: false,
                    },
                };
                let part = self.part(&child)?;
                let kind = part.kind.clone();
                Ok(Offer { title, kind, options: part.sizes.clone(), parts: vec![part], series: None })
            }
        }
    }

    /// One title with the sizes it can be kept at.
    pub fn part(&self, child: &Child) -> Result<Part, String> {
        let item = child.item.as_str();
        let sizes = self.call(async |client| client.get_offline_sizes(item).await)?;
        Ok(Part {
            item: child.item.clone(),
            title: child.title.clone(),
            kind: child.kind.clone(),
            runtime_ms: child.runtime_ms,
            has_video: child.kind != "track",
            position_ms: child.position_ms,
            watched: child.watched,
            sizes: sizes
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

    fn together(&self, title: String, kind: &str, children: &[Child]) -> Result<Offer, String> {
        let mut parts = Vec::new();
        let mut failed = None;
        for child in children {
            // One with no file, such as an episode that is missing, is left out.
            match self.part(child) {
                Ok(part) if !part.sizes.is_empty() => parts.push(part),
                Ok(_) => {}
                Err(why) => failed = Some(why),
            }
        }
        if parts.is_empty() {
            return Err(failed.unwrap_or_else(|| "There is nothing here to keep.".into()));
        }
        let options = shared_sizes(&parts);
        Ok(Offer { title, kind: kind.to_owned(), options, parts, series: None })
    }

    /// A season's episodes or an album's songs.
    fn group_offer(&self, group: &Item) -> Result<Offer, String> {
        let season = group.kind == ItemKind::Season;
        let show = season
            .then_some(group.parent_id.as_deref())
            .flatten()
            .and_then(|show| self.call(async |client| client.get_item(show).await).ok());
        let children: Vec<Child> = self
            .children(&group.id)?
            .iter()
            .filter(|item| matches!(item.kind, ItemKind::Episode | ItemKind::Track))
            .map(|item| {
                let title = match &show {
                    Some(show) => episode_title(&show.title, group.index, item),
                    None => item.title.clone(),
                };
                Child::of(item, title)
            })
            .collect();
        let many = if season { "episodes" } else { "songs" };
        let name = match &show {
            Some(show) => format!("{} · {}", show.title, group.title),
            None => group.title.clone(),
        };
        let title = format!("{name} · {} {many}", children.len());
        self.together(title, group.kind.as_str(), &children)
    }

    /// A show's choices: its next episodes, or one of its seasons.
    fn show_offer(&self, title: &str, show: &str) -> Result<Offer, String> {
        let choice = |quality: String, label: String| Choice { quality, label, bytes: None };
        let next = choice(format!("next:{show}"), format!("Keep the next {NEXT} episodes"));
        let seasons = self.children(show)?;
        let seasons = seasons.iter().filter(|item| item.kind == ItemKind::Season);
        let options = std::iter::once(next).chain(seasons.map(|item| choice(item.id.clone(), item.title.clone())));
        Ok(Offer {
            title: title.to_owned(),
            kind: "show".into(),
            options: options.collect(),
            parts: Vec::new(),
            series: None,
        })
    }

    fn next_offer(&self, show: &str) -> Result<Offer, String> {
        let title = self.call(async |client| client.get_item(show).await)?.title;
        let episodes = self.episodes(show, &title)?;
        let next: Vec<Child> = upcoming(&episodes, NEXT).cloned().collect();
        if next.is_empty() {
            return Err("There's no episode left to watch.".into());
        }
        let mut offer = self.together(format!("{title} · next {NEXT} episodes"), "next", &next)?;
        offer.series = Some((show.to_owned(), title));
        Ok(offer)
    }

    /// What is inside a title, in its own order.
    fn children(&self, parent: &str) -> Result<Vec<Item>, String> {
        let mut found = Vec::new();
        let mut cursor = None;
        // Far more than any season or album has; a server that never ends its pages is let be.
        for _ in 0..10 {
            let query = ListItemsQuery {
                parent: Some(parent.to_owned()),
                limit: Some(200),
                cursor,
                ..ListItemsQuery::default()
            };
            let page = self.call(async |client| client.list_items(&query).await)?;
            found.extend(page.items);
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        found.sort_by_key(|item| item.index.unwrap_or(i32::MAX));
        Ok(found)
    }

    /// A show's episodes in the order they are watched. Specials (season 0) are not among them.
    pub fn episodes(&self, show: &str, title: &str) -> Result<Vec<Child>, String> {
        let mut episodes = Vec::new();
        for item in self.children(show)? {
            match item.kind {
                ItemKind::Episode => episodes.push(Child::of(&item, episode_title(title, None, &item))),
                ItemKind::Season if item.index != Some(0) => {
                    for episode in self.children(&item.id)?.iter().filter(|one| one.kind == ItemKind::Episode) {
                        episodes.push(Child::of(episode, episode_title(title, item.index, episode)));
                    }
                }
                _ => {}
            }
        }
        Ok(episodes)
    }

    /// Whether the account has watched a title, as the server says.
    pub fn watched(&self, item: &str) -> Option<bool> {
        let found = self.call(async |client| client.get_item(item).await).ok()?;
        Some(found.progress.is_some_and(|progress| progress.watched))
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
            // It is not coming: said as a failure, never as one still in progress.
            OfflineState::Failed => Err("The server couldn't make this copy.".to_owned()),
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

    /// Whether this profile may keep downloads: its limits do not turn the feature off.
    pub fn downloads_allowed(&self) -> Result<bool, String> {
        let limits = self.limits().map_err(|failed| failed.words)?;
        Ok(!limits.off.is_some_and(|off| off.contains(&LimitFeature::Downloads)))
    }
}
