//! What this viewer likes to see, kept between starts in `viewing.json` beside the sign-in: the picture, the subtitles'
//! look, the quality, how to skip, and the filters. Some of it is for every title on this device, and the picture's
//! parts can also be kept for one title only (a film made for a wider screen, one with the subtitles too small).
//!
//! The sound, subtitle language, speed and the steps are `habits.rs`; they came first and are the same on every title.

use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::equalizer::FilmSound;
use super::filters::Choice as Filters;
use super::quality::Quality;
use super::segments::Skips;
use crate::disc::prefs::Discs;
use crate::engine::{Aspect, Fit, SubtitleColor, SubtitleLook, SubtitleSize, SubtitleStyle, ThreeD};

const FILE: &str = "viewing.json";
/// The zoom steps, as a percentage.
pub const ZOOMS: [u16; 6] = [100, 110, 125, 150, 175, 200];
/// How many titles keep choices of their own. The oldest are let go.
const TITLES: usize = 200;

/// The choices that can be made for one title as well as for all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture {
    pub fit: Fit,
    pub zoom: u16,
    pub aspect: Aspect,
    pub look: SubtitleLook,
    pub quality: Quality,
    pub three_d: ThreeD,
    /// How much later the subtitles show than the track says, in milliseconds. Less than nothing is earlier.
    pub delay: i32,
    /// How long the controls stay once nobody uses them, in seconds. 0: until they are put away.
    pub hide_after: u16,
    /// The seek bar shows, and the scenes' marks on it.
    pub seek_bar: bool,
    pub marks: bool,
    /// The on-screen remote is a strip above the seek bar, and doesn't float.
    pub strip: bool,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            fit: Fit::Whole,
            zoom: 100,
            aspect: Aspect::Auto,
            look: SubtitleLook::default(),
            quality: Quality::Auto,
            three_d: ThreeD::Stored,
            delay: 0,
            hide_after: 4,
            seek_bar: true,
            marks: true,
            strip: false,
        }
    }
}

impl Picture {
    /// How long the controls stay. A year is as good as for ever.
    pub const fn stay(&self) -> std::time::Duration {
        std::time::Duration::from_secs(if self.hide_after == 0 { 365 * 86_400 } else { self.hide_after as u64 })
    }
}

/// What one title has of its own: only what was changed for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub fit: Option<Fit>,
    pub zoom: Option<u16>,
    pub aspect: Option<Aspect>,
    pub look: Option<SubtitleLook>,
    pub quality: Option<Quality>,
    pub three_d: Option<ThreeD>,
    pub delay: Option<i32>,
    pub hide_after: Option<u16>,
    pub seek_bar: Option<bool>,
    pub marks: Option<bool>,
    pub strip: Option<bool>,
}

impl Own {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn over(&self, base: Picture) -> Picture {
        Picture {
            fit: self.fit.unwrap_or(base.fit),
            zoom: self.zoom.unwrap_or(base.zoom),
            aspect: self.aspect.unwrap_or(base.aspect),
            look: self.look.unwrap_or(base.look),
            quality: self.quality.unwrap_or(base.quality),
            three_d: self.three_d.unwrap_or(base.three_d),
            delay: self.delay.unwrap_or(base.delay),
            hide_after: self.hide_after.unwrap_or(base.hide_after),
            seek_bar: self.seek_bar.unwrap_or(base.seek_bar),
            marks: self.marks.unwrap_or(base.marks),
            strip: self.strip.unwrap_or(base.strip),
        }
    }
}

/// Which titles a choice is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    Everything,
    ThisTitle,
}

/// One change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Fit(Fit),
    Zoom(u16),
    Aspect(Aspect),
    Size(SubtitleSize),
    Style(SubtitleStyle),
    Color(SubtitleColor),
    Quality(Quality),
    ThreeD(ThreeD),
    Delay(i32),
    HideAfter(u16),
    SeekBar(bool),
    Marks(bool),
    Strip(bool),
}

/// How the server is asked to send titles to this device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Streaming {
    /// As the server thinks best.
    #[default]
    Server,
    Standard,
    /// Smooth playing on a poor connection before anything else.
    Robust,
}

impl Streaming {
    pub const ALL: [Self; 3] = [Self::Server, Self::Standard, Self::Robust];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Server => "The server's choice",
            Self::Standard => "Standard",
            Self::Robust => "Robust: smooth on a poor connection",
        }
    }
}

/// The on-screen remote: how big it is, how much of the picture shows through it, and where it was put.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pad {
    /// Percent of its usual size.
    pub size: u16,
    /// 0 is solid, 2 the most see-through.
    pub clear: u8,
    /// Drawn as a strip: what [`Picture::strip`] says of the title that plays.
    #[serde(skip)]
    pub strip: bool,
    /// Its middle, as parts of the window. `None` is its own place at the right.
    pub at: Option<(f32, f32)>,
}

