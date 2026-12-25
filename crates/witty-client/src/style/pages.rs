//! What the pages about how the app looks hold.

use witty_client_api::types::PersonalFor;
use witty_screens::themes::{Scheme, Seeds, ThemeData, make};
use witty_screens::{Region, RegionPlacements};

use super::{Do, Edited, Line, Of, Page, Regions, Room, hard};
use crate::modform::SWATCHES;
use crate::people::avatar::called;
use crate::settings::{Chip, Field, Item, Press, Slot, Tone};

/// The colours of a theme that can be set, by what they are for.
const TOKENS: [(&str, &[(&str, &str)]); 5] = [
    (
        "Accent",
        &[
            ("accent", "Accent"),
            ("accentHover", "Accent, pointed at"),
            ("accentFg", "Words on the accent"),
            ("accentText", "Accent as words"),
            ("accentLine", "Accent lines"),
            ("accentSoft", "Soft accent"),
            ("brandAccent", "Accent of the server's name"),
        ],
    ),
    (
        "Surfaces",
        &[
            ("bg", "Page"),
            ("bg2", "Menus and panels"),
            ("bg3", "Cards and fields"),
            ("bg4", "Pressed buttons"),
            ("hover", "Pointed at"),
            ("pressed", "Pressed"),
        ],
    ),
    ("Words", &[("fg", "Words"), ("fg2", "Quiet words"), ("fg3", "Hints")]),
    (
        "Lines and focus",
        &[
            ("border", "Lines"),
            ("borderStrong", "Strong lines"),
            ("controlLine", "Edges of controls"),
            ("focus", "Focus ring"),
        ],
    ),
    (
        "Messages",
        &[
            ("ok", "Went well"),
            ("okSoft", "Went well, behind"),
            ("warn", "Needs a look"),
            ("warnSoft", "Needs a look, behind"),
            ("danger", "Errors"),
            ("dangerSoft", "Errors, behind"),
        ],
    ),
];

/// What a colour is called.
pub fn label(token: &str) -> &str {
    let mut all = TOKENS.iter().flat_map(|(_, tokens)| tokens.iter());
    all.find(|(known, _)| *known == token).map_or(token, |(_, label)| label)
}

const CORNERS: [(i32, &str); 6] =
    [(0, "Square"), (4, "Slightly round"), (8, "Round"), (12, "Rounder"), (18, "Very round"), (24, "Roundest")];

fn quiet(words: impl Into<String>) -> Item {
    Item::Text(words.into(), Tone::Quiet)
}

fn heading(words: &str) -> Item {
    Item::Heading(words.to_owned())
}

fn chip(words: impl Into<String>, what: Do) -> Chip {
    Chip::new(words, Press::Style(what))
}

/// A place or a style of the frame by its name in the catalogue, as a person reads it.
fn readable(word: &str) -> String {
    let known = match word {
        "nav" => "In the menu",
        "top" => "At the top",
        "bottom" => "At the bottom",
        "start" => "At the left",
        "end" => "At the right",
        "center" => "In the middle",
        "side" => "At the side",
        "dock" => "In the dock",
        "floating" => "Floating",
        other => {
            let mut letters = other.chars();
            let first = letters.next().map(|letter| letter.to_uppercase().to_string()).unwrap_or_default();
            return first + letters.as_str();
        }
    };
    known.to_owned()
}

impl Room {
    fn line(&self, line: Line, label: &str) -> Item {
        Item::Field { field: Field::Style(line), label: label.to_owned(), value: self.text(line) }
    }

    fn whose_chips(&self) -> Option<Item> {
        let one = |words: &str, whose| chip(words, Do::Whose(whose)).chosen(self.whose == whose);
        let both = vec![one("For me", PersonalFor::Me), one("For everyone", PersonalFor::Everyone)];
        self.admin.then_some(Item::Chips(both))
    }

