//! Music, books and podcasts, apart from the server and the screen: how it sounds and what of that is kept on this
//! device, lyrics in time, karaoke, and the sleep timer. What asks the server is `api/music.rs`, what draws is
//! `screens/music.rs`, and `app/listening.rs` puts them together.

pub mod karaoke;
pub mod looks;
pub mod lyrics;
pub mod sleep;
pub mod sound;
pub mod voice;

/// A number as a person writes it: no zeros at the end.
pub fn number(value: f64) -> String {
    let words = format!("{value:.2}");
    words.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Seconds as a person says them.
pub fn spoken(seconds: f64) -> String {
    let all = seconds.max(0.0) as u64;
    let parts = [(all / 3600, "hour"), (all / 60 % 60, "minute"), (all % 60, "second")];
    let said: Vec<String> = parts
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, word)| format!("{n} {word}{}", if *n == 1 { "" } else { "s" }))
        .collect();
    if said.is_empty() { "0 seconds".to_owned() } else { said.join(" ") }
}