impl Default for Pad {
    fn default() -> Self {
        Self { size: 100, clear: 0, strip: false, at: None }
    }
}

/// The sizes of the remote.
pub const PAD_SIZES: [u16; 5] = [60, 80, 100, 130, 160];
/// How long the controls stay, in seconds. 0: until they are put away.
pub const HIDES: [u16; 7] = [2, 4, 5, 6, 10, 20, 0];
/// The most subtitles are moved by, in milliseconds.
pub const MOST_DELAY: i32 = 60_000;

/// Everything kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub device: Picture,
    /// By title's number, the last asked for last.
    pub titles: Vec<(String, Own)>,
    pub skips: Skips,
    pub filters: Filters,
    /// Going down a size by itself when the picture keeps stopping.
    pub auto_drop: bool,
    /// Back from a film keeps it playing in the corner, where it stops by default.
    pub corner_on_back: bool,
    /// How titles are sent to this device, and whether it times its connection before it asks.
    pub streaming: Streaming,
    pub measure: bool,
    /// A film's sound goes on when the app is out of sight.
    pub background: bool,
    /// On a computer: a film pauses when its window can't be seen.
    pub pause_hidden: bool,
    /// A film goes on in a small window of the system's when the app is left.
    pub small_on_leave: bool,
    /// A phone is turned on its side for a film.
    pub turn: bool,
    pub pad: Pad,
    /// A film's equaliser.
    pub equalizer: FilmSound,
    /// What it likes of discs, which have choices of their own.
    pub discs: Discs,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            device: Picture::default(),
            titles: Vec::new(),
            skips: Skips::default(),
            filters: Filters::default(),
            auto_drop: true,
            corner_on_back: false,
            streaming: Streaming::Server,
            measure: false,
            background: false,
            pause_hidden: false,
            small_on_leave: true,
            turn: true,
            pad: Pad::default(),
            equalizer: FilmSound::default(),
            discs: Discs::default(),
        }
    }
}

impl Kept {
    /// What is seen of a title: the device's, with what the title has of its own over it.
    pub fn of(&self, item: &str) -> Picture {
        let own = self.titles.iter().find(|(title, _)| title == item).map(|(_, own)| *own).unwrap_or_default();
        own.over(self.device)
    }

    /// Whether the title has choices of its own.
    pub fn has_own(&self, item: &str) -> bool {
        self.titles.iter().any(|(title, own)| title == item && !own.is_empty())
    }

    pub fn change(&mut self, scope: Scope, item: &str, change: Change) {
        match scope {
            Scope::Everything => Self::put(&mut self.device, change),
            Scope::ThisTitle => {
                let mut mine = self.of(item);
                Self::put(&mut mine, change);
                let at = self.titles.iter().position(|(title, _)| title == item);
                let mut own = at.map(|at| self.titles.remove(at).1).unwrap_or_default();
                let device = self.device;
                match change {
                    Change::Fit(_) => own.fit = Some(mine.fit).filter(|fit| *fit != device.fit),
                    Change::Zoom(_) => own.zoom = Some(mine.zoom).filter(|zoom| *zoom != device.zoom),
                    Change::Aspect(_) => own.aspect = Some(mine.aspect).filter(|aspect| *aspect != device.aspect),
                    Change::Size(_) | Change::Style(_) | Change::Color(_) => {
                        own.look = Some(mine.look).filter(|look| *look != device.look);
                    }
                    Change::Quality(_) => own.quality = Some(mine.quality).filter(|quality| *quality != device.quality),
                    Change::ThreeD(_) => own.three_d = Some(mine.three_d).filter(|mode| *mode != device.three_d),
                    Change::Delay(_) => own.delay = Some(mine.delay).filter(|delay| *delay != device.delay),
                    Change::HideAfter(_) => {
                        own.hide_after = Some(mine.hide_after).filter(|after| *after != device.hide_after);
                    }
                    Change::SeekBar(_) => own.seek_bar = Some(mine.seek_bar).filter(|on| *on != device.seek_bar),
                    Change::Marks(_) => own.marks = Some(mine.marks).filter(|on| *on != device.marks),
                    Change::Strip(_) => own.strip = Some(mine.strip).filter(|on| *on != device.strip),
                }
                if !own.is_empty() {
                    self.titles.push((item.to_owned(), own));
                    let extra = self.titles.len().saturating_sub(TITLES);
                    self.titles.drain(..extra);
                }
            }
        }
    }

    fn put(picture: &mut Picture, change: Change) {
        match change {
            Change::Fit(fit) => picture.fit = fit,
            Change::Zoom(zoom) => picture.zoom = zoom,
            Change::Aspect(aspect) => picture.aspect = aspect,
            Change::Size(size) => picture.look.size = size,
            Change::Style(style) => picture.look.style = style,
            Change::Color(color) => picture.look.color = color,
            Change::Quality(quality) => picture.quality = quality,
            Change::ThreeD(mode) => picture.three_d = mode,
            Change::Delay(delay) => picture.delay = delay.clamp(-MOST_DELAY, MOST_DELAY),
            Change::HideAfter(seconds) => picture.hide_after = seconds,
            Change::SeekBar(on) => picture.seek_bar = on,
            Change::Marks(on) => picture.marks = on,
            Change::Strip(on) => picture.strip = on,
        }
    }

