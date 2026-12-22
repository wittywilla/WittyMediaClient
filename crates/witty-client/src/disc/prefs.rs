//! What a viewer likes of discs, kept with the other viewing choices in `viewing.json`: for every disc on this device,
//! or for one disc only. And the page of the settings where it is changed, as lines.

use serde::{Deserialize, Serialize};

use crate::engine::{Fit, SubtitleSize, ThreeD};
use crate::screens::{Look, Row};
use crate::video::viewing::Scope;

/// How many discs keep something of their own. The oldest are let go.
const DISCS: usize = 200;
/// The choices of how long the controls stay, in tenths of a second. 0: they don't go away.
const STAYS: [u16; 4] = [20, 35, 60, 0];

/// What a disc does when it is put in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Begin {
    #[default]
    Menu,
    Film,
}

/// How the remote on the screen looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RemoteStyle {
    #[default]
    Sheet,
    /// A strip above the timeline.
    Bar,
    /// A strip below it.
    BarBelow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Choices {
    pub begin: Begin,
    pub insert_animation: bool,
    /// Heard with the animation, and never without it: ask [`Choices::drive_is_heard`].
    pub drive_sounds: bool,
    pub seek_bar: bool,
    pub chapter_marks: bool,
    /// Tenths of a second until the controls go away. 0: never.
    pub hide_after: u16,
    pub remote: bool,
    pub remote_style: RemoteStyle,
    pub fit: Fit,
    pub subtitles: SubtitleSize,
    /// The captions a disc shows even with subtitles off.
    pub forced: bool,
    /// The disc's bans on seeking and skipping are obeyed.
    pub locks: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            begin: Begin::Menu,
            insert_animation: true,
            drive_sounds: true,
            seek_bar: true,
            chapter_marks: true,
            hide_after: 35,
            remote: false,
            remote_style: RemoteStyle::Sheet,
            fit: Fit::Whole,
            subtitles: SubtitleSize::Normal,
            forced: true,
            locks: true,
        }
    }
}

impl Choices {
    /// Whether the drive is heard in the insert animation.
    pub const fn drive_is_heard(&self) -> bool {
        self.insert_animation && self.drive_sounds
    }

    /// How much larger than the disc has them its subtitles are.
    pub const fn subtitle_scale(&self) -> f32 {
        match self.subtitles {
            SubtitleSize::Small => 0.8,
            SubtitleSize::Normal => 1.0,
            SubtitleSize::Large => 1.25,
            SubtitleSize::Huge => 1.5,
        }
    }
}

/// The tracks that were picked on a disc, for the next time it's played.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Picked {
    pub audio_language: Option<String>,
    pub subtitle_language: Option<String>,
    pub subtitles_off: bool,
    pub angle: Option<i64>,
}

/// What one disc has of its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Own {
    pub choices: Option<Choices>,
    pub picked: Picked,
    /// Only ever for one disc: 3D shown for a flat picture is half of it.
    pub three_d: ThreeD,
}

/// What is kept about discs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Discs {
    pub device: Choices,
    /// By module and item, the last changed last.
    pub own: Vec<(String, Own)>,
}

impl Discs {
    pub fn of(&self, disc: &str) -> Choices {
        self.own_of(disc).and_then(|own| own.choices).unwrap_or(self.device)
    }

    fn own_of(&self, disc: &str) -> Option<&Own> {
        self.own.iter().find(|(name, _)| name == disc).map(|(_, own)| own)
    }

    pub fn picked(&self, disc: &str) -> Picked {
        self.own_of(disc).map(|own| own.picked.clone()).unwrap_or_default()
    }

    pub fn three_d(&self, disc: &str) -> ThreeD {
        self.own_of(disc).map(|own| own.three_d).unwrap_or_default()
    }

    /// Whether this disc has choices of its own, or those for everything.
    pub fn scope(&self, disc: &str) -> Scope {
        match self.own_of(disc).and_then(|own| own.choices) {
            Some(_) => Scope::ThisTitle,
            None => Scope::Everything,
        }
    }

