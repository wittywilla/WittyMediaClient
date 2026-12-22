//! The pages of the settings sheet's "More" tab, as lines. A page is a list: each line says what it is, what it is set to,
//! and what pressing it does. The sheet draws the lines and sends back the number of the one that was pressed; this
//! module turns the number into what to do, so that what is drawn and what happens can't differ.

use super::info::{self, Facts};
use super::quality::Quality;
use super::segments::{Kind, Skip};
use super::shortcuts;
use super::viewing::{Change, Kept, Scope, ZOOMS};
use super::{Session, filters};
use crate::engine::{Aspect, Features, Fit, Snapshot, Stats, SubtitleColor, SubtitleSize, SubtitleStyle, ThreeD};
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
}

/// What pressing a line does.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Open(Page),
    Change(Change),
    Scope(Scope),
    Skip(Kind, Skip),
    Filters(bool),
    FilterFrom(u8),
    FilterForce(filters::Force),
    FilterCategory(String),
    AutoDrop(bool),
    CornerOnBack(bool),
    Seek(f64),
    ForgetTitle,
    /// A key of the player, done from its line in the list of keys.
    Do(shortcuts::Command),
    /// The other devices, to play this on one of them.
    Elsewhere,
    /// Watching together with others.
    Party,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub label: String,
    pub detail: Option<String>,
    pub kind: Body,
    pub pick: Option<Pick>,
}

impl Line {
    fn radio(label: impl Into<String>, on: bool, pick: Pick) -> Self {
        Self { label: label.into(), detail: None, kind: Body::Radio(on), pick: Some(pick) }
    }

    fn switch(label: impl Into<String>, on: bool, pick: Pick) -> Self {
        Self { label: label.into(), detail: None, kind: Body::Switch(on), pick: Some(pick) }
    }

    fn text(label: impl Into<String>, detail: Option<String>) -> Self {
        Self { label: label.into(), detail, kind: Body::Text, pick: None }
    }

    fn link(label: impl Into<String>, detail: Option<String>, page: Page) -> Self {
        Self { label: label.into(), detail, kind: Body::Link, pick: Some(Pick::Open(page)) }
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

const fn size_words(size: SubtitleSize) -> &'static str {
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

const SIZES: [SubtitleSize; 4] = [SubtitleSize::Small, SubtitleSize::Normal, SubtitleSize::Large, SubtitleSize::Huge];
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
    Line {
        label: "Choices below are for".into(),
        detail: Some(words.into()),
        kind: Body::Link,
        pick: Some(Pick::Scope(next)),
    }
}

/// The note under a page for what the engine can't do yet.
fn kept_note(on: bool) -> Option<Line> {
    (!on).then(|| Line::text("This player can't do this yet. Your choice is kept, and applies when it can.", None))
}

pub fn lines(page: Page, ctx: &Ctx<'_>) -> Vec<Line> {
    let mine = ctx.kept.of(ctx.item);
    let mut out = Vec::new();
    if page != Page::Menu {
        out.push(Line::back());
    }
    match page {
        Page::Menu => menu(ctx, &mut out),
        Page::Quality => {
            out.push(scope_line(ctx));
            out.extend(Quality::ALL.iter().map(|quality| {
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
            out.push(heading("Colour"));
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
                out.push(
                    Line::radio(scene.words(at), here == Some(at), Pick::Seek(scene.start)).with(clock(scene.start)),
                );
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
                out.push(Line {
                    label,
                    detail: Some(choice.words().into()),
                    kind: Body::Link,
                    pick: Some(Pick::Skip(kind, next)),
                });
            }
        }
        Page::Filters => {
            let choice = &ctx.kept.filters;
            out.push(Line::switch("Filter what the title marks", choice.on, Pick::Filters(!choice.on)));
            let marked = ctx.session.filterer.hits().len();
            out.push(Line::text(
                if marked == 0 {
                    "This title has nothing marked.".to_owned()
                } else {
                    format!("{marked} stretches are marked in this title.")
                },
                None,
            ));
            out.push(heading("Act on"));
            out.extend((1..=3).rev().map(|from| {
                Line::radio(filters::Choice::severity_words(from), choice.from == from, Pick::FilterFrom(from))
            }));
            out.push(heading("What to do"));
            out.extend(
                filters::Force::ALL
                    .iter()
                    .map(|force| Line::radio(force.words(), choice.force == *force, Pick::FilterForce(*force))),
            );
            let categories = ctx.session.filterer.categories();
            if !categories.is_empty() {
                out.push(heading("Kinds"));
                out.extend(categories.into_iter().map(|category| {
                    let on = !choice.except.contains(&category);
                    Line::switch(capital(&category), on, Pick::FilterCategory(category))
                }));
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
            };
            out.extend(info::lines(&facts).into_iter().map(|(label, value)| Line::text(label, Some(value))));
        }
        Page::Viewing => {
            out.push(scope_line(ctx));
            if ctx.kept.has_own(ctx.item) {
                out.push(Line {
                    label: "Put this title's choices back".into(),
                    detail: None,
                    kind: Body::Link,
                    pick: Some(Pick::ForgetTitle),
                });
            }
            out.push(Line::switch(
                "Lower the quality by itself when the picture keeps stopping",
                ctx.kept.auto_drop,
                Pick::AutoDrop(!ctx.kept.auto_drop),
            ));
            out.push(Line::switch(
                "Back keeps a film playing in the corner",
                ctx.kept.corner_on_back,
                Pick::CornerOnBack(!ctx.kept.corner_on_back),
            ));
        }
        Page::Shortcuts => {
            out.extend(shortcuts::LINES.iter().map(|line| Line {
                label: line.does.to_owned(),
                detail: Some(line.keys.to_owned()),
                kind: if line.command.is_some() { Body::Link } else { Body::Text },
                pick: line.command.map(Pick::Do),
            }));
        }
    }
    out
}

/// What the way to other devices is called, in the film's settings and a disc's.
pub const ELSEWHERE: &str = "Play on another device";
pub const PARTY: &str = "Watch party";

fn menu(ctx: &Ctx<'_>, out: &mut Vec<Line>) {
    let mine = ctx.kept.of(ctx.item);
    let session = ctx.session;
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
    out.push(Line::link(
        Page::Filters.label(),
        Some(if ctx.kept.filters.on { "On".to_owned() } else { "Off".to_owned() }),
        Page::Filters,
    ));
    if session.served.stereo3d.is_some() {
        out.push(Line::link(Page::ThreeD.label(), Some(mine.three_d.words().to_owned()), Page::ThreeD));
    }
    out.push(Line { label: ELSEWHERE.into(), detail: None, kind: Body::Link, pick: Some(Pick::Elsewhere) });
    out.push(Line { label: PARTY.into(), detail: None, kind: Body::Link, pick: Some(Pick::Party) });
    out.push(Line::link(Page::Info.label(), None, Page::Info));
    out.push(Line::link(Page::Viewing.label(), None, Page::Viewing));
    out.push(Line::link(Page::Shortcuts.label(), None, Page::Shortcuts));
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
