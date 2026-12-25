//! The pages of the settings sheet's "More" tab, as lines. A page is a list: each line says what it is, what it is set to,
//! and what pressing it does. The sheet draws the lines and sends back the number of the one that was pressed; this
//! module turns the number into what to do, so that what is drawn and what happens can't differ.

use super::Session;
use super::filters::{self, Act, Rule, Rules};
use super::info::{self, Facts};
use super::quality::Quality;
use super::segments::{Kind, Skip};
use super::shortcuts;
use super::sleep::{self, Sleep};
use super::viewing::{Change, HIDES, Kept, MOST_DELAY, PAD_SIZES, Scope, Streaming, ZOOMS};
use crate::engine::{
    Aspect, Features, Fit, Snapshot, State, Stats, SubtitleColor, SubtitleSize, SubtitleStyle, ThreeD,
};
use crate::screens::clock;

/// Which page of More.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Menu,
    Quality,
    Picture,
    Look,
    Scenes,
    Skip,
    Filters,
    ThreeD,
    Info,
    Viewing,
    Shortcuts,
    Sleep,
    /// Subtitles earlier or later.
    Timing,
    /// Words looked for in the subtitles.
    Find,
    Streaming,
    /// What the controls show, and for how long.
    Controls,
    /// Drawn by itself: `screens/equalizer.rs`.
    Equalizer,
}

impl Page {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Menu => "More",
            Self::Quality => "Quality",
            Self::Picture => "Picture",
            Self::Look => "Subtitle look",
            Self::Scenes => "Scenes",
            Self::Skip => "Skipping",
            Self::Filters => "Content filters",
            Self::ThreeD => "3D",
            Self::Info => "How this is playing",
            Self::Viewing => "Viewing settings",
            Self::Shortcuts => "Keys",
            Self::Sleep => "Sleep timer",
            Self::Timing => "Subtitle timing",
            Self::Find => "Find in the subtitles",
            Self::Streaming => "Streaming",
            Self::Controls => "Controls",
            Self::Equalizer => "Equalizer",
        }
    }
}

/// What a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    /// One of several, of which one is chosen.
    Radio(bool),
    /// On or off.
    Switch(bool),
    /// Opens another page, or goes back.
    Link,
    /// Words only.
    Text,
    /// A field to type in.
    Field,
}

/// What pressing a line does.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Open(Page),
    Change(Change),
    Scope(Scope),
    Skip(Kind, Skip),
    /// What the content filters do about a kind, by its place in [`filters::KINDS`].
    Filter(usize, filters::Rule),
    AutoDrop(bool),
    CornerOnBack(bool),
    Seek(f64),
    ForgetTitle,
    /// A key of the player, done from its line in the list of keys.
    Do(shortcuts::Command),
    Sleep(Sleep),
    Streaming(Streaming),
    Measure(bool),
    Background(bool),
    SmallOnLeave(bool),
    Turn(bool),
    PadSize(u16),
    PadClear(u8),
    PadHome,
    /// The other devices, to play this on one of them.
    Elsewhere,
    /// The system's own player takes over, which has its AirPlay button.
    AirPlay,
    /// Watching together with others.
    Party,
    /// One picture back, or on.
    Frame(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub label: String,
    pub detail: Option<String>,
    pub kind: Body,
    pub pick: Option<Pick>,
    /// The number of a picture that says more than the words.
    pub picture: Option<String>,
}

impl Line {
    fn radio(label: impl Into<String>, on: bool, pick: Pick) -> Self {
        Self { label: label.into(), detail: None, kind: Body::Radio(on), pick: Some(pick), picture: None }
    }

    fn switch(label: impl Into<String>, on: bool, pick: Pick) -> Self {
        Self { label: label.into(), detail: None, kind: Body::Switch(on), pick: Some(pick), picture: None }
    }

    /// What is playing, as words at the head of a page.
    pub fn title(title: &str, under: Option<&str>) -> Self {
        let title = if title.is_empty() { "Playing" } else { title };
        Self::text(title, under.filter(|under| !under.is_empty()).map(str::to_owned))
    }

    fn text(label: impl Into<String>, detail: Option<String>) -> Self {
        Self { label: label.into(), detail, kind: Body::Text, pick: None, picture: None }
    }

