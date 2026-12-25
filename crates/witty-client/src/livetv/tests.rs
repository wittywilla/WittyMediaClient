use std::time::{Duration, Instant};

use witty_client_api::types::{ChannelLimit, LimitFeature, Limits};

use super::guard::{Auto, Do, Still};
use super::watch::{Place, Tv, Watch, When, Wish};
use super::*;
use crate::engine::{LiveWindow, State, Status};

fn channel(key: &str, number: &str) -> Channel {
    Channel { key: key.into(), number: number.into(), name: format!("Channel {number}"), ..Channel::default() }
}

fn programme(start: i64, end: i64) -> Programme {
    Programme { start, end, title: format!("From {start}"), ..Programme::default() }
}

fn limits(json: serde_json::Value) -> Limits {
    serde_json::from_value(json).expect("limits as the server sends them")
}

#[test]
fn limits_that_cannot_be_read_allow_nothing() {
    let none = Allowed::of(None);
    assert!(!none.any() && !none.record);
    for key in ["lib-1", "tun-1", "other-1", "", "lib"] {
        assert!(!none.channel(key), "{key}");
    }
    assert!(!Allowed::default().any());
    assert!(Tv::new().allowed.is_none(), "nothing is known at first, so nothing plays");
}

#[test]
fn a_limit_on_a_kind_of_channel_is_a_limit_on_every_channel_of_it() {
    let mut limits = limits(serde_json::json!({}));
    let all = Allowed::of(Some(&limits));
    assert!(all.channel("lib-1") && all.channel("tun-1") && all.record);
    limits.channels = Some(ChannelLimit { library: true, tuner: false });
    limits.off = Some(vec![LimitFeature::Recordings]);
    let some = Allowed::of(Some(&limits));
    assert!(some.channel("lib-1") && !some.channel("tun-1") && some.any() && !some.record);
    assert!(!some.channel("new-1"), "a kind that isn't known is only for who may watch every kind");
    limits.channels = Some(ChannelLimit { library: false, tuner: false });
    assert!(!Allowed::of(Some(&limits)).any());
}

