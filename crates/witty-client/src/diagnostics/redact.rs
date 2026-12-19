//! Takes the secrets out of words before they are written to the log, copied, saved or sent anywhere.
//!
//! What goes: a sign-in token wherever it is (a `Bearer` header, a `token=` in an address, a long run of letters and
//! digits that is plainly a key), a password or PIN written next to its name, the user and password in front of an address's
//! `@`, and the secret in a share link. The server's name and address stay: they are what someone helping needs.

/// Names whose value is a secret, when one is written next to them with `=` or `:`.
const KEYS: &[&str] = &[
    "token",
    "access_token",
    "refresh_token",
    "st",
    "key",
    "apikey",
    "api_key",
    "api-key",
    "secret",
    "password",
    "passwd",
    "pass",
    "pin",
    "parents_pin",
    "cookie",
    "set-cookie",
    "sig",
    "signature",
    "session",
    "x-emby-token",
    "x-api-key",
];

/// A run of letters and digits this long, with both, is taken for a key.
const KEY_LENGTH: usize = 32;

const HIDDEN: &str = "hidden";

fn word_char(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_' || letter == '-'
}

fn ends_value(letter: char) -> bool {
    letter.is_whitespace() || matches!(letter, '"' | '\'' | '&' | ',' | '}' | ')' | ']' | ';' | '#' | '<' | '>')
}

/// Whether `text` begins with `word`, ignoring case.
fn begins(text: &str, word: &str) -> bool {
    text.get(..word.len()).is_some_and(|start| start.eq_ignore_ascii_case(word))
}

/// The words with every secret in them replaced by "hidden".
pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        line_of(line, &mut out);
    }
    out
}

fn line_of(line: &str, out: &mut String) {
    let mut at = 0;
    let mut before = ' ';
    while at < line.len() {
        let rest = &line[at..];
        let letter = rest.chars().next().unwrap_or(' ');
        if !word_char(before) {
            if let Some(used) = secret_at(rest, out) {
                at += used;
                before = ' ';
                continue;
            }
            if letter.is_ascii_alphanumeric()
                && let Some(used) = key_run(rest)
            {
                out.push_str(HIDDEN);
                at += used;
                before = 'x';
                continue;
            }
        }
        if letter == ':'
            && rest.starts_with("://")
            && let Some(used) = userinfo(rest, out)
        {
            at += used;
            before = ' ';
            continue;
        }
        out.push(letter);
        at += letter.len_utf8();
        before = letter;
    }
}

/// A `Bearer` word, a share link or a secret's name with its value at the start of `rest`: what is written for it, and how
/// much of `rest` it used.
fn secret_at(rest: &str, out: &mut String) -> Option<usize> {
    if begins(rest, "bearer")
        && rest[6..].starts_with(char::is_whitespace)
        && let Some((_, end)) = value_after(&rest[6..], false)
    {
        out.push_str("Bearer ");
        out.push_str(HIDDEN);
        return Some(6 + end);
    }
    if begins(rest, "authorization")
        && let Some(used) = separator(&rest[13..])
    {
        // The whole line: "Basic abc" is two words.
        let end = rest.find('\n').unwrap_or(rest.len());
        out.push_str(&rest[..13 + used]);
        out.push_str(HIDDEN);
        return Some(end);
    }
    for key in KEYS {
        if !begins(rest, key) {
            continue;
        }
        let after = &rest[key.len()..];
        // A closing quote, as in JSON.
        let quote = after.strip_prefix(['"', '\'']).map_or(0, |_| 1);
        let Some(used) = separator(&after[quote..]) else { continue };
        let before = key.len() + quote + used;
        let Some((start, end)) = value_after(&after[quote + used..], true) else { continue };
        out.push_str(&rest[..before + start]);
        out.push_str(HIDDEN);
        return Some(before + end);
    }
    None
}

/// How much of `text` is `=` or `:` with spaces round it, when it begins with that.
fn separator(text: &str) -> Option<usize> {
    let spaces = text.len() - text.trim_start_matches(' ').len();
    let after = &text[spaces..];
    let mark = after.chars().next().filter(|mark| matches!(mark, '=' | ':'))?;
    let more = after[1..].len() - after[1..].trim_start_matches(' ').len();
    // "key://" is an address and not a key with a value.
    if mark == ':' && after[1..].starts_with("//") {
        return None;
    }
    Some(spaces + mark.len_utf8() + more)
}

