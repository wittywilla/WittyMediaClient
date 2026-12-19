//! The open-source credits screen, without drawing it: what the build embedded for this target, the search, and a licence
//! text cut into paragraphs. `credits_screens` draws it, and `app::credits` is how the app opens and presses it.

use witty_credits::{Bundle, Entry, Kind};

/// The credits of this target, as the build embedded them.
static PACKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/credits.bin"));

/// The most parts the list can name for pressing.
pub const MOST_PARTS: usize = 4096;

/// Everything the credits hold, in the order the list shows it.
pub struct Credits {
    pub bundle: Bundle,
    /// Entries by name, then version.
    order: Vec<usize>,
}

impl Credits {
    /// Opens the embedded bundle. Only when the screen is opened: nothing of it is kept in memory before.
    pub fn open() -> Result<Self, String> {
        Self::from_bundle(Bundle::unpack(PACKED)?)
    }

    pub fn from_bundle(bundle: Bundle) -> Result<Self, String> {
        if bundle.entries.len() > MOST_PARTS {
            return Err(format!("{} credits are more than the list can hold", bundle.entries.len()));
        }
        let mut order: Vec<usize> = (0..bundle.entries.len()).collect();
        order.sort_by_cached_key(|at| (bundle.entries[*at].name.to_lowercase(), bundle.entries[*at].version.clone()));
        Ok(Self { bundle, order })
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn entry(&self, at: usize) -> Option<&Entry> {
        self.bundle.entries.get(at)
    }

    /// The entries that match every word of the query, in the list's order. A word matches a name, a version, a
    /// licence or what kind of thing it is.
    pub fn search(&self, query: &str) -> Vec<usize> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        self.order
            .iter()
            .copied()
            .filter(|at| {
                let entry = &self.bundle.entries[*at];
                let hay = format!("{} {} {} {}", entry.name, entry.version, entry.licence, kind_words(entry.kind))
                    .to_lowercase();
                words.iter().all(|word| hay.contains(word.as_str()))
            })
            .collect()
    }

    /// The licence text of an entry as paragraphs, ready to be drawn and read.
    pub fn text_of(&self, at: usize) -> Vec<String> {
        self.entry(at).map(|entry| paragraphs(&self.bundle.text_of(entry))).unwrap_or_default()
    }
}

pub fn kind_words(kind: Kind) -> &'static str {
    match kind {
        Kind::Crate => "Rust library",
        Kind::Library => "Native library",
        Kind::Asset => "Font or artwork",
    }
}

/// What the list says under a name.
pub fn line_of(entry: &Entry) -> String {
    format!("{} · {}", entry.version, entry.licence)
}

/// A licence text as paragraphs: blank lines divide them, and the lines of one that were broken to fit a page of
/// eighty columns are joined again, so that it fills the width of the screen. Lines that are indented, or that begin a
/// list, stay lines of their own.
pub fn paragraphs(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut now = String::new();
    let mut flush = |now: &mut String| {
        let words = now.trim_end().to_owned();
        if !words.is_empty() {
            found.push(words);
        }
        now.clear();
    };
    for line in text.replace("\r\n", "\n").lines() {
        if line.trim().is_empty() {
            flush(&mut now);
            continue;
        }
        let own = line.starts_with("  ") || line.starts_with('\t') || starts_list(line.trim_start());
        if now.is_empty() {
            now.push_str(line.trim_end());
        } else if own {
            now.push('\n');
            now.push_str(line.trim_end());
        } else {
            now.push(' ');
            now.push_str(line.trim());
        }
    }
    flush(&mut now);
    found
}

fn starts_list(line: &str) -> bool {
    let mut chars = line.chars();
    match chars.next() {
        Some('*' | '-' | '•') => chars.next() == Some(' '),
        Some('(') => line.find(')').is_some_and(|end| end <= 4),
        Some(first) if first.is_ascii_digit() => {
            let digits = line.chars().take_while(char::is_ascii_digit).count();
            line[digits..].starts_with(". ") || line[digits..].starts_with(") ")
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, version: &str, licence: &str, kind: Kind) -> Entry {
        Entry {
            name: name.into(),
            version: version.into(),
            licence: licence.into(),
            texts: vec![0],
            source: format!("https://example.org/{name}"),
            note: String::new(),
            kind,
        }
    }

    fn credits() -> Credits {
        let bundle = Bundle {
            texts: vec!["The licence\nbroken at eighty.\n\nSecond paragraph.".into()],
            entries: vec![
                entry("zeta", "1.0.0", "MIT", Kind::Crate),
                entry("Alpha", "2.0.0", "Apache-2.0 OR MIT", Kind::Crate),
                entry("alpha", "1.0.0", "MIT", Kind::Crate),
                entry("fontish", "3", "OFL-1.1", Kind::Asset),
            ],
        };
        Credits::from_bundle(bundle).unwrap()
    }

    #[test]
    fn the_list_is_by_name_ignoring_case_and_then_by_version() {
        let credits = credits();
        let names: Vec<_> = credits.search("").into_iter().map(|at| line_of(credits.entry(at).unwrap())).collect();
        assert_eq!(names, ["1.0.0 · MIT", "2.0.0 · Apache-2.0 OR MIT", "3 · OFL-1.1", "1.0.0 · MIT"]);
    }

    #[test]
    fn every_word_of_a_search_must_match_something() {
        let credits = credits();
        let found = |query: &str| credits.search(query).len();
        assert_eq!(found("alpha"), 2);
        assert_eq!(found("ALPHA mit"), 2);
        assert_eq!(found("alpha apache"), 1);
        assert_eq!(found("font"), 1);
        assert_eq!(found("ofl"), 1);
        assert_eq!(found("alpha ofl"), 0);
        assert_eq!(found("   "), 4);
    }

    #[test]
    fn a_text_is_joined_into_paragraphs_and_keeps_indented_lines() {
        let text = "Copyright 2026 Someone\n\nThe licence is\nbroken at eighty\ncolumns.\n  indented line\n  another\n* item one\n* item two\n\n\n(a) first\n(b) second\n";
        assert_eq!(
            paragraphs(text),
            [
                "Copyright 2026 Someone",
                "The licence is broken at eighty columns.\n  indented line\n  another\n* item one\n* item two",
                "(a) first\n(b) second",
            ]
        );
        assert_eq!(paragraphs("a\r\nb\r\n\r\nc"), ["a b", "c"]);
        assert!(paragraphs("\n \n").is_empty());
    }

    #[test]
    fn the_embedded_bundle_has_the_app_itself_to_credit() {
        let credits = Credits::open().expect("the build embedded it");
        assert!(!credits.is_empty());
        // The drawing stack is in every target.
        let wgpu = credits.search("wgpu");
        assert!(!wgpu.is_empty());
        let paragraphs = credits.text_of(wgpu[0]);
        assert!(!paragraphs.is_empty());
        assert!(credits.entry(wgpu[0]).unwrap().source.starts_with("https://"));
    }
}
