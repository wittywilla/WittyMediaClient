//! Search, without drawing it or asking anyone: the words, when they are searched for, which answer counts, how what was
//! found is grouped, and what is said about it. `app::searching` does the asking and `screens::search` the drawing.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use witty_client_api::types::{ItemKind, LibraryKind};

/// How long the words have to stay as they are before they are searched for.
pub const WAIT: Duration = Duration::from_millis(300);
/// The most characters the server takes.
pub const LONGEST: usize = 200;
/// How many titles are asked for at once.
pub const PAGE: i32 = 100;

/// The headings the results stand under, in the order they come in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Films,
    Shows,
    Discs,
    Videos,
    Music,
    Audiobooks,
    Podcasts,
    Books,
    Games,
    Photos,
    Radio,
    Else,
}

impl Group {
    pub const ALL: [Self; 12] = [
        Self::Films,
        Self::Shows,
        Self::Discs,
        Self::Videos,
        Self::Music,
        Self::Audiobooks,
        Self::Podcasts,
        Self::Books,
        Self::Games,
        Self::Photos,
        Self::Radio,
        Self::Else,
    ];

    pub const fn heading(self) -> &'static str {
        match self {
            Self::Films => "Movies",
            Self::Shows => "Shows",
            Self::Discs => "Discs",
            Self::Videos => "Videos",
            Self::Music => "Music",
            Self::Audiobooks => "Audiobooks",
            Self::Podcasts => "Podcasts",
            Self::Books => "Books",
            Self::Games => "Games",
            Self::Photos => "Photos",
            Self::Radio => "Radio",
            Self::Else => "Everything else",
        }
    }

    /// Where a title goes. Its library says most: a track is music, an audiobook or a podcast by the library it is in.
    /// Without that, its own kind does.
    pub fn of(kind: ItemKind, library: Option<LibraryKind>) -> Self {
        // A trailer or a scene that was cut is a video, whatever it belongs to.
        if kind == ItemKind::Extra {
            return Self::Videos;
        }
        match library.unwrap_or(LibraryKind::Unknown) {
            LibraryKind::Movies => Self::Films,
            LibraryKind::Discs => Self::Discs,
            LibraryKind::Shows | LibraryKind::Anime => Self::Shows,
            LibraryKind::Videos
            | LibraryKind::Commercials
            | LibraryKind::Shorts
            | LibraryKind::Channels
            | LibraryKind::Musicvideos => Self::Videos,
            LibraryKind::Music => Self::Music,
            LibraryKind::Audiobooks => Self::Audiobooks,
            LibraryKind::Podcasts => Self::Podcasts,
            LibraryKind::Books => Self::Books,
            LibraryKind::Games => Self::Games,
            LibraryKind::Photos => Self::Photos,
            LibraryKind::Radio => Self::Radio,
            LibraryKind::Unknown => match kind {
                ItemKind::Movie => Self::Films,
                ItemKind::Show | ItemKind::Season | ItemKind::Episode => Self::Shows,
                ItemKind::Artist | ItemKind::Album | ItemKind::Track => Self::Music,
                ItemKind::Video | ItemKind::Extra => Self::Videos,
                ItemKind::Photo => Self::Photos,
                ItemKind::Book | ItemKind::Comic => Self::Books,
                ItemKind::Unknown => Self::Else,
            },
        }
    }

    /// Whether its pictures are wider than they are high.
    pub const fn wide(self) -> bool {
        matches!(self, Self::Videos | Self::Photos)
    }

    /// How high a picture is for its width: a poster, a sleeve or a still.
    pub const fn height(self) -> f32 {
        match self {
            Self::Music | Self::Audiobooks | Self::Podcasts | Self::Radio => 1.0,
            _ if self.wide() => 9.0 / 16.0,
            _ => 1.5,
        }
    }
}