    pub fn items(&self, page: Page, idle: bool) -> Vec<Item> {
        if page.admins() && !self.admin {
            return vec![quiet("Only administrators can change this.")];
        }
        let mut items = Vec::new();
        if matches!(page, Page::Colours | Page::Maker | Page::Themes | Page::Regions | Page::Menu) {
            items.extend(self.whose_chips());
        }
        let there = match page {
            Page::Colours => self.colours_page(idle),
            Page::Maker => Some(self.maker_page(idle)),
            Page::Themes => self.themes_page(idle),
            Page::Regions => self.regions_page(idle),
            Page::Menu => self.menu_page(idle),
            Page::Policy => self.policy_page(idle),
            Page::Logo => Some(self.logo_page(idle)),
        };
        match there {
            Some(there) => items.extend(there),
            None => items.push(quiet(if idle { "This couldn't be read. Go back and try again." } else { "Loading…" })),
        }
        items
    }

    /// The colours to pick from for the one that is being set, and the line for any other.
    fn colour_items(&self, page: Page) -> Vec<Item> {
        let now = self.colour(page, &self.pick);
        let swatches = SWATCHES.iter().map(|(name, hex)| {
            chip(*name, Do::Colour((*hex).to_owned())).swatch(hex).chosen(now.as_deref() == Some(*hex))
        });
        vec![
            Item::Heading(label(&self.pick).to_owned()),
            Item::Text(now.clone().unwrap_or_else(|| "The theme's own".into()), Tone::Plain),
            Item::Chips(swatches.collect()),
            self.line(Line::Hex, "Or a color code, such as #3a7bd5"),
            Item::Chips(
                std::iter::once(chip("Use this code", Do::UseHex))
                    .chain(crate::colour::THERE.then(|| chip("More colors…", Do::AskSystem)))
                    .collect(),
            ),
        ]
    }

    fn token_chips(&self, page: Page, tokens: &[(&str, &str)]) -> Item {
        let chips = tokens.iter().map(|(token, words)| {
            let one = chip(*words, Do::Pick((*token).to_owned())).chosen(self.pick == *token);
            match self.colour(page, token) {
                Some(colour) => one.swatch(&colour),
                None => one,
            }
        });
        Item::Chips(chips.collect())
    }

    fn foot(&self, idle: bool, changed: bool, (undo, redo): (bool, bool), reset: Option<&str>) -> Item {
        let mut chips = vec![
            chip("Save", Do::Save).main().works(idle && changed),
            chip("Undo", Do::Undo).works(undo),
            chip("Redo", Do::Redo).works(redo),
        ];
        chips.extend(reset.map(|words| chip(words, Do::Reset).works(idle)));
        Item::Chips(chips)
    }

    fn colours_page(&self, idle: bool) -> Option<Vec<Item>> {
        let colours = self.colours.as_ref()?;
        let mut items = vec![quiet("Colors of your own over the theme. What you leave alone follows the theme.")];
        for (group, tokens) in TOKENS {
            items.push(heading(group));
            items.push(self.token_chips(Page::Colours, tokens));
        }
        items.extend(self.colour_items(Page::Colours));
        if colours.now.contains_key(&self.pick) {
            items.push(Item::Chips(vec![chip("Use the theme's own color", Do::Clear)]));
        }
        let hard = self.unreadable();
        let told: Vec<String> = if hard.is_empty() { self.warned.clone() } else { hard };
        items.extend(told.into_iter().take(5).map(|words| Item::Text(words, Tone::Bad)));
        let steps = (!colours.before.is_empty(), !colours.after.is_empty());
        items.push(self.foot(idle, colours.changed(), steps, Some("Use the theme's colors")));
        Some(items)
    }

