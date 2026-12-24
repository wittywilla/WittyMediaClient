use serde_json::json;
use witty_client_api::types::Playback;

use super::filters::tests::only;
use super::filters::{Act, Rule};
use super::pages::{self, Body, Ctx, Page, Pick};
use super::quality::Quality;
use super::segments::{Kind, Skip};
use super::sleep::Sleep;
use super::viewing::{Change, Kept, Scope};
use super::*;
use crate::engine::{Features, Snapshot};

/// A made-up episode with an intro, credits, two scenes, a muted word and a skipped scene.
fn playback() -> Playback {
    serde_json::from_value(json!({
        "id": "p1", "kind": "episode", "hasVideo": true, "method": "transcode", "reasons": [
            {"code": "video-codec", "detail": "The picture is in a form this device can't show"}],
        "url": "/api/media/made-up.mp4", "mimeType": "video/mp4", "positionMs": 0, "runtimeMs": 600_000,
        "audioTracks": [], "subtitleTracks": [], "aspectRatio": "2.39:1", "stereo3d": "sbs",
        "chapters": [
            {"startMs": 0, "endMs": 300_000, "title": "Opening"},
            {"startMs": 300_000, "endMs": 600_000}],
        "segments": [
            {"kind": "intro", "startMs": 5_000, "endMs": 25_000, "action": "auto"},
            {"kind": "credits", "startMs": 540_000, "endMs": 600_000, "action": "button"}],
        "filters": [
            {"category": "language", "severity": 2, "startMs": 100_000, "endMs": 101_000, "action": "mute"},
            {"category": "fright", "severity": 3, "startMs": 200_000, "endMs": 210_000, "action": "skip"}],
        "next": {"itemId": "2", "title": "Next one", "kind": "episode", "reason": "next-episode", "autoplay": true,
            "countdownSec": 10, "showAtMs": 540_000}
    }))
    .expect("a playback")
}

/// Mutes strong language and skips what is of no known kind.
fn rules() -> Rules {
    only(&[("language", Act::Mute, 1), ("other", Act::Skip, 1)])
}

fn session() -> (Session, Kept) {
    let kept = Kept::default();
    (Session::open(&playback(), &kept, "1", false, rules()), kept)
}

#[test]
fn what_the_server_says_becomes_scenes_marks_and_where_the_next_title_is_offered_from() {
    let (session, _) = session();
    assert_eq!(session.served.method, Method::Transcode);
    assert_eq!(session.served.scenes.len(), 2);
    assert_eq!(session.served.scenes[0].words(0), "Opening");
    assert_eq!(session.served.scenes[1].words(1), "Scene 2");
    assert_eq!(session.served.next_at, Some(540.0));
    assert_eq!(session.served.scene_at(10.0), Some(0));
    assert_eq!(session.served.scene_at(300.0), Some(1));
    // The seek bar's ticks: where each scene after the first begins.
    assert_eq!(session.marks(600.0), [0.5]);
    assert!(session.marks(0.0).is_empty());
}

#[test]
fn looking_at_the_place_skips_by_the_viewers_choices() {
    let (mut session, kept) = session();
    let now = Instant::now();
    // The intro is skipped by itself as it begins, and can be undone.
    let looked = session.look(5.5, true, &kept, now);
    assert_eq!(looked.jump, Some(25.0));
    assert!(session.skipper.undoing().is_some());
    // The credits are a button.
    session.look(545.0, true, &kept, now + Duration::from_secs(11));
    assert_eq!(session.prompt.as_ref().map(|prompt| prompt.words.as_str()), Some("Skip credits"));
}

#[test]
fn the_filters_mute_and_skip_and_give_the_sound_back() {
    let (mut session, _) = session();
    let now = Instant::now();
    let mut look = |at: f64, now: Instant| {
        let done = session.filter(at, 1.0, Some(600.0), (true, true), now);
        (done, session.muted, session.hidden, session.noted().map(str::to_owned))
    };
    assert_eq!(look(50.0, now).0, Filtered::default());
    let (done, muted, hidden, noted) = look(100.5, now);
    assert_eq!((done.mute, done.jump, muted, hidden), (Some(true), None, true, false));
    assert_eq!(noted.as_deref(), Some("Part muted"));
    assert_eq!(look(100.8, now).0.mute, None);
    assert_eq!(look(102.0, now).0.mute, Some(false));
    // The picture is away until the player has left the part.
    let (done, muted, hidden, noted) = look(201.0, now);
    assert_eq!((done.mute, done.jump, muted, hidden), (Some(true), Some(210.0), true, true));
    assert_eq!(noted.as_deref(), Some("Part skipped"));
    let (done, muted, hidden, _) = look(201.1, now);
    assert_eq!((done.jump, muted, hidden), (None, true, true), "not sent twice at once");
    let (done, _, hidden, _) = look(210.1, now);
    assert_eq!((done.mute, hidden), (Some(false), false));
    // The note goes by itself.
    assert_eq!(look(300.0, now + Duration::from_secs(10)).3, None);
}

