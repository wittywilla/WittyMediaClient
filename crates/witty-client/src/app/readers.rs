//! What the app does for the readers (`crate::readers`): opening a book, bringing its chapters and pages, the keys,
//! presses and fingers, and keeping the place, the notes and the settings.

use std::collections::HashMap;

use image::ImageReader;
use serde_json::Value;
use witty_paint::{Pictures, Pixmap};
use witty_scene::Role;
use witty_shell::{Button, Key, NamedKey};

use witty_client_api::types::{AlbumExtra, MusicExtraKind};

use super::*;
use crate::api::{Closed, extras, level};
use crate::modview::decode as plain;
use crate::readers::sheet::{self, Line};
use crate::readers::{
    self, Arrived, Body, Foot, Hit, Note, Opening, PAGE, Panel, Reader, Reading, SLIDER, book, comic, pdf,
};

/// A page is never drawn from more dots than this: a phone has little room, and no screen shows more.
const MOST_DOTS: f32 = if cfg!(any(target_os = "android", any(target_os = "ios", target_os = "visionos"), target_os = "tvos", vega)) { 4.0e6 } else { 8.0e6 };
/// The field words are looked for with, and the one a note is written in.
const QUERY: &str = "reader/query";
const NOTE: &str = "reader/note-words";
/// A setting that is changed step by step is kept once it has stopped.
const KEEP_LOOK: Duration = Duration::from_millis(900);

/// What a reader of a file beside an album is called, as it is no title of the server's.
const EXTRA: &str = "extra:";

/// Writes a file from beside an album into the app's folder, for the device to open. Its name there is the app's own,
/// with an ending from the few that only show something: a file of the server's is never run.
fn hand_over(folder: &std::path::Path, file: &AlbumExtra, bytes: &[u8]) -> Result<std::path::PathBuf, String> {
    let ending = match file.kind {
        MusicExtraKind::Text => "txt",
        MusicExtraKind::Picture => {
            let name = file.name.to_ascii_lowercase();
            ["jpg", "jpeg", "png", "webp", "gif"]
                .into_iter()
                .find(|ending| name.rsplit_once('.').is_some_and(|(_, last)| last == *ending))
                .ok_or("This picture is of a kind that isn't opened.")?
        }
        MusicExtraKind::Booklet => "pdf",
        MusicExtraKind::Unknown => return Err("This kind of file isn't opened.".into()),
    };
    // The one before goes.
    let _ = std::fs::remove_dir_all(folder);
    let to = folder.join(format!("album-extra.{ending}"));
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&to, bytes))
        .map_err(|error| format!("The file couldn't be written: {error}"))?;
    Ok(to)
}

#[cfg(not(any(target_os = "android", any(target_os = "ios", target_os = "visionos"), target_os = "tvos", vega)))]
fn show(file: &std::path::Path) -> Result<(), String> {
    witty_shell::system::open_link(&file.to_string_lossy())
}

#[cfg(target_os = "android")]
fn show(file: &std::path::Path) -> Result<(), String> {
    let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    match crate::system::android::give(&file.to_string_lossy(), &name, true) {
        true => Ok(()),
        false => Err("The system couldn't be asked to open the file.".into()),
    }
}

#[cfg(any(target_os = "ios", target_os = "visionos"))]
fn show(file: &std::path::Path) -> Result<(), String> {
    witty_shell::system::share_file(file)
}

#[cfg(any(target_os = "tvos", vega))]
fn show(_: &std::path::Path) -> Result<(), String> {
    Err("This device can't open that file.".into())
}

/// `/read/<item>`.
fn route(to: &str) -> Option<String> {
    let item = to.split('?').next()?.strip_prefix("/read/")?;
    (!item.is_empty() && !item.contains('/')).then(|| plain(item))
}

/// Everything a book opens with, asked for in one go.
fn open(api: &Api, item: &str) -> Arrived {
    // Nothing opens for a profile whose limits can't be read. What is above the profile's age for books, the server
    // then refuses, call by call.
    if let Err(failed) = api.limits() {
        log::warn!("What this profile may read couldn't be checked: {}", failed.words);
        let words = "What this profile may read couldn't be checked, so the book stays closed.".to_owned();
        return Arrived::Opened(Err(Closed::Failed(words)));
    }
    let mut reading = match api.reading(item) {
        Ok(reading) => reading,
        Err(Closed::NoReader(_)) if api.is_audiobook(item) => return Arrived::Listen,
        // No module takes this one apart: a PDF's pages are drawn here.
        Err(Closed::NoReader(_)) if api.is_pdf(item) => Reading { format: "pdf".into(), ..Reading::default() },
        Err(closed) => return Arrived::Opened(Err(closed)),
    };
    let mut pdf = None;
    if reading.pages.is_none() && reading.spine.is_empty() {
        if !reading.format.eq_ignore_ascii_case("pdf") && !api.is_pdf(item) {
            let words = "Nothing on this server reads this kind of book.".to_owned();
            return Arrived::Opened(Err(Closed::NoReader(words)));
        }
        match api.book_file(item).and_then(pdf::Document::open) {
            Ok(document) => pdf = Some(Arc::new(document)),
            Err(words) => return Arrived::Opened(Err(Closed::Failed(words))),
        }
    }
    if reading.title.is_empty() {
        reading.title = api.title_of(item);
    }
    // A book can be read without any of these: what is missing is said when it is used.
    let place = api.place(item).unwrap_or_else(|words| {
        log::warn!("The place in the book didn't come: {words}");
        0.0
    });
    let (mut notes, mut values, mut define) = (Vec::new(), serde_json::Map::new(), false);
    if !reading.module.is_empty() {
        notes = api.book_notes(&reading.module, item).unwrap_or_default();
        (values, define) = api.reader_settings(&reading.module).unwrap_or_default();
    }
    let paged = reading.pages.is_some() && !reading.module.is_empty();
    let usual = if paged { api.view_settings(&reading.module).unwrap_or_default() } else { serde_json::Map::new() };
    Arrived::Opened(Ok(Box::new(Opening { reading, place, notes, values, define, usual, pdf })))
}

/// A chapter with the pictures it shows. A picture that doesn't come is said on the page, and stops nothing.
fn chapter(api: &Api, item: &str, path: &str) -> Result<book::Chapter, String> {
    use base64::Engine;
    let bytes = api.book_part(item, path)?;
    let words = book::text::Words::read(&String::from_utf8_lossy(&bytes));
    let (mut sizes, mut pictures) = (HashMap::new(), HashMap::new());
    for block in &words.blocks {
        let book::text::Kind::Picture { src, .. } = &block.kind else { continue };
        if sizes.contains_key(src) {
            continue;
        }
        let file = if let Some(path) = src.strip_prefix("wkres:") {
            api.book_part(item, &plain(path)).ok()
        } else {
            src.strip_prefix("data:").and_then(|data| data.split_once(";base64,")).and_then(|(_, data)| {
                base64::engine::general_purpose::STANDARD.decode(data.trim()).ok()
            })
        };
        if let Some(file) = file
            && let Some(size) = size_of(&file)
        {
            sizes.insert(src.clone(), size);
            pictures.insert(src.clone(), Arc::new(file));
        }
    }
    Ok(book::Chapter { words, sizes, pictures })
}

