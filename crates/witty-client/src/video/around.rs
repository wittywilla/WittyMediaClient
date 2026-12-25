//! Around a film or an episode: whether anyone is still watching, "What did they say?" and the sleep timer's fade.

use crate::tracks::Choice;

/// After how many episodes played by themselves it asks, until the account's own number is heard. 0 never asks.
pub const USUAL: i32 = 3;
/// The numbers offered.
pub const ASKS: [i32; 4] = [0, 2, 3, 5];
/// How far back "What did they say?" goes.
pub const BACK: f64 = 10.0;
/// The last seconds before the sleep timer pauses, over which the sound goes down.
pub const FADE: f64 = 10.0;

/// The episodes autoplay has started since anything was pressed.
#[derive(Debug)]
pub struct Patience {
    most: i32,
    unattended: i32,
}

impl Default for Patience {
    fn default() -> Self {
        Self { most: USUAL, unattended: 0 }
    }
}

impl Patience {
    /// A key, a pointer, a touch or a remote was pressed: someone is there.
    pub fn heard(&mut self) {
        self.unattended = 0;
    }

    pub fn set(&mut self, most: i32) {
        self.most = most;
    }

    /// Autoplay would go on. `true`: it does, and is counted. `false`: ask first.
    pub fn goes_on(&mut self) -> bool {
        if self.most > 0 && self.unattended >= self.most {
            return false;
        }
        self.unattended += 1;
        true
    }
}

/// Subtitles that were turned on to hear something again, until playback passes where it was.
#[derive(Debug)]
pub struct Said {
    pub until: f64,
    /// Playback has been seen back before `until`.
    pub began: bool,
}

impl Said {
    pub const fn new(until: f64) -> Self {
        Self { until, began: false }
    }

    /// Whether playback, now at `position`, has passed where it was.
    pub fn passed(&mut self, position: f64) -> bool {
        if position < self.until - 0.5 {
            self.began = true;
            return false;
        }
        self.began && position >= self.until
    }
}

/// The subtitles to turn on: full ones before forced, then in the language being heard, then ones this device draws
/// before ones the server has to burn in.
pub fn said_pick<'a>(choices: &'a [Choice], heard: Option<&str>) -> Option<&'a Choice> {
    let score = |one: &Choice| {
        let spoken = heard.is_some() && one.language.as_deref() == heard;
        u8::from(!one.forced) * 4 + u8::from(spoken) * 2 + u8::from(!one.asks)
    };
    // The first of equals: the list has the likely ones first.
    choices.iter().filter(|one| one.works()).rev().max_by_key(|one| score(one))
}

/// How loud it is with `left` seconds until the sleep timer pauses it.
pub fn faded(volume: f64, left: f64) -> f64 {
    volume * (left / FADE).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, Read, Write};

    use super::*;

    #[test]
    fn it_asks_after_its_number_of_episodes_with_nothing_pressed() {
        let mut patience = Patience::default();
        assert!(patience.goes_on() && patience.goes_on() && patience.goes_on());
        assert!(!patience.goes_on());
        patience.heard();
        assert!(patience.goes_on());
        patience.set(0);
        assert!((0..20).all(|_| patience.goes_on()));
    }

    /// A child's episodes for the day are used up: the server's words are passed on, and it is known by its code, which
    /// is what stops autoplay from going round it.
    #[test]
    fn the_episode_limit_is_known_and_its_words_are_the_servers() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
<<<<<<< HEAD
            // The whole request, however it arrives: closing with some of it unread resets the connection, and the
            // answer is lost.
            let mut asked = Vec::new();
            let mut part = [0; 8192];
            while let Ok(read @ 1..) = stream.read(&mut part) {
                asked.extend_from_slice(&part[..read]);
                let text = String::from_utf8_lossy(&asked);
                let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                let length = head.lines().find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse::<usize>().ok())?
                });
                if body.len() >= length.unwrap_or(0) {
                    break;
                }
            }
=======
            // All of the request is taken first: an answer that closes on the rest of it is lost to the one asking.
            let mut asked = std::io::BufReader::new(stream.try_clone().unwrap());
            let mut length = 0;
            let mut line = String::new();
            while asked.read_line(&mut line).is_ok_and(|read| read > 2) {
                if let Some(said) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = said.trim().parse().unwrap_or(0);
                }
                line.clear();
            }
            let _ = asked.read_exact(&mut vec![0; length]);
>>>>>>> origin/testing
            let body = r#"{"type":"about:blank","status":403,"code":"episode_limit","title":"No more","detail":"Good night."}"#;
            let _ = write!(
                stream,
                "HTTP/1.1 403 Forbidden\r\nContent-Type: application/problem+json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
        });
        let api = crate::api::Api::new(address);
        let refused = api.play("1", false, crate::video::Request::default(), None);
        assert_eq!(refused.err().as_deref(), Some("Good night."));
        assert_eq!(api.episodes_used_up().as_deref(), Some("Good night."));
    }
}