    fn maker_page(&self, idle: bool) -> Vec<Item> {
        let light = self.making.scheme == Scheme::Light;
        let seeds: Vec<(&str, &str)> = Seeds::NAMES.iter().map(|token| (*token, label(token))).collect();
        let corners = CORNERS.iter().map(|(radius, words)| {
            chip(*words, Do::Radius(*radius)).chosen(self.making.radius == *radius)
        });
        let mut items = vec![
            quiet("A whole theme from a few colors. Everything else is worked out from them."),
            self.line(Line::ThemeName, "Name of the theme"),
            Item::Chips(vec![
                chip("Dark", Do::Light(false)).chosen(!light),
                chip("Light", Do::Light(true)).chosen(light),
            ]),
            heading("Corners"),
            Item::Chips(corners.collect()),
            heading("Colors"),
            self.token_chips(Page::Maker, &seeds),
        ];
        items.extend(self.colour_items(Page::Maker));
        // Checked as it is made, whatever the name is yet.
        let mut made = self.made();
        if made.name.trim().is_empty() {
            made.name = "Theme".into();
        }
        match make(&made).and_then(|file| ThemeData::work_out(file, false)) {
            Ok(theme) => {
                items.extend(hard(&theme.warnings()).into_iter().take(5).map(|words| Item::Text(words, Tone::Bad)));
            }
            Err(error) => items.push(Item::Text(format!("{error}."), Tone::Bad)),
        }
        items.push(Item::Chips(vec![chip("Make the theme", Do::Make).main().works(idle)]));
        items
    }

    fn themes_page(&self, idle: bool) -> Option<Vec<Item>> {
        let there = self.there.as_ref()?;
        let everyone = self.whose == PersonalFor::Everyone;
        let mut items = Vec::new();
        for theme in there.themes.iter().filter(|theme| !theme.builtin && theme.own != everyone) {
            items.push(Item::Heading(theme.name.clone()));
            let by = theme.author.as_ref().map(|author| format!("By {author}."));
            items.extend(by.into_iter().chain(theme.description.clone()).map(quiet));
            let words = format!("Delete {}", theme.name);
            items.push(Item::Chips(vec![
                chip("Delete", Do::Delete(theme.id.clone())).danger().spoken(words).works(idle),
            ]));
        }
        if items.is_empty() {
            items.push(quiet("No theme was added yet."));
        }
        items.push(heading("Add one"));
        let mut chips = vec![chip("Make a theme", Do::Open(Page::Maker)).main()];
        if crate::picker::FILES {
            chips.push(chip("From a file", Do::Bring).works(idle));
        }
        items.push(Item::Chips(chips));
        if crate::picker::FILES {
            items.push(quiet("A theme's file is a ZIP of up to 25 MB."));
        }
        Some(items)
    }

    /// The window with the parts that can be moved where they are. One is taken up and put somewhere else it may be,
    /// or put back.
    fn region_map(&self, regions: &Regions, placed: &Edited<RegionPlacements>) -> Vec<Item> {
        let at = |region: &Region| {
            let own = placed.now.get(&region.id).map(|one| &one.position).filter(|one| !one.is_empty());
            let force = regions.placements.get(&region.id).map(|one| &one.position);
            own.or(force).filter(|one| !one.is_empty()).cloned()
        };
        let shown = |region: &&Region| {
            let own = placed.now.get(&region.id).and_then(|one| one.visible);
            let force = regions.placements.get(&region.id).and_then(|one| one.visible);
            own.or(force).unwrap_or(!region.off)
        };
        let movable: Vec<&Region> = regions.regions.iter().filter(|one| one.positions.len() > 1).filter(shown).collect();
        if movable.is_empty() {
            return Vec::new();
        }
        let held = self.held.as_ref().and_then(|id| movable.iter().find(|one| one.id == *id));
        let mut places: Vec<&String> = movable.iter().flat_map(|one| &one.positions).collect();
        places.sort_unstable();
        places.dedup();
        let slots = places.into_iter().map(|place| {
            let words = readable(place);
            let here = movable.iter().filter(|one| at(one).as_ref() == Some(place));
            let mut chips: Vec<Chip> = here
                .map(|one| match held {
                    Some(held) if held.id == one.id => {
                        let spoken = format!("{}: taken up. Put it back", one.label);
                        chip(one.label.clone(), Do::PutBack).chosen(true).spoken(spoken)
                    }
                    _ => {
                        let spoken = format!("{}, {}. Pick it up", one.label, words.to_lowercase());
                        chip(one.label.clone(), Do::PickUp(one.id.clone())).spoken(spoken)
                    }
                })
                .collect();
            if let Some(held) = held.filter(|held| held.positions.contains(place) && at(held).as_ref() != Some(place)) {
                let spoken = format!("Put {} {}", held.label, words.to_lowercase());
                chips.push(chip("Put it here", Do::Drop(place.clone())).main().spoken(spoken));
            }
            Slot { at: place.clone(), words, chips }
        });
        let help = match held {
            Some(held) => format!("{} is taken up. Choose where it goes, or press it again to put it back.", held.label),
            None => "Pick up a part and put it somewhere else.".to_owned(),
        };
        vec![Item::Text(help, Tone::Plain), Item::Map(slots.collect())]
    }