fn size_of(file: &[u8]) -> Option<(u32, u32)> {
    ImageReader::new(std::io::Cursor::new(file)).with_guessed_format().ok()?.into_dimensions().ok()
}

/// A piece of a page, no larger than it is shown.
fn piece(picture: &image::DynamicImage, (at, of): (usize, usize), width: u32, height: u32) -> Option<Arc<Pixmap>> {
    use image::{GenericImageView, imageops};
    let (wide, high) = picture.dimensions();
    let edge = |at: usize| (u64::from(high) * at as u64 / of as u64) as u32;
    let (top, long) = (edge(at), (edge(at + 1) - edge(at)).max(1));
    let fill = (width as f32 / wide as f32).max(height as f32 / long as f32).min(1.0);
    let fill = fill.min((MOST_DOTS / (wide as f32 * long as f32)).sqrt());
    let side = |side: u32| (side as f32 * fill).ceil().max(1.0) as u32;
    let part = picture.view(0, top, wide, long).to_image();
    let part = if fill < 1.0 {
        imageops::resize(&part, side(wide), side(long), imageops::FilterType::Triangle)
    } else {
        part
    };
    Pictures::from_rgba(part.width(), part.height(), &part)
}

impl Client {
    fn reader(&mut self) -> Option<&mut Reader> {
        match &mut self.screen {
            Screen::Reader(reader) => Some(reader),
            _ => None,
        }
    }

    /// Only the page of a book takes the keys.
    pub(super) fn reader_bare(&self) -> bool {
        matches!(&self.screen, Screen::Reader(reader) if reader.bare())
    }

    pub(super) fn reader_route(&mut self, to: &str) -> bool {
        for (route, song) in [(extras::ROUTE, false), (extras::SONG_ROUTE, true)] {
            if let Some(rest) = to.strip_prefix(route) {
                self.open_extra(rest, song);
                return true;
            }
        }
        let Some(item) = route(to) else { return false };
        let Some(api) = self.api.clone() else { return true };
        self.reader_leave();
        self.screen = Screen::Reader(Box::new(Reader::open(&item)));
        self.work.start(move || {
            let arrived = open(&api, &item);
            Done::Reader(item, Box::new(arrived))
        });
        true
    }

    /// A file beside an album or a `song`: a PDF is read here, anything else is handed to the device to open.
    fn open_extra(&mut self, rest: &str, song: bool) {
        let (Some(api), Some((album, name))) = (self.api.clone(), rest.split_once('/')) else { return };
        let (album, name) = (album.to_owned(), plain(name));
        let had = move |api: &Api, id: &str, name: &str| {
            if song { api.song_extra(id, name) } else { api.album_extra(id, name) }
        };
        if name.to_ascii_lowercase().ends_with(".pdf") {
            self.reader_leave();
            let item = format!("{EXTRA}{album}/{name}");
            self.screen = Screen::Reader(Box::new(Reader::open(&item)));
            self.work.start(move || {
                let arrived = Arrived::Opened(
                    had(&api, &album, &name)
                        .and_then(|(_, bytes)| pdf::Document::open(bytes))
                        .map(|document| {
                            Box::new(Opening {
                                reading: Reading { format: "pdf".into(), title: name, ..Reading::default() },
                                place: 0.0,
                                notes: Vec::new(),
                                values: Default::default(),
                                define: false,
                                usual: Default::default(),
                                pdf: Some(Arc::new(document)),
                            })
                        })
                        .map_err(Closed::Failed),
                );
                Done::Reader(item, Box::new(arrived))
            });
            return;
        }
        let Some(folder) = self.folder.as_ref().map(|folder| folder.join("extras")) else { return };
        self.work.start(move || {
            let opened = had(&api, &album, &name).and_then(|(file, bytes)| hand_over(&folder, &file, &bytes));
            Done::HandOver(opened)
        });
    }

    /// The file is written: the device is asked to open it from here, as a share sheet is only shown from the main thread.
    pub(super) fn handed_over(&mut self, written: Result<std::path::PathBuf, String>, ask: &mut Ask) {
        let opened = written.and_then(|file| show(&file)).map(|()| "Opened on this device".to_owned());
        self.paged(paging::Arrived::Changed(opened), ask);
    }

    /// What a job for the reader brought. What is for a book that was closed since is nobody's.
    pub(super) fn reader_arrived(&mut self, item: &str, arrived: Arrived, ask: &mut Ask) {
        if let Arrived::Kept(Err(words)) | Arrived::Noted(Err(words)) = &arrived {
            self.reader_says(&format!("That couldn't be kept. {words}"), true, ask);
        }
        let Some(reader) = self.reader().filter(|reader| reader.item == item) else { return };
        match arrived {
            Arrived::Listen => {
                let item = item.to_owned();
                self.settle();
                return self.play(item, true, None);
            }
            Arrived::Opened(Ok(opening)) => reader.opened(*opening),
            Arrived::Opened(Err(Closed::NoReader(words) | Closed::Failed(words))) => reader.body = Body::Closed(words),
            Arrived::Chapter(at, result) => {
                if let Body::Book(book) = &mut reader.body {
                    book.asked.remove(&at);
                    book.chapters.insert(at, result);
                }
            }
            Arrived::Page(at, result) => {
                if let Body::Comic(comic) = &mut reader.body {
                    if let Err(words) = &result {
                        log::warn!("Page {at} didn't come: {words}");
                    }
                    comic.arrived(at, result.ok());
                }
            }
            Arrived::Found(words, result) => {
                if reader.asked.as_deref() == Some(words.as_str()) {
                    reader.found = Some(result);
                }
            }
            Arrived::Noted(Ok(note)) => reader.notes.push(note),
            Arrived::Defined(word, result) => {
                if reader.query_word().as_deref() == Some(word.as_str()) {
                    reader.meaning = Some(result);
                }
            }
            Arrived::Noted(Err(_)) | Arrived::Kept(_) => {}
        }
        self.reader_tend();
    }

    fn reader_says(&mut self, words: &str, bad: bool, ask: &mut Ask) {
        ask.announce(words);
        self.toast = Some((words.to_owned(), bad, Instant::now() + TOAST));
        ask.refresh();
    }

