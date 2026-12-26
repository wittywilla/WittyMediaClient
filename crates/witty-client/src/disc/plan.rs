//! The disc player's decisions that need no screen, no clock and no server.

use witty_scene::{Direction, Rect};

use super::route::Pick;
use super::wire::{Act, Button, Info, Kind, Media, Menu, Presentation, Title, Track};

/// The frame a disc's own programs draw on, and take a pointer on.
pub const FRAME: (f32, f32) = (1920.0, 1080.0);
/// How far the arrows go in a film.
pub const STEP: f64 = 10.0;
/// How long one asked-for stretch of subtitles is, in seconds.
pub const SUB_WINDOW: f64 = 120.0;

/// What moving a chapter comes down to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Seek(f64),
    /// The disc decides, as at the end of what plays.
    Ended,
    /// The disc decides what is before this.
    Previous,
}

/// The next scene is the following one, and on to the disc from the last. The previous one starts this one over after
/// three seconds, or goes to the one before; at the start of a film with one scene it's the disc's to say.
pub fn step_chapter(chapters: &[f64], at: f64, forward: bool) -> Option<Move> {
    if !forward && chapters.len() <= 1 && at < 3.0 && !chapters.is_empty() {
        return Some(Move::Previous);
    }
    let now = chapters.iter().filter(|start| **start <= at + 1.0).count().saturating_sub(1);
    if forward {
        return Some(chapters.get(now + 1).map_or(Move::Ended, |start| Move::Seek(*start)));
    }
    let start = *chapters.get(now)?;
    if at - start > 3.0 {
        return Some(Move::Seek(start));
    }
    chapters.get(now.saturating_sub(1)).map(|start| Move::Seek(*start))
}

/// Which chapter a place is in, from 0.
pub fn chapter_at(chapters: &[f64], at: f64) -> Option<usize> {
    chapters.iter().filter(|start| **start <= at + 0.05).count().checked_sub(1)
}

/// The largest rectangle of the disc's own shape in a window, or the smallest that covers it.
pub fn picture_rect((width, height): (f32, f32), aspect: &str, cover: bool) -> Rect {
    let shape = if aspect == "4:3" { 4.0 / 3.0 } else { 16.0 / 9.0 };
    let by_width = (width, width / shape);
    let by_height = (height * shape, height);
    let whole = by_width.1 <= height;
    let (w, h) = if whole == cover { by_height } else { by_width };
    Rect::new((width - w) / 2.0, (height - h) / 2.0, w, h)
}

/// Where the disc's programs put the film inside the picture. Nothing said is all of it.
pub fn film_rect(picture: Rect, video: &[f64]) -> Rect {
    let [x, y, w, h] = *video else { return picture };
    let (across, down) = (picture.w / FRAME.0, picture.h / FRAME.1);
    let place = Rect::new(x as f32 * across, y as f32 * down, w as f32 * across, h as f32 * down);
    place.translated(picture.x, picture.y)
}

/// Where a press on the window lands on the disc's frame. `None` when it's beside the picture.
pub fn frame_point(x: f32, y: f32, picture: Rect) -> Option<(i64, i64)> {
    if picture.w <= 0.0 || picture.h <= 0.0 || !picture.contains(x, y) {
        return None;
    }
    let place =
        |at: f32, from: f32, long: f32, all: f32| ((at - from) / long * all).floor().clamp(0.0, all - 1.0) as i64;
    Some((place(x, picture.x, picture.w, FRAME.0), place(y, picture.y, picture.h, FRAME.1)))
}

/// Whether the menu's buttons work at this place in its clip. A menu that says nothing of it always has them.
pub fn buttons_on(menu: &Menu, at: f64) -> bool {
    at >= menu.buttons_from_sec && (menu.buttons_until_sec <= 0.0 || at < menu.buttons_until_sec)
}