    fn link(label: impl Into<String>, detail: Option<String>, page: Page) -> Self {
        Self { label: label.into(), detail, kind: Body::Link, pick: Some(Pick::Open(page)), picture: None }
    }

    /// A line that does something, and is neither on nor off.
    fn does(label: impl Into<String>, detail: Option<String>, pick: Pick) -> Self {
        Self { label: label.into(), detail, kind: Body::Link, pick: Some(pick), picture: None }
    }

    /// The way back, at the head of a page.
    fn back() -> Self {
        Self::link("‹ More", None, Page::Menu)
    }

    fn with(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// What the pages are made from.
pub struct Ctx<'a> {
    pub kept: &'a Kept,
    pub item: &'a str,
    pub session: &'a Session,
    pub snapshot: &'a Snapshot,
    pub features: Features,
    /// The engine's numbers, read only for "How this is playing".
    pub stats: Option<&'a Stats>,
    pub sleep: Sleep,
    pub now: std::time::Instant,
}

pub const fn fit_words(fit: Fit) -> &'static str {
    match fit {
        Fit::Whole => "Fit: all of it, with bars where it doesn't reach",
        Fit::Fill => "Fill: the window full, the edges cut off",
        Fit::Stretch => "Stretch: the window full, the picture pulled to it",
    }
}

const fn fit_short(fit: Fit) -> &'static str {
    match fit {
        Fit::Whole => "Fit",
        Fit::Fill => "Fill",
        Fit::Stretch => "Stretch",
    }
}

pub(crate) const fn size_words(size: SubtitleSize) -> &'static str {
    match size {
        SubtitleSize::Small => "Small",
        SubtitleSize::Normal => "Normal",
        SubtitleSize::Large => "Large",
        SubtitleSize::Huge => "Huge",
    }
}

const fn style_words(style: SubtitleStyle) -> &'static str {
    match style {
        SubtitleStyle::Plain => "Plain",
        SubtitleStyle::Outline => "Outline",
        SubtitleStyle::Shadow => "Shadow",
        SubtitleStyle::Box => "On a dark box",
    }
}

const fn color_words(color: SubtitleColor) -> &'static str {
    match color {
        SubtitleColor::White => "White",
        SubtitleColor::Yellow => "Yellow",
        SubtitleColor::Cyan => "Cyan",
        SubtitleColor::Green => "Green",
    }
}

pub(crate) const SIZES: [SubtitleSize; 4] =
    [SubtitleSize::Small, SubtitleSize::Normal, SubtitleSize::Large, SubtitleSize::Huge];
const STYLES: [SubtitleStyle; 4] =
    [SubtitleStyle::Plain, SubtitleStyle::Outline, SubtitleStyle::Shadow, SubtitleStyle::Box];
const COLORS: [SubtitleColor; 4] =
    [SubtitleColor::White, SubtitleColor::Yellow, SubtitleColor::Cyan, SubtitleColor::Green];
const FITS: [Fit; 3] = [Fit::Whole, Fit::Fill, Fit::Stretch];

/// A line that only names the group of lines under it.
fn heading(words: &str) -> Line {
    Line::text(words, None)
}

fn scope_line(ctx: &Ctx<'_>) -> Line {
    let (words, next) = match ctx.session.scope {
        Scope::Everything => ("All titles on this device", Scope::ThisTitle),
        Scope::ThisTitle => ("This title only", Scope::Everything),
    };
    Line::does("Choices below are for", Some(words.into()), Pick::Scope(next))
}

/// The note under a page for what the engine can't do yet.
fn kept_note(on: bool) -> Option<Line> {
    (!on).then(|| Line::text("This player can't do this yet. Your choice is kept, and applies when it can.", None))
}