    /// Asks for the chapters and pages that are to be ready, and notes that the place has changed.
    fn reader_tend(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let mut jobs: Vec<Box<dyn FnOnce() -> Arrived + Send>> = Vec::new();
        let Some(reader) = self.reader() else { return };
        reader.moved(Instant::now());
        let item = reader.item.clone();
        match &mut reader.body {
            Body::Book(book) => {
                for at in book.wanted() {
                    let (api, item, path) = (api.clone(), item.clone(), reader.reading.spine[at].clone());
                    jobs.push(Box::new(move || Arrived::Chapter(at, chapter(&api, &item, &path).map(Arc::new))));
                }
            }
            Body::Comic(comic) => {
                for at in comic.wanted() {
                    let (api, item, shelf) = (api.clone(), item.clone(), Arc::clone(&reader.shelf));
                    jobs.push(Box::new(move || {
                        let size = shelf.file(&api, &item, at, true).and_then(|file| {
                            size_of(&file).ok_or_else(|| "This page's picture is of a kind that can't be read.".to_owned())
                        });
                        Arrived::Page(at, size)
                    }));
                }
            }
            _ => {}
        }
        for job in jobs {
            let item = item.clone();
            self.work.start(move || Done::Reader(item, Box::new(job())));
        }
    }

    /// A picture of the reader's is seen. `false` when it isn't the reader's.
    pub(super) fn reader_picture(&mut self, url: &str, width: u32, height: u32) -> bool {
        if !url.starts_with(readers::LOCAL) {
            return false;
        }
        let (Some(api), Screen::Reader(reader)) = (self.api.clone(), &self.screen) else { return true };
        let name = url.to_owned();
        if let (Some((at, src)), Body::Book(book)) = (book::asked(url), &reader.body) {
            let file = book.chapters.get(&at).and_then(|chapter| chapter.as_ref().ok()?.pictures.get(src).cloned());
            if let Some(file) = file {
                self.work.start(move || Done::Picture(name, decode(&file, width, height)));
            }
        } else if let Some((page, at, of)) = comic::asked(url) {
            let (item, shelf, pdf) = (reader.item.clone(), Arc::clone(&reader.shelf), reader.pdf.clone());
            // The small pictures of a whole comic don't push the pages that are read off the shelf.
            let small = url.contains("/thumb/");
            self.work.start(move || {
                let picture = match pdf {
                    Some(pdf) if of == 1 => pdf.draw(page, width, height),
                    Some(pdf) => pdf.draw(page, width, height * of as u32).and_then(|page| cut(&page, at, of)),
                    None => shelf.file(&api, &item, page, !small).ok().and_then(|file| {
                        if small { decode(&file, width, height) } else {
                            piece(&*shelf.picture(page, &file)?, (at, of), width, height)
                        }
                    }),
                };
                Done::Picture(name, picture)
            });
        }
        true
    }

    /// Keeps the place now, when it has changed: on leaving the book, and when the app is put away.
    pub(super) fn reader_save(&mut self) {
        let Some(api) = self.api.clone() else { return };
        // A booklet has no place the server keeps.
        let Some(reader) = self.reader().filter(|reader| !reader.item.starts_with(EXTRA)) else { return };
        reader.moved(Instant::now());
        let item = reader.item.clone();
        let look = reader.settings_at.take().map(|_| (reader.reading.module.clone(), reader.values.clone()));
        if let Some((place, done)) = reader.take_place() {
            let (api, item) = (api.clone(), item.clone());
            self.work.start(move || {
                let kept = api.save_place(&item, place, done);
                Done::Reader(item, Box::new(Arrived::Kept(kept)))
            });
        }
        if let Some((module, values)) = look.filter(|(module, _)| !module.is_empty()) {
            self.work.start(move || {
                let kept = api.keep_reader_settings(&module, &values);
                Done::Reader(item, Box::new(Arrived::Kept(kept)))
            });
        }
    }

    /// The app ends: the place is kept before it does.
    pub(super) fn reader_closing(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let Some(reader) = self.reader().filter(|reader| !reader.item.starts_with(EXTRA)) else { return };
        reader.moved(Instant::now());
        if let Some((place, done)) = reader.take_place()
            && let Err(words) = api.save_place(&reader.item, place, done)
        {
            log::warn!("The place in the book wasn't kept: {words}");
        }
    }

    fn reader_leave(&mut self) {
        self.reader_save();
    }

    /// Back in a reader: what is open over the page closes, and then the book.
    pub(super) fn reader_back(&mut self) -> bool {
        let Some(reader) = self.reader() else { return false };
        if reader.close_one() {
            return true;
        }
        self.reader_leave();
        self.settle();
        // The page under it says how far the book is read.
        self.changed();
        true
    }

    pub(super) fn reader_alarm(&self) -> Option<Instant> {
        match &self.screen {
            Screen::Reader(reader) => reader.keep_at.into_iter().chain(reader.settings_at).min(),
            _ => None,
        }
    }

    pub(super) fn reader_wake(&mut self, now: Instant) {
        if self.reader_alarm().is_some_and(|due| due <= now) {
            self.reader_save();
        }
    }

    fn reader_turn(&mut self, on: bool, ask: &mut Ask) {
        let Some(reader) = self.reader() else { return };
        let turned = match &mut reader.body {
            Body::Book(book) => book.turn(on),
            Body::Comic(comic) => comic.turn(on),
            _ => return,
        };
        self.reader_turned(turned, on, ask);
    }

    fn reader_turned(&mut self, turned: bool, on: bool, ask: &mut Ask) {
        if turned {
            self.reader_tend();
        } else if on {
            if let Some(reader) = self.reader() {
                reader.moved(Instant::now());
            }
            self.reader_says("This is the end.", false, ask);
        } else {
            self.reader_says("This is the start.", false, ask);
        }
        ask.refresh();
    }

