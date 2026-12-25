//! What music asks of the server beside playing: words, karaoke's parts, the moving picture, likes, playlists, and
//! what follows a song. The server's answers about words and karaoke are put into this app's own types.

use serde_json::Value;
use witty_client_api::types::QueueCurrentInput;
use witty_client_api::types::{
    CollectionInput, CollectionKind, CollectionPreviewInput, CollectionRule, CollectionTitles, GetPictureQuery, Item,
    ItemKind, LibraryKind, ListItemsQuery, MusicLinks, Queue, Reaction, SetQueueCurrentQuery, ViewEvent,
};
use witty_client_api::types::{
    GetKaraokeQuery, GetLyricsQuery, KaraokePrepare, KaraokeState, LyricsChoice, LyricsOffset, LyricsSearch,
    PlayStemQuery,
};
use witty_player::remote;

use super::{Api, Failed};
use crate::music::karaoke::{Status, Stem, Way};
use crate::music::lyrics::{Line, Lyrics, Match, Word};

/// How many titles are asked for at a time, and at the most for "play all my music".
const PAGE: i32 = 200;
const MOST: usize = 2000;

/// What the player wants to know of the title that plays, beside its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    /// A book or a podcast: its place is kept, and it is steered by seconds and chapters.
    pub spoken: bool,
    /// The album or the book it is in, and who made it: a title's number and its name.
    pub album: Option<(String, String)>,
    pub artist: Option<(String, String)>,
    pub genres: Vec<String>,
    /// Where someone left off, in seconds, when it isn't finished.
    pub place: Option<f64>,
    pub liked: bool,
    /// The large picture.
    pub cover: Option<String>,
    /// The music video that goes with a song, and how much later the video is, in milliseconds, when that is known.
    pub video: Option<(String, Option<i64>)>,
    /// The song that goes with a music video.
    pub song: Option<String>,
    /// A few words about who made it, and their picture.
    pub about: Option<String>,
    pub photo: Option<String>,
    /// The chapters of this book that were heard to their end, when the one that plays is one of them.
    pub finished: Vec<String>,
    /// The fastest the server lets anyone play.
    pub max_speed: Option<f64>,
    /// The small silent clip that loops while this plays, when it has one.
    pub canvas: Option<Canvas>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Canvas {
    /// Which clip and part: the same for songs that show the same one.
    pub id: String,
    /// Where the copy that is ready to loop is, once the server made it.
    pub url: Option<String>,
}

/// How another entry was made the queue's current one.
pub enum Claimed {
    /// This device moved it on.
    Ours(Box<Queue>),
    /// Another device had already moved it on.
    Theirs(Box<Queue>),
}

fn lyrics_of(answer: witty_client_api::types::Lyrics) -> Lyrics {
    let line = |line: witty_client_api::types::LyricsLine| Line {
        at_ms: line.at_ms as f64,
        end_ms: line.end_ms.map(|ms| ms as f64),
        text: line.text,
        words: line.words.into_iter().map(|word| Word { at_ms: word.at_ms as f64, text: word.text }).collect(),
    };
    Lyrics {
        source: answer.source,
        credit_name: answer.credit_name,
        credit_url: answer.credit_url,
        synced: answer.synced,
        lines: answer.lines.into_iter().map(line).collect(),
        plain: answer.plain,
        instrumental: answer.instrumental,
        offset_ms: answer.offset_ms,
        online: answer.online,
        can_edit: answer.can_edit,
        tried: answer.tried,
        failed: answer.failed,
    }
}

fn karaoke_of(answer: KaraokeState) -> Status {
    Status {
        state: answer.state,
        quality: answer.quality,
        mix: answer.mix,
        stems: answer
            .stems
            .into_iter()
            .map(|part| Stem { name: part.name, role: part.role, mime: part.mime })
            .collect(),
        version: answer.version,
        improving: answer.improving,
        progress: answer.progress.map(f64::from),
        can_improve: answer.can_improve,
        message: answer.message,
        poll_seconds: f64::from(answer.poll_seconds),
        ways: answer
            .ways
            .into_iter()
            .map(|way| Way { id: way.id, name: way.name, available: way.available, reason: way.reason })
            .collect(),
        way: answer.way,
    }
}

