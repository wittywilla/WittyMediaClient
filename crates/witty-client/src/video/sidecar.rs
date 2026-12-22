//! Subtitles read by the client itself: a track the server sends beside the stream, or a file. Their lines are all here,
//! so they can be moved earlier or later and looked through for words, which a track inside the film can't be.

/// One line, and when it shows, in milliseconds of the title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub start: i64,
    pub end: i64,
    pub words: String,
}

/// The lines of one track, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    lines: Vec<Line>,
    /// How long the longest line shows, so that looking for what shows now needn't go through all of them.
    longest: i64,
}

/// The most a subtitle file is read as: a whole series of films is far smaller.
pub const LARGEST: usize = 16 * 1024 * 1024;

impl Lines {
    /// Reads WebVTT or SubRip, which differ only in their heads and in the point before the milliseconds.
    pub fn read(bytes: &[u8]) -> Self {
        let text = decode(bytes);
        let mut lines = Vec::new();
        let mut rows = text.lines().peekable();
        while let Some(row) = rows.next() {
            let Some((start, end)) = times(row) else { continue };
            let mut words = Vec::new();
            while let Some(said) = rows.next_if(|row| !row.trim().is_empty() && times(row).is_none()) {
                let said = plain(said);
                if !said.trim().is_empty() {
                    words.push(said.trim().to_owned());
                }
            }
            if end > start && !words.is_empty() {
                lines.push(Line { start, end, words: words.join("\n") });
            }
        }
        lines.sort_by_key(|line| line.start);
        let longest = lines.iter().map(|line| line.end - line.start).max().unwrap_or(0);
        Self { lines, longest }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// What shows at a place in the title, with the whole track `delay` later (earlier when it is less than nothing).
    pub fn at(&self, position: f64, delay: i64) -> Vec<String> {
        let now = (position * 1000.0) as i64 - delay;
        let from = self.lines.partition_point(|line| line.start < now - self.longest);
        self.lines[from..]
            .iter()
            .take_while(|line| line.start <= now)
            .filter(|line| now < line.end)
            .map(|line| line.words.clone())
            .collect()
    }

    /// When what shows next changes, in seconds of the title.
    pub fn next_change(&self, position: f64, delay: i64) -> Option<f64> {
        let now = (position * 1000.0) as i64 - delay;
        let from = self.lines.partition_point(|line| line.start < now - self.longest);
        self.lines[from..]
            .iter()
            .take_while(|line| line.start <= now + self.longest.max(600_000))
            .flat_map(|line| [line.start, line.end])
            .filter(|moment| *moment > now)
            .min()
            .map(|moment| (moment + delay) as f64 / 1000.0)
    }

    /// The lines with these words in them, whatever their case, and where in the title each is said.
    pub fn find(&self, words: &str, delay: i64, most: usize) -> Vec<(f64, String)> {
        let wanted = words.trim().to_lowercase();
        if wanted.is_empty() {
            return Vec::new();
        }
        self.lines
            .iter()
            .filter(|line| line.words.replace('\n', " ").to_lowercase().contains(&wanted))
            .take(most)
            .map(|line| (((line.start + delay).max(0)) as f64 / 1000.0, line.words.replace('\n', " ")))
            .collect()
    }
}

/// The words of a file, in UTF-8 or UTF-16 as its first bytes say, and otherwise as Windows wrote them in the west.
fn decode(bytes: &[u8]) -> String {
    let wide = |big: bool| {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|two| if big { u16::from_be_bytes([two[0], two[1]]) } else { u16::from_le_bytes([two[0], two[1]]) })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [0xFF, 0xFE, ..] => wide(false),
        [0xFE, 0xFF, ..] => wide(true),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => text.to_owned(),
            Err(_) => bytes.iter().map(|byte| char::from(*byte)).collect(),
        },
    }
}

/// `00:01:02.500 --> 00:01:04,000 position:50%` in milliseconds.
fn times(row: &str) -> Option<(i64, i64)> {
    let (start, end) = row.split_once("-->")?;
    Some((time(start.trim())?, time(end.trim().split_whitespace().next()?)?))
}

fn time(text: &str) -> Option<i64> {
    let (whole, part) = text.split_once(['.', ',']).unwrap_or((text, "0"));
    let mut seconds = 0_i64;
    for piece in whole.split(':') {
        seconds = seconds.checked_mul(60)?.checked_add(piece.trim().parse::<i64>().ok().filter(|n| *n >= 0)?)?;
    }
    let part: String = part.chars().take_while(char::is_ascii_digit).chain("000".chars()).take(3).collect();
    seconds.checked_mul(1000)?.checked_add(part.parse::<i64>().ok()?)
}

/// The words without their marks: `<i>`, `<v Name>`, `{\an8}` and the few names WebVTT writes characters by.
fn plain(row: &str) -> String {
    let mut out = String::with_capacity(row.len());
    let mut rest = row;
    while let Some(at) = rest.find(['<', '{']) {
        let (before, mark) = rest.split_at(at);
        out.push_str(before);
        let close = if mark.starts_with('<') { '>' } else { '}' };
        let is_mark = mark.starts_with("{\\")
            || mark[1..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '/') && mark.starts_with('<');
        match mark.find(close).filter(|_| is_mark) {
            Some(end) => rest = &mark[end + 1..],
            None => {
                out.push_str(&mark[..1]);
                rest = &mark[1..];
            }
        }
    }
    out.push_str(rest);
    for (name, with) in
        [("&lt;", "<"), ("&gt;", ">"), ("&nbsp;", " "), ("&lrm;", "\u{200E}"), ("&rlm;", "\u{200F}"), ("&amp;", "&")]
    {
        if out.contains(name) {
            out = out.replace(name, with);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MADE_UP: &str = "WEBVTT\n\n1\n00:01.000 --> 00:03.000 line:90%\n<i>Good</i> morning\n&amp; hello\n\n\
        00:00:02,500 --> 00:00:04,000\n{\\an8}Second\n";

    #[test]
    fn lines_come_with_their_times_and_without_their_marks() {
        let lines = Lines::read(MADE_UP.as_bytes());
        assert_eq!(lines.at(1.5, 0), ["Good morning\n& hello"]);
        assert_eq!(lines.at(2.6, 0), ["Good morning\n& hello", "Second"]);
        assert!(lines.at(0.5, 0).is_empty() && lines.at(4.0, 0).is_empty());
        assert_eq!(lines.next_change(0.0, 0), Some(1.0));
        assert_eq!(lines.next_change(2.6, 0), Some(3.0));
    }

    #[test]
    fn a_delay_moves_them_all_and_words_are_found_where_they_are_said() {
        let lines = Lines::read(MADE_UP.as_bytes());
        assert_eq!(lines.at(2.0, 1500), Vec::<String>::new());
        assert_eq!(lines.at(3.0, 1500), ["Good morning\n& hello"]);
        assert_eq!(lines.at(2.0, -1000), ["Second"]);
        assert_eq!(lines.find("MORNING & h", 500, 10), [(1.5, "Good morning & hello".to_owned())]);
        assert!(lines.find("  ", 0, 10).is_empty());
    }

    #[test]
    fn what_is_not_a_mark_stays_and_what_cannot_be_read_is_nothing() {
        assert_eq!(plain("2 < 3 {yes}"), "2 < 3 {yes}");
        assert!(Lines::read(b"not subtitles").is_empty());
        assert_eq!(time("1:02:03.5"), Some(3_723_500));
        assert_eq!(time("x"), None);
    }
}
