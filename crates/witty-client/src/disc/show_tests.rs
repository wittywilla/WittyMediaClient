use super::*;
use serde_json::json;

fn answer(value: serde_json::Value) -> Answer {
    serde_json::from_value(value).expect("an answer")
}

fn playing(position: f64) -> Status {
    Status { position, duration: Some(100.0), state: State::Playing }
}

fn film(serial: i64, token: &str) -> serde_json::Value {
    json!({"info": {"kind": "bluray", "mainTitle": 1, "hasMenus": true}, "stream": {"url": "/film", "token": token},
        "presentation": {"kind": "title", "serial": serial, "media": {"type": "clip", "durationSec": 100},
            "title": {"ttn": 1, "durationSec": 100, "startSec": 5, "chapters": [0, 50],
                "audio": [{"n": 0}, {"n": 1}], "subtitles": [{"n": 0, "language": "nl"}]}}})
}

fn menu(serial: i64) -> serde_json::Value {
    json!({"presentation": {"kind": "menu", "serial": serial, "media": {"type": "none", "stillSec": -1},
        "menu": {"selected": 1, "hasHighlights": true, "buttons": [
            {"n": 1, "down": 2, "soundSelect": 1, "soundPress": 3}, {"n": 2, "up": 1, "soundSelect": 2, "auto": false},
            {"n": 3, "auto": true}]}}})
}

fn shown(value: serde_json::Value, at: Instant) -> Show {
    let mut show = Show::new(Wants::default(), true);
    show.take(answer(value), &playing(0.0), at);
    show
}

fn after(at: Instant, seconds: f64) -> Instant {
    at + Duration::from_secs_f64(seconds)
}

#[test]
fn a_new_stream_opens_where_the_title_starts_and_the_same_one_only_moves() {
    let now = Instant::now();
    let mut show = Show::new(Wants::default(), true);
    let stream = |token: &str| Stream { url: "/film".into(), token: token.into() };
    assert_eq!(show.take(answer(film(1, "a")), &playing(0.0), now), [Order::Open(stream("a"), 5.0)]);
    // The same serial and stream: nothing to do.
    assert!(show.take(answer(film(1, "a")), &playing(30.0), now).is_empty());
    // A chapter chosen in a pop-up menu: the same stream from another place.
    let mut moved = film(2, "a");
    moved["presentation"]["title"]["startSec"] = json!(50);
    assert_eq!(show.take(answer(moved.clone()), &playing(30.0), now), [Order::Seek(50.0)]);
    moved["presentation"]["serial"] = json!(3);
    assert!(show.take(answer(moved), &playing(50.5), now).is_empty(), "it's there already");
    // The module says where the stream itself begins, when that is elsewhere.
    let mut other = film(4, "b");
    other["presentation"]["media"]["startAt"] = json!(0.0);
    assert_eq!(show.take(answer(other), &playing(50.0), now), [Order::Open(stream("b"), 0.0)]);
}

#[test]
fn a_song_goes_on_while_its_address_is_the_same_and_a_disc_with_no_picture_closes_the_stream() {
    let now = Instant::now();
    let mut show = shown(film(1, "a"), now);
    let song = |token: &str| json!({"url": "/song", "token": token});
    let mut first = menu(2);
    first["music"] = song("x");
    let orders = show.take(answer(first), &playing(0.0), now);
    assert!(matches!(&orders[..], [Order::Music(Some(_)), Order::Close]), "{orders:?}");
    let mut second = menu(3);
    second["music"] = song("y");
    assert!(show.take(answer(second), &playing(0.0), now).is_empty());
    assert_eq!(show.take(answer(menu(4)), &playing(0.0), now), [Order::Music(None)]);
}

#[test]
fn the_film_is_asked_for_once_when_the_viewer_wants_no_menus() {
    let now = Instant::now();
    let mut show = Show::new(Wants { film: true, ..Wants::default() }, true);
    let mut first = menu(1);
    first["info"] = json!({"mainTitle": 4});
    assert_eq!(show.take(answer(first.clone()), &playing(0.0), now), [Order::Send(Act::Title { ttn: 4 })]);
    first["presentation"]["serial"] = json!(2);
    assert!(show.take(answer(first), &playing(0.0), now).is_empty(), "Menu shows the menu after that");
}

#[test]
fn the_tracks_of_last_time_are_put_back_on_the_first_title_only() {
    let now = Instant::now();
    let mut show = Show::new(Wants { subtitle_language: Some("nl".into()), ..Wants::default() }, true);
    assert!(show.take(answer(menu(1)), &playing(0.0), now).is_empty());
    let orders = show.take(answer(film(2, "a")), &playing(0.0), now);
    assert_eq!(orders[1..], [Order::Send(Act::Subtitle { stream: 0, on: true })]);
    assert_eq!(show.take(answer(film(3, "b")), &playing(0.0), now).len(), 1);
}