/// What a title is, where its heading doesn't say it, and its year.
pub fn line(kind: ItemKind, year: Option<i32>) -> String {
    let what = match kind {
        ItemKind::Season => "Season",
        ItemKind::Episode => "Episode",
        ItemKind::Artist => "Artist",
        ItemKind::Album => "Album",
        ItemKind::Track => "Track",
        ItemKind::Extra => "Extra",
        ItemKind::Comic => "Comic",
        _ => "",
    };
    let year = year.map(|year| year.to_string()).unwrap_or_default();
    [what, &year].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ")
}

/// One title that was found.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub id: String,
    pub title: String,
    /// What it is and its year, or nothing.
    pub line: String,
    pub group: Group,
    /// The address of its picture.
    pub picture: Option<String>,
}

/// What the server answered: these titles of so many, and where the rest go on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub hits: Vec<Hit>,
    pub total: usize,
    pub next: Option<String>,
}

/// The hits under their headings, in the headings' order; within one as the server had them. Empty ones are left out.
pub fn grouped(hits: &[Hit]) -> Vec<(Group, Vec<&Hit>)> {
    Group::ALL
        .into_iter()
        .map(|group| (group, hits.iter().filter(|hit| hit.group == group).collect::<Vec<_>>()))
        .filter(|(_, hits)| !hits.is_empty())
        .collect()
}

/// What to ask the server.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub serial: u64,
    pub words: String,
    /// The rest of what was found, from here.
    pub cursor: Option<String>,
}

/// What there is to show for the words.
#[derive(Clone, Debug, Default, PartialEq)]
enum Shown {
    #[default]
    Nothing,
    Found(Found),
    /// The server's words for why not.
    Failed(String),
}

