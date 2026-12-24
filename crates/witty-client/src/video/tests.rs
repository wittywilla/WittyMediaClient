use serde_json::json;
use witty_client_api::types::Playback;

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

fn session() -> (Session, Kept) {
    let kept = Kept::default();
    (Session::open(&playback(), &kept, "1", false), kept)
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
fn looking_at_the_place_skips_mutes_and_notes_by_the_viewers_choices() {
    let (mut session, mut kept) = session();
    let now = Instant::now();
    // The intro is skipped by itself as it begins, and can be undone.
    let looked = session.look(5.5, true, &kept, now);
    assert_eq!(looked.jump, Some(25.0));
    assert!(session.skipper.undoing().is_some());
    // The filters are off until they are turned on.
    assert_eq!(session.look(100.5, true, &kept, now), Looked::default());
    kept.filters.on = true;
    let looked = session.look(100.5, true, &kept, now);
    assert_eq!(looked.mute, Some(true));
    assert!(session.note.as_ref().is_some_and(|(words, _)| words.contains("Sound off")));
    // Still muted: nothing new to say. Past it, the sound is back.
    assert_eq!(session.look(100.8, true, &kept, now).mute, None);
    assert_eq!(session.look(102.0, true, &kept, now).mute, Some(false));
    // A scene skipped.
    assert_eq!(session.look(201.0, true, &kept, now).jump, Some(210.0));
    // The note goes by itself.
    assert!(session.next_moment(300.0, 1.0, now, &kept).is_some());
    session.look(300.0, true, &kept, now + Duration::from_secs(10));
    assert!(session.note.is_none());
    // The credits are a button.
    session.look(545.0, true, &kept, now + Duration::from_secs(11));
    assert_eq!(session.prompt.as_ref().map(|prompt| prompt.words.as_str()), Some("Skip credits"));
}

#[test]
fn nothing_is_waited_for_in_a_title_with_nothing_marked() {
    let plain: Playback = serde_json::from_value(json!({
        "id": "p2", "kind": "film", "hasVideo": true, "method": "direct", "reasons": [], "url": "/x.mp4",
        "mimeType": "video/mp4", "positionMs": 0, "audioTracks": [], "subtitleTracks": [], "chapters": [],
        "segments": []}))
    .unwrap();
    let kept = Kept::default();
    let session = Session::open(&plain, &kept, "9", false);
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
    let (session, kept) = session();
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
    let session = Session::open(&plain, &kept, "9", false);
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
fn the_skip_page_goes_round_the_choices_and_the_filter_page_lists_what_the_title_marks() {
    let (session, kept) = session();
    let snapshot = Snapshot::default();
    let ctx = ctx(&session, &kept, &snapshot, Features::default());
    let skips = pages::lines(Page::Skip, &ctx);
    let intro = skips.iter().find(|line| line.label.starts_with("Intro")).unwrap();
    assert!(intro.label.ends_with("in this title"));
    assert_eq!(intro.pick, Some(Pick::Skip(Kind::Intro, Skip::Button)));
    let recap = skips.iter().find(|line| line.label == "Recap").unwrap();
    assert_eq!(recap.detail.as_deref(), Some("As the title says"));
    let filters = pages::lines(Page::Filters, &ctx);
    assert!(filters.iter().any(|line| line.label == "Language" && line.kind == Body::Switch(true)));
    assert!(filters.iter().any(|line| line.label == "Fright"));
    assert!(filters.iter().any(|line| line.label.contains("2 stretches")));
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