#[test]
fn a_player_on_its_way_into_a_part_is_silent_before_it_gets_there() {
    let (mut session, _) = session();
    let now = Instant::now();
    session.sent(20.0, 100.5, now);
    assert_eq!(session.filter(20.0, 1.0, None, (true, true), now).mute, Some(true));
    assert!(session.filter_at.is_some());
    // One that never gets there isn't silent for ever.
    let later = now + Duration::from_secs(60);
    assert_eq!(session.filter(20.0, 1.0, None, (true, true), later).mute, Some(false));
}

#[test]
fn a_part_that_ends_with_the_title_goes_to_the_titles_end() {
    let (mut session, _) = session();
    let done = session.filter(205.0, 1.0, Some(210.4), (true, true), Instant::now());
    assert_eq!(done.jump, Some(210.4));
}

#[test]
fn nothing_is_waited_for_in_a_title_with_nothing_marked() {
    let plain: Playback = serde_json::from_value(json!({
        "id": "p2", "kind": "film", "hasVideo": true, "method": "direct", "reasons": [], "url": "/x.mp4",
        "mimeType": "video/mp4", "positionMs": 0, "audioTracks": [], "subtitleTracks": [], "chapters": [],
        "segments": []}))
    .unwrap();
    let kept = Kept::default();
    let session = Session::open(&plain, &kept, "9", false, Rules::Unread);
    assert_eq!(session.next_moment(10.0, 1.0, Instant::now(), &kept), None);
    assert_eq!(session.served.next_at, None);
}

#[test]
fn only_a_change_of_quality_or_one_eye_means_asking_the_server_again() {
    let (mut session, mut kept) = session();
    let first = kept.of("1");
    let plain = session.asked;
    assert_eq!(session.replay(first, &kept), None);
    kept.change(Scope::Everything, "1", Change::Fit(Fit::Fill));
    assert_eq!(session.replay(kept.of("1"), &kept), None);
    kept.change(Scope::ThisTitle, "1", Change::Quality(Quality::P480));
    assert_eq!(session.replay(kept.of("1"), &kept), Some(Request { quality: Quality::P480, ..plain }));
    kept.change(Scope::ThisTitle, "1", Change::ThreeD(ThreeD::Flat));
    assert_eq!(session.replay(kept.of("1"), &kept), Some(Request { quality: Quality::P480, flatten: true, ..plain }));
    session.asked = Request { quality: Quality::P480, flatten: true, ..plain };
    assert_eq!(session.replay(kept.of("1"), &kept), None);
    // The engine is told about the picture once, and again only when it changes.
    assert!(session.picture_to_send(kept.of("1")).is_some());
    assert!(session.picture_to_send(kept.of("1")).is_none());
    kept.change(Scope::Everything, "1", Change::Zoom(150));
    assert!(session.picture_to_send(kept.of("1")).is_some());
}

fn ctx<'a>(session: &'a Session, kept: &'a Kept, snapshot: &'a Snapshot, features: Features) -> Ctx<'a> {
    Ctx { kept, item: "1", session, snapshot, features, stats: None, sleep: Sleep::Off, now: Instant::now() }
}

#[test]
fn every_page_has_its_lines_and_a_way_back_and_nothing_is_a_dead_end() {
    let (mut session, kept) = session();
    session.chooses = true;
    let snapshot = Snapshot { position: 310.0, duration: Some(600.0), speed: 1.0, ..Snapshot::default() };
    let ctx = ctx(&session, &kept, &snapshot, Features::default());
    let menu = pages::lines(Page::Menu, &ctx);
    let labels: Vec<_> = menu.iter().map(|line| line.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Quality",
            "Picture",
            "Subtitle look",
            "Subtitle timing",
            "Find in the subtitles",
            "Scenes",
            "Skipping",
            "Content filters",
            "3D",
            "Sleep timer",
            "Equalizer",
            "Sound off or on",
            "Full screen",
            "Small window over the others",
            "Remote on the screen",
            "Play on another device",
            "Watch party",
            "Streaming",
            "Controls",
            "How this is playing",
            "Viewing settings",
            "Keys"
        ]
    );
    assert!(menu.iter().all(|line| line.pick.is_some()));
    for line in &menu {
        let Some(Pick::Open(page)) = &line.pick else { continue };
        let lines = pages::lines(*page, &ctx);
        assert!(!lines.is_empty(), "{page:?}");
        assert_eq!(lines[0].pick, Some(Pick::Open(Page::Menu)), "{page:?} has no way back");
        // Every choice names what it does, and words are never empty.
        assert!(lines.iter().all(|line| !line.label.is_empty()), "{page:?}");
    }
    // The scene the film is in is the chosen one, and pressing another goes there.
    let scenes = pages::lines(Page::Scenes, &ctx);
    assert_eq!(scenes[1].kind, Body::Radio(false));
    assert_eq!(scenes[2].kind, Body::Radio(true));
    assert_eq!(scenes[1].pick, Some(Pick::Seek(0.0)));
    assert_eq!(scenes[2].detail.as_deref(), Some("Playing now"));
}