#[test]
fn a_clip_ends_once_a_loop_starts_over_and_a_last_picture_is_held() {
    let now = Instant::now();
    let ended = Status { state: State::Ended, ..playing(100.0) };
    let mut show = shown(film(1, "a"), now);
    assert_eq!(show.look(&ended, &[], now), [Order::Send(Act::Ended)]);
    assert!(show.look(&ended, &[], after(now, 5.0)).is_empty());

    let mut looping = film(1, "a");
    looping["presentation"]["media"]["loop"] = json!(true);
    assert_eq!(shown(looping, now).look(&ended, &[], now), [Order::Seek(0.0), Order::Play]);

    let mut held = film(1, "a");
    held["presentation"]["media"]["stillSec"] = json!(-1);
    assert!(shown(held.clone(), now).look(&ended, &[], after(now, 99.0)).is_empty(), "until the viewer acts");
    held["presentation"]["media"]["stillSec"] = json!(3);
    let mut show = shown(held, now);
    assert!(show.look(&ended, &[], now).is_empty());
    assert_eq!(show.look(&ended, &[], after(now, 3.0)), [Order::Send(Act::Ended)]);
}

#[test]
fn a_still_picture_shows_for_a_moment_at_least_and_the_discs_clock_ticks_a_little_late() {
    let now = Instant::now();
    let mut still = menu(1);
    still["presentation"]["media"]["stillSec"] = json!(0.0);
    let mut show = shown(still, now);
    assert!(show.look(&playing(0.0), &[], after(now, 0.29)).is_empty());
    assert_eq!(show.look(&playing(0.0), &[], after(now, 0.3)), [Order::Send(Act::Ended)]);

    let mut timed = menu(1);
    timed["presentation"]["timerSec"] = json!(2.0);
    let mut show = shown(timed, now);
    assert!(show.look(&playing(0.0), &[], after(now, 2.1)).is_empty());
    assert_eq!(show.look(&playing(0.0), &[], after(now, 2.15)), [Order::Send(Act::Tick { position_sec: 0.0 })]);
}

#[test]
fn a_stalled_film_steps_over_a_small_hole_and_one_that_stands_at_its_end_has_ended() {
    let now = Instant::now();
    let mut show = shown(film(1, "a"), now);
    let buffered = [(0.0, 20.0), (20.4, 60.0)];
    // It opened and moved, so what it waits for now isn't a seek.
    for (at, position) in [(0.0, 5.0), (1.0, 6.0), (2.0, 20.0)] {
        assert!(show.look(&playing(position), &buffered, after(now, at)).is_empty());
    }
    let nudged =
        (3..20).find_map(|second| show.look(&playing(20.0), &buffered, after(now, second.into())).into_iter().next());
    assert!(matches!(nudged, Some(Order::Seek(to)) if (20.4..21.0).contains(&to)), "{nudged:?}");

    let mut show = shown(film(1, "a"), now);
    for at in 0..3 {
        show.look(&playing(97.0 + f64::from(at)), &[], after(now, at.into()));
    }
    let end = (3..20).find_map(|second| show.look(&playing(99.7), &[], after(now, second.into())).into_iter().next());
    assert_eq!(end, Some(Order::Send(Act::Ended)));
}

#[test]
fn the_highlight_moves_at_once_and_the_disc_hears_of_it_behind_that() {
    let now = Instant::now();
    let mut show = shown(menu(1), now);
    assert_eq!(show.towards(Direction::Down), Some(2));
    assert_eq!(show.towards(Direction::Left), None, "a link that isn't there leads out");
    let orders = show.reach(2, &playing(0.0), now);
    assert_eq!(orders, [Order::Sound(1), Order::Tell(Act::Select { button: 2 })]);
    assert_eq!(show.selected, 2);
    assert!(show.reach(2, &playing(0.0), now).is_empty());
    show.reach(1, &playing(0.0), now);
    let pressed = show.pressed(1, &playing(0.0));
    assert_eq!(pressed, [Order::Sound(2), Order::Send(Act::Press { button: 1, position_sec: 0.0 })]);
}

#[test]
fn a_button_that_presses_itself_is_pressed_once_by_a_tap() {
    let now = Instant::now();
    let mut show = shown(menu(1), now);
    let press = Order::Send(Act::Press { button: 3, position_sec: 0.0 });
    assert_eq!(show.reach(3, &playing(0.0), now), [press]);
    assert!(show.pressed(3, &playing(0.0)).is_empty());
}

