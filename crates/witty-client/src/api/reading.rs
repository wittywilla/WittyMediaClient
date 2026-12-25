//! What the readers ask of the server: what a book is, its chapters and pages, where the person stopped, and their notes
//! and settings, which the module that reads the book keeps. The calls are the contract's (`getReader`, `getReaderPage`,
//! `getReaderChapter`, `searchReader`, `getProgress`, `saveProgress`) and the reader modules' own person routes.

use std::io::Read;

use bytes::Bytes;
use serde_json::{Map, Value, json};
use ureq::http::Request;
use witty_client_api::types::{GetReaderChapterQuery, ProgressInput, SearchReaderQuery};

use super::{Api, Failed, encode};
use crate::readers::{Entry, Hit, Note, Reading, Senses};

/// The largest book file that is held on this device to be read: a PDF, whose pages are drawn here.
const LARGEST_BOOK: u64 = 512 * 1024 * 1024;

const ODD: &str = "The server's answer can't be read. The server or this app may need an update.";

/// Why a book couldn't be opened.
#[derive(Clone, Debug, PartialEq)]
pub enum Closed {
    /// No reader for the format takes books apart: a module's own view may read it.
    NoReader(String),
    Failed(String),
}

fn read_as<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|error| {
        log::warn!("A reader's answer that can't be read: {error}");
        ODD.to_owned()
    })
}

/// A word of a query, with nothing left that means something in an address.
fn word(text: &str) -> String {
    encode(text).replace('/', "%2F")
}

fn own(module: &str, rest: &str) -> String {
    format!("/api/v2/modules/{}/reader/{rest}", encode(module))
}

impl Api {
    /// What a book or comic is made of, and which module reads it.
    pub fn reading(&self, item: &str) -> Result<Reading, Closed> {
        let said = self.attempt(async |client| client.get_reader(item).await).map_err(|failed: Failed| match failed
            .status
        {
            404 => Closed::NoReader(failed.words),
            _ => Closed::Failed(failed.words),
        })?;
        let entry = |entry: witty_client_api::types::ReaderEntry| Entry { title: entry.title, href: entry.href };
        Ok(Reading {
            format: said.format,
            title: said.title,
            module: said.module,
            pages: said.pages.and_then(|pages| usize::try_from(pages).ok()),
            spine: said.spine.unwrap_or_default(),
            toc: said.toc.unwrap_or_default().into_iter().map(entry).collect(),
            words: said
                .words
                .unwrap_or_default()
                .into_iter()
                .map(|words| u64::try_from(words).unwrap_or_default())
                .collect(),
            author: said.author,
            language: said.language,
            direction: said.direction,
        })
    }

    /// Where the person stopped: the book's own number, a comic's page or a chapter and how far into it.
    pub fn place(&self, item: &str) -> Result<f64, String> {
        let progress = self.call(async |client| client.get_progress(item).await)?;
        Ok(progress.position_ms as f64 / 1000.0)
    }

    /// Keeps where the person is. `done` once the end was reached.
    pub fn save_place(&self, item: &str, place: f64, done: bool) -> Result<(), String> {
        let body = ProgressInput {
            position_ms: (place * 1000.0).round() as i64,
            watched: done.then_some(true),
            paused: None,
            made_at: None,
        };
        self.call(async |client| client.save_progress(item, &body).await)
    }

    /// A page of a comic, as the picture it is.
    pub fn book_page(&self, item: &str, page: usize) -> Result<Vec<u8>, String> {
        let path = self.call(async |client| client.get_reader_page_path(item, &page.to_string()))?;
        self.read(&path).map(|bytes| bytes.to_vec())
    }

    /// A chapter of a book as HTML, or a picture a chapter names.
    pub fn book_part(&self, item: &str, path: &str) -> Result<Vec<u8>, String> {
        let query = GetReaderChapterQuery { path: path.to_owned() };
        let address = self.call(async |client| client.get_reader_chapter_path(item, &query))?;
        self.read(&address).map(|bytes| bytes.to_vec())
    }

    pub fn search_book(&self, item: &str, words: &str) -> Result<Vec<Hit>, String> {
        let query = SearchReaderQuery { q: words.to_owned() };
        let found = self.call(async |client| client.search_reader(item, &query).await)?;
        let hit = |hit: witty_client_api::types::ReaderHit| Hit {
            chapter: usize::try_from(hit.chapter).unwrap_or_default(),
            snippet: hit.snippet,
            quote: hit.quote,
            prefix: hit.prefix,
        };
        Ok(found.hits.into_iter().map(hit).collect())
    }

    /// Where the book's own file is.
    fn book_address(&self, item: &str) -> Result<String, String> {
        self.call(async |client| client.get_item_file_path(item)).map(|path| self.url(&path))
    }

    /// The book's own file, whole.
    pub fn book_file(&self, item: &str) -> Result<Vec<u8>, String> {
        let mut request = self.transfer_agent().get(self.book_address(item)?);
        if let Some(token) = self.token() {
            request = request.header("Authorization", format!("Bearer {}", token.expose()));
        }
        let answer = request.call().map_err(|error| {
            log::warn!("The book's file didn't come: {error}");
            "The book's file couldn't be had from the server.".to_owned()
        })?;
        if !answer.status().is_success() {
            return Err(format!("The server wouldn't give the book's file ({}).", answer.status()));
        }
        let mut bytes = Vec::new();
        let read = answer.into_body().into_reader().take(LARGEST_BOOK + 1).read_to_end(&mut bytes);
        read.map_err(|_| "The book's file broke off while it was loading.".to_owned())?;
        if bytes.len() as u64 > LARGEST_BOOK {
            return Err("This book is too large to read on this device.".into());
        }
        Ok(bytes)
    }