impl Api {
    /// A song's words. `fetch` lets the server look for them online when it has none, and `again` even if it did.
    pub fn lyrics(&self, item: &str, fetch: bool, again: bool) -> Result<Lyrics, String> {
        let query = GetLyricsQuery { fetch: Some(fetch), again: Some(again) };
        self.call(async |client| client.get_lyrics(item, &query).await).map(lyrics_of)
    }

    /// Keeps words for a song: typed (`text`), marked as having none (`instrumental`), or one of those found.
    pub fn keep_lyrics(&self, item: &str, words: &Value) -> Result<(), String> {
        let body: LyricsChoice = serde_json::from_value(words.clone()).map_err(|error| error.to_string())?;
        self.call(async |client| client.save_lyrics(item, &body).await)
    }

    /// Takes back the words kept here, so that the file's own are used again.
    pub fn drop_lyrics(&self, item: &str) -> Result<(), String> {
        self.call(async |client| client.forget_lyrics(item).await)
    }

    /// Moves the words against the song, for this person. `None` puts them back.
    pub fn move_lyrics(&self, item: &str, ms: Option<i64>) -> Result<(), String> {
        let body = LyricsOffset { offset_ms: ms, shared: None };
        self.call(async |client| client.set_lyrics_offset(item, &body).await)
    }

    pub fn find_lyrics(&self, item: &str, words: &str) -> Result<Vec<Match>, String> {
        let words = words.trim();
        let body = LyricsSearch { q: (!words.is_empty()).then(|| words.to_owned()) };
        let found = self.call(async |client| client.search_lyrics(item, &body).await)?;
        let of = |found: witty_client_api::types::LyricsResult| Match {
            provider: found.provider,
            id: found.id,
            title: found.title,
            artist: found.artist,
            album: found.album,
            duration_ms: found.duration_ms,
            synced: found.synced,
            instrumental: found.instrumental,
        };
        Ok(found.results.into_iter().map(of).collect())
    }

    /// How loud the server found a song to be, for levelling one whose file says nothing. `None` when it doesn't know,
    /// or the title is no song.
    pub fn loudness(&self, item: &str) -> Option<witty_sound::Loudness> {
        let found = self.call(async |client| client.get_song_loudness(item).await).ok()?;
        let number = |value: Option<f64>| value.map(|value| value as f32);
        let known = found.track_gain_db.is_some() || found.album_gain_db.is_some();
        known.then(|| witty_sound::Loudness {
            track_db: number(found.track_gain_db),
            album_db: number(found.album_gain_db),
            track_peak: number(found.track_peak),
            album_peak: number(found.album_peak),
        })
    }

    /// A song's separate parts: how they are doing, or `make` to have them made. An empty `way` leaves the choice to
    /// the server.
    pub fn karaoke(&self, item: &str, make: bool, way: &str) -> Result<Status, String> {
        let way = (!way.is_empty()).then(|| way.to_owned());
        let answer = if make {
            let body = KaraokePrepare { quick: Some(true), way };
            self.call(async |client| client.prepare_karaoke(item, &body).await)
        } else {
            self.call(async |client| client.get_karaoke(item, &GetKaraokeQuery { way }).await)
        };
        answer.map(karaoke_of)
    }

    /// Where a part is. It takes the sign-in, which goes in the request and never in the address.
    pub fn stem(&self, item: &str, stem: &str, way: &str) -> witty_sound::Source {
        let query = PlayStemQuery { way: (!way.is_empty()).then(|| way.to_owned()) };
        // It fails only for a name that is no name, and then nothing is there to play.
        let path = self.call(async |client| client.play_stem_path(item, stem, &query)).unwrap_or_default();
        witty_sound::Source { url: self.url(&path), token: self.token().map(|token| token.expose().to_owned()) }
    }