    /// The keys of the page, and what is typed in a panel's field.
    pub(super) fn reader_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let Some(reader) = self.reader() else { return false };
        match event {
            Event::Hidden => {
                self.reader_save();
                return false;
            }
            Event::Type(field, words) => {
                let Some(typed) = reader.field(*field) else { return false };
                typed.push_str(words);
                return true;
            }
            Event::Erase(field) => {
                let Some(typed) = reader.field(*field) else { return false };
                typed.pop();
                return true;
            }
            _ => {}
        }
        if !reader.bare() {
            // A slider of the menu isn't reached with arrows: these go by a tenth.
            return false;
        }
        let from_right = reader.reading.direction.as_deref() == Some("rtl");
        match (&mut reader.body, event) {
            (Body::Book(book), Event::Left | Event::Right | Event::Up | Event::Down) if book.pick.is_some() => {
                match event {
                    Event::Left => book.move_pick(-1, 0),
                    Event::Right => book.move_pick(1, 0),
                    Event::Up => book.move_pick(0, -1),
                    _ => book.move_pick(0, 1),
                }
                let words = book.chosen().map(|note| note.quote).unwrap_or_default();
                ask.announce(words);
            }
            (Body::Book(book), Event::Up | Event::Down) if book.pages == book::Pages::Scroll => {
                let by = if *event == Event::Down { 120.0 } else { -120.0 };
                let turned = book.scroll_by(by);
                self.reader_turned(turned, by > 0.0, ask);
            }
            (Body::Book(_), Event::Left) => self.reader_turn(from_right, ask),
            (Body::Book(_), Event::Right) => self.reader_turn(!from_right, ask),
            (Body::Book(_), Event::Up) => self.reader_turn(false, ask),
            (Body::Book(_), Event::Down) => self.reader_turn(true, ask),
            (Body::Comic(comic), Event::Left | Event::Right | Event::Up | Event::Down) => {
                let (dx, dy) = match event {
                    Event::Left => (-1, 0),
                    Event::Right => (1, 0),
                    Event::Up => (0, -1),
                    _ => (0, 1),
                };
                let turned = comic.arrow(dx, dy).is_some();
                let on = if dx != 0 { (dx > 0) != comic.right_to_left || comic.mode == comic::Mode::Strip && dx > 0 } else { dy > 0 };
                self.reader_turned(turned, on, ask);
            }
            (_, Event::Button(Button::RightTrigger)) => self.reader_turn(true, ask),
            (_, Event::Button(Button::LeftTrigger)) => self.reader_turn(false, ask),
            (_, Event::Key { key: Key::Named(NamedKey::PageDown), .. }) => self.reader_turn(true, ask),
            (_, Event::Key { key: Key::Named(NamedKey::PageUp), .. }) => self.reader_turn(false, ask),
            (_, Event::Key { key: Key::Named(NamedKey::Home), .. }) => return self.reader_act("first", ask),
            (_, Event::Key { key: Key::Named(NamedKey::End), .. }) => return self.reader_act("last", ask),
            (_, Event::Key { key: Key::Named(NamedKey::ContextMenu), .. }) => return self.reader_act("menu", ask),
            // OK on a page that is being read brings the menu: a remote may have no other button for it.
            (_, Event::PlayPause) => return self.reader_act("menu", ask),
            (Body::Book(_), Event::Context(_)) => {
                let (x, y) = self.pointing;
                return self.reader_pick(x, y, ask);
            }
            (_, Event::Key { key: Key::Char(letter), ctrl: false, .. }) => {
                let part = match letter {
                    '+' | '=' => "zoom-in",
                    '-' | '_' => "zoom-out",
                    '0' => "fit-again",
                    'b' => "bookmark",
                    't' => "contents",
                    '/' => "search",
                    'n' => "notes",
                    'm' => "menu",
                    _ => return false,
                };
                return self.reader_act(part, ask);
            }
            _ => return false,
        }
        true
    }

    /// Chooses the word at a place, when there is one.
    fn reader_pick(&mut self, x: f32, y: f32, ask: &mut Ask) -> bool {
        let Some(Reader { body: Body::Book(book), .. }) = self.reader() else { return false };
        let Some(word) = book.word_at(x, y) else { return false };
        book.pick = Some(book::Pick { from: word.clone(), to: word, fixed: true });
        self.reader_says("Press the last word to choose more, or this one again for what can be done.", false, ask);
        true
    }

    /// A press or a tap on the page: at its sides it turns, in the middle it opens the menu.
    pub(super) fn reader_pointed(&mut self, id: NodeId, (x, y): (f32, f32), ask: &mut Ask) -> bool {
        let size = self.viewport.as_ref().map_or((1.0, 1.0), |viewport| viewport.size);
        let insets = self.viewport.as_ref().map(|viewport| viewport.insets).unwrap_or_default();
        let letters = self.viewport.as_ref().map_or(17.0, readers::letters);
        let Some(reader) = self.reader() else { return false };
        if id == NodeId::of(SLIDER) {
            let pad = letters * 0.8;
            let wide = size.0 - insets.left - insets.right - pad * 2.0;
            let share = f64::from((x - insets.left - pad) / wide.max(1.0)).clamp(0.0, 1.0);
            self.reader_go_far(share, ask);
            return true;
        }
        if id != NodeId::of(PAGE) {
            return false;
        }
        if !reader.bare() {
            (reader.menu, reader.panel) = (false, None);
            ask.refresh();
            return true;
        }
        let from_right = match &reader.body {
            Body::Comic(comic) => comic.right_to_left && comic.mode != comic::Mode::Strip,
            _ => reader.reading.direction.as_deref() == Some("rtl"),
        };
        if let Body::Book(book) = &mut reader.body {
            if book.onward_at(y) {
                let turned = book.turn_chapter(true);
                self.reader_turned(turned, true, ask);
                return true;
            }
            let word = book.word_at(x, y);
            if let Some(pick) = &mut book.pick {
                match word {
                    // The same word again, or one that is chosen already: what can be done with them.
                    Some(word) if pick.range().contains(&word.start) => reader.panel = Some(Panel::Chosen),
                    Some(word) => (pick.to, pick.fixed) = (word, true),
                    None => book.pick = None,
                }
                ask.refresh();
                return true;
            }
            if let Some(link) = book.link_at(x, y) {
                self.reader_link(&link, ask);
                return true;
            }
            if let Some(id) = word.and_then(|word| book.mark_at(&word)) {
                return self.reader_act(&format!("note-edit/{id}"), ask);
            }
        }
        let third = x / size.0.max(1.0);
        let scrolls = matches!(&reader.body, Body::Book(book) if book.pages == book::Pages::Scroll)
            || matches!(&reader.body, Body::Comic(comic) if comic.mode == comic::Mode::Strip);
        if scrolls || (0.3..0.7).contains(&third) || matches!(reader.body, Body::Opening | Body::Closed(_)) {
            return self.reader_act("menu", ask);
        }
        self.reader_turn((third >= 0.7) != from_right, ask);
        true
    }

    fn reader_link(&mut self, link: &str, ask: &mut Ask) {
        if link.starts_with("http://") || link.starts_with("https://") || link.starts_with("mailto:") {
            ask.open_link(link);
            return;
        }
        let Some(reader) = self.reader() else { return };
        let to = reader.goes_to(link).or_else(|| reader.goes_to(&plain(link)));
        if let (Some((chapter, anchor)), Body::Book(book)) = (to, &mut reader.body) {
            book.go(chapter, anchor.map_or(book::Target::Offset(0), book::Target::Anchor));
            self.reader_tend();
        }
        ask.refresh();
    }

    fn reader_go_far(&mut self, share: f64, ask: &mut Ask) {
        let Some(reader) = self.reader() else { return };
        match &mut reader.body {
            Body::Book(book) => book.go_far(share, &reader.reading.words),
            Body::Comic(comic) => comic.go((share * comic.count().saturating_sub(1) as f64).round() as usize),
            _ => {}
        }
        self.reader_tend();
        ask.refresh();
    }

    /// The page scrolled. `true` when the scene is to be made again.
    pub(super) fn reader_scrolled(&mut self, scene: &Scene) -> bool {
        let Some(reader) = self.reader().filter(|reader| reader.panel.is_none()) else { return false };
        let find = |name: &str| scene.scrollers.iter().find(|one| one.id == NodeId::of(name)).map(|one| one.offset);
        match &mut reader.body {
            Body::Book(book) => {
                if let Some(offset) = find("reader/scroll") {
                    book.scrolled(offset);
                }
            }
            Body::Comic(comic) => {
                if let Some(offset) = find("reader/strip") {
                    comic.scrolled(offset);
                }
            }
            _ => {}
        }
        self.reader_tend();
        false
    }

    /// Two fingers, or the wheel with Control held: a comic grows around them, a book's letters do.
    pub(super) fn reader_pinched(&mut self, by: f32, at: (f32, f32)) -> bool {
        match self.reader().filter(|reader| reader.bare()).map(|reader| &mut reader.body) {
            Some(Body::Comic(comic)) => {
                comic.zoom_by(by, Some(at));
                true
            }
            _ => false,
        }
    }

    pub(super) fn reader_drag(&mut self, dx: f32, dy: f32) -> bool {
        match self.reader().filter(|reader| reader.bare()).map(|reader| &mut reader.body) {
            Some(Body::Comic(comic)) => comic.pan_by(dx, dy),
            _ => false,
        }
    }

    /// The wheel where nothing scrolls: it pans what is larger than the screen, and turns the page.
    pub(super) fn reader_wheeled(&mut self, dx: f32, dy: f32, ask: &mut Ask) -> bool {
        let Some(reader) = self.reader().filter(|reader| reader.bare()) else { return false };
        if let Body::Comic(comic) = &mut reader.body
            && (comic.pan_by(-dx, -dy) || comic.mode == comic::Mode::Strip)
        {
            return true;
        }
        // A trackpad sends many small steps: one page for each turn of a notch.
        let now = Instant::now();
        let by = if dy.abs() > dx.abs() { dy } else { dx };
        let scrolls = matches!(&reader.body, Body::Book(book) if book.pages == book::Pages::Scroll);
        let rests = reader.wheel.is_some_and(|last| now.duration_since(last) < Duration::from_millis(280));
        if by.abs() < 12.0 || rests || scrolls && by < 0.0 {
            return false;
        }
        reader.wheel = Some(now);
        if !scrolls {
            self.reader_turn(by > 0.0, ask);
        }
        true
    }

    pub(super) fn reader_pans(&self) -> bool {
        matches!(&self.screen, Screen::Photo(photo) if photo.zoomed()) || matches!(&self.screen, Screen::Reader(reader)
            if reader.bare() && matches!(&reader.body, Body::Comic(comic) if comic.zoom > 1.0))
    }

    /// Everything the reader's buttons do, by the part of the node that was pressed.
    pub(super) fn reader_act(&mut self, part: &str, ask: &mut Ask) -> bool {
        if !matches!(self.screen, Screen::Reader(_)) {
            return false;
        }
        let now = Instant::now();
        let (name, rest) = part.split_once('/').unwrap_or((part, ""));
        ask.refresh();
        match name {
            "back" => {
                if let Some(reader) = self.reader() {
                    (reader.menu, reader.panel) = (false, None);
                    if let Body::Comic(comic) = &mut reader.body {
                        comic.fit_again();
                    }
                }
                return self.reader_back();
            }
            "close" => {
                if let Some(reader) = self.reader() {
                    reader.close_one();
                }
                return true;
            }
            "chapter-back" | "chapter-on" => {
                let on = name == "chapter-on";
                let Some(Reader { body: Body::Book(book), .. }) = self.reader() else { return true };
                let turned = match book.chapter.checked_sub(1) {
                    Some(before) if !on => {
                        book.go(before, book::Target::Offset(0));
                        true
                    }
                    _ => on && book.turn_chapter(true),
                };
                self.reader_turned(turned, on, ask);
                return true;
            }
            "first" | "last" => {
                self.reader_go_far(if name == "last" { 1.0 } else { 0.0 }, ask);
                return true;
            }
            "look-up" => {
                self.reader_look_up(ask);
                return true;
            }
            "find" => {
                self.reader_find();
                return true;
            }
            "bookmark" => {
                self.reader_bookmark(ask);
                return true;
            }
            "note-save" | "mark" => {
                self.reader_keep_note(rest, ask);
                return true;
            }
            "note-removed" => {
                self.reader_remove_note(ask);
                return true;
            }
            _ => {}
        }
        let Some(reader) = self.reader() else { return false };
        match name {
            "menu" => match &mut reader.body {
                Body::Book(book) if book.pick.is_some() => {
                    let fixed = book.pick.as_mut().is_some_and(|pick| std::mem::replace(&mut pick.fixed, true));
                    if fixed {
                        reader.panel = Some(Panel::Chosen);
                    } else {
                        self.reader_says("Go to the last word, and press OK.", false, ask);
                    }
                }
                _ => (reader.menu, reader.panel) = (!reader.menu, None),
            },
            "contents" => reader.panel = Some(Panel::Contents),
            "search" if matches!(reader.body, Body::Book(_)) => reader.panel = Some(Panel::Search),
            "notes" => reader.panel = Some(Panel::Notes),
            "look" => reader.panel = Some(Panel::Look),
            "choose" => {
                if let Body::Book(book) = &mut reader.body
                    && book.start_pick()
                {
                    (reader.menu, reader.panel) = (false, None);
                    self.reader_says("Go to the first word, and press OK.", false, ask);
                }
            }
            "zoom-in" | "zoom-out" => match &mut reader.body {
                Body::Comic(comic) => {
                    comic.zoom_by(if name == "zoom-in" { comic::ZOOM_STEP } else { 1.0 / comic::ZOOM_STEP }, None);
                    if name == "zoom-in" {
                        reader.menu = false;
                    }
                }
                _ => {
                    let size = reader.values.get("textSize").and_then(Value::as_f64).unwrap_or(100.0);
                    let size = (size + if name == "zoom-in" { 10.0 } else { -10.0 }).clamp(60.0, 250.0);
                    reader.values.insert("textSize".into(), size.into());
                    reader.settings_at = Some(now + KEEP_LOOK);
                }
            },
            "fit-again" => {
                if let Body::Comic(comic) = &mut reader.body {
                    comic.fit_again();
                }
            }
            "toc" => {
                let href = rest.parse::<usize>().ok().and_then(|at| reader.reading.toc.get(at)).map(|e| e.href.clone());
                (reader.menu, reader.panel) = (false, None);
                if let Some(href) = href {
                    self.reader_link(&href, ask);
                }
            }
            "page" => {
                if let (Ok(page), Body::Comic(comic)) = (rest.parse(), &mut reader.body) {
                    comic.go(page);
                }
                (reader.menu, reader.panel) = (false, None);
                self.reader_tend();
            }
            "hit" => {
                let hit = rest.parse::<usize>().ok().and_then(|at| reader.found.as_ref()?.as_ref().ok()?.get(at).cloned());
                if let (Some(Hit { chapter, quote, prefix, .. }), Body::Book(book)) = (hit, &mut reader.body) {
                    book.go(chapter, book::Target::Quote { quote, prefix });
                    (reader.menu, reader.panel) = (false, None);
                }
                self.reader_tend();
            }
            "note-go" => {
                let note = rest.parse().ok().and_then(|id: i64| reader.notes.iter().find(|note| note.id == id).cloned());
                if let Some(note) = note {
                    match &mut reader.body {
                        Body::Book(book) if note.kind == "bookmark" => {
                            book.go(note.chapter, book::Target::Share(note.pos.fract()));
                        }
                        Body::Book(book) => {
                            let target = book::Target::Quote { quote: note.quote, prefix: note.prefix };
                            book.go(note.chapter, target);
                        }
                        Body::Comic(comic) => comic.go(note.chapter),
                        _ => {}
                    }
                    (reader.menu, reader.panel) = (false, None);
                }
                self.reader_tend();
            }
            "note-edit" | "note-remove" => {
                let note = rest.parse().ok().and_then(|id: i64| reader.notes.iter().find(|note| note.id == id).cloned());
                if note.is_some() {
                    reader.note = note;
                    reader.panel = Some(if name == "note-edit" { Panel::Note } else { Panel::Remove });
                }
            }
            // A note for the words that are chosen, before it is kept.
            "note-new" => {
                if let Body::Book(book) = &reader.body {
                    reader.note = book.chosen();
                    reader.panel = Some(Panel::Note);
                }
            }
            "note-color" => {
                if let Some(note) = &mut reader.note {
                    note.color = rest.to_owned();
                }
            }
            "copy" => {
                if let Body::Book(book) = &mut reader.body {
                    if let Some(note) = book.chosen() {
                        ask.copy(note.quote);
                    }
                    book.pick = None;
                }
                reader.panel = None;
                self.reader_says("Copied.", false, ask);
            }
            "set" | "number" | "switch" => {
                let Some((name_of, value)) = rest.split_once('/') else { return true };
                let value = match name {
                    "set" => Value::from(value),
                    "switch" => Value::from(value == "on"),
                    _ => value.parse::<f64>().map_or(Value::Null, |value| (value as i64).into()),
                };
                reader.values.insert(name_of.to_owned(), value);
                reader.settings_at = Some(now + KEEP_LOOK);
            }
            "mode" | "dir" | "fit" => {
                if let Body::Comic(comic) = &mut reader.body {
                    match rest {
                        "single" => comic.mode = comic::Mode::Single,
                        "double" => comic.mode = comic::Mode::Double,
                        "strip" => comic.mode = comic::Mode::Strip,
                        "ltr" | "rtl" => comic.right_to_left = rest == "rtl",
                        _ => comic.fit_width = rest == "width",
                    }
                    comic.go(comic.page);
                    comic.keep(&mut reader.values, super::now());
                    reader.settings_at = Some(now + KEEP_LOOK);
                }
                self.reader_tend();
            }
            "nothing" | "slider" => {}
            _ => return false,
        }
        true
    }

    fn reader_find(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let Some(reader) = self.reader() else { return };
        let words = reader.query.trim().to_owned();
        if words.is_empty() {
            return;
        }
        (reader.asked, reader.found) = (Some(words.clone()), None);
        let item = reader.item.clone();
        self.work.start(move || {
            let found = api.search_book(&item, &words);
            Done::Reader(item, Box::new(Arrived::Found(words, found)))
        });
    }

    fn reader_look_up(&mut self, ask: &mut Ask) {
        let Some(api) = self.api.clone() else { return };
        let Some(reader) = self.reader() else { return };
        let Some(word) = reader.query_word() else {
            return self.reader_says("Choose one word to look it up.", true, ask);
        };
        (reader.meaning, reader.panel) = (None, Some(Panel::Meaning));
        let (item, module) = (reader.item.clone(), reader.reading.module.clone());
        self.work.start(move || {
            let meaning = api.define(&module, &word);
            Done::Reader(item, Box::new(Arrived::Defined(word, meaning)))
        });
    }

    /// Puts a bookmark on the page, or takes off the one it has.
    fn reader_bookmark(&mut self, ask: &mut Ask) {
        let Some(reader) = self.reader() else { return };
        if let Some(id) = reader.bookmark().map(|note| note.id) {
            reader.note = reader.notes.iter().find(|note| note.id == id).cloned();
            return self.reader_remove_note(ask);
        }
        let Some(place) = reader.place() else { return };
        let (chapter, quote) = match &reader.body {
            Body::Book(book) => (book.chapter, book.first_words()),
            Body::Comic(comic) => (comic.page, String::new()),
            _ => return,
        };
        let note = Note { kind: "bookmark".into(), chapter, pos: place, quote, ..Note::default() };
        self.reader_add(note);
        self.reader_says("Bookmarked.", false, ask);
    }

    fn reader_add(&mut self, note: Note) {
        let Some(api) = self.api.clone() else { return };
        let Some(reader) = self.reader() else { return };
        let (item, module) = (reader.item.clone(), reader.reading.module.clone());
        self.work.start(move || {
            let added = api.add_note(&module, &item, &note);
            Done::Reader(item, Box::new(Arrived::Noted(added)))
        });
    }

    /// Keeps the note that is open; or marks the chosen words in a colour straight away.
    fn reader_keep_note(&mut self, color: &str, ask: &mut Ask) {
        let Some(api) = self.api.clone() else { return };
        let Some(reader) = self.reader() else { return };
        let note = match &mut reader.body {
            Body::Book(book) if !color.is_empty() => book.chosen().map(|note| Note { color: color.to_owned(), ..note }),
            _ => reader.note.take(),
        };
        if let Body::Book(book) = &mut reader.body {
            book.pick = None;
        }
        reader.panel = None;
        let Some(note) = note else { return };
        if note.id == 0 {
            self.reader_add(note);
        } else {
            let (item, module) = (reader.item.clone(), reader.reading.module.clone());
            if let Some(old) = reader.notes.iter_mut().find(|old| old.id == note.id) {
                *old = note.clone();
            }
            self.work.start(move || {
                let kept = api.change_note(&module, &item, &note);
                Done::Reader(item, Box::new(Arrived::Kept(kept)))
            });
        }
        self.reader_says("Marked.", false, ask);
    }

    /// Removes the note that is open: it was asked about, or it is a bookmark, which one press puts back.
    fn reader_remove_note(&mut self, ask: &mut Ask) {
        let Some(api) = self.api.clone() else { return };
        let Some(reader) = self.reader() else { return };
        let Some(note) = reader.note.take() else { return };
        reader.notes.retain(|one| one.id != note.id);
        reader.panel = reader.panel.map(|_| Panel::Notes);
        let (item, module) = (reader.item.clone(), reader.reading.module.clone());
        self.work.start(move || {
            let kept = api.remove_note(&module, &item, note.id);
            Done::Reader(item, Box::new(Arrived::Kept(kept)))
        });
        self.reader_says("Removed.", false, ask);
    }

    pub(super) fn reader_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let theme = self.theme.clone();
        let toast = self.toast.clone();
        let Some(reader) = self.reader() else { return Scene::new("Reader", viewport.size, &theme) };
        let bare = reader.bare();
        let title = reader.reading.title.clone();
        let mut scene = match &mut reader.body {
            Body::Opening => readers::sheet::message(viewport, &theme, "Opening…", Role::Status),
            Body::Closed(words) => readers::sheet::message(viewport, &theme, words, Role::Alert),
            Body::Book(book) => {
                book::scene(book, viewport, &theme, &title, &reader.values, &reader.notes, bare, text)
            }
            Body::Comic(comic) => comic::scene(comic, viewport, &theme, &title, bare),
        };
        readers::dim(&mut scene, viewport, &reader.values);
        if let Some(panel) = reader.panel {
            // Another list is another screen to focus, which starts at the list's own start.
            scene.id = NodeId::of(&format!("Reader/{panel:?}"));
            reader.draw_panel(panel, &mut scene, viewport, before, text, &theme);
        } else if reader.menu {
            scene.id = NodeId::of("Reader/menu");
            let foot = match &reader.body {
                Body::Book(book) => {
                    let far = book.far(&reader.reading.words);
                    let mut words = reader.chapter_name(book.chapter).unwrap_or_default();
                    if let Some((page, of)) = book.numbers() {
                        words = format!("{words}{}Page {page} of {of}", if words.is_empty() { "" } else { " · " });
                    }
                    Foot { words: format!("{words} · {:.0}% read", far * 100.0), far, steps: book::STEPS }
                }
                Body::Comic(comic) => Foot { words: comic.words(), far: comic.far(), steps: comic::STEPS },
                _ => Foot { words: String::new(), far: 0.0, steps: comic::STEPS },
            };
            readers::menu(&mut scene, viewport, &theme, reader, &foot);
            scene.default_focus = Some(NodeId::of("reader/back"));
        }
        if let Some((words, bad, _)) = &toast {
            screens::toast(&mut scene, viewport, &theme, words, *bad);
        }
        // The first scene after a place was found is when it is known.
        self.reader_tend();
        scene
    }
}