/// Where the disc says an arrow goes from a button. `None` for a button that leads nowhere, or to itself.
pub fn neighbour<'a>(buttons: &'a [Button], from: &Button, direction: Direction) -> Option<&'a Button> {
    let to = match direction {
        Direction::Up => from.up,
        Direction::Down => from.down,
        Direction::Left => from.left,
        Direction::Right => from.right,
        Direction::Next | Direction::Previous => return None,
    };
    buttons.iter().find(|button| button.n == to && to != from.n)
}

/// The button a number key presses.
pub fn numbered(buttons: &[Button], digit: i64) -> Option<&Button> {
    buttons.iter().find(|button| if button.num > 0 { button.num == digit } else { button.n == digit })
}

/// Which stretch of subtitles a place is in, and whether the next one is asked for already.
pub fn sub_window(at: f64) -> (u32, bool) {
    let window = (at.max(0.0) / SUB_WINDOW).floor();
    (window as u32, at - window * SUB_WINDOW > SUB_WINDOW * 0.7)
}

/// The title Play movie plays: the main one, which may be number 0, and the first when the disc doesn't say.
pub fn film_title(main: Option<i64>) -> i64 {
    main.filter(|main| *main >= 0).unwrap_or(1)
}

/// How much of its picture a Java menu has to draw, of 1, before it counts as being up over a film.
pub const DRAWN_SHARE: f64 = 0.005;

/// How much of a picture is drawn, of 1, from its pixels: red, green, blue and alpha, a byte each.
pub fn drawn_share(rgba: &[u8]) -> f64 {
    let (pixels, _) = rgba.as_chunks::<4>();
    let drawn = pixels.iter().filter(|pixel| pixel[3] > 8).count();
    drawn as f64 / pixels.len().max(1) as f64
}

/// Whether a disc's Java menu is what the viewer is in: before the film, whenever its programs have drawn something (a
/// pop-up menu over the film), and in a loop that isn't the film and allows neither pausing nor seeking.
pub fn in_java_menu(on: &Presentation, main: Option<i64>, drawn: bool) -> bool {
    if on.bdj.is_none() || on.kind == Kind::Stop {
        return false;
    }
    let locked = |title: &Title, what: &str| title.locks.iter().any(|lock| lock == what);
    let looped = |title: &Title| Some(title.ttn) != main && locked(title, "pause") && locked(title, "seek");
    on.kind == Kind::Menu || drawn || on.title.as_ref().is_some_and(looped)
}

/// The disc's own key that Skip sends while one of a Java disc's clips plays, if its rules allow one. Not over a menu the
/// disc has drawn, and not for a picture that loops: neither is an opening.
pub fn skip_key(on: &Presentation, drawn: bool) -> Option<&str> {
    let clip = on.media.as_ref().is_some_and(|media| media.is_clip() && !media.looping);
    if drawn || on.kind != Kind::Menu || !clip {
        return None;
    }
    on.bdj.as_ref()?.skip.as_deref().filter(|key| matches!(*key, "next" | "menu"))
}

/// A disc's label as a name: discs write THE_FILM where they mean The Film.
pub fn label_name(label: &str) -> String {
    let words: Vec<&str> = label.split(['_', ' ']).filter(|word| !word.is_empty()).collect();
    if label.chars().any(char::is_lowercase) {
        return words.join(" ");
    }
    let name = |word: &&str| {
        let mut letters = word.chars();
        letters.next().map(|first| first.to_string() + &letters.as_str().to_lowercase()).unwrap_or_default()
    };
    words.iter().map(name).collect::<Vec<_>>().join(" ")
}

/// What a title is called.
pub fn title_name(title: &Title, info: Option<&Info>) -> String {
    let main = match info.and_then(|info| info.main_title) {
        Some(main) => main == title.ttn,
        None => info.is_some_and(|info| info.titles.iter().any(|each| each.n == title.ttn && each.main)),
    };
    if main { "Feature presentation".to_owned() } else { format!("Title {}", title.ttn) }
}

