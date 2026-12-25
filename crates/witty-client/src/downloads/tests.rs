//! The downloads against the made-up server: real transfers over real sockets into a folder of their own.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use witty_client_api::Secret;
use witty_mock_server::{Mock, NAME};
use witty_shell::Waker;

use super::*;

/// A film that is not made of one byte over and over, so a wrong piece in a wrong place shows.
fn film() -> Vec<u8> {
    (0..400_000_u32).map(|at| (at.wrapping_mul(2_654_435_761) >> 24) as u8).collect()
}

struct Setup {
    mock: Mock,
    downloads: Downloads,
    api: Api,
    folder: PathBuf,
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn setup() -> Setup {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let folder = std::env::temp_dir().join(format!(
        "witty-downloads-test-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let mock = Mock::start("127.0.0.1:0", Some(film())).unwrap();
    let api = Api::resume(mock.url(), NAME.to_owned(), Secret::new("made-up-token"));
    let downloads = Downloads::new(Some(folder.clone()), &Waker::new(|| {}));
    downloads.set_account(Some(Who { server: mock.url(), name: NAME.to_owned() }), Some(api.clone()));
    Setup { mock, downloads, api, folder }
}

fn spec(item: &str, quality: &str) -> Spec {
    Spec {
        item: item.into(),
        title: "Film 1".into(),
        kind: "film".into(),
        audio_only: false,
        runtime_ms: Some(20_000),
        quality: quality.into(),
        label: "Original".into(),
        bytes: None,
        position_ms: 0,
        show: None,
        watched: false,
    }
}

/// Waits for something that happens on another thread.
fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !ready() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn state_of(setup: &Setup, id: &str) -> Option<State> {
    let inner = lock(&setup.downloads.shared.inner);
    inner.index.items.iter().find(|item| item.id == id).map(|item| item.state.clone())
}

fn id_for(setup: &Setup, item: &str) -> String {
    store::id_of(&setup.mock.url(), NAME, item)
}

fn file_of(setup: &Setup, id: &str) -> PathBuf {
    let inner = lock(&setup.downloads.shared.inner);
    let item = inner.index.items.iter().find(|item| item.id == id).unwrap();
    store::folder(&setup.folder).join(&item.file)
}

fn done(setup: &Setup, item: &str) {
    let id = id_for(setup, item);
    until("the download to finish", || state_of(setup, &id) == Some(State::Done));
}

fn only_files(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(store::folder(folder))
        .map(|found| {
            found.filter_map(Result::ok).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn a_title_comes_into_a_file_of_the_apps_own_and_is_still_there_after_a_restart() {
    let setup = setup();
    setup.downloads.add(spec("101", "original")).unwrap();
    done(&setup, "101");
    let id = id_for(&setup, "101");
    let path = file_of(&setup, &id);
    assert_eq!(std::fs::read(&path).unwrap(), film());
    // Only the app's own folder, and a name the server didn't choose.
    assert!(path.starts_with(store::folder(&setup.folder)));
    assert!(path.file_name().unwrap().to_string_lossy().starts_with(&id));
    let snapshot = setup.downloads.snapshot();
    assert_eq!(snapshot.used, film().len() as u64);
    assert_eq!(snapshot.rows[0].buttons, [Button::Play, Button::Delete]);
    assert!(snapshot.free.is_some());
    // The next start finds it.
    let again = Downloads::new(Some(setup.folder.clone()), &Waker::new(|| {}));
    again.set_account(Some(Who { server: setup.mock.url(), name: NAME.to_owned() }), None);
    assert_eq!(again.snapshot().rows.len(), 1);
    let local = again.local(&id).unwrap();
    assert!(local.url.starts_with("file://"), "{}", local.url);
}

#[test]
fn a_smaller_size_is_a_smaller_file() {
    let setup = setup();
    setup.downloads.add(spec("102", "low")).unwrap();
    done(&setup, "102");
    let path = file_of(&setup, &id_for(&setup, "102"));
    assert_eq!(std::fs::read(path).unwrap(), film()[..film().len() / 2]);
}

#[test]
fn pausing_stops_where_it_is_and_resuming_goes_on_from_there_with_a_range() {
    let setup = setup();
    setup.mock.throttle(15);
    setup.downloads.add(spec("101", "original")).unwrap();
    let id = id_for(&setup, "101");
    until("some of it", || lock(&setup.downloads.shared.inner).index.items[0].done > 40_000);
    setup.downloads.pause(&id);
    until("the pause", || lock(&setup.downloads.shared.inner).running.is_none());
    assert_eq!(state_of(&setup, &id), Some(State::Paused));
    let stopped_at = lock(&setup.downloads.shared.inner).index.items[0].done;
    assert!(stopped_at > 0 && stopped_at < film().len() as u64, "{stopped_at}");
    let row = &setup.downloads.snapshot().rows[0];
    assert_eq!(row.buttons, [Button::Resume, Button::Cancel]);
    assert!(row.line.starts_with("Paused at"), "{}", row.line);
    setup.mock.throttle(0);
    setup.downloads.resume(&id);
    done(&setup, "101");
    assert_eq!(std::fs::read(file_of(&setup, &id)).unwrap(), film());
    // The second request asked for the rest and not the whole.
    let ranges = setup.mock.ranges();
    assert_eq!(ranges.first().map(String::as_str), Some("bytes=0-"));
    assert!(
        ranges.iter().any(|range| range != "bytes=0-" && range.starts_with("bytes=") && !range.starts_with("bytes=0")),
        "{ranges:?}"
    );
}

#[test]
fn cancelling_lets_go_of_what_came_and_deleting_lets_go_of_what_is_kept() {
    let setup = setup();
    setup.mock.throttle(15);
    setup.downloads.add(spec("101", "original")).unwrap();
    let id = id_for(&setup, "101");
    until("some of it", || {
        lock(&setup.downloads.shared.inner).index.items.first().is_some_and(|item| item.done > 20_000)
    });
    setup.downloads.remove(&id);
    until("it to go", || state_of(&setup, &id).is_none() && lock(&setup.downloads.shared.inner).running.is_none());
    assert_eq!(only_files(&setup.folder), ["index.json"]);
    setup.mock.throttle(0);
    setup.downloads.add(spec("103", "original")).unwrap();
    done(&setup, "103");
    let id = super::store::id_of(&setup.mock.url(), NAME, "103");
    assert_eq!(only_files(&setup.folder).len(), 2);
    setup.downloads.remove(&id);
    assert_eq!(only_files(&setup.folder), ["index.json"]);
    assert!(setup.downloads.snapshot().rows.is_empty());
}

#[test]
fn a_copy_the_server_is_making_waits_and_asks_again_only_when_told() {
    let setup = setup();
    setup.mock.making(1);
    setup.downloads.add(spec("101", "original")).unwrap();
    let id = id_for(&setup, "101");
    until("the wait", || state_of(&setup, &id) == Some(State::Preparing));
    let row = setup.downloads.snapshot().rows[0].clone();
    assert!(row.line.contains("making it"), "{}", row.line);
    assert!(row.line.contains("40%"), "{}", row.line);
    assert_eq!(row.progress, Some(0.4));
    // In the line: its place is said.
    setup.mock.making(2);
    setup.downloads.offline_changed();
    until("the second wait", || setup.downloads.snapshot().rows[0].line.contains("2 in line"));
    // Nothing asks by itself: one call each time it was told.
    let asks =
        |setup: &Setup| setup.mock.seen().iter().filter(|seen| seen.starts_with("POST /api/v2/offline/items/")).count();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(asks(&setup), 2);
    // Ready, and told so.
    setup.mock.making(0);
    setup.downloads.offline_changed();
    done(&setup, "101");
    assert_eq!(std::fs::read(file_of(&setup, &id)).unwrap(), film());
    assert_eq!(asks(&setup), 3);
}

#[test]
fn a_copy_is_named_for_what_the_server_said_it_is() {
    let setup = setup();
    setup.downloads.add(spec("101", "original")).unwrap();
    done(&setup, "101");
    let path = file_of(&setup, &id_for(&setup, "101"));
    assert_eq!(path.extension().unwrap(), "mp4");
    let seen = setup.mock.seen();
    assert!(seen.iter().any(|seen| seen.starts_with("GET /api/v2/offline/items/101/copies/original")), "{seen:?}");
}

#[test]
fn a_licence_end_is_read_from_a_time_with_a_zone() {
    use super::remote::epoch_secs;
    assert_eq!(epoch_secs("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(epoch_secs("2030-01-01T00:00:00Z"), Some(1_893_456_000));
    assert_eq!(epoch_secs("2030-01-01T02:00:00.250+02:00"), Some(1_893_456_000));
    assert_eq!(epoch_secs("nonsense"), None);
}

#[test]
fn a_licence_has_an_end_and_a_copy_past_it_is_not_played() {
    let setup = setup();
    setup.mock.licence(30 * 86_400);
    setup.downloads.add(spec("101", "original")).unwrap();
    done(&setup, "101");
    let id = id_for(&setup, "101");
    assert!(setup.downloads.snapshot().rows[0].line.contains("Expires in 30 days"));
    assert!(setup.downloads.local(&id).is_ok());
    // The end passes.
    lock(&setup.downloads.shared.inner).index.items[0].expires_at = Some(now() - 5);
    let row = setup.downloads.snapshot().rows[0].clone();
    assert!(row.line.starts_with("Expired"), "{}", row.line);
    assert_eq!(row.buttons, [Button::Delete]);
    assert!(setup.downloads.local(&id).unwrap_err().contains("run out"));
    // The server says it goes on.
    setup.downloads.refresh(&setup.api);
    assert!(setup.downloads.local(&id).is_ok());
}

#[test]
fn a_title_the_server_takes_back_is_deleted_when_it_is_asked() {
    let setup = setup();
    setup.downloads.add(spec("101", "original")).unwrap();
    done(&setup, "101");
    setup.mock.take_back("101");
    setup.downloads.refresh(&setup.api);
    assert!(setup.downloads.snapshot().rows.is_empty());
    assert_eq!(only_files(&setup.folder), ["index.json"]);
}

#[test]
fn a_profile_that_may_not_keep_downloads_is_refused_and_sees_none() {
    let setup = setup();
    setup.downloads.add(spec("101", "original")).unwrap();
    done(&setup, "101");
    setup.mock.downloads_off(true);
    setup.downloads.refresh(&setup.api);
    assert!(!setup.downloads.allowed());
    let snapshot = setup.downloads.snapshot();
    assert!(!snapshot.allowed && snapshot.rows.is_empty());
    assert!(setup.downloads.add(spec("102", "original")).unwrap_err().contains("turned off"));
    assert!(setup.downloads.local(&id_for(&setup, "101")).is_err());
    // The server says it is on again, and what was kept is there.
    setup.mock.downloads_off(false);
    setup.downloads.refresh(&setup.api);
    assert_eq!(setup.downloads.snapshot().rows.len(), 1);
}

#[test]
fn where_a_copy_was_left_is_kept_and_sent_when_the_server_is_there() {
    let setup = setup();
    setup.downloads.add(spec("101", "original")).unwrap();
    done(&setup, "101");
    let id = id_for(&setup, "101");
    // Played with no server: only kept.
    setup.downloads.played(&id, 12.5);
    assert!(setup.downloads.snapshot().rows[0].line.contains("Place not sent"));
    assert_eq!(setup.downloads.local(&id).unwrap().position_ms, 12_500);
    setup.downloads.refresh(&setup.api);
    let sent = setup.mock.sent();
    assert!(
        sent.iter().any(|sent| sent.starts_with("PUT /api/v2/items/101/progress") && sent.contains("12500")),
        "{sent:?}"
    );
    assert!(!setup.downloads.snapshot().rows[0].line.contains("Place not sent"));
    // Near the end, it begins again.
    setup.downloads.played(&id, 19.0);
    assert_eq!(setup.downloads.local(&id).unwrap().position_ms, 0);
}

#[test]
fn nothing_is_fetched_without_a_server_and_it_starts_when_there_is_one() {
    let setup = setup();
    setup.downloads.set_account(Some(Who { server: setup.mock.url(), name: NAME.to_owned() }), None);
    setup.downloads.add(spec("101", "original")).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    let id = id_for(&setup, "101");
    assert_eq!(state_of(&setup, &id), Some(State::Queued));
    assert!(!lock(&setup.downloads.shared.inner).worker, "a thread that waits for nothing");
    assert_eq!(setup.downloads.snapshot().rows[0].line, "Waiting for the server · Original");
    setup.downloads.set_account(Some(Who { server: setup.mock.url(), name: NAME.to_owned() }), Some(setup.api.clone()));
    done(&setup, "101");
    // And no thread is left when it is done.
    until("the thread to end", || !lock(&setup.downloads.shared.inner).worker);
}

#[test]
fn one_account_cannot_see_or_play_anothers_and_forgetting_a_server_lets_go_of_its_files() {
    let setup = setup();
    setup.downloads.add(spec("101", "original")).unwrap();
    done(&setup, "101");
    let id = id_for(&setup, "101");
    setup.downloads.set_account(Some(Who { server: setup.mock.url(), name: "Kim".into() }), None);
    assert!(setup.downloads.snapshot().rows.is_empty());
    assert!(setup.downloads.local(&id).is_err());
    setup.downloads.set_account(Some(Who { server: setup.mock.url(), name: NAME.to_owned() }), None);
    assert_eq!(setup.downloads.snapshot().rows.len(), 1);
    setup.downloads.forget_server(&setup.mock.url());
    assert!(setup.downloads.snapshot().rows.is_empty());
    assert_eq!(only_files(&setup.folder), ["index.json"]);
}

#[test]
fn there_is_no_room_for_what_is_too_big() {
    let setup = setup();
    let mut big = spec("101", "original");
    big.bytes = Some(u64::MAX / 2);
    let why = setup.downloads.add(big).unwrap_err();
    assert!(why.starts_with("There isn't room"), "{why}");
    assert!(setup.downloads.snapshot().rows.is_empty());
}

#[test]
fn what_a_title_marks_is_kept_with_its_copy_without_the_words_about_it() {
    let setup = setup();
    setup.mock.marked(true);
    setup.downloads.add(spec("101", "original")).unwrap();
    done(&setup, "101");
    let id = id_for(&setup, "101");
    setup.downloads.learn(&setup.api, &id, true);
    let marks = setup.downloads.local(&id).unwrap().marks.unwrap();
    assert_eq!(marks.len(), 2);
    assert!(marks.iter().all(|mark| mark.label.is_none()));
    // Filters nobody has read aren't kept as if they were, and aren't "off".
    setup.downloads.keep_filters(&setup.api);
    assert_eq!(setup.downloads.filters(), Rules::Unread);
}

fn episode(item: &str, watched: bool) -> remote::Child {
    remote::Child {
        item: item.into(),
        title: item.into(),
        kind: "episode".into(),
        runtime_ms: Some(20_000),
        position_ms: 0,
        watched,
    }
}

#[test]
fn the_next_episodes_are_the_ones_after_the_last_watched() {
    let next = |watched: &[bool]| -> Vec<String> {
        let all: Vec<_> = watched.iter().enumerate().map(|(at, seen)| episode(&at.to_string(), *seen)).collect();
        remote::upcoming(&all, NEXT).map(|one| one.item.clone()).collect()
    };
    assert_eq!(next(&[false; 5]), ["0", "1", "2"]);
    // One skipped early on stays behind.
    assert_eq!(next(&[true, false, true, false, false]), ["3", "4"]);
    assert!(next(&[true, true]).is_empty());
}

#[test]
fn a_season_has_the_sizes_all_its_episodes_have() {
    let choice = |quality: &str, bytes| Choice { quality: quality.into(), label: quality.into(), bytes };
    let part = |sizes| remote::Part {
        item: "1".into(),
        title: "1".into(),
        kind: "episode".into(),
        runtime_ms: None,
        has_video: true,
        position_ms: 0,
        watched: false,
        sizes,
    };
    let parts = [part(vec![choice("original", Some(10)), choice("low", Some(4))]), part(vec![choice("low", Some(5))])];
    assert_eq!(remote::shared_sizes(&parts), [choice("low", Some(9))]);
}

#[test]
fn several_titles_are_added_at_once_and_what_is_there_is_left() {
    let setup = setup();
    setup.downloads.add(spec("101", "original")).unwrap();
    done(&setup, "101");
    assert_eq!(setup.downloads.add_all(vec![spec("101", "original"), spec("102", "low")]), Ok(1));
    done(&setup, "102");
    let mut huge = spec("103", "low");
    huge.bytes = Some(u64::MAX / 2);
    let why = setup.downloads.add_all(vec![huge, spec("104", "low")]).unwrap_err();
    assert!(why.starts_with("There isn't room for them"), "{why}");
    assert_eq!(setup.downloads.snapshot().rows.len(), 2);
}

#[test]
fn watched_copies_go_only_when_that_is_chosen_and_the_server_knows_the_place() {
    let setup = setup();
    setup.downloads.add(spec("101", "original")).unwrap();
    done(&setup, "101");
    let id = id_for(&setup, "101");
    setup.downloads.played(&id, 19.9);
    setup.downloads.synced(&id, 19.9);
    setup.downloads.clear_watched(&[], None);
    assert!(state_of(&setup, &id).is_some(), "not chosen");
    setup.downloads.set_remove_watched(true);
    setup.downloads.played(&id, 19.9);
    setup.downloads.clear_watched(&[], None);
    assert!(state_of(&setup, &id).is_some(), "the place isn't sent yet");
    setup.downloads.synced(&id, 19.9);
    setup.downloads.clear_watched(&[], Some(&id));
    assert!(state_of(&setup, &id).is_some(), "it is playing");
    setup.downloads.clear_watched(&[], None);
    assert_eq!(state_of(&setup, &id), None);
    assert!(only_files(&setup.folder).iter().all(|name| name == "index.json"));
}

#[test]
fn a_counted_connection_is_waited_out_when_only_wifi_is_chosen() {
    let setup = setup();
    let counted = std::sync::Arc::new(AtomicBool::new(true));
    let said = counted.clone();
    let downloads = Downloads::with_connection(Some(setup.folder.clone()), &Waker::new(|| {}), move || {
        said.load(Ordering::Relaxed)
    });
    downloads.set_wifi_only(true);
    let who = Who { server: setup.mock.url(), name: NAME.to_owned() };
    downloads.set_account(Some(who), Some(setup.api.clone()));
    downloads.add(spec("101", "original")).unwrap();
    until("the wait", || downloads.snapshot().rows[0].line.starts_with("Waiting for Wi-Fi"));
    assert!(!downloads.snapshot().busy);
    assert_eq!(downloads.plan(), Plan { pending: true, tend: false, wifi_only: true });
    counted.store(false, Ordering::Relaxed);
    downloads.nudge();
    until("the file", || downloads.snapshot().rows[0].buttons.contains(&Button::Play));
}

#[test]
fn a_shows_next_episodes_can_be_stopped() {
    let setup = setup();
    setup.downloads.keep_series("7", "Show 1", "low", "Smaller");
    assert!(setup.downloads.plan().tend);
    let row = setup.downloads.snapshot().rows[0].clone();
    assert_eq!((row.line.as_str(), row.buttons.as_slice()), ("Keeps the next 3 episodes", [Button::Stop].as_slice()));
    setup.downloads.remove(&row.id);
    assert!(setup.downloads.snapshot().rows.is_empty());
}

#[test]
fn a_shows_page_gets_a_download_button_once() {
    let page = |kind: &str| -> witty_screens::Document {
        serde_json::from_value(
            serde_json::json!({"version": 9, "page": {"id": "detail", "kind": "detail", "title": "Show 1"},
            "root": {"type": "Page", "id": "page", "children": [{"type": "DetailHeader", "id": "header",
                "props": {"kind": kind, "itemId": "7", "actions": []}}]}}),
        )
        .unwrap()
    };
    let actions =
        |document: &witty_screens::Document| document.root.children[0].props["actions"].as_array().map(Vec::len);
    let mut document = page("show");
    add_download_button(&mut document);
    add_download_button(&mut document);
    assert_eq!(actions(&document), Some(1));
    let mut document = page("film");
    add_download_button(&mut document);
    assert_eq!(actions(&document), Some(0));
}
