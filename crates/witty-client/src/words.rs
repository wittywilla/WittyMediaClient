//! The app's own words in the language somebody chose, in the way gettext has it: the English is in the program and is
//! the key, so words nobody translated yet are shown in English and nothing is ever blank. A language is one file,
//! `words/<tag>.po`, which any translation tool opens. They hold the web app's translations of the same sentences.
//!
//! What a server sends, and what people wrote, is never looked up: only the app's own words go through [`tr`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, PoisonError, RwLock};

/// A language the app is offered in.
#[derive(Debug)]
pub struct Language {
    pub tag: &'static str,
    /// Its name in its own words and script.
    pub own: &'static str,
    /// Its English name, which it can also be searched by.
    pub english: &'static str,
    /// "partly in English", in itself. Every language but English is: the catalogues only hold what the web app
    /// has a translation of.
    pub partly: &'static str,
}

macro_rules! languages {
    ($($tag:literal $own:literal $english:literal $partly:literal)*) => {
        &[$(Language { tag: $tag, own: $own, english: $english, partly: $partly }),*]
    };
}

/// Every language there is, English first and the rest as the web app lists them.
pub const LANGUAGES: &[Language] = languages! {
    "en" "English" "English" "partly in English"
    "es" "Español" "Spanish" "en parte en inglés"
    "fr" "Français" "French" "en partie en anglais"
    "de" "Deutsch" "German" "teilweise auf Englisch"
    "it" "Italiano" "Italian" "in parte in inglese"
    "pt-BR" "Português (Brasil)" "Portuguese (Brazil)" "em parte em inglês"
    "pt-PT" "Português europeu" "Portuguese (Portugal)" "em parte em inglês"
    "nl" "Nederlands" "Dutch" "deels in het Engels"
    "sv" "Svenska" "Swedish" "delvis på engelska"
    "da" "Dansk" "Danish" "delvist på engelsk"
    "no" "Norsk" "Norwegian" "delvis på engelsk"
    "fi" "Suomi" "Finnish" "osittain englanniksi"
    "pl" "Polski" "Polish" "częściowo po angielsku"
    "cs" "Čeština" "Czech" "částečně v angličtině"
    "hu" "Magyar" "Hungarian" "részben angolul"
    "el" "Ελληνικά" "Greek" "εν μέρει στα αγγλικά"
    "tr" "Türkçe" "Turkish" "kısmen İngilizce"
    "ru" "Русский" "Russian" "частично на английском"
    "uk" "Українська" "Ukrainian" "частково англійською"
    "ja" "日本語" "Japanese" "一部は英語"
    "ko" "한국어" "Korean" "일부는 영어"
    "zh" "中文" "Chinese" "部分为英文"
    "hi" "हिन्दी" "Hindi" "कुछ हिस्सा अंग्रेज़ी में"
    "ar" "العربية" "Arabic" "جزئيًا بالإنجليزية"
    "he" "עברית" "Hebrew" "חלקית באנגלית"
    "th" "ไทย" "Thai" "บางส่วนเป็นภาษาอังกฤษ"
    "vi" "Tiếng Việt" "Vietnamese" "một phần bằng tiếng Anh"
};

/// The file of words of a language. English needs none.
fn catalogue(tag: &str) -> Option<&'static str> {
    macro_rules! files {
        ($($known:literal)*) => {
            match tag {
                $($known => Some(include_str!(concat!("../words/", $known, ".po"))),)*
                _ => None,
            }
        };
    }
    files!("es" "fr" "de" "it" "pt-BR" "pt-PT" "nl" "sv" "da" "no" "fi" "pl" "cs" "hu" "el" "tr" "ru" "uk" "ja" "ko" "zh" "hi" "ar" "he" "th" "vi")
}

/// The offered language a system's tag means: `nb_NO.UTF-8` is Norwegian, `pt-AO` the Portuguese of Portugal.
fn offered(locale: &str) -> Option<&'static Language> {
    let tag = locale.split(['.', '@']).next().unwrap_or_default();
    let mut parts = tag.split(['-', '_']);
    let first = parts.next().unwrap_or_default().to_ascii_lowercase();
    let wanted = match first.as_str() {
        "nb" | "nn" => "no".to_owned(),
        "iw" => "he".to_owned(),
        "pt" => {
            let region = parts.find(|part| part.len() == 2);
            if region.is_none_or(|region| region.eq_ignore_ascii_case("BR")) { "pt-BR" } else { "pt-PT" }.to_owned()
        }
        _ => first,
    };
    LANGUAGES.iter().find(|language| language.tag == wanted)
}

/// The languages this device asks for that are offered, best first, each once.
pub fn device() -> Vec<&'static Language> {
    let mut mine: Vec<&'static Language> = Vec::new();
    for language in sys_locale::get_locales().filter_map(|locale| offered(&locale)) {
        if !mine.iter().any(|known| known.tag == language.tag) {
            mine.push(language);
        }
    }
    mine
}

/// The language that is spoken for a choice, or for the device's without one.
pub fn spoken(chosen: Option<&str>) -> &'static Language {
    let found = match chosen {
        Some(tag) => offered(tag),
        None => device().first().copied(),
    };
    found.unwrap_or(&LANGUAGES[0])
}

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
    LANGUAGES.iter().map(|language| (language.tag, language.own))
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
    let tag = spoken(chosen).tag;
    // From what was asked for, not from the catalogue: words nobody translated are still read by the same person.
    let wanted = chosen.map(str::to_owned).or_else(sys_locale::get_locale);
    MIRRORED.store(wanted.as_deref().is_some_and(right_to_left), Ordering::Relaxed);
    let words = catalogue(tag).map(read);
    *WORN.write().unwrap_or_else(PoisonError::into_inner) = words;
}

/// The app's own words, in the language that is spoken.
pub fn tr(english: &str) -> String {
    said(english).to_owned()
}

/// [`tr`] with nothing copied, for words that are only looked at.
pub fn said(english: &str) -> &str {
    let worn = WORN.read().unwrap_or_else(PoisonError::into_inner);
    worn.as_ref().and_then(|words| words.get(english).copied()).unwrap_or(english)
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
        assert_eq!(spoken(Some("en-GB")).tag, "en");
        assert_eq!(spoken(Some("no such language")).tag, "en");
        assert_eq!(tr("Never translated"), "Never translated");
    }

    #[test]
    fn a_systems_tag_finds_its_language_and_every_language_has_its_words() {
        for (locale, tag) in
            [("nb_NO.UTF-8", "no"), ("iw", "he"), ("pt", "pt-BR"), ("pt-AO", "pt-PT"), ("zh-Hans-CN", "zh")]
        {
            assert_eq!(offered(locale).map(|language| language.tag), Some(tag), "{locale}");
        }
        assert!(offered("C").is_none());
        for language in &LANGUAGES[1..] {
            let words = read(catalogue(language.tag).unwrap());
            assert!(words.contains_key("Choose your language"), "{}", language.tag);
            assert!(words.contains_key("Continue"), "{}", language.tag);
        }
    }
}