/// A piece of a page that was drawn whole.
fn cut(page: &Pixmap, at: usize, of: usize) -> Option<Arc<Pixmap>> {
    let (wide, high) = (usize::from(page.width()), usize::from(page.height()));
    let (top, bottom) = (high * at / of, high * (at + 1) / of);
    let dots = page.data().get(top * wide..bottom * wide)?;
    // A PDF's page has white under it, so nothing of it is see-through.
    let bytes: Vec<u8> = dots.iter().flat_map(|dot| [dot.r, dot.g, dot.b, dot.a]).collect();
    Pictures::from_rgba(wide as u32, (bottom - top) as u32, &bytes)
}

impl Reader {
    /// What is typed in a field.
    fn field(&mut self, id: NodeId) -> Option<&mut String> {
        if id == NodeId::of(QUERY) {
            return Some(&mut self.query);
        }
        self.note.as_mut().filter(|_| id == NodeId::of(NOTE)).map(|note| &mut note.note)
    }

    /// The one word that is chosen.
    fn query_word(&self) -> Option<String> {
        let Body::Book(book) = &self.body else { return None };
        let words = book.chosen()?.quote;
        let word = words.trim_matches(|letter: char| !letter.is_alphanumeric()).to_lowercase();
        (!word.is_empty() && !word.contains(' ')).then_some(word)
    }