#[test]
fn the_disc_presses_its_own_button_when_it_said_and_a_pop_up_goes_away_untouched() {
    let now = Instant::now();
    let mut forced = menu(1);
    forced["presentation"]["menu"]["forcedAction"] = json!(2);
    forced["presentation"]["menu"]["actionAtSec"] = json!(4.0);
    let mut show = shown(forced, now);
    assert!(show.look(&playing(0.0), &[], after(now, 3.9)).is_empty());
    let press = Order::Send(Act::Press { button: 2, position_sec: 0.0 });
    assert_eq!(show.look(&playing(0.0), &[], after(now, 4.0)), [press]);
    assert!(show.look(&playing(0.0), &[], after(now, 9.0)).is_empty());

    let mut with = film(1, "a");
    with["presentation"]["menu"] = json!({"popup": true, "userTimeoutSec": 5, "selected": 1, "buttons": [{"n": 1}]});
    let mut show = shown(with, now);
    assert!(show.key(Key::Menu, &playing(10.0), now).is_empty() && show.popup_open);
    show.look(&playing(11.0), &[], after(now, 4.0));
    assert!(show.popup_open);
    show.look(&playing(16.0), &[], after(now, 5.0));
    assert!(!show.popup_open);
}

#[test]
fn a_page_opens_with_its_pictures_and_a_lit_button_moves() {
    let now = Instant::now();
    let mut page = menu(1);
    page["presentation"]["menu"]["inEffect"] = json!([0.5, 0.0]);
    page["presentation"]["menu"]["buttons"][0]["frames"] = json!(4);
    page["presentation"]["menu"]["buttons"][0]["fps"] = json!(10);
    let show = shown(page, now);
    assert_eq!(show.opening(after(now, 0.4)), Some(0));
    assert_eq!(show.opening(after(now, 0.51)), Some(1), "each shows for a frame at least");
    assert_eq!(show.opening(after(now, 0.6)), None);
    assert_eq!(show.highlight(&playing(0.0), after(now, 0.25)), (2, 4));
    assert_eq!(show.highlight(&playing(0.0), after(now, 0.45)), (0, 4));
    let due = show.due(&playing(0.0), after(now, 0.25)).unwrap();
    assert!((due - now).as_secs_f64() - 0.3 < 0.001);
}

#[test]
fn a_menu_on_a_still_picture_has_nothing_to_wake_for() {
    let now = Instant::now();
    assert_eq!(shown(menu(1), now).due(&playing(0.0), after(now, 1.0)), None);
    let paused = Status { state: State::Paused, ..playing(10.0) };
    assert_eq!(shown(film(1, "a"), now).due(&paused, now), None);
}

#[test]
fn a_locked_film_refuses_and_a_viewer_who_doesnt_obey_isnt_refused() {
    let now = Instant::now();
    let mut locked = film(1, "a");
    locked["presentation"]["title"]["locks"] = json!(["seek", "skip", "pause", "audio"]);
    let mut show = shown(locked, now);
    let refused = |orders: Vec<Order>| matches!(&orders[..], [Order::Say(_)]);
    let status = playing(20.0);
    assert!(refused(show.step(10.0, &status)) && refused(show.seek_to(3.0)) && refused(show.pause()));
    assert!(refused(show.key(Key::Next, &status, now)) && refused(show.key(Key::Audio, &status, now)));
    show.obey = false;
    assert_eq!(show.step(10.0, &status), [Order::Seek(30.0)]);
    assert_eq!(show.key(Key::Audio, &status, now), [Order::Choose(Tracks::Audio)]);
}

#[test]
fn an_answer_that_was_overtaken_is_left_and_a_program_keeps_its_own_time() {
    let now = Instant::now();
    let mut show = shown(film(5, "a"), now);
    assert!(show.take(answer(menu(4)), &playing(0.0), now).is_empty());
    assert_eq!((show.on.kind, show.on.serial), (Kind::Title, 5));

    let mut java = menu(6);
    java["presentation"]["media"]["stillSec"] = json!(0.0);
    java["presentation"]["bdj"] = json!({});
    show.take(answer(java), &playing(0.0), now);
    let said = show.look(&playing(0.0), &[], after(now, 5.0));
    assert!(!said.contains(&Order::Send(Act::Ended)), "{said:?}");
}

#[test]
fn a_discs_programs_get_their_keys_and_the_place_each_second() {
    let now = Instant::now();
    let mut java = film(1, "a");
    java["presentation"]["bdj"] = json!({});
    let mut show = shown(java, now);
    let status = playing(20.0);
    let up = Order::Java(Act::Key { key: "up".into(), position_sec: 20.0 });
    assert_eq!(show.key(Key::Up, &status, now), [up]);
    assert_eq!(show.look(&status, &[], after(now, 1.0)), [Order::Java(Act::Tick { position_sec: 20.0 })]);
    let poll = Poll { sounds: vec![7], pause: Some(false), seek: Some(9.0), ..Poll::default() };
    let orders = show.heard(poll, &status, now);
    assert_eq!(orders, [Order::Sound(7), Order::Play, Order::MusicHeld(false), Order::Seek(9.0)]);
}