/// Whether the disc forbids something now, for a viewer who lets it.
pub fn is_locked(obeyed: bool, title: Option<&Title>, what: &str) -> bool {
    obeyed && title.is_some_and(|title| title.locks.iter().any(|lock| lock == what))
}

/// The button that goes on from a screen of the disc that isn't its film, when there is a way on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Onward {
    /// Past a clip that is playing.
    Skip,
    /// Past a picture that is held until the viewer acts.
    Continue,
}

pub fn onward(presentation: &Presentation) -> Option<Onward> {
    let media: &Media = presentation.media.as_ref()?;
    let choices = presentation.menu.as_ref().is_some_and(|menu| !menu.buttons.is_empty());
    if !media.is_clip() {
        return (media.still_sec < 0.0 && !choices).then_some(Onward::Continue);
    }
    if presentation.bdj.is_some() {
        return None;
    }
    // A clip that comes round again, or goes straight on, is the menu's own when it has something to choose.
    let goes_on = !media.looping && media.still_sec != 0.0;
    (goes_on || !choices).then_some(Onward::Skip)
}

/// What the viewer picked on this disc before, put back the first time a title shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remembered<'a> {
    pub subtitle_language: Option<&'a str>,
    pub subtitles_off: bool,
}

/// What to ask of the disc the first time a title shows: the tracks picked last time, and over them what the address
/// asked for. Only what the title has, and only what isn't so already.
pub fn first_tracks(
    title: &Title,
    remembered: &Remembered<'_>,
    audio: Option<&Pick>,
    subtitle: Option<&Pick>,
    at: f64,
) -> Vec<Act> {
    let off = || (title.subtitle_stream >= 0).then_some(Act::Subtitle { stream: 0, on: false });
    let on = |stream: i64| {
        let there = title.subtitles.iter().any(|track| track.n == stream) && stream != title.subtitle_stream;
        there.then_some(Act::Subtitle { stream, on: true })
    };
    // A language named in the address went along with the opening of the disc, so the disc chose by it already.
    let subtitles = match subtitle {
        Some(Pick::Off) => off(),
        Some(Pick::Number(stream)) => on(*stream),
        Some(Pick::Language(_)) => None,
        None if remembered.subtitles_off => off(),
        None => remembered
            .subtitle_language
            .and_then(|language| title.subtitles.iter().find(|t| t.language == language && t.purpose.is_empty()))
            .and_then(|track| on(track.n)),
    };
    let audio = match audio {
        Some(Pick::Number(stream)) if *stream != title.audio_stream && title.audio.iter().any(|t| t.n == *stream) => {
            Some(Act::Audio { stream: *stream, position_sec: at })
        }
        _ => None,
    };
    audio.into_iter().chain(subtitles).collect()
}

/// A track in the words of the pickers: its language, and what it is for.
pub fn track_words(track: &Track) -> String {
    let language = crate::languages::name(&track.language).map_or_else(
        || if track.language.is_empty() { format!("Track {}", track.n + 1) } else { track.language.clone() },
        str::to_owned,
    );
    if track.purpose.is_empty() { language } else { format!("{language} · {}", track.purpose) }
}