    /// Whether the book's file is a PDF, by how it starts.
    pub fn is_pdf(&self, item: &str) -> bool {
        let Ok(address) = self.book_address(item) else { return false };
        let mut request = self.transfer_agent().get(address);
        if let Some(token) = self.token() {
            request = request.header("Authorization", format!("Bearer {}", token.expose()));
        }
        let mut start = Vec::new();
        let answer = request.header("Range", "bytes=0-1023").call().ok().filter(|answer| answer.status().is_success());
        answer.is_some_and(|answer| {
            let read = answer.into_body().into_reader().take(1024).read_to_end(&mut start);
            read.is_ok() && start.windows(5).any(|part| part == b"%PDF-")
        })
    }

    /// What an item is called, when the server says.
    pub fn title_of(&self, item: &str) -> String {
        self.call(async |client| client.get_item(item).await).map(|item| item.title).unwrap_or_default()
    }

    /// Whether an item is a book that is listened to.
    pub fn is_audiobook(&self, item: &str) -> bool {
        self.is_kind(item, &["audiobook", "track"])
    }

    /// Whether it is read, not played.
    pub fn is_read(&self, item: &str) -> bool {
        self.is_kind(item, &["book", "comic"])
    }

    fn is_kind(&self, item: &str, kinds: &[&str]) -> bool {
        let answer = self.call(async |client| client.get_item(item).await);
        answer.ok().and_then(|item| serde_json::to_value(item).ok()).is_some_and(|item| {
            item.get("kind").and_then(serde_json::Value::as_str).is_some_and(|kind| kinds.contains(&kind))
        })
    }

    /// The person's bookmarks, highlights and notes in a book.
    pub fn book_notes(&self, module: &str, item: &str) -> Result<Vec<Note>, String> {
        #[derive(serde::Deserialize)]
        struct Notes {
            annotations: Vec<Note>,
        }
        let bytes = self.read(&own(module, &format!("{}/annotations", word(item))))?;
        read_as::<Notes>(&bytes).map(|kept| kept.annotations)
    }

    pub fn add_note(&self, module: &str, item: &str, note: &Note) -> Result<Note, String> {
        #[derive(serde::Deserialize)]
        struct Added {
            annotation: Note,
        }
        let body = json!({"kind": note.kind, "chapter": note.chapter, "pos": note.pos, "quote": note.quote,
            "prefix": note.prefix, "suffix": note.suffix, "color": note.color, "note": note.note});
        let bytes = self.send_json("POST", &own(module, &format!("{}/annotations", word(item))), &body)?;
        read_as::<Added>(&bytes).map(|added| added.annotation)
    }

    /// Changes a note's colour and words.
    pub fn change_note(&self, module: &str, item: &str, note: &Note) -> Result<(), String> {
        let body = json!({"color": note.color, "note": note.note});
        self.send_json("PUT", &own(module, &format!("{}/annotations/{}", word(item), note.id)), &body).map(drop)
    }

    pub fn remove_note(&self, module: &str, item: &str, id: i64) -> Result<(), String> {
        let request = Request::builder().method("DELETE");
        let address = own(module, &format!("{}/annotations/{id}", word(item)));
        self.exchange(request.uri(address), Bytes::new()).map(drop)
    }

    /// The person's reader settings, and whether the reader has a dictionary.
    pub fn reader_settings(&self, module: &str) -> Result<(Map<String, Value>, bool), String> {
        #[derive(serde::Deserialize)]
        struct Settings {
            #[serde(default)]
            values: Map<String, Value>,
            #[serde(default)]
            define: bool,
        }
        let bytes = self.read(&own(module, "settings"))?;
        read_as::<Settings>(&bytes).map(|settings| (settings.values, settings.define))
    }

    pub fn keep_reader_settings(&self, module: &str, values: &Map<String, Value>) -> Result<(), String> {
        self.send_json("PUT", &own(module, "settings"), &json!({"values": values})).map(drop)
    }

    /// What a word means, as the reader's dictionary has it.
    pub fn define(&self, module: &str, what: &str) -> Result<Vec<Senses>, String> {
        #[derive(serde::Deserialize)]
        struct Found {
            definitions: Vec<Senses>,
        }
        let bytes = self.read(&own(module, &format!("define?word={}", word(what))))?;
        read_as::<Found>(&bytes).map(|found| found.definitions)
    }
}

/// The table of contents as the server gives it: each title is set in by two spaces for every level.
pub fn level(entry: &Entry) -> (usize, &str) {
    let title = entry.title.trim_start_matches(' ');
    ((entry.title.len() - title.len()) / 2, title.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_says_how_deep_it_is_and_an_address_holds_no_stray_signs() {
        let entry = Entry { title: "    The Lamp ".into(), href: String::new() };
        assert_eq!(level(&entry), (2, "The Lamp"));
        assert_eq!(word("text/ch 1.xhtml#a&b"), "text%2Fch%201.xhtml%23a%26b");
        assert_eq!(own("madeup", "settings"), "/api/v2/modules/madeup/reader/settings");
    }
}