pub fn lines(page: Page, ctx: &Ctx<'_>) -> Vec<Line> {
    let mine = ctx.kept.of(ctx.item);
    let mut out = Vec::new();
    if page != Page::Menu {
        out.push(Line::back().with(page.label()));
    }
    match page {
        Page::Menu => menu(ctx, &mut out),
        Page::Quality => {
            out.push(scope_line(ctx));
            // The title's own sizes, and the chosen one whether it is among them or not.
            let ladder = &ctx.session.served.ladder;
            let listed = Quality::ALL.iter().filter(|one| one.offered(ladder) || **one == mine.quality);
            out.extend(listed.map(|quality| {
                Line::radio(quality.words(), mine.quality == *quality, Pick::Change(Change::Quality(*quality)))
            }));
            if ctx.session.guard.asking() != mine.quality {
                out.push(Line::text(
                    format!(
                        "Lowered to {} for now, because the picture kept stopping.",
                        ctx.session.guard.asking().words()
                    ),
                    None,
                ));
            }
        }
        Page::Picture => {
            out.push(scope_line(ctx));
            out.extend(kept_note(ctx.features.picture));
            out.push(heading("Fit"));
            out.extend(
                FITS.iter().map(|fit| Line::radio(fit_words(*fit), mine.fit == *fit, Pick::Change(Change::Fit(*fit)))),
            );
            out.push(heading("Zoom"));
            out.extend(ZOOMS.iter().map(|zoom| {
                let words = if *zoom == 100 { "No zoom".to_owned() } else { format!("{zoom}%") };
                Line::radio(words, mine.zoom == *zoom, Pick::Change(Change::Zoom(*zoom)))
            }));
            out.push(heading("Shape"));
            out.extend(Aspect::ALL.iter().map(|aspect| {
                let words = if *aspect == Aspect::Auto {
                    shape(ctx.session.served.aspect.as_deref())
                } else {
                    aspect.words().to_owned()
                };
                Line::radio(words, mine.aspect == *aspect, Pick::Change(Change::Aspect(*aspect)))
            }));
        }
        Page::Look => {
            out.push(scope_line(ctx));
            out.extend(kept_note(ctx.features.subtitle_look));
            out.push(heading("Size"));
            out.extend(SIZES.iter().map(|size| {
                Line::radio(size_words(*size), mine.look.size == *size, Pick::Change(Change::Size(*size)))
            }));
            out.push(heading("Style"));
            out.extend(STYLES.iter().map(|style| {
                Line::radio(style_words(*style), mine.look.style == *style, Pick::Change(Change::Style(*style)))
            }));
            out.push(heading("Color"));
            out.extend(COLORS.iter().map(|color| {
                Line::radio(color_words(*color), mine.look.color == *color, Pick::Change(Change::Color(*color)))
            }));
        }
        Page::Scenes => {
            let here = ctx.session.served.scene_at(ctx.snapshot.position);
            if ctx.session.served.scenes.is_empty() {
                out.push(Line::text("This title has no scenes marked.", None));
            }
            for (at, scene) in ctx.session.served.scenes.iter().enumerate() {
                let playing = here == Some(at);
                let when = if playing { "Playing now".to_owned() } else { clock(scene.start) };
                let line = Line::radio(scene.words(at), playing, Pick::Seek(scene.start)).with(when);
                let picture = scene.picture.clone().filter(|_| !ctx.session.filterer.hidden(scene.start));
                out.push(Line { picture, ..line });
            }
        }
        Page::Skip => {
            out.push(Line::text("What to do about the parts a title marks.", None));
            for kind in Kind::ALL {
                let choice = ctx.kept.skips.get(kind);
                let marked = ctx.session.skipper.segs().iter().any(|seg| seg.kind == kind);
                let next =
                    Skip::ALL[(Skip::ALL.iter().position(|skip| *skip == choice).unwrap_or(0) + 1) % Skip::ALL.len()];
                let mut label = capital(kind.name());
                if marked {
                    label.push_str(" · in this title");
                }
                out.push(Line::does(label, Some(choice.words().into()), Pick::Skip(kind, next)));
            }
        }
        Page::Filters if !ctx.session.chooses => {
            out.push(Line::text("Whoever looks after this profile chooses these.", None));
        }
        Page::Filters => {
            let marked = ctx.session.filterer.hits().len();
            out.push(Line::text(
                match marked {
                    0 => "This title has nothing marked.".to_owned(),
                    1 => "1 part is marked in this title.".to_owned(),
                    many => format!("{many} parts are marked in this title."),
                },
                None,
            ));
            let rules = ctx.session.filterer.rules();
            if *rules == Rules::Unread {
                out.push(Line::text(
                    "Your filters couldn't be read. Until they are, every marked part is skipped.",
                    None,
                ));
            } else {
                out.push(Line::text("These are your profile's, on every device.", None));
                for (kind, (_, words)) in filters::KINDS.iter().enumerate() {
                    let rule = rules.rule(kind);
                    let at = Act::ALL.iter().position(|act| *act == rule.act).unwrap_or(0);
                    let act = Act::ALL[(at + 1) % Act::ALL.len()];
                    let pick = Pick::Filter(kind, Rule { act, ..rule });
                    out.push(Line::does(*words, Some(rule.act.words().into()), pick));
                    if rule.act != Act::Off {
                        let pick = Pick::Filter(kind, Rule { from: rule.from % 3 + 1, ..rule });
                        let strength = Rule::strength_words(rule.from).into();
                        out.push(Line::does(format!("{words}: how strong"), Some(strength), pick));
                    }
                }
            }
        }
        Page::ThreeD => {
            out.push(scope_line(ctx));
            out.extend(kept_note(ctx.features.three_d));
            out.extend(
                ThreeD::ALL
                    .iter()
                    .map(|mode| Line::radio(mode.words(), mine.three_d == *mode, Pick::Change(Change::ThreeD(*mode)))),
            );
        }
        Page::Info => {
            let facts = Facts {
                served: &ctx.session.served,
                chosen: mine.quality,
                asking: ctx.session.guard.asking(),
                snapshot: ctx.snapshot,
                features: ctx.features,
                stats: ctx.stats,
                work: ctx.session.work.as_ref(),
            };
            out.extend(info::lines(&facts).into_iter().map(|(label, value)| Line::text(label, Some(value))));
        }
        Page::Viewing => {
            out.push(scope_line(ctx));
            if ctx.kept.has_own(ctx.item) {
                out.push(Line::does("Put this title's choices back", None, Pick::ForgetTitle));
            }
            out.push(Line::switch(
                "Lower the quality by itself when the picture keeps stopping",
                ctx.kept.auto_drop,
                Pick::AutoDrop(!ctx.kept.auto_drop),
            ));
            out.push(Line::switch(
                "Back keeps a movie playing in the corner",
                ctx.kept.corner_on_back,
                Pick::CornerOnBack(!ctx.kept.corner_on_back),
            ));
            let kept = ctx.kept;
            out.push(Line::switch(
                "A movie's sound goes on when the app is out of sight",
                kept.background,
                Pick::Background(!kept.background),
            ));
            out.push(Line::switch(
                "Picture in picture when the app is left",
                kept.small_on_leave,
                Pick::SmallOnLeave(!kept.small_on_leave),
            ));
            out.push(Line::switch("Turn a phone on its side for a movie", kept.turn, Pick::Turn(!kept.turn)));
        }
        Page::Sleep => {
            // What is set comes first, and the way to turn it off beside it.
            let words = match ctx.sleep.at() {
                Some(_) => format!("Playing stops {}.", ctx.sleep.words(ctx.now).to_lowercase()),
                None => "Playing stops by itself after a while.".to_owned(),
            };
            out.push(Line::text(words, None));
            let off = if ctx.sleep == Sleep::Off { "Off" } else { "Turn off" };
            out.push(Line::radio(off, ctx.sleep == Sleep::Off, Pick::Sleep(Sleep::Off)));
            out.push(Line::radio("At the end of this title", ctx.sleep == Sleep::End, Pick::Sleep(Sleep::End)));
            out.extend(sleep::MINUTES.iter().map(|minutes| {
                Line::does(format!("In {minutes} minutes"), None, Pick::Sleep(Sleep::after(*minutes, ctx.now)))
            }));
        }
        Page::Timing => {
            out.push(scope_line(ctx));
            out.push(Line::text("Now", Some(delay_words(mine.delay))));
            for (words, by) in [
                ("0.1 s later", 100),
                ("0.1 s earlier", -100),
                ("1 s later", 1000),
                ("1 s earlier", -1000),
                ("10 s later", 10_000),
                ("10 s earlier", -10_000),
            ] {
                let to = (mine.delay + by).clamp(-MOST_DELAY, MOST_DELAY);
                out.push(Line::does(words, None, Pick::Change(Change::Delay(to))));
            }
            out.push(Line::does("As the movie has them", None, Pick::Change(Change::Delay(0))));
            if ctx.session.beside.is_none() {
                out.push(Line::text("Subtitles inside a movie can be shown later, but not earlier.", None));
            }
        }
        Page::Find => {
            out.push(Line {
                label: "Words to look for".into(),
                detail: Some(ctx.session.find.clone()),
                kind: Body::Field,
                pick: None,
                picture: None,
            });
            let delay = i64::from(mine.delay);
            match ctx.session.beside.as_ref().and_then(|beside| beside.lines.as_ref()) {
                None => out.push(Line::text(
                    "Choose subtitles that come beside the movie first. Those inside it can't be looked through.",
                    None,
                )),
                Some(_) if ctx.session.find.trim().is_empty() => {}
                Some(lines) => {
                    let mut said = lines.find(&ctx.session.find, delay, MOST_FOUND);
                    // What the filters mute or skip isn't to be read here either.
                    said.retain(|(at, _)| !ctx.session.filterer.silences(*at));
                    if said.is_empty() {
                        out.push(Line::text("Nobody says that.", None));
                    }
                    out.extend(said.into_iter().map(|(at, words)| Line::does(words, Some(clock(at)), Pick::Seek(at))));
                }
            }
        }
        Page::Streaming => {
            out.extend(
                Streaming::ALL
                    .iter()
                    .map(|way| Line::radio(way.words(), ctx.kept.streaming == *way, Pick::Streaming(*way))),
            );
            out.push(Line::switch(
                "Time the connection before a title starts",
                ctx.kept.measure,
                Pick::Measure(!ctx.kept.measure),
            ));
        }
        // Only the way back: the rest is its own panel.
        Page::Equalizer => {}
        Page::Controls => {
            let kept = ctx.kept;
            out.push(scope_line(ctx));
            out.push(heading("Hide the controls after"));
            out.extend(HIDES.iter().map(|seconds| {
                let words = if *seconds == 0 { "Never".to_owned() } else { format!("{seconds} seconds") };
                Line::radio(words, mine.hide_after == *seconds, Pick::Change(Change::HideAfter(*seconds)))
            }));
            out.push(Line::switch("Show the seek bar", mine.seek_bar, Pick::Change(Change::SeekBar(!mine.seek_bar))));
            out.push(Line::switch("Mark the scenes on it", mine.marks, Pick::Change(Change::Marks(!mine.marks))));
            out.push(heading("Style of the on-screen remote"));
            for (words, strip) in [("Floating", false), ("A strip above the seek bar", true)] {
                out.push(Line::radio(words, mine.strip == strip, Pick::Change(Change::Strip(strip))));
            }
            out.push(heading("Size of the on-screen remote"));
            out.extend(
                PAD_SIZES
                    .iter()
                    .map(|size| Line::radio(format!("{size}%"), kept.pad.size == *size, Pick::PadSize(*size))),
            );
            out.push(heading("The remote over the picture"));
            out.extend(
                ["Solid", "See-through", "Very see-through"]
                    .iter()
                    .zip(0_u8..)
                    .map(|(words, clear)| Line::radio(*words, kept.pad.clear == clear, Pick::PadClear(clear))),
            );
            out.push(Line::does("When the app is left", None, Pick::Do(shortcuts::Command::Leaving)));
            if kept.pad.at.is_some() {
                out.push(Line::does("Put the remote back in its place", None, Pick::PadHome));
            }
        }
        Page::Shortcuts => {
            out.extend(shortcuts::LINES.iter().map(|line| Line {
                label: line.does.to_owned(),
                detail: Some(line.keys.to_owned()),
                kind: if line.command.is_some() { Body::Link } else { Body::Text },
                pick: line.command.map(Pick::Do),
                picture: None,
            }));
        }
    }
    out
}