/// Where the value to hide begins and ends in `text`: after one opening quote if there is one, up to what ends a value.
/// `None` when there is nothing there, or it is already hidden.
fn value_after(text: &str, quoted: bool) -> Option<(usize, usize)> {
    let skip = text.len() - text.trim_start_matches(char::is_whitespace).len();
    let mut start = skip;
    if quoted && text[start..].starts_with(['"', '\'']) {
        start += 1;
    }
    let length: usize = text[start..].chars().take_while(|letter| !ends_value(*letter)).map(char::len_utf8).sum();
    (length > 0 && &text[start..start + length] != HIDDEN).then_some((start, start + length))
}

/// A run of letters and digits long enough to be a key, at the start of `rest`: how long it is.
fn key_run(rest: &str) -> Option<usize> {
    let length = rest.find(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_' || letter == '-'));
    let length = length.unwrap_or(rest.len());
    let run = &rest[..length];
    (length >= KEY_LENGTH
        && run.bytes().any(|byte| byte.is_ascii_digit())
        && run.bytes().any(|byte| byte.is_ascii_alphabetic()))
    .then_some(length)
}

/// At the `://` of an address: when the part before the first `/` has an `@`, what is in front of it goes. How much of
/// `rest` was used, `None` when nothing was to go.
fn userinfo(rest: &str, out: &mut String) -> Option<usize> {
    let body = &rest[3..];
    let end =
        body.find(|letter: char| matches!(letter, '/' | '?' | '#') || letter.is_whitespace()).unwrap_or(body.len());
    let at = body[..end].rfind('@')?;
    out.push_str("://");
    out.push_str(HIDDEN);
    Some(3 + at)
}

/// Words that are safe to send or save: the secrets out, and no longer than `most` characters.
pub fn clean(text: &str, most: usize) -> String {
    let said = redact(text);
    match said.char_indices().nth(most) {
        Some((cut, _)) => format!("{}…", &said[..cut]),
        None => said,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bearer_token_and_a_token_in_an_address_go() {
        assert_eq!(redact("Authorization: Bearer abc.def-123 sent"), "Authorization: hidden");
        assert_eq!(redact("sent Bearer abc123 ok"), "sent Bearer hidden ok");
        assert_eq!(
            redact("GET http://10.0.0.5:8096/api/media/film.mp4?st=s3cr3t&w=480 failed"),
            "GET http://10.0.0.5:8096/api/media/film.mp4?st=hidden&w=480 failed"
        );
    }

    #[test]
    fn a_password_next_to_its_name_goes_in_any_of_the_ways_it_is_written() {
        assert_eq!(
            redact(r#"{"name":"sam","password":"hunter2","x":1}"#),
            r#"{"name":"sam","password":"hidden","x":1}"#
        );
        assert_eq!(redact("password=hunter2 pin: 4321"), "password=hidden pin: hidden");
        assert_eq!(redact("token = abc"), "token = hidden");
    }

    #[test]
    fn the_user_and_password_of_an_address_go_and_the_host_stays() {
        assert_eq!(redact("at https://sam:hunter2@media.example/x"), "at https://hidden@media.example/x");
        assert_eq!(redact("at https://media.example:8096/x?a=b"), "at https://media.example:8096/x?a=b");
    }

    #[test]
    fn a_long_key_is_taken_for_one_and_ordinary_words_stay() {
        let key = "9f8e7d6c5b4a39281706f5e4d3c2b1a09f8e7d6c";
        assert_eq!(redact(&format!("the key was {key}!")), "the key was hidden!");
        assert_eq!(redact("monkey=banana and stone: cold"), "monkey=banana and stone: cold");
        assert_eq!(
            redact("ExtremelyLongFunctionNameWithoutAnyDigitsAtAll is fine"),
            "ExtremelyLongFunctionNameWithoutAnyDigitsAtAll is fine"
        );
        assert_eq!(redact("No answer from the server: timed out"), "No answer from the server: timed out");
    }

    #[test]
    fn lines_stay_lines_and_nothing_is_hidden_twice() {
        assert_eq!(redact("a token=x\nb pin=1\n"), "a token=hidden\nb pin=hidden\n");
        assert_eq!(redact("token=hidden"), "token=hidden");
        assert_eq!(redact("Ünïcödé token=é ok"), "Ünïcödé token=hidden ok");
    }

    #[test]
    fn clean_cuts_long_words_on_a_letter() {
        assert_eq!(clean("aé😀bc", 3), "aé😀…");
        assert_eq!(clean("short", 50), "short");
    }
}