/// What the screen shows under the field.
#[derive(Debug, PartialEq)]
pub enum View<'a> {
    /// Nothing is typed: what was searched for lately.
    Start,
    /// The first answer is on its way.
    Searching,
    Found(&'a Found),
    Failed(&'a str),
}

/// One search, as it stands.
#[derive(Default)]
pub struct Search {
    words: String,
    /// The words that were last asked about, tidied.
    asked: String,
    /// The number of the newest search: an answer to another one is ignored. Jobs that haven't begun read it too.
    newest: Arc<AtomicU64>,
    /// When the words are searched for, if they stay as they are.
    due: Option<Instant>,
    flying: bool,
    shown: Shown,
    /// Why there aren't more of the results, when they were asked for.
    pub more_problem: Option<String>,
    /// The keyboard on the screen is there, because nothing better to type on was used.
    pub keys: bool,
    /// It can be had back by a button, once it was hidden: this is a television, or a controller was used.
    pub offers_keys: bool,
    /// How far the results are scrolled.
    pub scrolled: f32,
    /// They are other results than the last scene had, so its scrolling isn't theirs.
    pub fresh: bool,
}

/// Words as they are searched for: a space more or less is the same search.
fn tidy(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Search {
    pub fn new(keys: bool) -> Self {
        Self { keys, offers_keys: keys, ..Self::default() }
    }

    /// What the field holds.
    pub fn words(&self) -> &str {
        &self.words
    }

    /// The words as they'd be remembered.
    pub fn tidied(&self) -> String {
        tidy(&self.words)
    }

    /// The number of the newest search, for a job to see whether it is still wanted.
    pub fn newest(&self) -> Arc<AtomicU64> {
        self.newest.clone()
    }

    fn serial(&self) -> u64 {
        self.newest.load(Ordering::Relaxed)
    }

    pub fn type_in(&mut self, words: &str, now: Instant) {
        let room = LONGEST.saturating_sub(self.words.chars().count());
        self.words.extend(words.chars().filter(|char| !char.is_control()).take(room));
        self.changed(now + WAIT);
    }

    /// The field holds these words instead, searched for once they stay as they are: what is being said aloud.
    pub fn replace(&mut self, words: &str, now: Instant) {
        self.words.clear();
        self.type_in(words, now);
    }

    pub fn erase(&mut self, now: Instant) {
        self.words.pop();
        self.changed(now + WAIT);
    }

    pub fn clear(&mut self) {
        self.words.clear();
        self.changed(Instant::now());
    }

    /// Searches for these words at once, as when a recent search is chosen.
    pub fn set(&mut self, words: &str, now: Instant) {
        self.words.clear();
        self.type_in(words, now);
        self.hurry(now);
    }

    /// Return was pressed: no more waiting.
    pub fn hurry(&mut self, now: Instant) {
        self.due = self.due.map(|_| now);
    }

    /// The words are others now.
    fn changed(&mut self, due: Instant) {
        let words = tidy(&self.words);
        let answered = self.flying || matches!(self.shown, Shown::Found(_));
        // Back at what is on the screen, or on its way.
        if !words.is_empty() && words == self.asked && answered {
            self.due = None;
            return;
        }
        // Whatever is on its way is for older words.
        self.newest.fetch_add(1, Ordering::Relaxed);
        (self.flying, self.more_problem) = (false, None);
        if words.is_empty() {
            (self.due, self.shown) = (None, Shown::Nothing);
            self.asked.clear();
            self.top();
        } else {
            self.due = Some(due);
        }
    }

    fn top(&mut self) {
        (self.scrolled, self.fresh) = (0.0, true);
    }

    /// When to look again whether to search.
    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    /// What to ask the server now, if the words have stood still.
    pub fn take_due(&mut self, now: Instant) -> Option<Wanted> {
        self.due.filter(|due| *due <= now)?;
        self.due = None;
        Some(self.ask())
    }

    fn ask(&mut self) -> Wanted {
        self.asked = tidy(&self.words);
        self.flying = true;
        Wanted { serial: self.serial(), words: self.asked.clone(), cursor: None }
    }

    /// Asks again after a failure.
    pub fn again(&mut self) -> Option<Wanted> {
        if !matches!(self.shown, Shown::Failed(_)) || self.busy() {
            return None;
        }
        self.newest.fetch_add(1, Ordering::Relaxed);
        Some(self.ask())
    }

    /// Asks for more of the same results.
    pub fn more(&mut self) -> Option<Wanted> {
        let Shown::Found(Found { next: Some(next), .. }) = &self.shown else { return None };
        if self.busy() {
            return None;
        }
        let cursor = Some(next.clone());
        (self.flying, self.more_problem) = (true, None);
        Some(Wanted { serial: self.serial(), words: self.asked.clone(), cursor })
    }

    /// A search is on its way, or about to be.
    pub fn busy(&self) -> bool {
        self.flying || self.due.is_some()
    }

    /// An answer came. `false` when it is for older words, and nothing changed.
    pub fn answered(&mut self, serial: u64, more: bool, result: Result<Found, String>) -> bool {
        if serial != self.serial() || !self.flying {
            return false;
        }
        self.flying = false;
        match (result, &mut self.shown) {
            (Ok(rest), Shown::Found(found)) if more => {
                // A title added meanwhile can move one onto the next page as well.
                let new = |hit: &Hit| !found.hits.iter().any(|have| have.id == hit.id);
                let new: Vec<Hit> = rest.hits.into_iter().filter(new).collect();
                found.hits.extend(new);
                (found.total, found.next) = (rest.total, rest.next);
            }
            (Err(problem), Shown::Found(_)) if more => self.more_problem = Some(problem),
            (Ok(found), _) => {
                self.shown = Shown::Found(found);
                self.top();
            }
            (Err(problem), _) => {
                self.shown = Shown::Failed(problem);
                self.top();
            }
        }
        true
    }

    pub fn view(&self) -> View<'_> {
        match &self.shown {
            _ if tidy(&self.words).is_empty() => View::Start,
            // What was found stays until there is something to put in its place.
            Shown::Found(found) => View::Found(found),
            Shown::Failed(problem) if !self.busy() => View::Failed(problem),
            _ => View::Searching,
        }
    }

    /// How it stands, in a line: it is drawn under the field, and said when an answer comes.
    pub fn status(&self) -> String {
        match self.view() {
            View::Start | View::Failed(_) => String::new(),
            _ if self.busy() => "Searching…".to_owned(),
            View::Searching => String::new(),
            View::Found(found) if found.hits.is_empty() => format!("Nothing found for “{}”", self.asked),
            View::Found(found) if found.next.is_some() => {
                format!("Showing {} of {} results", found.hits.len(), found.total.max(found.hits.len()))
            }
            View::Found(found) if found.hits.len() == 1 => "1 result".to_owned(),
            View::Found(found) => format!("{} results", found.hits.len()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(id: &str, group: Group) -> Hit {
        Hit { id: id.into(), title: format!("Made up {id}"), line: String::new(), group, picture: None }
    }

    fn found(ids: &[&str], next: Option<&str>) -> Found {
        let hits: Vec<Hit> = ids.iter().map(|id| hit(id, Group::Films)).collect();
        Found { total: hits.len(), hits, next: next.map(str::to_owned) }
    }

    /// A search that was typed, and asked for.
    fn asked(words: &str, now: Instant) -> (Search, Wanted) {
        let mut search = Search::new(false);
        search.type_in(words, now);
        let wanted = search.take_due(now + WAIT).unwrap();
        (search, wanted)
    }

    #[test]
    fn words_are_searched_for_once_they_stand_still() {
        let now = Instant::now();
        let mut search = Search::new(false);
        search.type_in("la", now);
        assert_eq!(search.due(), Some(now + WAIT));
        let later = now + Duration::from_millis(200);
        search.type_in("n", later);
        assert_eq!(search.take_due(now + WAIT), None, "the wait starts again with every key");
        let wanted = search.take_due(later + WAIT).unwrap();
        assert_eq!((wanted.words.as_str(), wanted.cursor), ("lan", None));
        assert_eq!(search.take_due(later + WAIT * 2), None);
        assert_eq!((search.view(), search.status().as_str()), (View::Searching, "Searching…"));
    }

    #[test]
    fn return_does_not_wait_and_a_space_more_is_the_same_search() {
        let now = Instant::now();
        let mut search = Search::new(false);
        search.type_in("paper", now);
        search.hurry(now);
        let wanted = search.take_due(now).unwrap();
        search.type_in("  ", now);
        assert_eq!(search.due(), None);
        assert!(search.answered(wanted.serial, false, Ok(found(&["1"], None))), "the one on its way still counts");
        assert_eq!(search.status(), "1 result");
        search.hurry(now);
        assert_eq!(search.due(), None, "it was searched for already");
    }

    #[test]
    fn an_answer_for_older_words_is_ignored() {
        let now = Instant::now();
        let (mut search, old) = asked("paper", now);
        search.type_in("s", now);
        assert!(!search.answered(old.serial, false, Ok(found(&["1"], None))));
        let new = search.take_due(now + WAIT).unwrap();
        assert!(!search.answered(old.serial, false, Err("late".into())));
        assert!(search.answered(new.serial, false, Ok(found(&["2", "3"], None))));
        assert!(!search.answered(old.serial, false, Ok(found(&["1"], None))));
        assert_eq!(search.status(), "2 results");
        // And one for words that were cleared.
        search.type_in("x", now);
        let gone = search.take_due(now + WAIT).unwrap();
        search.clear();
        assert!(!search.answered(gone.serial, false, Ok(found(&["1"], None))));
        assert_eq!(search.view(), View::Start);
    }

    #[test]
    fn what_was_found_stays_until_the_next_answer() {
        let now = Instant::now();
        let (mut search, wanted) = asked("paper", now);
        search.answered(wanted.serial, false, Ok(found(&["1"], None)));
        search.type_in("x", now);
        assert!(matches!(search.view(), View::Found(_)));
        assert_eq!(search.status(), "Searching…");
        // Back to the words it is for, there is nothing to ask.
        search.erase(now);
        assert_eq!((search.due(), search.status().as_str()), (None, "1 result"));
    }

    #[test]
    fn nothing_found_says_for_what_and_a_failure_can_be_tried_again() {
        let now = Instant::now();
        let (mut search, wanted) = asked(" qu  zz ", now);
        assert_eq!(wanted.words, "qu zz");
        assert!(search.again().is_none(), "it hasn't failed");
        search.answered(wanted.serial, false, Ok(Found::default()));
        assert_eq!(search.status(), "Nothing found for “qu zz”");
        search.type_in("y", now);
        let wanted = search.take_due(now + WAIT).unwrap();
        search.answered(wanted.serial, false, Err("The server is busy.".into()));
        assert_eq!(search.view(), View::Failed("The server is busy."));
        let again = search.again().unwrap();
        assert_eq!(again.words, "qu zz y");
        assert_eq!(search.view(), View::Searching);
        assert!(search.answered(again.serial, false, Ok(found(&["1"], None))));
        assert_eq!(search.status(), "1 result");
    }

    #[test]
    fn more_results_go_on_from_the_ones_there_are() {
        let now = Instant::now();
        let (mut search, wanted) = asked("reel", now);
        search.answered(wanted.serial, false, Ok(Found { total: 3, ..found(&["1", "2"], Some("on")) }));
        assert_eq!(search.status(), "Showing 2 of 3 results");
        let more = search.more().unwrap();
        assert_eq!(more.cursor.as_deref(), Some("on"));
        assert!(search.more().is_none(), "it is on its way");
        search.answered(more.serial, true, Err("Not now.".into()));
        assert_eq!(search.more_problem.as_deref(), Some("Not now."));
        let more = search.more().unwrap();
        search.answered(more.serial, true, Ok(Found { total: 3, ..found(&["2", "3"], None) }));
        assert_eq!((search.status().as_str(), search.more_problem.as_deref()), ("3 results", None));
        assert!(search.more().is_none(), "there are no more");
    }

    #[test]
    fn groups_come_in_their_order_and_empty_ones_are_left_out() {
        let hits = [
            hit("a", Group::Else),
            hit("b", Group::Music),
            hit("c", Group::Films),
            hit("d", Group::Music),
            hit("e", Group::Radio),
        ];
        let groups: Vec<(&str, Vec<&str>)> = grouped(&hits)
            .into_iter()
            .map(|(group, hits)| (group.heading(), hits.into_iter().map(|hit| hit.id.as_str()).collect()))
            .collect();
        let want =
            [("Movies", vec!["c"]), ("Music", vec!["b", "d"]), ("Radio", vec!["e"]), ("Everything else", vec!["a"])];
        assert_eq!(groups, want);
    }

    #[test]
    fn a_title_goes_where_its_library_says_and_else_by_what_it_is() {
        for (kind, library, group) in [
            (ItemKind::Movie, Some(LibraryKind::Discs), Group::Discs),
            (ItemKind::Track, Some(LibraryKind::Audiobooks), Group::Audiobooks),
            (ItemKind::Track, Some(LibraryKind::Podcasts), Group::Podcasts),
            (ItemKind::Track, Some(LibraryKind::Music), Group::Music),
            (ItemKind::Extra, Some(LibraryKind::Movies), Group::Videos),
            (ItemKind::Unknown, Some(LibraryKind::Games), Group::Games),
            (ItemKind::Unknown, Some(LibraryKind::Radio), Group::Radio),
            (ItemKind::Episode, None, Group::Shows),
            (ItemKind::Comic, Some(LibraryKind::Unknown), Group::Books),
            (ItemKind::Photo, None, Group::Photos),
            (ItemKind::Unknown, None, Group::Else),
        ] {
            assert_eq!(Group::of(kind, library), group, "{kind:?} in {library:?}");
        }
    }

    #[test]
    fn a_line_says_what_the_heading_does_not() {
        assert_eq!(line(ItemKind::Movie, Some(1987)), "1987");
        assert_eq!(line(ItemKind::Album, Some(2001)), "Album, 2001");
        assert_eq!(line(ItemKind::Artist, None), "Artist");
        assert_eq!(line(ItemKind::Show, None), "");
    }

    #[test]
    fn no_more_is_typed_than_the_server_takes() {
        let mut search = Search::new(true);
        search.type_in(&"é".repeat(LONGEST + 50), Instant::now());
        assert_eq!(search.words().chars().count(), LONGEST);
        search.type_in("a\tb", Instant::now());
        assert_eq!(search.words().chars().count(), LONGEST);
    }
}