/// How many lines of the subtitles are listed at once.
const MOST_FOUND: usize = 50;

pub fn delay_words(delay: i32) -> String {
    let seconds = f64::from(delay.abs()) / 1000.0;
    match delay {
        0 => "As the movie has them".to_owned(),
        1.. => format!("{seconds:.1} s later"),
        _ => format!("{seconds:.1} s earlier"),
    }
}

/// What the way to other devices is called, in the film's settings and a disc's.
pub const ELSEWHERE: &str = "Play on another device";
pub const PARTY: &str = "Watch party";

fn menu(ctx: &Ctx<'_>, out: &mut Vec<Line>) {
    let mine = ctx.kept.of(ctx.item);
    let session = ctx.session;
    // A picture at a time, while it stands still.
    if ctx.snapshot.state == State::Paused {
        out.push(Line::does("Previous frame", None, Pick::Frame(false)));
        out.push(Line::does("Next frame", None, Pick::Frame(true)));
    }
    out.push(Line::link(Page::Quality.label(), Some(mine.quality.words().to_owned()), Page::Quality));
    out.push(Line::link(
        Page::Picture.label(),
        Some(format!("{} · {}%", fit_short(mine.fit), mine.zoom)),
        Page::Picture,
    ));
    out.push(Line::link(
        Page::Look.label(),
        Some(format!("{} · {}", size_words(mine.look.size), color_words(mine.look.color))),
        Page::Look,
    ));
    out.push(Line::link(Page::Timing.label(), Some(delay_words(mine.delay)), Page::Timing));
    out.push(Line::link(Page::Find.label(), None, Page::Find));
    if !session.served.scenes.is_empty() {
        out.push(Line::link(
            Page::Scenes.label(),
            Some(format!("{} marked", session.served.scenes.len())),
            Page::Scenes,
        ));
    }
    let marked = session.skipper.segs().len();
    out.push(Line::link(
        Page::Skip.label(),
        Some(if marked == 0 { "Nothing marked".to_owned() } else { format!("{marked} marked") }),
        Page::Skip,
    ));
    // A child's or a guest's are chosen by whoever looks after the profile.
    if session.chooses {
        let on = session.filterer.rules().any();
        out.push(Line::link(Page::Filters.label(), Some(if on { "On" } else { "Off" }.to_owned()), Page::Filters));
    }
    if session.served.stereo3d.is_some() {
        out.push(Line::link(Page::ThreeD.label(), Some(mine.three_d.words().to_owned()), Page::ThreeD));
    }
    out.push(Line::link(Page::Sleep.label(), Some(ctx.sleep.words(ctx.now)), Page::Sleep));
    let sound = &ctx.kept.equalizer;
    let chosen = if sound.on { sound.preset_name() } else { "Off" };
    out.push(Line::link(Page::Equalizer.label(), Some(chosen.to_owned()), Page::Equalizer));
    out.push(Line::does("Sound off or on", None, Pick::Do(shortcuts::Command::Mute)));
    out.push(Line::does("Full screen", None, Pick::Do(shortcuts::Command::Fullscreen)));
    if session.turns {
        out.push(Line::does("Turn the picture on its side, or back", None, Pick::Do(shortcuts::Command::Turn)));
    }
    if session.pip {
        out.push(Line::does("Picture in picture", None, Pick::Do(shortcuts::Command::Small)));
    } else if !session.turns {
        out.push(Line::does("Small window over the others", None, Pick::Do(shortcuts::Command::Small)));
    }
    out.push(Line::does("Remote on the screen", None, Pick::Do(shortcuts::Command::Remote)));
    if session.airplay {
        out.push(Line::does("AirPlay", None, Pick::AirPlay));
    }
    out.push(Line::does(ELSEWHERE, None, Pick::Elsewhere));
    out.push(Line::does(PARTY, None, Pick::Party));
    out.push(Line::link(Page::Streaming.label(), Some(ctx.kept.streaming.words().to_owned()), Page::Streaming));
    out.push(Line::link(Page::Controls.label(), None, Page::Controls));
    out.push(Line::link(Page::Info.label(), None, Page::Info));
    out.push(Line::link(Page::Viewing.label(), None, Page::Viewing));
    if crate::keys_page::offered() {
        out.push(Line::link(Page::Shortcuts.label(), None, Page::Shortcuts));
    }
}

/// The line for letting the file choose the shape, with what the file says.
fn shape(said: Option<&str>) -> String {
    said.map_or_else(|| Aspect::Auto.words().to_owned(), |said| format!("As the file says ({said})"))
}

/// The first letter a capital.
fn capital(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}