    fn draw_panel(
        &self,
        panel: Panel,
        scene: &mut Scene,
        viewport: &Viewport,
        before: Option<&Scene>,
        text: &mut Text,
        theme: &Theme,
    ) {
        if let (Panel::Contents, Body::Comic(comic)) = (panel, &self.body) {
            return comic::pages(scene, comic, viewport, before, theme);
        }
        let colors = |part: &str, now: &str| Line::Chips {
            label: "Color".into(),
            options: [("Yellow", "yellow"), ("Green", "green"), ("Blue", "blue"), ("Pink", "pink")]
                .map(|(words, color)| (words.to_owned(), format!("{part}/{color}"), now == color))
                .into(),
        };
        let (title, lines) = match panel {
            Panel::Contents => {
                let here = match &self.body {
                    Body::Book(book) => self
                        .reading
                        .toc
                        .iter()
                        .enumerate()
                        .filter_map(|(at, entry)| Some((at, self.goes_to(&entry.href)?.0)))
                        .filter(|(_, chapter)| *chapter <= book.chapter)
                        .max_by_key(|(at, chapter)| (*chapter, std::cmp::Reverse(*at)))
                        .map(|(at, _)| at),
                    _ => None,
                };
                let lines = self.reading.toc.iter().enumerate().map(|(at, entry)| {
                    let (inset, label) = level(entry);
                    Line::Row {
                        label: label.to_owned(),
                        note: String::new(),
                        part: format!("toc/{at}"),
                        on: here == Some(at),
                        inset,
                        more: Vec::new(),
                    }
                });
                ("Contents", lines.collect())
            }
            Panel::Search => {
                let mut lines = vec![
                    Line::Field { id: QUERY, label: "Words to look for", value: self.query.clone(), part: "find" },
                    Line::row("Search", "find"),
                ];
                match (&self.found, &self.asked) {
                    (Some(Err(words)), _) => lines.push(Line::Words(words.clone())),
                    (Some(Ok(hits)), Some(asked)) if hits.is_empty() => {
                        lines.push(Line::Words(format!("Nothing in this book says “{asked}”.")));
                    }
                    (Some(Ok(hits)), _) => {
                        let many = if hits.len() == 1 { "1 place".to_owned() } else { format!("{} places", hits.len()) };
                        lines.push(Line::Title(many));
                        lines.extend(hits.iter().enumerate().map(|(at, hit)| Line::Row {
                            label: hit.snippet.split_whitespace().collect::<Vec<_>>().join(" "),
                            note: self.chapter_name(hit.chapter).unwrap_or_default(),
                            part: format!("hit/{at}"),
                            on: false,
                            inset: 0,
                            more: Vec::new(),
                        }));
                    }
                    (None, Some(_)) => lines.push(Line::Words("Searching…".into())),
                    (None, None) => {}
                }
                ("Search", lines)
            }
            Panel::Notes => {
                let mut notes: Vec<&Note> = self.notes.iter().filter(|note| note.kind != "ink").collect();
                notes.sort_by(|a, b| a.pos.max(a.chapter as f64).total_cmp(&b.pos.max(b.chapter as f64)));
                let mut lines: Vec<Line> = notes
                    .into_iter()
                    .map(|note| {
                        let place = self.where_of(note);
                        let mark = note.kind == "bookmark";
                        let label = if note.quote.is_empty() { place.clone() } else { note.quote.clone() };
                        let mut under = if mark { "Bookmark".to_owned() } else { String::new() };
                        for more in [&place, &note.note] {
                            if !more.is_empty() && *more != label {
                                under = if under.is_empty() { more.clone() } else { format!("{under} · {more}") };
                            }
                        }
                        let mut more = vec![("Remove", format!("note-remove/{}", note.id))];
                        if !mark {
                            more.insert(0, ("Edit", format!("note-edit/{}", note.id)));
                        }
                        let part = format!("note-go/{}", note.id);
                        Line::Row { label, note: under, part, on: false, inset: 0, more }
                    })
                    .collect();
                if lines.is_empty() {
                    let words = match &self.body {
                        Body::Book(_) => "Nothing is marked yet. Bookmark a page, or mark words with Mark words.",
                        _ => "Nothing is marked yet. Bookmark a page to find it again.",
                    };
                    lines.push(Line::Words(words.into()));
                }
                (if matches!(self.body, Body::Book(_)) { "Notes" } else { "Bookmarks" }, lines)
            }
            Panel::Look => match &self.body {
                Body::Comic(comic) => ("Look", comic::looks(comic, &self.values)),
                _ => ("Look", book::looks(&self.values)),
            },
            Panel::Chosen => {
                let quote = match &self.body {
                    Body::Book(book) => book.chosen().map(|note| note.quote).unwrap_or_default(),
                    _ => String::new(),
                };
                let mut lines = vec![colors("mark", ""), Line::row("Write a note", "note-new"), Line::row("Copy", "copy")];
                if self.define && self.query_word().is_some() {
                    lines.push(Line::row("Look it up", "look-up"));
                }
                lines.push(Line::Words(quote));
                ("Chosen words", lines)
            }
            Panel::Meaning => {
                let mut lines = Vec::new();
                match &self.meaning {
                    None => lines.push(Line::Words("Looking it up…".into())),
                    Some(Err(words)) => lines.push(Line::Words(words.clone())),
                    Some(Ok(found)) if found.is_empty() => {
                        lines.push(Line::Words("The dictionary doesn't have this word.".into()));
                    }
                    Some(Ok(found)) => {
                        for entry in found {
                            lines.push(Line::Title(format!("{} {}", entry.word, entry.phonetic).trim().to_owned()));
                            for meaning in &entry.meanings {
                                lines.push(Line::Title(meaning.part_of_speech.clone()));
                                for sense in &meaning.definitions {
                                    lines.push(Line::Words(match sense.example.is_empty() {
                                        true => sense.definition.clone(),
                                        false => format!("{} “{}”", sense.definition, sense.example),
                                    }));
                                }
                            }
                        }
                    }
                }
                ("Meaning", lines)
            }
            Panel::Note => {
                let Some(note) = &self.note else { return };
                let mut lines = vec![
                    Line::Field { id: NOTE, label: "Your note", value: note.note.clone(), part: "note-save" },
                    colors("note-color", &note.color),
                    Line::row("Save", "note-save"),
                ];
                if note.id != 0 {
                    lines.push(Line::row("Remove", format!("note-remove/{}", note.id)));
                }
                lines.push(Line::Words(note.quote.clone()));
                ("Note", lines)
            }
            Panel::Remove => {
                let Some(note) = &self.note else { return };
                let what = if note.quote.is_empty() { self.where_of(note) } else { format!("“{}”", note.quote) };
                let words = format!("Remove the mark at {what}? It can't be brought back.");
                ("Remove", vec![Line::Words(words), Line::row("Keep it", "close"), Line::row("Remove it", "note-removed")])
            }
        };
        sheet::draw(scene, viewport, before, text, theme, readers::letters(viewport), title, &lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_stays_closed_when_the_limits_cannot_be_read() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let api = Api::new(format!("http://{}", listener.local_addr().unwrap()));
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = Arc::clone(&asked);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut request = [0; 2048];
                let read = stream.read(&mut request).unwrap_or(0);
                seen.lock().unwrap().push(String::from_utf8_lossy(&request[..read]).into_owned());
                let _ = stream.write_all(b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        });
        assert!(matches!(open(&api, "7"), Arrived::Opened(Err(Closed::Failed(_)))));
        let asked = asked.lock().unwrap();
        assert!(!asked.is_empty() && asked.iter().all(|request| request.contains("/api/v2/me/limits")), "{asked:?}");
    }