    /// Changes what this disc has of its own, and lets the oldest go when there are too many.
    pub fn keep(&mut self, disc: &str, change: impl FnOnce(&mut Own)) {
        let at = self.own.iter().position(|(name, _)| name == disc);
        let mut own = at.map(|at| self.own.remove(at).1).unwrap_or_default();
        change(&mut own);
        if own != Own::default() {
            self.own.push((disc.to_owned(), own));
            let extra = self.own.len().saturating_sub(DISCS);
            self.own.drain(..extra);
        }
    }

    /// Makes the choices in force this disc's own, or everything's.
    pub fn set_scope(&mut self, disc: &str, scope: Scope) {
        let now = self.of(disc);
        match scope {
            Scope::ThisTitle => self.keep(disc, |own| own.choices = Some(now)),
            Scope::Everything => {
                self.device = now;
                self.keep(disc, |own| own.choices = None);
            }
        }
    }

    /// Makes a choice, for this disc or for everything, as its scope is.
    pub fn choose(&mut self, disc: &str, change: impl FnOnce(&mut Choices)) {
        let mut now = self.of(disc);
        change(&mut now);
        match self.scope(disc) {
            Scope::ThisTitle => self.keep(disc, |own| own.choices = Some(now)),
            Scope::Everything => self.device = now,
        }
    }

    /// Whatever the file said, held to what the settings can do.
    pub fn sane(&mut self) {
        let extra = self.own.len().saturating_sub(DISCS);
        self.own.drain(..extra);
        for choices in
            std::iter::once(&mut self.device).chain(self.own.iter_mut().filter_map(|(_, o)| o.choices.as_mut()))
        {
            if choices.hide_after != 0 {
                choices.hide_after = choices.hide_after.clamp(10, 300);
            }
        }
    }
}

/// What pressing a line of the settings does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Scope(Scope),
    Begin(Begin),
    InsertAnimation(bool),
    DriveSounds(bool),
    SeekBar(bool),
    ChapterMarks(bool),
    HideAfter(u16),
    Remote(bool),
    RemoteStyle(RemoteStyle),
    Fit(Fit),
    Subtitles(SubtitleSize),
    Forced(bool),
    Locks(bool),
    ThreeD(ThreeD),
    /// The other devices, to play the disc on one of them.
    Elsewhere,
    /// The watch party's screen.
    Party,
}

impl Discs {
    pub fn pick(&mut self, disc: &str, pick: Pick) {
        match pick {
            Pick::Scope(scope) => self.set_scope(disc, scope),
            Pick::ThreeD(mode) => self.keep(disc, |own| own.three_d = mode),
            Pick::Elsewhere | Pick::Party => {}
            _ => self.choose(disc, |now| match pick {
                Pick::Begin(begin) => now.begin = begin,
                Pick::InsertAnimation(on) => now.insert_animation = on,
                Pick::DriveSounds(on) => now.drive_sounds = on,
                Pick::SeekBar(on) => now.seek_bar = on,
                Pick::ChapterMarks(on) => now.chapter_marks = on,
                Pick::HideAfter(tenths) => now.hide_after = tenths,
                Pick::Remote(on) => now.remote = on,
                Pick::RemoteStyle(style) => now.remote_style = style,
                Pick::Fit(fit) => now.fit = fit,
                Pick::Subtitles(size) => now.subtitles = size,
                Pick::Forced(on) => now.forced = on,
                Pick::Locks(on) => now.locks = on,
                Pick::Scope(_) | Pick::ThreeD(_) | Pick::Elsewhere | Pick::Party => {}
            }),
        }
    }
}

/// What a way of showing 3D is called, when it is on.
pub const fn three_d_words(mode: ThreeD) -> Option<&'static str> {
    match mode {
        ThreeD::Stored | ThreeD::Flat => None,
        ThreeD::SideBySide => Some("side by side"),
        ThreeD::OverUnder => Some("over-under"),
        ThreeD::Anaglyph => Some("red and cyan"),
    }
}