    /// The moving picture behind a title, fetched whole: it is short, and it plays over and over. `None` when there is
    /// none, it is larger than `most` bytes, or its picture has more than `dots` dots.
    pub fn canvas(&self, item: &str, most: u64, dots: u64) -> Result<Option<Vec<u8>>, String> {
        let canvas = self.call(async |client| client.get_canvas(item).await)?;
        let large = canvas.size_bytes.is_some_and(|size| u64::try_from(size).is_ok_and(|size| size > most));
        let size = |side: Option<i32>| u64::try_from(side.unwrap_or(0)).unwrap_or(0);
        let dense = size(canvas.width) * size(canvas.height) > dots;
        if !canvas.available || large || dense {
            return Ok(None);
        }
        let path = self.call(async |client| client.get_canvas_file_path(item))?;
        self.moving(&path, most).map(Some)
    }

    /// A clip at this address on the server, fetched whole, up to `most` bytes of it.
    pub fn moving(&self, path: &str, most: u64) -> Result<Vec<u8>, String> {
        let mut agent = remote::Ranged::new(
            self.token().map_or_else(remote::agent, |token| remote::agent_as(token.expose())),
            &self.url(path),
        );
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut std::io::Read::take(&mut agent, most), &mut bytes)
            .map_err(|error| error.to_string())?;
        Ok(bytes)
    }

    /// What the full player shows of a title: what it is in, who made it, and whether it is liked.
    pub fn about(&self, item: &str) -> Result<Known, String> {
        let own = self.call(async |client| client.get_item(item).await)?;
        let above = |item: &Item| {
            let parent = item.parent_id.clone()?;
            self.call(async |client| client.get_item(&parent).await).ok()
        };
        let watched = own.progress.as_ref().is_some_and(|progress| progress.watched);
        let place = own.progress.as_ref().filter(|progress| !progress.watched && progress.position_ms > 0);
        let place = place.map(|progress| progress.position_ms as f64 / 1000.0);
        let mut known = Known { place, genres: own.genres.clone().unwrap_or_default(), ..Known::default() };
        known.canvas = own
            .canvas
            .as_ref()
            .map(|canvas| Canvas { id: canvas.id.clone(), url: canvas.url.clone().filter(|_| canvas.ready) });
        let mut picture = own.pictures.as_ref().and_then(|pictures| pictures.poster.clone());
        let mut next = above(&own);
        while let Some(item) = next {
            let named = (item.id.clone(), item.title.clone());
            if picture.is_none() {
                picture = item.pictures.as_ref().and_then(|pictures| pictures.poster.clone());
            }
            if known.genres.is_empty() {
                known.genres = item.genres.clone().unwrap_or_default();
            }
            match item.kind {
                ItemKind::Artist => {
                    known.about = item.overview.clone().filter(|words| !words.trim().is_empty());
                    known.artist = Some(named);
                    let small = GetPictureQuery { w: Some(600), h: Some(600), strict: None };
                    let face = item.pictures.as_ref().and_then(|pictures| pictures.poster.clone());
                    known.photo =
                        face.and_then(|id| self.call(async |client| client.get_picture_path(&id, &small)).ok());
                    break;
                }
                _ if known.album.is_none() => known.album = Some(named),
                _ => {}
            }
            next = above(&item);
        }
        let library = own.library_id.clone();
        known.spoken = self
            .call(async |client| client.list_libraries().await)
            .ok()
            .and_then(|all| all.libraries.into_iter().find(|each| each.id == library))
            .is_some_and(|library| matches!(library.kind, LibraryKind::Audiobooks | LibraryKind::Podcasts));
        let large = GetPictureQuery { w: Some(1200), h: Some(1200), strict: None };
        known.cover = picture.and_then(|id| self.call(async |client| client.get_picture_path(&id, &large)).ok());
        // A server that says nothing of it leaves it to the app.
        known.max_speed = self
            .call(async |client| client.get_app_choices().await)
            .ok()
            .map(|choices| f64::from(choices.max_speed_percent) / 100.0)
            .filter(|fastest| *fastest >= 1.0);
        if known.spoken
            && watched
            && let Some(book) = own.parent_id.clone()
        {
            let query = ListItemsQuery {
                module: None,
                module_kind: None,
                library: None,
                kind: None,
                parent: Some(book),
                search: None,
                sort: None,
                descending: None,
                limit: Some(PAGE),
                cursor: None,
            };
            let chapters = self.call(async |client| client.list_items(&query).await);
            known.finished = chapters.map_or_else(
                |_| Vec::new(),
                |page| {
                    let done = |item: &Item| item.progress.as_ref().is_some_and(|progress| progress.watched);
                    page.items.into_iter().filter(done).map(|item| item.id).collect()
                },
            );
        }
        if !known.spoken {
            known.liked = self.is_liked(item, &own.title);
            if let Ok(links) = self.music_links(item) {
                let tied = links.tied.iter().find(|link| link.state != "refused");
                known.video =
                    tied.filter(|link| link.song_id == item).map(|link| (link.video_id.clone(), link.sync_ms));
                known.song = tied.filter(|link| link.video_id == item).map(|link| link.song_id.clone());
            }
        }
        Ok(known)
    }

    fn music_links(&self, item: &str) -> Result<MusicLinks, String> {
        self.call(async |client| client.get_music_links(item).await)
    }

    /// Titles that fit a rule, a sample of them.
    fn fitting(&self, rule: CollectionRule) -> Result<Vec<Item>, String> {
        let body = CollectionPreviewInput { rule };
        self.call(async |client| client.preview_collection_rule(&body).await).map(|preview| preview.items)
    }

    /// The server doesn't say of a title whether it is liked, but a list of what is liked can be asked for it.
    fn is_liked(&self, item: &str, title: &str) -> bool {
        let rule = CollectionRule { liked: Some(true), search: Some(title.to_owned()), ..no_rule() };
        self.fitting(rule).is_ok_and(|found| found.iter().any(|each| each.id == item))
    }

    pub fn like(&self, item: &str, liked: bool) -> Result<(), String> {
        let body = Reaction { value: i32::from(liked) };
        self.call(async |client| client.set_reaction(item, &body).await).map(drop)
    }

    /// Tells the server how long a song was listened to, and whether it was heard to its end or passed over.
    pub fn listened(&self, item: &str, seconds: f64, completed: bool) -> Result<(), String> {
        let body = ViewEvent { seconds: Some(seconds), completed: Some(completed), skipped: Some(!completed) };
        self.call(async |client| client.record_view(item, &body).await)
    }

    /// This person's playlists, by name: the lists filled by hand.
    pub fn playlists(&self) -> Result<Vec<(String, String)>, String> {
        let all = self.call(async |client| client.list_collections().await)?.collections;
        let mut mine: Vec<(String, String)> = all
            .into_iter()
            .filter(|list| list.mine && list.kind == CollectionKind::Manual && list.system.is_none())
            .map(|list| (list.id, list.name))
            .collect();
        mine.sort_by_key(|(_, name)| name.to_lowercase());
        Ok(mine)
    }

    pub fn add_to_playlist(&self, list: &str, items: Vec<String>) -> Result<(), String> {
        let body = CollectionTitles { items: Some(items), shows: None };
        self.call(async |client| client.add_to_collection(list, &body).await).map(drop)
    }

    pub fn new_playlist(&self, name: &str, items: Vec<String>) -> Result<(), String> {
        let body = CollectionInput {
            name: name.to_owned(),
            description: None,
            kind: Some(CollectionKind::Manual),
            shared: None,
            rule: None,
        };
        let made = self.call(async |client| client.create_collection(&body).await)?;
        self.add_to_playlist(&made.id, items)
    }

    /// Makes `to` the current entry of the queue, but only if `from` still is: of several devices that come to the end
    /// of a title together, the server takes the move from one, and the others are told that it was made.
    pub fn move_on(&self, from: &str, to: &str, version: i64) -> Result<Claimed, String> {
        let body = QueueCurrentInput { entry_id: to.to_owned() };
        let mut version = version;
        for _ in 0..5 {
            let query = SetQueueCurrentQuery { version: Some(version) };
            match self.attempt(async |client| client.set_queue_current(&query, &body).await) {
                Ok(queue) => return Ok(Claimed::Ours(Box::new(queue))),
                Err(Failed { status: 412, current: Some(current), .. }) => {
                    let there = current.items.iter().any(|entry| entry.entry_id == to);
                    if current.current.as_deref() != Some(from) || !there {
                        return Ok(Claimed::Theirs(current));
                    }
                    // Something else of the queue changed, and the move still means the same.
                    version = current.version;
                }
                Err(failed) => return Err(failed.words),
            }
        }
        Err("The queue is being changed on another device.".to_owned())
    }

    /// The song a station is made from: this one, or one of an artist's or an album's.
    pub(super) fn station_song(&self, item: &str) -> Result<String, String> {
        let mut found = self.call(async |client| client.get_item(item).await)?;
        // An artist holds albums, and an album songs.
        for _ in 0..3 {
            if found.kind == ItemKind::Track {
                return Ok(found.id);
            }
            let query = ListItemsQuery {
                library: None,
                kind: None,
                module: None,
                module_kind: None,
                parent: Some(found.id),
                search: None,
                sort: None,
                descending: None,
                limit: Some(PAGE),
                cursor: None,
            };
            let mut under = self.call(async |client| client.list_items(&query).await)?.items;
            under.retain(|item| matches!(item.kind, ItemKind::Track | ItemKind::Album));
            if under.is_empty() {
                break;
            }
            let chance = std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), item);
            found = under.swap_remove((chance % under.len() as u64) as usize);
        }
        Err("There is no song here to make a station from.".to_owned())
    }

    /// Every artist of every music library, which stand for all their songs.
    pub fn all_music(&self) -> Result<Vec<String>, String> {
        let libraries = self.call(async |client| client.list_libraries().await)?.libraries;
        let mut all = Vec::new();
        for library in libraries.into_iter().filter(|library| library.kind == LibraryKind::Music) {
            let mut cursor = None;
            loop {
                let query = ListItemsQuery {
                    library: Some(library.id.clone()),
                    kind: Some(ItemKind::Artist),
                    module: None,
                    module_kind: None,
                    parent: None,
                    search: None,
                    sort: None,
                    descending: None,
                    limit: Some(PAGE),
                    cursor: cursor.take(),
                };
                let page = self.call(async |client| client.list_items(&query).await)?;
                all.extend(page.items.into_iter().map(|item| item.id));
                cursor = page.next_cursor;
                if cursor.is_none() || all.len() >= MOST {
                    break;
                }
            }
        }
        if all.is_empty() { Err("There is no music here yet.".to_owned()) } else { Ok(all) }
    }
}

/// A rule that asks for nothing yet.
fn no_rule() -> CollectionRule {
    CollectionRule {
        libraries: None,
        library_types: None,
        genres: None,
        tags: None,
        search: None,
        artist: None,
        year_from: None,
        year_to: None,
        rating_min: None,
        runtime_min_sec: None,
        runtime_max_sec: None,
        watched: None,
        liked: None,
        added_within_days: None,
        sort: None,
        desc: None,
        limit: None,
        episodes: None,
    }
}