    #[test]
    fn a_route_names_the_book() {
        assert_eq!(route("/read/104").as_deref(), Some("104"));
        assert_eq!(route("/read/a%20b?x=1").as_deref(), Some("a b"));
        for bad in ["/read/", "/read/1/2", "/reader/1", "/photo/1"] {
            assert_eq!(route(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_note_is_only_removed_by_its_own_button_after_the_question() {
        let mut reader = Reader::open("7");
        reader.body = Body::Closed(String::new());
        reader.notes = vec![Note { id: 3, kind: "highlight".into(), quote: "a lamp".into(), ..Note::default() }];
        reader.note = reader.notes.first().cloned();
        let viewport = Viewport {
            size: (800.0, 600.0),
            scale: 1.0,
            insets: Default::default(),
            tv: false,
            comfort: Default::default(),
        };
        let theme = Theme::default();
        let parts = |panel: Panel| {
            let mut scene = Scene::new("Reader", viewport.size, &theme);
            reader.draw_panel(panel, &mut scene, &viewport, None, &mut Text::default(), &theme);
            let first = scene.default_focus.and_then(|id| scene.node(id)?.action.clone());
            let all: Vec<Action> = scene.nodes.into_iter().filter_map(|node| node.action).collect();
            (all, first)
        };
        let removes = readers::does("note-removed");
        assert!(!parts(Panel::Notes).0.contains(&removes) && !parts(Panel::Note).0.contains(&removes));
        let (all, first) = parts(Panel::Remove);
        assert!(all.contains(&removes));
        assert_eq!(first, Some(readers::does("close")), "keeping it is what OK does first");
    }
}
