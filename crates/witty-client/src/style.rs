//! What the app looks like, beyond choosing a look and a theme: colours of one's own over the theme, making a theme and
//! bringing one from a file, where the parts of the frame are, the order of the main menu, what an administrator
//! requires of whom, and the server's logo. Pages of the settings, like those about people: what they hold and do is
//! here, without a window, and colours are checked by the same rules the server and the web page use.

mod pages;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use witty_client_api::types::{Account, FormFactor, LookPolicy, LookRule, LookRules, PersonalFor, ThemeSummary};
use witty_screens::themes::{self, Made, Palette, Scheme, Seeds};
use witty_screens::{Personal, PersonalInfo, Placement, Region, RegionPlacements};

use crate::looks::{self, Appearance};

/// The most the server's logo may be.
pub const LARGEST_LOGO: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Colours,
    Maker,
    /// The themes somebody brought or made.
    Themes,
    Regions,
    Menu,
    Policy,
    Logo,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Self::Colours => "Your colors",
            Self::Maker => "Make a theme",
            Self::Themes => "Themes you added",
            Self::Regions => "Edit layout",
            Self::Menu => "Main menu",
            Self::Policy => "What people may choose",
            Self::Logo => "Server logo",
        }
    }

    pub fn admins(self) -> bool {
        matches!(self, Self::Policy | Self::Logo)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Line {
    /// The colour, as `#rrggbb`.
    Hex,
    ThemeName,
    /// A layout somebody shared, as text.
    Layout,
}

impl Line {
    pub fn most(self) -> usize {
        match self {
            Self::Hex => 9,
            Self::ThemeName => themes::MADE_NAME,
            Self::Layout => 4000,
        }
    }

    pub fn takes(self, letter: char) -> bool {
        match self {
            Self::Hex => letter.is_ascii_hexdigit() || letter == '#',
            _ => !letter.is_control(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Open(Page),
    Whose(PersonalFor),
    /// Which colour is being set, by its token.
    Pick(String),
    Colour(String),
    UseHex,
    /// The system's own picker.
    AskSystem,
    /// Back to the theme's own colour.
    Clear,
    Save,
    /// Puts back what the look, the theme or an administrator has.
    Reset,
    Undo,
    Redo,
    // The maker.
    Light(bool),
    Radius(i32),
    Make,
    // Themes from files.
    Bring,
    Delete(String),
    // The frame.
    Position(String, String),
    Style(String, String),
    Show(String, bool),
    /// A part is taken up on the drawing of the window, to be put somewhere else.
    PickUp(String),
    /// The part taken up is put here.
    Drop(String),
    PutBack,
    CopyLayout,
    PasteLayout,
    // The menu.
    Earlier(String),
    Later(String),
    Hide(String, bool),
    Grouped(bool),
    Overflow(String),
    // The policy.
    MayLook(String, bool),
    OwnThemes(bool),
    Of(Of),
    RequireLook(Option<String>),
    RequireTheme(Option<String>),
    // The logo.
    ChooseLogo,
    NoLogo,
}

/// Whom an administrator requires a look or a theme of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Of {
    Everyone,
    Kids,
    Profile(String),
}

#[derive(Clone, Debug)]
pub enum Ask {
    Colours(PersonalFor),
    SetColours(PersonalFor, Palette),
    ResetColours(PersonalFor),
    Make(PersonalFor, Box<Made>),
    /// A theme's file, already read.
    Bring(PersonalFor, String, bytes::Bytes),
    Delete(String),
    Regions(FormFactor),
    SaveRegions(Where, RegionPlacements),
    ResetRegions(Where),
    Menu(PersonalFor),
    SaveMenu(PersonalFor, Box<Personal>),
    ResetMenu(PersonalFor),
    Policy,
    SavePolicy(Box<LookPolicy>),
    Logo(&'static str, bytes::Bytes),
    NoLogo,
}

impl Ask {
    /// Whether what is on the screens is different once it's done.
    pub fn changes(&self) -> bool {
        !matches!(self, Self::Colours(_) | Self::Regions(_) | Self::Menu(_) | Self::Policy | Self::Make(..) | Self::Bring(..))
    }
}

/// Which arrangement of the frame: one's own on a kind of device, or everyone's in a look.
#[derive(Clone, Debug, PartialEq)]
pub struct Where {
    pub whose: PersonalFor,
    pub form: FormFactor,
    pub look: String,
}

/// Where the frame's parts are, as `GET /placements` says.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Regions {
    pub look: String,
    #[serde(default)]
    pub regions: Vec<Region>,
    #[serde(default)]
    pub placements: RegionPlacements,
    #[serde(default)]
    pub own: RegionPlacements,
    #[serde(default)]
    pub editable: bool,
}

#[derive(Debug)]
pub enum Told {
    Colours(Palette, Box<Appearance>),
    /// The colours are kept; what is hard to read with them.
    ColoursSet(Vec<String>),
    Theme(Box<ThemeSummary>),
    Regions(Box<Regions>),
    Menu(Box<Personal>),
    Policy(Box<LookPolicy>, Box<Appearance>, Vec<Account>),
    Done,
}

#[derive(Debug)]
pub enum Turn {
    None,
    Ask(Ask),
    Go(Page),
    Back(String),
    Say(String, bool),
    Copy(String),
    /// Asks the system for a file, whose bytes come back through [`Room::chosen`].
    Choose(File),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum File {
    Theme(PersonalFor),
    Logo,
    /// No file, but a colour from the system's picker, for this page. It starts at this one, and comes as `#rrggbb`.
    Colour(Page, [u8; 3]),
    /// The same, for the server's name on its own page.
    NameColour([u8; 3]),
}

/// A file somebody chose: its name, its type when it's a picture, and its bytes.
pub type Chosen = (String, &'static str, Vec<u8>);

/// What the pages need of the app.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub form: FormFactor,
    pub look: &'a str,
    /// The menu's entries and what may be changed about them.
    pub menu: Option<&'a PersonalInfo>,
}

/// Something edited, with what it was before each change.
#[derive(Clone, Debug)]
struct Edited<T> {
    base: T,
    now: T,
    before: Vec<T>,
    after: Vec<T>,
}

impl<T: Clone + PartialEq> Edited<T> {
    fn new(base: T) -> Self {
        Self { now: base.clone(), base, before: Vec::new(), after: Vec::new() }
    }

    fn change(&mut self, change: impl FnOnce(&mut T)) {
        let old = self.now.clone();
        change(&mut self.now);
        if self.now != old {
            self.before.push(old);
            self.after.clear();
        }
    }

    fn step(&mut self, undo: bool) {
        let (from, to) = if undo { (&mut self.before, &mut self.after) } else { (&mut self.after, &mut self.before) };
        if let Some(there) = from.pop() {
            to.push(std::mem::replace(&mut self.now, there));
        }
    }

    fn changed(&self) -> bool {
        self.now != self.base
    }
}

/// A theme while it is made.
#[derive(Clone, Debug, PartialEq)]
struct Making {
    scheme: Scheme,
    seeds: Seeds,
    radius: i32,
}

pub struct Room {
    admin: bool,
    whose: PersonalFor,
    look: String,
    form: FormFactor,
    /// The colour that is being set.
    pick: String,
    colours: Option<Edited<Palette>>,
    there: Option<Box<Appearance>>,
    /// What the server said is hard to read with the colours it kept.
    warned: Vec<String>,
    making: Making,
    regions: Option<Box<Regions>>,
    placed: Option<Edited<RegionPlacements>>,
    /// The part taken up on the drawing of the window.
    held: Option<String>,
    menu: Option<Edited<Personal>>,
    entries: Option<PersonalInfo>,
    policy: Option<Edited<LookPolicy>>,
    people: Vec<Account>,
    of: Of,
    texts: BTreeMap<Line, String>,
}

/// The seeds a theme starts from: the first built-in theme of that kind.
fn seeds(scheme: Scheme) -> Seeds {
    let mut all = themes::built_in_ids().filter_map(themes::built_in);
    all.find(|theme| theme.file.scheme == scheme).map(|theme| theme.file.seeds.clone()).unwrap_or_default()
}

/// A seed by its token, to change.
fn seed<'a>(seeds: &'a mut Seeds, token: &str) -> Option<&'a mut String> {
    Some(match token {
        "bg" => &mut seeds.bg,
        "bg2" => &mut seeds.bg2,
        "bg3" => &mut seeds.bg3,
        "bg4" => &mut seeds.bg4,
        "fg" => &mut seeds.fg,
        "fg2" => &mut seeds.fg2,
        "fg3" => &mut seeds.fg3,
        "accent" => &mut seeds.accent,
        "danger" => &mut seeds.danger,
        "ok" => &mut seeds.ok,
        "warn" => &mut seeds.warn,
        _ => return None,
    })
}

/// The colours of a theme by token, as the list of themes has them.
fn palette(theme: &ThemeSummary) -> Palette {
    let colours = theme.design.get("colors").and_then(Value::as_object).into_iter().flatten();
    colours.filter_map(|(token, colour)| Some((token.clone(), colour.as_str()?.to_owned()))).collect()
}

/// The four colours that stand for a theme in a list: the page, a card, the words and the accent.
pub fn preview(theme: &ThemeSummary) -> Vec<String> {
    let colours = palette(theme);
    ["bg", "bg3", "fg", "accent"].iter().filter_map(|token| colours.get(*token).cloned()).collect()
}

fn hard(issues: &[themes::ContrastIssue]) -> Vec<String> {
    issues.iter().map(|issue| hard_words(&issue.text, &issue.surface, issue.ratio, issue.need)).collect()
}

/// What can't be read well, in words.
pub fn hard_words(text: &str, surface: &str, ratio: f64, need: f64) -> String {
    let (text, surface) = (pages::label(text), pages::label(surface));
    format!("“{text}” is hard to read on “{surface}”: {ratio:.1} to 1, and it needs {need:.1}.")
}

fn say(words: &str) -> Turn {
    Turn::Say(words.to_owned(), true)
}

impl Room {
    pub fn new(admin: bool) -> Self {
        Self {
            admin,
            whose: PersonalFor::Me,
            look: String::new(),
            form: FormFactor::Desktop,
            pick: "accent".into(),
            colours: None,
            there: None,
            warned: Vec::new(),
            making: Making { scheme: Scheme::Dark, seeds: seeds(Scheme::Dark), radius: 8 },
            regions: None,
            placed: None,
            held: None,
            menu: None,
            entries: None,
            policy: None,
            people: Vec::new(),
            of: Of::Everyone,
            texts: BTreeMap::new(),
        }
    }

    pub fn text(&self, line: Line) -> String {
        self.texts.get(&line).cloned().unwrap_or_default()
    }

    pub fn store(&mut self, line: Line, text: String) {
        self.texts.insert(line, text);
    }

    /// What the app knows when a page is opened.
    pub fn around(&mut self, around: Around<'_>) {
        (self.form, self.look) = (around.form, around.look.to_owned());
        self.entries = around.menu.cloned();
    }

    pub fn enter(&mut self, page: Page) -> Option<Ask> {
        self.texts.clear();
        self.whose = PersonalFor::Me;
        self.read(page)
    }

    /// What a page needs from the server, for whom it is about now.
    fn read(&mut self, page: Page) -> Option<Ask> {
        match page {
            // The list of themes comes with the colours.
            Page::Colours | Page::Themes => {
                (self.colours, self.there, self.warned) = (None, None, Vec::new());
                Some(Ask::Colours(self.whose))
            }
            Page::Maker => {
                self.pick = "accent".into();
                None
            }
            Page::Regions => {
                (self.regions, self.placed, self.held) = (None, None, None);
                Some(Ask::Regions(self.form))
            }
            Page::Menu => {
                self.menu = None;
                Some(Ask::Menu(self.whose))
            }
            Page::Policy => {
                (self.policy, self.of) = (None, Of::Everyone);
                Some(Ask::Policy)
            }
            Page::Logo => None,
        }
    }

    /// The colours of the theme in force here.
    fn worn(&self) -> Palette {
        let theme = self.there.as_ref().and_then(|there| {
            let id = looks::theme(&there.list, &self.look, self.form)?;
            let id = looks::drawn(&id, false);
            there.themes.iter().find(|theme| theme.id == id)
        });
        theme.map(palette).unwrap_or_default()
    }

    /// What can't be read with the colours that are set, by the rules the server checks with.
    fn unreadable(&self) -> Vec<String> {
        let Some(colours) = &self.colours else { return Vec::new() };
        let mut all = self.worn();
        // A colour that others are worked out from takes those along.
        let over = themes::derive(&all, &colours.now);
        all.extend(over.clone());
        hard(&themes::check_contrast(&all, Some(&over)))
    }

    fn made(&self) -> Made {
        Made {
            name: self.text(Line::ThemeName),
            scheme: self.making.scheme,
            seeds: self.making.seeds.clone(),
            overrides: BTreeMap::new(),
            radius: f64::from(self.making.radius),
        }
    }

    /// The colour a token has now on this page.
    fn colour(&self, page: Page, token: &str) -> Option<String> {
        if page == Page::Maker {
            let mut seeds = self.making.seeds.clone();
            return seed(&mut seeds, token).map(|colour| colour.clone());
        }
        let own = self.colours.as_ref().and_then(|colours| colours.now.get(token).cloned());
        own.or_else(|| self.worn().get(token).cloned())
    }

    fn set_colour(&mut self, page: Page, colour: &str) -> Turn {
        let Some(colour) = themes::normalise_colour(colour) else {
            return say("A color is # and six letters or numbers, such as #3a7bd5.");
        };
        let token = self.pick.clone();
        if page == Page::Maker {
            if let Some(there) = seed(&mut self.making.seeds, &token) {
                *there = colour;
            }
        } else if let Some(colours) = &mut self.colours {
            self.warned.clear();
            colours.change(|now| drop(now.insert(token, colour)));
        }
        Turn::None
    }

    fn place(&mut self, region: String, change: impl FnOnce(&mut Placement)) -> Turn {
        if let Some(placed) = &mut self.placed {
            placed.change(|now| change(now.entry(region).or_default()));
        }
        Turn::None
    }

    fn arrange(&mut self, change: impl FnOnce(&mut Personal)) -> Turn {
        if let Some(menu) = &mut self.menu {
            menu.change(change);
        }
        Turn::None
    }

    /// The menu's entries in the order they have now: id, name, and whether it stays where it is.
    fn ordered(&self) -> Vec<(String, String, bool)> {
        let (Some(entries), Some(menu)) = (&self.entries, &self.menu) else { return Vec::new() };
        let order = &menu.now.order;
        let mut rows: Vec<_> =
            entries.sections.iter().map(|entry| (entry.id.clone(), entry.title.clone(), entry.locked)).collect();
        // One the order doesn't name stays after those it does.
        rows.sort_by_key(|(id, ..)| order.iter().position(|one| one == id).unwrap_or(usize::MAX));
        rows
    }

    fn move_entry(&mut self, id: &str, by: isize) -> Turn {
        let mut order: Vec<String> = self.ordered().into_iter().map(|(id, ..)| id).collect();
        let Some(at) = order.iter().position(|one| one == id) else { return Turn::None };
        let to = at.saturating_add_signed(by).min(order.len() - 1);
        order.swap(at, to);
        self.arrange(|now| now.order = order)
    }

    /// Changes what is required of whom: `{experience, theme}` under `everyone`, `kids` or a profile's id.
    fn require(&mut self, what: &str, value: Option<String>) -> Turn {
        let path: Vec<&str> = match &self.of {
            Of::Everyone => vec!["everyone"],
            Of::Kids => vec!["kids"],
            Of::Profile(id) => vec!["profiles", id],
        };
        let Some(policy) = &mut self.policy else { return Turn::None };
        policy.change(|now| {
            let rules = now.required.get_or_insert_with(LookRules::default);
            match path[..] {
                ["profiles", id] => {
                    let profiles = rules.profiles.get_or_insert_with(Map::new);
                    let place = profiles.entry(id).or_insert_with(|| Value::Object(Map::new()));
                    // Something the server wrote that this app can't read is left alone.
                    let Value::Object(place) = place else { return };
                    match value {
                        Some(value) => drop(place.insert(what.to_owned(), Value::String(value))),
                        None => drop(place.remove(what)),
                    }
                    if place.is_empty() {
                        profiles.remove(id);
                    }
                    rules.profiles.take_if(|profiles| profiles.is_empty());
                }
                _ => {
                    let place = if path == ["kids"] { &mut rules.kids } else { &mut rules.everyone };
                    let rule = place.get_or_insert_with(LookRule::default);
                    match what {
                        "experience" => rule.experience = value,
                        _ => rule.theme = value,
                    }
                    place.take_if(|rule| rule.experience.is_none() && rule.theme.is_none());
                }
            }
        });
        Turn::None
    }

    fn required(&self, what: &str) -> Option<&str> {
        let required = self.policy.as_ref()?.now.required.as_ref()?;
        let of = match &self.of {
            Of::Everyone => required.everyone.as_ref(),
            Of::Kids => required.kids.as_ref(),
            Of::Profile(id) => {
                let value = required.profiles.as_ref()?.get(id)?.get(what)?.as_str();
                return value.filter(|value| !value.is_empty());
            }
        }?;
        let value = if what == "experience" { &of.experience } else { &of.theme };
        value.as_deref().filter(|value| !value.is_empty())
    }

    /// Lets a look be chosen, or not. With every one allowed there is no list, so one that comes later is allowed too.
    fn may_look(&mut self, look: &str, may: bool) -> Turn {
        let looks = self.there.iter().flat_map(|there| &there.list.looks);
        let all: Vec<String> = looks.map(|info| info.id.clone()).collect();
        let Some(policy) = &mut self.policy else { return Turn::None };
        let had = policy.now.allowed.clone().filter(|list| !list.is_empty());
        let has = |one: &String| had.as_ref().is_none_or(|had| had.contains(one));
        let left: Vec<String> = all.iter().filter(|one| if *one == look { may } else { has(one) }).cloned().collect();
        if left.is_empty() {
            return say("People need at least one layout to choose.");
        }
        policy.change(|now| now.allowed = (left.len() < all.len()).then_some(left));
        Turn::None
    }

    fn step(&mut self, page: Page, undo: bool) {
        match page {
            Page::Colours => _ = self.colours.as_mut().map(|one| one.step(undo)),
            Page::Regions => _ = self.placed.as_mut().map(|one| one.step(undo)),
            Page::Menu => _ = self.menu.as_mut().map(|one| one.step(undo)),
            Page::Policy => _ = self.policy.as_mut().map(|one| one.step(undo)),
            _ => {}
        }
    }

    pub fn press(&mut self, page: Page, what: Do) -> Turn {
        match what {
            Do::Open(page) => return Turn::Go(page),
            Do::Whose(whose) => {
                self.whose = whose;
                if page != Page::Maker {
                    return self.read(page).map_or(Turn::None, Turn::Ask);
                }
            }
            Do::Pick(token) => {
                self.pick = token;
                self.texts.remove(&Line::Hex);
            }
            Do::Colour(colour) => return self.set_colour(page, &colour),
            Do::AskSystem => {
                let now = self.colour(page, &self.pick).and_then(|now| crate::screens::colour_of(&now));
                let [red, green, blue, _] = now.map_or([128, 128, 128, 255], |now| now.0);
                return Turn::Choose(File::Colour(page, [red, green, blue]));
            }
            Do::UseHex => {
                let turn = self.set_colour(page, &self.text(Line::Hex));
                if matches!(turn, Turn::None) {
                    self.texts.remove(&Line::Hex);
                }
                return turn;
            }
            Do::Clear => {
                if let Some(colours) = &mut self.colours {
                    colours.change(|now| drop(now.remove(&self.pick)));
                }
            }
            Do::Undo => self.step(page, true),
            Do::Redo => self.step(page, false),
            Do::Save => return self.save(page),
            Do::Reset => {
                return match page {
                    Page::Colours => Turn::Ask(Ask::ResetColours(self.whose)),
                    Page::Menu => Turn::Ask(Ask::ResetMenu(self.whose)),
                    Page::Regions => Turn::Ask(Ask::ResetRegions(self.place_of())),
                    _ => Turn::None,
                };
            }
            Do::Light(light) => {
                let scheme = if light { Scheme::Light } else { Scheme::Dark };
                if scheme != self.making.scheme {
                    // Colours for dark don't do for light: it starts again from that kind's own.
                    (self.making.scheme, self.making.seeds) = (scheme, seeds(scheme));
                }
            }
            Do::Radius(radius) => self.making.radius = radius,
            Do::Make => {
                let made = self.made();
                return match themes::make(&made).and_then(|file| themes::ThemeData::work_out(file, false)) {
                    Ok(theme) => match hard(&theme.warnings()).into_iter().next() {
                        Some(words) => Turn::Say(words, true),
                        None => Turn::Ask(Ask::Make(self.whose, Box::new(made))),
                    },
                    Err(error) => Turn::Say(format!("{error}."), true),
                };
            }
            Do::Bring => return Turn::Choose(File::Theme(self.whose)),
            Do::Delete(id) => return Turn::Ask(Ask::Delete(id)),
            Do::Position(region, position) => return self.place(region, |one| one.position = position),
            Do::Style(region, style) => return self.place(region, |one| one.style = style),
            Do::Show(region, visible) => return self.place(region, |one| one.visible = Some(visible)),
            Do::PickUp(region) => self.held = Some(region),
            Do::PutBack => self.held = None,
            Do::Drop(position) => {
                if let Some(region) = self.held.take() {
                    return self.place(region, |one| one.position = position);
                }
            }
            Do::CopyLayout => {
                let words = self.placed.as_ref().and_then(|placed| serde_json::to_string(&placed.now).ok());
                return words.map_or(Turn::None, Turn::Copy);
            }
            Do::PasteLayout => return self.paste(),
            Do::Earlier(id) => return self.move_entry(&id, -1),
            Do::Later(id) => return self.move_entry(&id, 1),
            Do::Hide(id, hide) => {
                return self.arrange(|now| {
                    now.hidden.retain(|one| *one != id);
                    if hide {
                        now.hidden.push(id);
                    }
                });
            }
            Do::Grouped(on) => return self.arrange(|now| now.grouped = on),
            Do::Overflow(how) => return self.arrange(|now| now.overflow = how),
            Do::MayLook(look, may) => return self.may_look(&look, may),
            Do::OwnThemes(on) => {
                if let Some(policy) = &mut self.policy {
                    policy.change(|now| now.profile_themes = Some(on));
                }
            }
            Do::Of(of) => self.of = of,
            Do::RequireLook(look) => return self.require("experience", look),
            Do::RequireTheme(theme) => return self.require("theme", theme),
            Do::ChooseLogo => return Turn::Choose(File::Logo),
            Do::NoLogo => return Turn::Ask(Ask::NoLogo),
        }
        Turn::None
    }

    fn place_of(&self) -> Where {
        let look = self.regions.as_ref().map_or(&self.look, |regions| &regions.look);
        Where { whose: self.whose, form: self.form, look: look.clone() }
    }

    fn save(&mut self, page: Page) -> Turn {
        let ask = match page {
            Page::Colours => {
                if let Some(words) = self.unreadable().into_iter().next() {
                    return Turn::Say(words, true);
                }
                self.colours.as_ref().map(|colours| match colours.now.is_empty() {
                    true => Ask::ResetColours(self.whose),
                    false => Ask::SetColours(self.whose, colours.now.clone()),
                })
            }
            Page::Regions => {
                self.placed.as_ref().map(|placed| Ask::SaveRegions(self.place_of(), placed.now.clone()))
            }
            Page::Menu => self.menu.as_ref().map(|menu| Ask::SaveMenu(self.whose, Box::new(menu.now.clone()))),
            Page::Policy => self.policy.as_ref().map(|policy| Ask::SavePolicy(Box::new(policy.now.clone()))),
            _ => None,
        };
        // What wasn't read is never saved over.
        ask.map_or_else(|| say("This couldn't be read, so nothing was saved."), Turn::Ask)
    }

    /// A layout that was shared as text takes the place of the one being edited, if this frame has all of it.
    fn paste(&mut self) -> Turn {
        let Ok(shared) = serde_json::from_str::<RegionPlacements>(self.text(Line::Layout).trim()) else {
            return say("That isn't a layout. Copy all of it, from { to }.");
        };
        if let Some(issue) = witty_screens::validate_placements(&shared, "").into_iter().next() {
            return Turn::Say(format!("That layout doesn't fit here: {}.", issue.message), true);
        }
        self.texts.remove(&Line::Layout);
        if let Some(placed) = &mut self.placed {
            placed.change(|now| *now = shared);
        }
        Turn::Say("The layout is here. Save it to use it.".into(), false)
    }

    /// The file the system was asked for came, or why it can't be used.
    pub fn chosen(&mut self, file: File, chosen: Result<Chosen, String>) -> Turn {
        match (file, chosen) {
            (_, Err(words)) => Turn::Say(words, true),
            (File::Colour(page, _), Ok((colour, ..))) => self.set_colour(page, &colour),
            // The settings' own page takes it before it gets here.
            (File::NameColour(_), Ok(_)) => Turn::None,
            // Looked through here by the rules the server has, without anything being written anywhere: its size, its
            // names (none that leaves the package) and what each file is. The server checks it again.
            (File::Theme(whose), Ok((name, _, data))) => match witty_screens::themes::ThemePackage::read(&data, &name) {
                Ok(_) => Turn::Ask(Ask::Bring(whose, name, data.into())),
                Err(wrong) => Turn::Say(format!("That theme can't be added: {wrong}."), true),
            },
            (File::Logo, Ok((_, _, data))) if data.len() > LARGEST_LOGO => say("A logo may be up to 2 MB."),
            (File::Logo, Ok((_, "image/gif", _))) => say("A logo is a PNG, JPEG, WebP or SVG picture."),
            (File::Logo, Ok((_, kind, data))) => Turn::Ask(Ask::Logo(kind, data.into())),
        }
    }

    pub fn enter_line(&mut self, page: Page, line: Line) -> Turn {
        match line {
            Line::Hex => self.press(page, Do::UseHex),
            Line::ThemeName => self.press(page, Do::Make),
            Line::Layout => self.press(page, Do::PasteLayout),
        }
    }

    pub fn told(&mut self, ask: Ask, told: Told) -> Turn {
        let said = |words: &str| Turn::Say(words.to_owned(), false);
        match (ask, told) {
            (Ask::Colours(whose), Told::Colours(colours, there)) if whose == self.whose => {
                self.colours = Some(Edited::new(colours));
                self.there = Some(there);
            }
            (Ask::SetColours(_, kept), Told::ColoursSet(warnings)) => {
                (self.colours, self.warned) = (Some(Edited::new(kept)), warnings);
                return said("The colors are saved.");
            }
            (Ask::ResetColours(_), Told::Done) => {
                (self.colours, self.warned) = (Some(Edited::new(Palette::new())), Vec::new());
                return said("The theme's own colors are back.");
            }
            (Ask::Make(..), Told::Theme(theme)) => {
                return Turn::Back(format!("{} is made. Choose it under Theme.", theme.name));
            }
            (Ask::Bring(..), Told::Theme(theme)) => {
                let words = format!("{} is added. Choose it under Theme.", theme.name);
                if let Some(there) = &mut self.there {
                    there.themes.retain(|one| one.id != theme.id);
                    there.themes.push(*theme);
                }
                return Turn::Say(words, false);
            }
            (Ask::Delete(id), Told::Done) => {
                if let Some(there) = &mut self.there {
                    there.themes.retain(|theme| theme.id != id);
                }
                return said("The theme is deleted.");
            }
            (Ask::Regions(_), Told::Regions(regions)) => {
                // For everyone the server says only what is in force, so that is what is arranged.
                let own = if self.whose == PersonalFor::Me { &regions.own } else { &regions.placements };
                self.placed = Some(Edited::new(own.clone()));
                self.regions = Some(regions);
            }
            (Ask::SaveRegions(..), Told::Done) => return Turn::Back("The layout is saved.".into()),
            (Ask::ResetRegions(_), Told::Done) => return Turn::Back("The look's own layout is back.".into()),
            (Ask::Menu(whose), Told::Menu(personal)) if whose == self.whose => {
                self.menu = Some(Edited::new(*personal));
            }
            (Ask::SaveMenu(..), Told::Done) => return Turn::Back("The menu is saved.".into()),
            (Ask::ResetMenu(_), Told::Done) => return Turn::Back("The menu is as it was.".into()),
            (Ask::Policy, Told::Policy(policy, there, people)) => {
                self.policy = Some(Edited::new(*policy));
                (self.there, self.people) = (Some(there), people);
            }
            (Ask::SavePolicy(policy), Told::Done) => {
                self.policy = Some(Edited::new(*policy));
                return said("Saved. It counts from the next page people open.");
            }
            (Ask::Logo(..), Told::Done) => return said("The logo is set."),
            (Ask::NoLogo, Told::Done) => return said("The logo is gone."),
            _ => {}
        }
        Turn::None
    }
}