#[test]
fn every_403_is_a_no_and_an_encrypted_channel_names_another() {
    let plain = Refusal::of(403, b"", false);
    assert!(matches!(plain, Refusal::NotAllowed(_)));
    let rated = Refusal::of(403, br#"{"error":"this programme isn't for you","code":"programme-rating"}"#, false);
    assert_eq!(rated, Refusal::NotAllowed("This programme isn't for you.".into()));
    let body = br#"{"error":"protected","encrypted":true,"alternative":{"key":"tun-4","number":"4","name":"Four"}}"#;
    let Refusal::Encrypted { instead: Some(other), .. } = Refusal::of(403, body, false) else { panic!("encrypted") };
    assert_eq!(other.key, "tun-4");
    assert!(matches!(Refusal::of(404, b"", true), Refusal::NotKept(_)));
    assert_eq!(Refusal::of(404, b"", false), Refusal::Gone);
    assert!(matches!(Refusal::of(503, b"not json", false), Refusal::Busy(_)));
}

#[test]
fn a_number_is_typed_with_one_point_and_finds_its_channel() {
    let mut typed = String::new();
    assert!(!dial(&mut typed, '.'), "it doesn't begin with a point");
    for key in ['0', '4', '-', '1'] {
        assert!(dial(&mut typed, key));
    }
    assert!(!dial(&mut typed, '.') && !dial(&mut typed, 'x'));
    let channels = [channel("tun-1", "4"), channel("tun-2", "4.1"), channel("tun-3", "")];
    assert_eq!(dialled(&channels, &typed).map(|one| one.key.as_str()), Some("tun-2"));
    assert_eq!(dialled(&channels, "4.").map(|one| one.key.as_str()), Some("tun-1"));
    assert!(dialled(&channels, "0").is_none() && dialled(&channels, "5").is_none());
}

#[test]
fn channel_up_goes_round_and_passes_over_encrypted_ones() {
    let mut channels = vec![channel("a", "1"), channel("b", "2"), channel("c", "3")];
    channels[1].encrypted = "protected".into();
    let next = |key, by| beside(&channels, key, by).map(|one| one.key.as_str());
    assert_eq!((next("a", 1), next("c", 1), next("a", -1)), (Some("c"), Some("a"), Some("c")));
    assert_eq!((next("gone", 1), next("gone", -1)), (Some("a"), Some("c")));
    assert!(beside(&channels[..1], "a", 1).is_none(), "the only one has none beside it");
}

#[test]
fn how_far_behind_is_said_only_once_it_shows() {
    assert_eq!(behind(4.0), None);
    assert_eq!(behind(30.0).as_deref(), Some("30 s behind live"));
    assert_eq!(behind(150.0).as_deref(), Some("2 min behind live"));
    assert_eq!(behind(3900.0).as_deref(), Some("1 h 05 min behind live"));
}

#[test]
fn a_started_over_stream_is_told_on_the_schedules_clock() {
    let mut watch = Watch::new("lib-1", When::Past { from: 1000, to: None }, Place::Full, Wish::Auto, None);
    watch.take(Tuned::default());
    assert_eq!(watch.at(), 1000.0);
    watch.learn(Some(LiveWindow { start: 5000.0, end: 5060.0, over: false }));
    watch.status = Status { position: 5030.0, duration: None, state: State::Playing };
    assert_eq!(watch.at(), 1030.0);
    assert_eq!(watch.kept(), Some((1000.0, 1060.0)));
    assert_eq!(watch.stream(1010.0), 5010.0);
    // The window moves on; the clocks stay as they were.
    watch.learn(Some(LiveWindow { start: 5020.0, end: 5090.0, over: false }));
    assert_eq!(watch.at(), 1030.0);
}

#[test]
fn only_a_break_that_is_over_can_be_skipped() {
    let mut watch = Watch::new("lib-1", When::Now, Place::Full, Wish::Auto, None);
    let now = seconds() as i64;
    let breaks = vec![Span { start: now - 600, end: now - 500 }, Span { start: now - 30, end: now + 30 }];
    watch.take(Tuned { timeline: Some(Timeline { breaks, ..Timeline::default() }), ..Tuned::default() });
    watch.status.position = (now - 550) as f64;
    assert_eq!(watch.break_now().map(|span| span.end), Some(now - 500));
    watch.status.position = now as f64;
    assert_eq!(watch.break_now(), None);
}

#[test]
fn a_picture_that_keeps_waiting_gets_smaller_and_grows_when_there_is_room() {
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let mut auto = Auto::new(None, start);
    assert_eq!(auto.choice(), "");
    assert_eq!(auto.look(true, at(10)), None);
    assert_eq!(auto.look(true, at(17)).as_deref(), Some("h720-b3000"));
    assert_eq!(auto.look(true, at(20)), None, "a change waits by itself");
    assert_eq!(auto.look(false, at(60)), None);
    assert_eq!(auto.look(false, at(120)).as_deref(), Some(""));
    assert_eq!(super::guard::height("h540-b2000"), Some(540));
    assert_eq!(super::guard::height(""), None);
}

#[test]
fn sound_is_silenced_while_the_picture_stands_still_and_comes_back_with_it() {
    let start = Instant::now();
    let at = |millis: u64| start + Duration::from_millis(millis);
    let mut still = Still::default();
    assert_eq!(still.look(10, 1.0, true, at(0)), None);
    assert_eq!(still.look(10, 2.0, true, at(1000)), None);
    assert_eq!(still.look(10, 5.0, true, at(4000)), Some(Do::Silence));
    assert_eq!(still.look(10, 6.0, true, at(5000)), Some(Do::Seek));
    assert_eq!(still.look(20, 7.0, true, at(6000)), Some(Do::Sound));
    assert_eq!(still.look(20, 8.0, false, at(20_000)), None, "a picture that waits isn't one that stands still");
}

#[test]
fn a_reminder_comes_before_its_programme_and_stays_after_it_began() {
    let mut tv = Tv::new();
    tv.reminders = vec![Reminder { id: 7, start: 1000, end: 2000, ..Reminder::default() }];
    let due = |tv: &Tv, now: f64| tv.due(now).map(|one| one.id);
    assert_eq!((due(&tv, 900.0), due(&tv, 950.0), due(&tv, 1500.0), due(&tv, 2000.0)), (None, Some(7), Some(7), None));
    tv.dismissed.insert(7);
    assert_eq!(due(&tv, 1500.0), None);
}

#[test]
fn a_recording_with_minutes_around_it_is_the_programmes() {
    let recording = Recording {
        channel_key: "tun-1".into(),
        start: 940,
        stop: 2060,
        status: "scheduled".into(),
        ..Recording::default()
    };
    assert!(recording.covers("tun-1", &programme(1000, 2000)));
    assert!(!recording.covers("tun-2", &programme(1000, 2000)));
    assert!(!recording.covers("tun-1", &programme(2000, 3000)));
    let over = Recording { status: "done".into(), ..recording };
    assert!(!over.covers("tun-1", &programme(1000, 2000)));
}

#[test]
fn what_is_of_a_channel_that_is_not_allowed_is_not_shown() {
    let reminder = |channel: &str| Reminder { channel: channel.into(), ..Reminder::default() };
    let recording = |channel: &str| Recording { channel_key: channel.into(), ..Recording::default() };
    let both = || (vec![reminder("lib-1"), reminder("tun-1")], vec![recording("lib-2"), recording("tun-2")]);
    let (mut reminders, mut recordings) = both();
    trim(Allowed { library: true, tuner: false, record: true }, &mut reminders, &mut recordings);
    assert_eq!((reminders.len(), recordings.len()), (1, 1));
    assert_eq!(reminders[0].channel, "lib-1");
    let (mut reminders, mut recordings) = both();
    trim(Allowed::of(None), &mut reminders, &mut recordings);
    assert!(reminders.is_empty() && recordings.is_empty(), "nothing is known, so nothing is shown");
}

#[test]
fn a_channel_is_found_by_its_name_or_its_number() {
    let one = Channel { number: "4.1".into(), name: "Harbour News".into(), ..Channel::default() };
    for typed in ["", "harbour", "news har", "4", "4.1", "4-1"] {
        assert!(finds(&one, typed), "{typed}");
    }
    for typed in ["5", "harbour sport", "1"] {
        assert!(!finds(&one, typed), "{typed}");
    }
}

#[test]
fn the_look_is_the_persons_then_the_themes_then_the_apps_then_modern() {
    use witty_screens::tv_look;
    assert_eq!(tv_look("teletext", "classic", "", "satellite"), "teletext");
    assert_eq!(tv_look("custom", "classic", "", "satellite"), "custom");
    assert_eq!(tv_look("made-up", "classic", "", "satellite"), "classic");
    assert_eq!(tv_look("", "custom", "", "satellite"), "satellite");
    assert_eq!(tv_look("", "", "", ""), "modern");
}

#[test]
fn no_words_about_what_is_next_over_credits_the_stream_has_squeezed() {
    let up: UpNext = serde_json::from_value(serde_json::json!({
        "at": [100], "sec": 10, "squeeze": true, "credits": {"start": 3000, "end": 3100}
    }))
    .expect("read");
    assert!(!up.squeezed(2999.0));
    assert!(up.squeezed(3000.0) && up.squeezed(3098.0));
    assert!(!up.squeezed(3099.0));
    assert!(!UpNext { squeeze: false, ..up }.squeezed(3050.0));
}
