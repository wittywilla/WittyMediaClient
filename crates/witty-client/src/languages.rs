//! Names for the languages tracks come in. Files tag them with two letters or three, and both mean the same.

/// Two-letter tag, the three-letter ones that mean it, and its name.
const KNOWN: &[(&str, &[&str], &str)] = &[
    ("ar", &["ara"], "Arabic"),
    ("cs", &["ces", "cze"], "Czech"),
    ("da", &["dan"], "Danish"),
    ("de", &["deu", "ger"], "German"),
    ("el", &["ell", "gre"], "Greek"),
    ("en", &["eng"], "English"),
    ("es", &["spa"], "Spanish"),
    ("fi", &["fin"], "Finnish"),
    ("fr", &["fra", "fre"], "French"),
    ("fa", &["fas", "per"], "Persian"),
    ("he", &["heb"], "Hebrew"),
    ("hi", &["hin"], "Hindi"),
    ("hu", &["hun"], "Hungarian"),
    ("id", &["ind"], "Indonesian"),
    ("it", &["ita"], "Italian"),
    ("ja", &["jpn"], "Japanese"),
    ("ko", &["kor"], "Korean"),
    ("nb", &["nob"], "Norwegian"),
    ("nl", &["nld", "dut"], "Dutch"),
    ("no", &["nor"], "Norwegian"),
    ("pl", &["pol"], "Polish"),
    ("pt", &["por"], "Portuguese"),
    ("ro", &["ron", "rum"], "Romanian"),
    ("ru", &["rus"], "Russian"),
    ("sv", &["swe"], "Swedish"),
    ("th", &["tha"], "Thai"),
    ("tr", &["tur"], "Turkish"),
    ("uk", &["ukr"], "Ukrainian"),
    ("vi", &["vie"], "Vietnamese"),
    ("zh", &["zho", "chi"], "Chinese"),
];

/// The tag without its region or script, in lower case, and in its two-letter form when it has one.
fn base(tag: &str) -> String {
    let first = tag.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
    match KNOWN.iter().find(|(two, threes, _)| *two == first || threes.contains(&first.as_str())) {
        Some((two, ..)) => (*two).to_owned(),
        None => first,
    }
}

/// What a tag is called, when this knows.
pub fn name(tag: &str) -> Option<&'static str> {
    let base = base(tag);
    KNOWN.iter().find(|(two, ..)| *two == base).map(|(.., name)| *name)
}

/// Whether two tags are the same language, whatever their form.
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (base(a), base(b));
    !a.is_empty() && a == b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_letters_and_three_are_one_language() {
        assert!(same("en", "eng"));
        assert!(same("en-GB", "ENG"));
        assert!(same("fre", "fr-CA"));
        assert!(!same("en", "fr"));
        assert!(!same("", ""));
        assert_eq!(name("deu"), Some("German"));
        assert_eq!(name("xx"), None);
    }
}
