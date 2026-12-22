//! The disc's own subtitles: which are asked for, which show now, and where on the picture they go.

use std::collections::HashMap;

use witty_scene::Rect;

use super::plan::{SUB_WINDOW, sub_window};
use super::wire::{SubEvent, Title};

/// The letters of a disc that doesn't say how large they are, on the title's own frame.
pub const LETTERS: f64 = 42.0;

/// One stretch of one stream of one title.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Window {
    pub ttn: i64,
    pub stream: i64,
    pub at: u32,
}

impl Window {
    /// The seconds it is of.
    pub fn span(self) -> (f64, f64) {
        (f64::from(self.at) * SUB_WINDOW, f64::from(self.at + 1) * SUB_WINDOW)
    }
}

#[derive(Default)]
pub struct Subs {
    /// `None` while the module is being asked.
    windows: HashMap<Window, Option<Vec<SubEvent>>>,
}

/// The stream to draw, and whether only its forced captions: those of the chosen one, or, with subtitles off, the lines
/// the disc shows regardless, for a viewer who wants them.
pub fn stream(title: &Title, forced: bool) -> Option<(i64, bool)> {
    if title.subtitle_stream >= 0 {
        return Some((title.subtitle_stream, false));
    }
    (forced && title.forced_stream >= 0).then_some((title.forced_stream, true))
}

impl Subs {
    /// What isn't here yet of what this place needs. Each is asked for once.
    pub fn wanted(&mut self, title: &Title, forced: bool, at: f64) -> Vec<Window> {
        let Some((stream, _)) = stream(title, forced) else { return Vec::new() };
        let (here, next) = sub_window(at);
        [Some(here), next.then_some(here + 1)]
            .into_iter()
            .flatten()
            .map(|at| Window { ttn: title.ttn, stream, at })
            .filter(|window| !self.windows.contains_key(window))
            .collect::<Vec<_>>()
            .into_iter()
            .inspect(|window| drop(self.windows.insert(*window, None)))
            .collect()
    }

    /// The module answered. A stretch that couldn't be had is asked for again when it's next needed.
    pub fn arrived(&mut self, window: Window, events: Option<Vec<SubEvent>>) {
        match events {
            Some(events) => drop(self.windows.insert(window, Some(events))),
            None => drop(self.windows.remove(&window)),
        }
    }

    fn here(&self, title: &Title, forced: bool, at: f64) -> impl Iterator<Item = &SubEvent> {
        let found = stream(title, forced).and_then(|(stream, only_forced)| {
            let events = self.windows.get(&Window { ttn: title.ttn, stream, at: sub_window(at).0 })?.as_ref()?;
            Some(events.iter().filter(move |event| !only_forced || event.forced))
        });
        found.into_iter().flatten()
    }

    /// The subtitles on the picture at this place.
    pub fn now(&self, title: &Title, forced: bool, at: f64) -> Vec<&SubEvent> {
        self.here(title, forced, at).filter(|event| event.start <= at && at < event.end).collect()
    }

    /// Where in the title the subtitles next change, or more of them are to be asked for. `None` with none to draw.
    pub fn next_change(&self, title: &Title, forced: bool, at: f64) -> Option<f64> {
        stream(title, forced)?;
        let (window, late) = sub_window(at);
        let ask = (f64::from(window) + if late { 1.0 } else { 0.7 }) * SUB_WINDOW + 0.01;
        self.here(title, forced, at)
            .flat_map(|event| [event.start, event.end])
            .filter(|edge| *edge > at)
            .chain([ask])
            .min_by(f64::total_cmp)
    }
}

/// How far all of them move up to stay clear of what covers the foot of the window: `floor` is where that starts.
pub fn lift(events: &[&SubEvent], title: &Title, picture: Rect, floor: f32) -> f32 {
    let down = f64::from(picture.h) / title.frame_h.max(1.0);
    let lowest = events.iter().map(|event| (event.y + event.h) * down).fold(0.0, f64::max) as f32;
    (picture.y + lowest - floor).max(0.0)
}

/// Where a subtitle goes: its place on the frame, larger or smaller around the middle of its foot, so that bigger ones
/// grow upwards. Words keep the box the disc gave them, and only their letters change.
pub fn place(event: &SubEvent, title: &Title, picture: Rect, size: f32) -> Rect {
    let (across, down) = (picture.w / title.frame_w.max(1.0) as f32, picture.h / title.frame_h.max(1.0) as f32);
    let (x, y, w, h) = (event.x as f32, event.y as f32, event.w as f32, event.h as f32);
    let size = if event.text.is_empty() { size } else { 1.0 };
    let (wide, high) = (w * across * size, h * down * size);
    Rect::new(picture.x + (x + w / 2.0) * across - wide / 2.0, picture.y + (y + h) * down - high, wide, high)
}