    /// Lets go of what a title has of its own.
    pub fn forget(&mut self, item: &str) {
        self.titles.retain(|(title, _)| title != item);
    }

    /// Whatever the file said, held to what the controls can do.
    fn sane(mut self) -> Self {
        self.device.zoom = held(self.device.zoom);
        if !HIDES.contains(&self.device.hide_after) {
            self.device.hide_after = 4;
        }
        for (_, own) in &mut self.titles {
            own.zoom = own.zoom.map(held);
            own.hide_after = own.hide_after.filter(|seconds| HIDES.contains(seconds));
        }
        self.filters.from = self.filters.from.clamp(1, 3);
        self.pad.size = PAD_SIZES.iter().copied().min_by_key(|size| size.abs_diff(self.pad.size)).unwrap_or(100);
        self.pad.clear = self.pad.clear.min(2);
        self.pad.at = self.pad.at.filter(|(x, y)| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y));
        self.titles.truncate(TITLES);
        self.discs.sane();
        self
    }
}

/// The zoom step nearest to what the file said.
fn held(zoom: u16) -> u16 {
    ZOOMS.iter().copied().min_by_key(|step| step.abs_diff(zoom)).unwrap_or(100)
}

/// What was kept, or the usual for what wasn't or can't be read.
pub fn load(folder: &Path) -> Kept {
    let Ok(bytes) = std::fs::read(folder.join(FILE)) else { return Kept::default() };
    match serde_json::from_slice::<Kept>(&bytes) {
        Ok(kept) => kept.sane(),
        Err(error) => {
            log::warn!("The kept picture choices can't be read: {error}");
            Kept::default()
        }
    }
}

pub fn save(folder: &Path, kept: &Kept) {
    if let Err(error) = write(folder, kept) {
        log::warn!("The picture choices weren't kept: {error}");
    }
}

fn write(folder: &Path, kept: &Kept) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let part = folder.join(format!("{FILE}.part"));
    let mut file = std::fs::File::create(&part)?;
    file.write_all(&serde_json::to_vec(kept)?)?;
    file.sync_all()?;
    std::fs::rename(part, folder.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_has_the_devices_choices_and_what_it_changed_over_them() {
        let mut kept = Kept::default();
        kept.change(Scope::Everything, "1", Change::Fit(Fit::Fill));
        kept.change(Scope::ThisTitle, "7", Change::Zoom(150));
        kept.change(Scope::ThisTitle, "7", Change::Size(SubtitleSize::Large));
        let seven = kept.of("7");
        assert_eq!((seven.fit, seven.zoom, seven.look.size), (Fit::Fill, 150, SubtitleSize::Large));
        let other = kept.of("8");
        assert_eq!((other.fit, other.zoom, other.look.size), (Fit::Fill, 100, SubtitleSize::Normal));
        assert!(kept.has_own("7") && !kept.has_own("8"));
        // Putting a title's choice back to what the device has leaves it with none of its own.
        kept.change(Scope::ThisTitle, "7", Change::Zoom(100));
        kept.change(Scope::ThisTitle, "7", Change::Size(SubtitleSize::Normal));
        assert!(!kept.has_own("7"));
        assert!(kept.titles.is_empty());
        kept.change(Scope::ThisTitle, "9", Change::Quality(Quality::P480));
        kept.forget("9");
        assert_eq!(kept.of("9").quality, Quality::Auto);
    }

    #[test]
    fn only_so_many_titles_keep_choices_and_the_file_is_held_to_range() {
        let mut kept = Kept::default();
        for at in 0..(TITLES + 20) {
            kept.change(Scope::ThisTitle, &at.to_string(), Change::Zoom(125));
        }
        assert_eq!(kept.titles.len(), TITLES);
        assert!(!kept.has_own("0") && kept.has_own(&(TITLES + 19).to_string()));

        let folder = std::env::temp_dir().join(format!("witty-viewing-test-{}", std::process::id()));
        assert_eq!(load(&folder), Kept::default());
        kept.device.look.color = SubtitleColor::Yellow;
        save(&folder, &kept);
        assert_eq!(load(&folder), kept);
        std::fs::write(folder.join(FILE), br#"{"device": {"zoom": 133}, "filters": {"from": 9}}"#).unwrap();
        let loaded = load(&folder);
        assert_eq!((loaded.device.zoom, loaded.filters.from), (125, 3));
        std::fs::write(folder.join(FILE), b"not json").unwrap();
        assert_eq!(load(&folder), Kept::default());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