/// The page of viewing settings for a disc. `shows_3d`: this device's player can turn a 3D picture into one eye's.
pub fn lines(discs: &Discs, disc: &str, shows_3d: bool) -> Vec<(Row, Option<Pick>)> {
    let now = discs.of(disc);
    let text = |label: &str| (Row { label: label.into(), look: Look::Text, ..Row::default() }, None);
    let line = |look, label: &str, chosen, pick| {
        (Row { label: label.into(), chosen, works: true, look, ..Row::default() }, Some(pick))
    };
    let radio = |label: &str, chosen, pick| line(Look::Radio, label, chosen, pick);
    let switch = |label: &str, on, pick: fn(bool) -> Pick| line(Look::Switch, label, on, pick(!on));
    let mine = discs.scope(disc) == Scope::ThisTitle;
    let mut out = vec![
        text("These choices are for"),
        radio("This disc", mine, Pick::Scope(Scope::ThisTitle)),
        radio("Everything", !mine, Pick::Scope(Scope::Everything)),
        text("Controls"),
        switch("Seek bar", now.seek_bar, Pick::SeekBar),
        switch("Chapter marks", now.chapter_marks, Pick::ChapterMarks),
        switch("Disc remote", now.remote, Pick::Remote),
        text("Remote style"),
    ];
    for (label, style) in [
        ("Floating", RemoteStyle::Sheet),
        ("Above the timeline", RemoteStyle::Bar),
        ("Below the timeline", RemoteStyle::BarBelow),
    ] {
        out.push(radio(label, now.remote_style == style, Pick::RemoteStyle(style)));
    }
    out.push(text("Hide controls after"));
    for stay in STAYS {
        let label = if stay == 0 { "Never".to_owned() } else { format!("{} s", f32::from(stay) / 10.0) };
        out.push(radio(&label, now.hide_after == stay, Pick::HideAfter(stay)));
    }
    out.push(text("Picture"));
    out.push(radio("Fit", now.fit != Fit::Fill, Pick::Fit(Fit::Whole)));
    out.push(radio("Fill the screen", now.fit == Fit::Fill, Pick::Fit(Fit::Fill)));
    out.push(switch("Forced captions with subtitles off", now.forced, Pick::Forced));
    out.push(switch("Obey the disc's restrictions", now.locks, Pick::Locks));
    out.push(text("Subtitle size"));
    for (label, size) in [
        ("Small", SubtitleSize::Small),
        ("Normal", SubtitleSize::Normal),
        ("Large", SubtitleSize::Large),
        ("Huge", SubtitleSize::Huge),
    ] {
        out.push(radio(label, now.subtitles == size, Pick::Subtitles(size)));
    }
    out.push(text("When a disc is inserted"));
    out.push(radio("Start with the disc menu", now.begin == Begin::Menu, Pick::Begin(Begin::Menu)));
    out.push(radio("Skip menus, play the movie", now.begin == Begin::Film, Pick::Begin(Begin::Film)));
    out.push(switch("Disc insert animation", now.insert_animation, Pick::InsertAnimation));
    let (mut sounds, pick) = switch("Drive sounds", now.drive_is_heard(), Pick::DriveSounds);
    sounds.works = now.insert_animation;
    out.push((sounds, pick.filter(|_| now.insert_animation)));
    out.push(text("3D, for this disc only"));
    if !shows_3d {
        out.push(text("This player can't do this yet. Your choice is kept, and applies when it can."));
    }
    let three_d = discs.three_d(disc);
    for (label, mode) in [
        ("Off", ThreeD::Stored),
        ("Side by side", ThreeD::SideBySide),
        ("Over-under", ThreeD::OverUnder),
        ("Red and cyan glasses", ThreeD::Anaglyph),
    ] {
        out.push(radio(label, three_d == mode, Pick::ThreeD(mode)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line<'a>(lines: &'a [(Row, Option<Pick>)], label: &str) -> &'a (Row, Option<Pick>) {
        lines.iter().find(|(row, _)| row.label == label).unwrap_or_else(|| panic!("no {label}"))
    }

    #[test]
    fn a_disc_starts_with_its_menu_the_animation_and_the_drives_sounds_until_someone_chooses() {
        let usual = Choices::default();
        assert_eq!((usual.begin, usual.remote_style), (Begin::Menu, RemoteStyle::Sheet));
        assert!(usual.insert_animation && usual.drive_is_heard() && usual.locks && usual.forced);
    }

    #[test]
    fn drive_sounds_are_off_and_cant_be_chosen_while_the_animation_is_off() {
        let mut discs = Discs::default();
        discs.pick("d", Pick::InsertAnimation(false));
        assert!(!discs.of("d").drive_is_heard());
        let lines = lines(&discs, "d", true);
        let (row, pick) = line(&lines, "Drive sounds");
        assert!(!row.chosen && !row.works && pick.is_none());
        discs.pick("d", Pick::InsertAnimation(true));
        assert!(discs.of("d").drive_is_heard(), "what was chosen before comes back with it");
    }

    #[test]
    fn a_choice_is_for_everything_until_a_disc_has_its_own_and_only_that_disc_after() {
        let mut discs = Discs::default();
        discs.pick("a", Pick::Begin(Begin::Film));
        assert_eq!(discs.of("b").begin, Begin::Film);
        discs.pick("a", Pick::Scope(Scope::ThisTitle));
        discs.pick("a", Pick::SeekBar(false));
        assert!(!discs.of("a").seek_bar && discs.of("b").seek_bar);
        discs.pick("a", Pick::Scope(Scope::Everything));
        assert!(!discs.of("b").seek_bar && discs.own.is_empty());
    }

    #[test]
    fn three_d_is_only_ever_for_one_disc() {
        let mut discs = Discs::default();
        discs.pick("a", Pick::ThreeD(ThreeD::SideBySide));
        assert_eq!((discs.three_d("a"), discs.three_d("b")), (ThreeD::SideBySide, ThreeD::Stored));
        assert_eq!(three_d_words(discs.three_d("a")), Some("side by side"));
        discs.pick("a", Pick::ThreeD(ThreeD::Stored));
        assert!(discs.own.is_empty());
    }

    #[test]
    fn the_tracks_picked_on_a_disc_are_remembered_for_it() {
        let mut discs = Discs::default();
        discs.keep("a", |own| own.picked.subtitle_language = Some("nl".into()));
        assert_eq!(discs.picked("a").subtitle_language.as_deref(), Some("nl"));
        assert_eq!(discs.picked("b"), Picked::default());
        assert_eq!(discs.scope("a"), Scope::Everything, "that makes none of the choices its own");
        for at in 0..DISCS {
            discs.keep(&at.to_string(), |own| own.picked.angle = Some(2));
        }
        assert_eq!((discs.own.len(), discs.picked("a")), (DISCS, Picked::default()), "the oldest went");
    }

    #[test]
    fn every_setting_is_on_the_page_with_what_is_chosen() {
        let discs = Discs::default();
        let lines = lines(&discs, "d", false);
        for label in
            ["Everything", "Seek bar", "Chapter marks", "3.5 s", "Fit", "Obey the disc's restrictions", "Normal"]
        {
            assert!(line(&lines, label).0.chosen, "{label}");
        }
        for label in ["Below the timeline", "Skip menus, play the movie", "Side by side", "Never", "Disc remote"] {
            assert!(!line(&lines, label).0.chosen && line(&lines, label).1.is_some(), "{label}");
        }
        assert!(lines.iter().any(|(row, _)| row.label.starts_with("This player can't")));
        assert!(lines.len() <= crate::screens::MOST_ROWS);
    }
}