/// How large a subtitle's letters are on the screen.
pub fn letters(event: &SubEvent, title: &Title, picture: Rect, size: f32) -> f32 {
    let on_frame = if event.size > 0.0 { event.size } else { LETTERS };
    (on_frame * f64::from(picture.h) / title.frame_h.max(1.0)) as f32 * size
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(subtitle_stream: i64, forced_stream: i64) -> Title {
        Title { ttn: 1, subtitle_stream, forced_stream, frame_w: 720.0, frame_h: 480.0, ..Title::default() }
    }

    fn event(start: f64, end: f64, forced: bool) -> SubEvent {
        SubEvent { start, end, forced, pic: "p".into(), x: 260.0, y: 400.0, w: 200.0, h: 40.0, ..SubEvent::default() }
    }

    #[test]
    fn each_stretch_is_asked_for_once_and_again_only_after_it_failed() {
        let (mut subs, title) = (Subs::default(), title(2, -1));
        let first = Window { ttn: 1, stream: 2, at: 0 };
        assert_eq!(subs.wanted(&title, true, 10.0), [first]);
        assert_eq!(first.span(), (0.0, 120.0));
        assert!(subs.wanted(&title, true, 20.0).is_empty());
        assert_eq!(subs.wanted(&title, true, 100.0), [Window { at: 1, ..first }], "the next, late in this one");
        subs.arrived(first, None);
        assert_eq!(subs.wanted(&title, true, 30.0), [first]);
    }

    #[test]
    fn a_subtitle_shows_from_its_start_until_its_end_and_the_next_look_is_at_the_next_edge() {
        let (mut subs, title) = (Subs::default(), title(0, -1));
        let window = subs.wanted(&title, true, 0.0)[0];
        subs.arrived(window, Some(vec![event(5.0, 8.0, false), event(20.0, 22.0, false)]));
        assert!(subs.now(&title, true, 4.9).is_empty());
        assert_eq!(subs.now(&title, true, 5.0).len(), 1);
        assert!(subs.now(&title, true, 8.0).is_empty());
        let next = [0.0, 5.0, 8.0].map(|at| subs.next_change(&title, true, at));
        assert_eq!(next, [Some(5.0), Some(8.0), Some(20.0)]);
        assert!((subs.next_change(&title, true, 30.0).unwrap() - 84.01).abs() < 1e-6, "when more is asked for");
    }

    #[test]
    fn with_subtitles_off_only_forced_captions_show_and_only_for_a_viewer_who_wants_them() {
        let (mut subs, title) = (Subs::default(), title(-1, 3));
        let window = subs.wanted(&title, true, 0.0)[0];
        assert_eq!(window.stream, 3);
        subs.arrived(window, Some(vec![event(1.0, 9.0, false), event(1.0, 9.0, true)]));
        assert_eq!(subs.now(&title, true, 2.0).len(), 1);
        assert!(subs.now(&title, false, 2.0).is_empty());
        assert_eq!(subs.next_change(&title, false, 2.0), None);
        assert!(subs.wanted(&title, false, 500.0).is_empty());
    }

    #[test]
    fn a_larger_subtitle_grows_up_from_its_foot_and_all_move_clear_of_the_controls() {
        let title = title(0, -1);
        let picture = Rect::new(100.0, 0.0, 1440.0, 960.0);
        let shown = event(0.0, 1.0, false);
        let usual = place(&shown, &title, picture, 1.0);
        assert_eq!(usual, Rect::new(620.0, 800.0, 400.0, 80.0));
        let large = place(&shown, &title, picture, 1.5);
        assert_eq!((large.w, large.h, large.bottom(), large.x + large.w / 2.0), (600.0, 120.0, 880.0, 820.0));
        assert_eq!(lift(&[&shown], &title, picture, 850.0), 30.0);
        assert_eq!(lift(&[&shown], &title, picture, 900.0), 0.0);
        let words = SubEvent { text: "Words".into(), pic: String::new(), ..shown };
        assert_eq!(place(&words, &title, picture, 1.5), usual, "words keep their box");
        assert_eq!(letters(&words, &title, picture, 1.5), 126.0);
    }
}