#[test]
fn a_page_says_when_the_player_cant_do_what_is_chosen_yet_and_not_when_it_can() {
    let (session, kept) = session();
    let snapshot = Snapshot::default();
    let says = |features: Features, page: Page| {
        let ctx = ctx(&session, &kept, &snapshot, features);
        pages::lines(page, &ctx).iter().any(|line| line.label.contains("can't do this yet"))
    };
    assert!(says(Features::default(), Page::Picture));
    assert!(!says(Features { picture: true, ..Features::default() }, Page::Picture));
    assert!(says(Features::default(), Page::Look));
    assert!(!says(Features { subtitle_look: true, ..Features::default() }, Page::Look));
    assert!(says(Features::default(), Page::ThreeD));
}

#[test]
fn the_menu_leaves_out_what_the_title_does_not_have() {
    let plain: Playback = serde_json::from_value(json!({
        "id": "p2", "kind": "film", "hasVideo": true, "method": "direct", "reasons": [], "url": "/x.mp4",
        "mimeType": "video/mp4", "positionMs": 0, "audioTracks": [], "subtitleTracks": [], "chapters": [],
        "segments": []}))
    .unwrap();
    let kept = Kept::default();
    let session = Session::open(&plain, &kept, "9", false, Rules::Unread);
    let snapshot = Snapshot::default();
    let ctx = Ctx {
        kept: &kept,
        item: "9",
        session: &session,
        snapshot: &snapshot,
        features: Features::default(),
        stats: None,
        sleep: Sleep::Off,
        now: Instant::now(),
    };
    let labels: Vec<_> = pages::lines(Page::Menu, &ctx).into_iter().map(|line| line.label).collect();
    assert!(!labels.iter().any(|label| label == "Scenes" || label == "3D"));
    assert!(labels.iter().any(|label| label == "Skipping"));
}

#[test]
fn the_skip_page_goes_round_the_choices() {
    let (session, kept) = session();
    let snapshot = Snapshot::default();
    let ctx = ctx(&session, &kept, &snapshot, Features::default());
    let skips = pages::lines(Page::Skip, &ctx);
    let intro = skips.iter().find(|line| line.label.starts_with("Intro")).unwrap();
    assert!(intro.label.ends_with("in this title"));
    assert_eq!(intro.pick, Some(Pick::Skip(Kind::Intro, Skip::Button)));
    let recap = skips.iter().find(|line| line.label == "Recap").unwrap();
    assert_eq!(recap.detail.as_deref(), Some("As the title says"));
}

#[test]
fn a_grown_up_chooses_the_filters_and_nobody_else_is_offered_them() {
    let (mut session, kept) = session();
    let snapshot = Snapshot::default();
    let offered = |session: &Session| {
        let ctx = ctx(session, &kept, &snapshot, Features::default());
        let menu = pages::lines(Page::Menu, &ctx).iter().any(|line| line.label == "Content filters");
        let page = pages::lines(Page::Filters, &ctx);
        let picks = page.into_iter().filter(|line| matches!(line.pick, Some(Pick::Filter(..))));
        (menu, picks.map(|line| (line.label, line.detail, line.pick)).collect::<Vec<_>>())
    };
    assert_eq!(offered(&session), (false, Vec::new()));
    session.chooses = true;
    let (menu, picks) = offered(&session);
    assert!(menu);
    let muted = picks.iter().position(|(label, ..)| label == "Strong language").unwrap();
    assert_eq!(picks[muted].1.as_deref(), Some("Mute"));
    assert_eq!(picks[muted].2, Some(Pick::Filter(1, Rule { act: Act::Skip, from: 1 })));
    assert_eq!(picks[muted + 1].2, Some(Pick::Filter(1, Rule { act: Act::Mute, from: 2 })));
    // Ones that couldn't be read aren't shown as if they were known.
    session.filterer.set(Rules::Unread);
    assert!(offered(&session).1.is_empty());
}

#[test]
fn the_info_page_says_how_it_is_being_sent_and_the_shape_of_the_picture() {
    let (session, kept) = session();
    let snapshot = Snapshot::default();
    let ctx = ctx(&session, &kept, &snapshot, Features::default());
    let info = pages::lines(Page::Info, &ctx);
    assert!(info.iter().any(|line| line.label == "How" && line.detail.as_deref() == Some("Converted by the server")));
    assert!(info.iter().any(|line| line.label == "Shape of the picture" && line.detail.as_deref() == Some("2.39:1")));
    assert!(info.iter().any(|line| line.label == "3D"));
    let picture = pages::lines(Page::Picture, &ctx);
    assert!(picture.iter().any(|line| line.label == "As the file says (2.39:1)"));
}

#[test]
fn zoom_and_fit_go_round() {
    assert_eq!(next_fit(Fit::Whole), Fit::Fill);
    assert_eq!(next_fit(Fit::Stretch), Fit::Whole);
    assert_eq!(next_zoom(100), 110);
    assert_eq!(next_zoom(200), 100);
    assert_eq!(next_zoom(133), 150);
}
