//! Times of the server in words: how long ago something was, and what the clock on the wall says at a time.

use jiff::Timestamp;
use jiff::tz::TimeZone;

/// How long ago a time was, such as "3 hours ago". Nothing for one that can't be read.
pub fn ago(time: &str, now: Timestamp) -> Option<String> {
    let minutes = now.duration_since(time.parse().ok()?).as_secs().max(0) / 60;
    let count = |n: i64, one: &str| if n == 1 { format!("1 {one} ago") } else { format!("{n} {one}s ago") };
    Some(match minutes {
        0 => "just now".to_owned(),
        1..60 => count(minutes, "minute"),
        60..1440 => count(minutes / 60, "hour"),
        1440..86_400 => count(minutes / 1440, "day"),
        _ => count(minutes / 43_200, "month"),
    })
}

/// The clock where the person is at a time of the server, such as "19:30".
pub fn clock(time: &str, here: TimeZone) -> Option<String> {
    let at = time.parse::<Timestamp>().ok()?.to_zoned_datetime(here);
    Some(crate::frame::time_of_day(at.hour().into(), at.minute().into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_told_in_words_and_on_the_clock_here() {
        let now: Timestamp = "2030-01-01T12:00:00Z".parse().unwrap();
        assert_eq!(ago("2030-01-01T11:59:30Z", now).as_deref(), Some("just now"));
        assert_eq!(ago("2030-01-01T11:00:00Z", now).as_deref(), Some("1 hour ago"));
        assert_eq!(ago("2029-12-30T12:00:00Z", now).as_deref(), Some("2 days ago"));
        assert_eq!(ago("soon", now), None);
        let ahead = TimeZone::fixed(jiff::tz::offset(2));
        assert_eq!(clock("2030-01-01T18:30:00Z", ahead).as_deref(), Some("20:30"));
        assert_eq!(clock("2030-01-02T02:15:00Z", TimeZone::fixed(jiff::tz::offset(-5))).as_deref(), Some("21:15"));
    }
}