/// How a sound is made up: its codec, and how many channels.
pub fn sound_words(track: &Track) -> String {
    let channels = match track.channels {
        0 => String::new(),
        1 => "Mono".to_owned(),
        2 => "Stereo".to_owned(),
        many if many >= 6 => format!("{}.1", many - 1),
        many => format!("{many} channels"),
    };
    [track.codec.to_uppercase(), channels].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disc::wire::TitleInfo;

    #[test]
    fn the_next_scene_is_the_following_one_and_on_to_the_disc_from_the_last() {
        let chapters = [0.0, 100.0, 200.0];
        assert_eq!(step_chapter(&chapters, 50.0, true), Some(Move::Seek(100.0)));
        assert_eq!(step_chapter(&chapters, 150.0, true), Some(Move::Seek(200.0)));
        assert_eq!(step_chapter(&chapters, 250.0, true), Some(Move::Ended));
        assert_eq!(step_chapter(&[0.0], 10.0, true), Some(Move::Ended));
        assert_eq!(step_chapter(&[], 20.0, true), Some(Move::Ended));
    }

    #[test]
    fn the_previous_scene_starts_this_one_over_after_three_seconds_and_is_the_one_before_until_then() {
        let chapters = [0.0, 100.0, 200.0];
        assert_eq!(step_chapter(&chapters, 150.0, false), Some(Move::Seek(100.0)));
        assert_eq!(step_chapter(&chapters, 101.0, false), Some(Move::Seek(0.0)));
        assert_eq!(step_chapter(&[0.0], 2.0, false), Some(Move::Previous));
        assert_eq!(step_chapter(&[0.0], 20.0, false), Some(Move::Seek(0.0)));
        assert_eq!(step_chapter(&[], 20.0, false), None);
    }

    #[test]
    fn a_press_lands_on_the_discs_frame_or_nowhere_when_it_is_beside_the_picture() {
        let picture = Rect::new(100.0, 50.0, 960.0, 540.0);
        assert_eq!(frame_point(580.0, 320.0, picture), Some((960, 540)));
        assert_eq!(frame_point(50.0, 100.0, picture), None);
        assert_eq!(frame_point(1060.0, 100.0, picture), None);
        assert_eq!(frame_point(5.0, 5.0, Rect::default()), None);
    }

    #[test]
    fn the_picture_is_as_large_as_fits_in_the_discs_own_shape() {
        assert_eq!(picture_rect((1600.0, 900.0), "16:9", false), Rect::new(0.0, 0.0, 1600.0, 900.0));
        assert_eq!(picture_rect((1600.0, 900.0), "4:3", false), Rect::new(200.0, 0.0, 1200.0, 900.0));
        let square = picture_rect((1000.0, 1000.0), "", false);
        assert_eq!((square.w, square.h, square.y), (1000.0, 562.5, 218.75));
        let cover = picture_rect((1600.0, 1000.0), "16:9", true);
        assert!(cover.w >= 1600.0 && cover.h >= 1000.0 && cover.x < 0.0, "{cover:?}");
    }

    #[test]
    fn a_program_of_the_disc_can_put_the_film_in_a_corner_of_its_menu() {
        let picture = Rect::new(0.0, 100.0, 960.0, 540.0);
        assert_eq!(film_rect(picture, &[]), picture);
        assert_eq!(film_rect(picture, &[960.0, 540.0, 480.0, 270.0]), Rect::new(480.0, 370.0, 240.0, 135.0));
    }

    #[test]
    fn buttons_work_from_their_start_until_their_end_and_always_when_the_disc_says_neither() {
        let menu = |from, until| Menu { buttons_from_sec: from, buttons_until_sec: until, ..Menu::default() };
        assert!(buttons_on(&menu(0.0, 0.0), 0.0));
        assert!(!buttons_on(&menu(2.0, 0.0), 1.0) && buttons_on(&menu(2.0, 0.0), 2.0));
        assert!(!buttons_on(&menu(0.0, 5.0), 5.0));
    }

    #[test]
    fn arrows_follow_the_discs_links_and_a_link_to_itself_or_nowhere_leads_out() {
        let button = |n, up, down| Button { n, up, down, ..Button::default() };
        let list = [button(1, 0, 2), button(2, 1, 2), button(3, 0, 0)];
        assert_eq!(neighbour(&list, &list[0], Direction::Down).map(|b| b.n), Some(2));
        assert_eq!(neighbour(&list, &list[1], Direction::Up).map(|b| b.n), Some(1));
        assert_eq!(neighbour(&list, &list[1], Direction::Down), None, "itself");
        assert_eq!(neighbour(&list, &list[0], Direction::Left), None, "nowhere");
    }

    #[test]
    fn a_number_key_presses_the_button_the_disc_gave_that_number() {
        let list = [Button { n: 1, num: 5, ..Button::default() }, Button { n: 2, ..Button::default() }];
        assert_eq!(numbered(&list, 5).map(|b| b.n), Some(1));
        assert_eq!(numbered(&list, 2).map(|b| b.n), Some(2));
        assert_eq!(numbered(&list, 1), None);
    }

    #[test]
    fn subtitle_windows_are_two_minutes_with_the_next_asked_for_late_in_one() {
        assert_eq!([sub_window(10.0), sub_window(100.0), sub_window(125.0)], [(0, false), (0, true), (1, false)]);
    }

    #[test]
    fn play_movie_plays_the_main_title_which_may_be_number_0() {
        assert_eq!([film_title(Some(0)), film_title(Some(7)), film_title(None), film_title(Some(-1))], [0, 7, 1, 1]);
        let title = |ttn| Title { ttn, ..Title::default() };
        let info = Info { main_title: Some(0), ..Info::default() };
        assert_eq!(title_name(&title(0), Some(&info)), "Feature presentation");
        assert_eq!(title_name(&title(4), Some(&info)), "Title 4");
        let listed = Info { titles: vec![TitleInfo { n: 4, main: true }], ..Info::default() };
        assert_eq!(title_name(&title(4), Some(&listed)), "Feature presentation");
    }

    #[test]
    fn a_locked_action_is_refused_unless_the_viewer_turned_the_restrictions_off() {
        let title = Title { locks: vec!["seek".into(), "skip".into()], ..Title::default() };
        assert!(is_locked(true, Some(&title), "seek") && !is_locked(true, Some(&title), "pause"));
        assert!(!is_locked(false, Some(&title), "seek") && !is_locked(true, None, "seek"));
    }

    #[test]
    fn a_clip_is_skipped_a_held_picture_is_continued_and_a_menu_with_choices_is_neither() {
        let shown = |kind: &str, looping, still_sec, buttons: usize| Presentation {
            media: Some(Media { kind: kind.into(), looping, still_sec, ..Media::default() }),
            menu: Some(Menu { buttons: vec![Button::default(); buttons], ..Menu::default() }),
            ..Presentation::default()
        };
        assert_eq!(onward(&shown("clip", false, -1.0, 2)), Some(Onward::Skip), "an opening that ends in a still");
        assert_eq!(onward(&shown("clip", false, 0.0, 0)), Some(Onward::Skip), "a trailer");
        assert_eq!(onward(&shown("clip", true, 0.0, 0)), Some(Onward::Skip));
        assert_eq!(onward(&shown("clip", true, 0.0, 3)), None, "a menu that loops");
        assert_eq!(onward(&shown("none", false, -1.0, 0)), Some(Onward::Continue));
        assert_eq!(onward(&shown("none", false, -1.0, 2)), None);
        assert_eq!(onward(&shown("none", false, 5.0, 0)), None, "it goes on by itself");
        let java = Presentation { bdj: Some(super::super::wire::Bdj::default()), ..shown("clip", false, 0.0, 0) };
        assert_eq!(onward(&java), None);
    }

    fn java(kind: Kind, skip: Option<&str>) -> Presentation {
        let bdj = super::super::wire::Bdj { skip: skip.map(str::to_owned), ..Default::default() };
        let media = Media { kind: "clip".into(), ..Media::default() };
        Presentation { kind, bdj: Some(bdj), media: Some(media), ..Presentation::default() }
    }

    #[test]
    fn a_java_menu_is_up_before_the_film_in_a_locked_loop_and_when_it_draws_over_the_film() {
        let title = |ttn, locks: &[&str]| {
            let locks = locks.iter().map(|lock| (*lock).to_owned()).collect();
            Presentation { title: Some(Title { ttn, locks, ..Title::default() }), ..java(Kind::Title, None) }
        };
        assert!(in_java_menu(&java(Kind::Menu, None), Some(1), false));
        assert!(!in_java_menu(&Presentation { bdj: None, ..java(Kind::Menu, None) }, Some(1), true));
        assert!(in_java_menu(&title(20, &["seek", "pause"]), Some(1), false), "the menu's loop");
        assert!(!in_java_menu(&title(20, &["seek"]), Some(1), false), "an extra that may be paused");
        assert!(!in_java_menu(&title(1, &["seek", "pause"]), Some(1), false), "the film");
        assert!(in_java_menu(&title(1, &[]), Some(1), true), "a pop-up over the film");
        assert!(!in_java_menu(&java(Kind::Stop, None), Some(1), true));
    }

    #[test]
    fn skip_sends_the_key_the_disc_allows_on_its_clips_only() {
        assert_eq!(skip_key(&java(Kind::Menu, Some("next")), false), Some("next"));
        assert_eq!(skip_key(&java(Kind::Menu, Some("menu")), false), Some("menu"));
        assert_eq!(skip_key(&java(Kind::Menu, None), false), None, "the disc forbids both, or the module doesn't say");
        assert_eq!(skip_key(&java(Kind::Menu, Some("next")), true), None, "the menu is drawn");
        let looping = Some(Media { kind: "clip".into(), looping: true, ..Media::default() });
        assert_eq!(skip_key(&Presentation { media: looping, ..java(Kind::Menu, Some("next")) }, false), None);
        assert_eq!(skip_key(&Presentation { media: None, ..java(Kind::Menu, Some("next")) }, false), None);
        assert_eq!(skip_key(&java(Kind::Title, Some("next")), false), None);
    }

    #[test]
    fn how_much_of_a_menus_picture_is_drawn() {
        let share = drawn_share(&[0, 0, 0, 0, 9, 9, 9, 255, 0, 0, 0, 8, 1, 1, 1, 9]);
        assert!((share - 0.5).abs() < 1e-9 && drawn_share(&[]) < 1e-9);
    }

    #[test]
    fn a_discs_label_reads_as_a_name() {
        assert_eq!(label_name("OUR_HOME__FILM"), "Our Home Film");
        assert_eq!(label_name("Our Home_Film"), "Our Home Film");
        assert_eq!(label_name(""), "");
    }

    #[test]
    fn the_first_title_gets_the_tracks_picked_last_time_and_the_address_wins_over_them() {
        let track = |n, language: &str| Track { n, language: language.into(), ..Track::default() };
        let title = Title {
            audio: vec![track(0, "en"), track(1, "fr")],
            subtitles: vec![track(0, "en"), track(1, "nl")],
            subtitle_stream: 0,
            ..Title::default()
        };
        let dutch = Remembered { subtitle_language: Some("nl"), subtitles_off: false };
        assert_eq!(first_tracks(&title, &dutch, None, None, 3.0), [Act::Subtitle { stream: 1, on: true }]);
        let off = Remembered { subtitles_off: true, ..Remembered::default() };
        assert_eq!(first_tracks(&title, &off, None, None, 3.0), [Act::Subtitle { stream: 0, on: false }]);
        assert_eq!(
            first_tracks(&title, &off, Some(&Pick::Number(1)), Some(&Pick::Number(1)), 3.0),
            [Act::Audio { stream: 1, position_sec: 3.0 }, Act::Subtitle { stream: 1, on: true }]
        );
        assert!(first_tracks(&title, &Remembered::default(), Some(&Pick::Number(9)), None, 0.0).is_empty());
    }

    #[test]
    fn sounds_are_named_by_language_purpose_codec_and_channels() {
        let track =
            Track { language: "en".into(), codec: "ac3".into(), channels: 6, purpose: "Commentary".into(), n: 0 };
        assert_eq!(track_words(&track), "English · Commentary");
        assert_eq!(sound_words(&track), "AC3 · 5.1");
        assert_eq!(track_words(&Track { n: 2, ..Track::default() }), "Track 3");
    }
}