    fn regions_page(&self, idle: bool) -> Option<Vec<Item>> {
        let (regions, placed) = (self.regions.as_ref()?, self.placed.as_ref()?);
        if !regions.editable {
            return Some(vec![Item::Text("This profile can't change the layout.".into(), Tone::Plain)]);
        }
        let mut items = vec![quiet("Where the parts around the pages are. What you leave alone is where the look has it.")];
        items.extend(self.region_map(regions, placed));
        for region in &regions.regions {
            let own = placed.now.get(&region.id);
            let force = regions.placements.get(&region.id);
            let position = own.map(|one| &one.position).filter(|one| !one.is_empty());
            let position = position.or(force.map(|one| &one.position));
            let style = own.map(|one| &one.style).filter(|one| !one.is_empty()).or(force.map(|one| &one.style));
            let shown = own.and_then(|one| one.visible).or(force.and_then(|one| one.visible)).unwrap_or(!region.off);
            if region.positions.len() < 2 && region.styles.len() < 2 && region.locked {
                continue;
            }
            items.push(Item::Heading(region.label.clone()));
            if !region.locked {
                items.push(Item::Switch {
                    label: format!("Show: {}", region.label),
                    on: shown,
                    press: Press::Style(Do::Show(region.id.clone(), !shown)),
                    works: true,
                });
            }
            let choices = |all: &[String], now: Option<&String>, make: fn(String, String) -> Do| {
                let chips = all.iter().map(|one| {
                    let words = readable(one);
                    let spoken = format!("{}: {words}", region.label);
                    chip(words, make(region.id.clone(), one.clone())).chosen(now == Some(one)).spoken(spoken)
                });
                Item::Chips(chips.collect())
            };
            if shown && region.positions.len() > 1 {
                items.push(choices(&region.positions, position, Do::Position));
            }
            if shown && region.styles.len() > 1 {
                items.push(choices(&region.styles, style, Do::Style));
            }
        }
        items.push(heading("Share it"));
        items.push(quiet("A layout can be sent to somebody as text, and put in here."));
        if witty_shell::system::can_copy() {
            items.push(Item::Chips(vec![chip("Copy this layout", Do::CopyLayout)]));
        }
        items.push(self.line(Line::Layout, "A layout you were sent"));
        items.push(Item::Chips(vec![chip("Put it in", Do::PasteLayout)]));
        let steps = (!placed.before.is_empty(), !placed.after.is_empty());
        items.push(self.foot(idle, placed.changed(), steps, Some("Use the look's own")));
        Some(items)
    }

