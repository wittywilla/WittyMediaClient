//! The app's own words in the language somebody chose, in the way gettext has it: the English is in the program and is
//! the key, so words nobody translated yet are shown in English and nothing is ever blank. A language is one file,
//! `words/<tag>.po`, named in [`FILES`], which any translation tool opens.
//!
//! What a server sends, and what people wrote, is never looked up: only the app's own words go through [`tr`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, PoisonError, RwLock};

/// The catalogues there are: the language's tag, its name in itself, and its file. English needs none.
const FILES: &[(&str, &str, &str)] = &[];

type Words = HashMap<String, &'static str>;

static WORN: LazyLock<RwLock<Option<Words>>> = LazyLock::new(|| RwLock::new(None));

/// Whether the interface language is written right to left, as [`speak`] last settled it.
static MIRRORED: AtomicBool = AtomicBool::new(false);

/// Whether a language is written right to left. A script in the tag says so by itself; without one the language does.
fn right_to_left(language: &str) -> bool {
    // A system may say it as `ar_EG.UTF-8`.
    let tag = language.split(['.', '@']).next().unwrap_or_default();
    let mut parts = tag.split(['-', '_']);
    let primary = parts.next().unwrap_or_default().to_ascii_lowercase();
    let script = parts.find(|part| part.len() == 4 && part.bytes().all(|byte| byte.is_ascii_alphabetic()));
    match script {
        Some(script) => ["arab", "hebr", "thaa"].iter().any(|known| script.eq_ignore_ascii_case(known)),
        None => ["ar", "he", "iw", "fa", "ur", "ps", "sd", "ug", "yi", "dv", "ckb"].contains(&primary.as_str()),
    }
}

/// Whether the screens that can mirror do.
pub fn mirrored() -> bool {
    MIRRORED.load(Ordering::Relaxed)
}

/// The languages the app's words can be had in, as a tag and a name.
pub fn languages() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("en", "English")).chain(FILES.iter().map(|(tag, name, _)| (*tag, *name)))
}

/// The tag to use for what somebody chose, or else for what the system speaks.
fn settled(chosen: Option<&str>) -> &'static str {
    let system = sys_locale::get_locale();
    let wanted = chosen.or(system.as_deref()).unwrap_or("en");
    let first = |tag: &str| tag.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
    languages()
        .find(|(tag, _)| tag.eq_ignore_ascii_case(wanted))
        .or_else(|| languages().find(|(tag, _)| first(tag) == first(wanted)))
        .map_or("en", |(tag, _)| tag)
}

fn read(file: &str) -> Words {
    match rspolib::pofile(file) {
        Ok(catalogue) => catalogue
            .entries
            .into_iter()
            .filter(|entry| !entry.fuzzy() && !entry.obsolete)
            .filter_map(|entry| Some((entry.msgid, &*entry.msgstr.filter(|words| !words.is_empty())?.leak())))
            .collect(),
        Err(problem) => {
            log::error!("A file of words can't be read: {problem}");
            Words::new()
        }
    }
}

/// Speaks this language from now on: a tag, or `None` for the system's.
pub fn speak(chosen: Option<&str>) {
    let tag = settled(chosen);
    // From what was asked for, not from the catalogue: words nobody translated are still read by the same person.
    let wanted = chosen.map(str::to_owned).or_else(sys_locale::get_locale);
    MIRRORED.store(wanted.as_deref().is_some_and(right_to_left), Ordering::Relaxed);
    let words = FILES.iter().find(|(known, ..)| *known == tag).map(|(.., file)| read(file));
    *WORN.write().unwrap_or_else(PoisonError::into_inner) = words;
}

/// The app's own words, in the language that is spoken.
pub fn tr(english: &str) -> String {
    let worn = WORN.read().unwrap_or_else(PoisonError::into_inner);
    worn.as_ref().and_then(|words| words.get(english)).map_or_else(|| english.to_owned(), |words| (*words).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_or_its_script_says_which_way_it_reads() {
        for tag in ["ar", "ar-EG", "he_IL.UTF-8", "iw", "FA-ir", "ur", "ps", "sd", "ug", "yi", "dv", "ckb", "ku-Arab"] {
            assert!(right_to_left(tag), "{tag}");
        }
        for tag in ["pa-Arab-PK", "az_Arab", "xx-Hebr", "xx-thaa"] {
            assert!(right_to_left(tag), "{tag}");
        }
        for tag in ["en", "en-GB", "da_DK.UTF-8", "ku", "ku-Latn", "ug-Cyrl", "zh-Hans-CN", "arn", "", "C"] {
            assert!(!right_to_left(tag), "{tag}");
        }
    }

    #[test]
    fn words_nobody_translated_stay_english_and_unsure_ones_are_left_out() {
        let file = "msgid \"\"\nmsgstr \"\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\n\
            msgid \"Settings\"\nmsgstr \"Indstillinger\"\n\n#, fuzzy\nmsgid \"Home\"\nmsgstr \"Hus\"\n\n\
            msgid \"Look\"\nmsgstr \"\"\n";
        let words = read(file);
        assert_eq!(words.get("Settings"), Some(&"Indstillinger"));
        assert!(!words.contains_key("Home") && !words.contains_key("Look"));
        assert_eq!(settled(Some("en-GB")), "en");
        assert_eq!(settled(Some("no such language")), "en");
        assert_eq!(tr("Never translated"), "Never translated");
    }
}