    fn menu_page(&self, idle: bool) -> Option<Vec<Item>> {
        let menu = self.menu.as_ref()?;
        let Some(info) = self.entries.as_ref().filter(|info| info.editable) else {
            return Some(vec![Item::Text("This profile can't change the menu.".into(), Tone::Plain)]);
        };
        let may = |what: &str| info.allow.iter().any(|one| one == what);
        let mut items = Vec::new();
        let rows = self.ordered();
        let last = rows.len().saturating_sub(1);
        for (at, (id, title, locked)) in rows.iter().enumerate() {
            let hidden = menu.now.hidden.contains(id);
            items.push(Item::Heading(if hidden { format!("{title} (hidden)") } else { title.clone() }));
            if *locked {
                items.push(quiet("Always there."));
                continue;
            }
            let mut chips = Vec::new();
            if may("reorder") {
                chips.push(chip("Earlier", Do::Earlier(id.clone())).spoken(format!("{title}: earlier")).works(at > 0));
                chips.push(chip("Later", Do::Later(id.clone())).spoken(format!("{title}: later")).works(at < last));
            }
            if may("hide") {
                let words = if hidden { "Show" } else { "Hide" };
                chips.push(chip(words, Do::Hide(id.clone(), !hidden)).spoken(format!("{words} {title}")));
            }
            if !chips.is_empty() {
                items.push(Item::Chips(chips));
            }
        }
        if may("group") {
            let on = menu.now.grouped;
            let press = Press::Style(Do::Grouped(!on));
            items.push(Item::Switch { label: "Under headings".into(), on, press, works: true });
        }
        if may("overflow") {
            items.push(heading("When there are more than fit"));
            let one = |words: &str, how: &str| {
                chip(words, Do::Overflow(how.to_owned())).chosen(menu.now.overflow == how)
            };
            items.push(Item::Chips(vec![one("As the look has it", ""), one("Under More", "more"), one("Scroll", "scroll")]));
        }
        let steps = (!menu.before.is_empty(), !menu.after.is_empty());
        items.push(self.foot(idle, menu.changed(), steps, Some("Put it back")));
        Some(items)
    }

    fn policy_page(&self, idle: bool) -> Option<Vec<Item>> {
        let (policy, there) = (self.policy.as_ref()?, self.there.as_ref()?);
        let mut items = vec![heading("Layouts people may choose")];
        let allowed = policy.now.allowed.as_ref().filter(|list| !list.is_empty());
        for look in &there.list.looks {
            let on = allowed.is_none_or(|list| list.contains(&look.id));
            let press = Press::Style(Do::MayLook(look.id.clone(), !on));
            items.push(Item::Switch { label: look.name.clone(), on, press, works: true });
        }
        let on = policy.now.profile_themes.unwrap_or(false);
        let press = Press::Style(Do::OwnThemes(!on));
        items.push(heading("Themes"));
        items.push(Item::Switch { label: "People may add themes of their own".into(), on, press, works: true });
        items.push(heading("Set the look for"));
        let mut of = vec![
            chip("Everyone", Do::Of(Of::Everyone)).chosen(self.of == Of::Everyone),
            chip("Kids profiles", Do::Of(Of::Kids)).chosen(self.of == Of::Kids),
        ];
        of.extend(self.people.iter().map(|person| {
            let one = Of::Profile(person.id.clone());
            chip(called(person), Do::Of(one.clone())).chosen(self.of == one)
        }));
        items.push(Item::Chips(of));
        let look = self.required("experience");
        let mut looks = vec![chip("Free to choose", Do::RequireLook(None)).chosen(look.is_none())];
        looks.extend(there.list.looks.iter().map(|info| {
            chip(info.name.clone(), Do::RequireLook(Some(info.id.clone()))).chosen(look == Some(&info.id))
        }));
        items.push(heading("Their layout"));
        items.push(Item::Chips(looks));
        let theme = self.required("theme");
        let mut themes = vec![chip("Free to choose", Do::RequireTheme(None)).chosen(theme.is_none())];
        // Somebody's own theme isn't there for others.
        themes.extend(there.themes.iter().filter(|one| !one.own).map(|one| {
            let what = Do::RequireTheme(Some(one.id.clone()));
            chip(one.name.clone(), what).chosen(theme == Some(&one.id)).swatches(super::preview(one))
        }));
        items.push(heading("Their theme"));
        items.push(Item::Chips(themes));
        let steps = (!policy.before.is_empty(), !policy.after.is_empty());
        items.push(self.foot(idle, policy.changed(), steps, None));
        Some(items)
    }

    fn logo_page(&self, idle: bool) -> Vec<Item> {
        vec![
            quiet("A picture for the sign-in page and the menu, up to 2 MB: PNG, JPEG, WebP or SVG. The badge of the \
                   server's name can show it too."),
            Item::Chips(vec![
                chip("Choose a picture", Do::ChooseLogo).main().works(idle && crate::picker::PICTURES),
                chip("Remove the logo", Do::NoLogo).danger().works(idle),
            ]),
        ]
    }
}
