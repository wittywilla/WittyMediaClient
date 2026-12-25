//! A module's settings page, as someone changes it. A module only describes its settings (witty-screens'
//! `SettingsPage`); this app draws them in its own style. What is on the screen while a value is edited is here. Where
//! a value is kept is by the row's scope: the server's (an administrator's), the account's own, or this device's, which
//! never leaves it.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use witty_client_api::types::FolderListing;
use witty_screens::{SettingRow, SettingsPage, check_setting};

use crate::here::Here;

/// Colours to pick from, by name. Sixteen make a grid of four across and four down.
pub const SWATCHES: [(&str, &str); 16] = [
    ("Red", "#d32f2f"),
    ("Orange", "#f57c00"),
    ("Amber", "#ffb300"),
    ("Yellow", "#fdd835"),
    ("Lime", "#afb42b"),
    ("Green", "#388e3c"),
    ("Teal", "#00897b"),
    ("Cyan", "#00acc1"),
    ("Blue", "#1e88e5"),
    ("Indigo", "#3949ab"),
    ("Purple", "#8e24aa"),
    ("Pink", "#d81b60"),
    ("Brown", "#6d4c41"),
    ("Gray", "#757575"),
    ("White", "#ffffff"),
    ("Black", "#000000"),
];

/// One value that changed, and where it is kept.
#[derive(Clone, PartialEq, Debug)]
pub struct Change {
    pub key: String,
    /// `server`, `profile` or `device`.
    pub scope: String,
    pub value: Value,
}

/// What a button of a row does.
#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    /// Sets the row to this.
    Set(Value),
    /// Moves a number by this many steps.
    Step(i64),
    /// Opens the picker of a colour or a folder.
    Open,
    /// The row is text that is typed.
    Type,
}

/// A button, or a field, of one row.
#[derive(Clone, PartialEq, Debug)]
pub struct Control {
    /// Which row of [`Form::rows`].
    pub row: usize,
    pub does: Do,
    pub words: String,
    pub spoken: String,
    /// `None` for a button; for one of several choices, whether it is the one chosen.
    pub chosen: Option<bool>,
    pub works: bool,
}

/// Picking a colour: a grid of swatches, and a field for the code.
#[derive(Clone, PartialEq, Debug)]
pub struct ColourPick {
    pub key: String,
    pub label: String,
    /// What is in the field.
    pub text: String,
}

impl ColourPick {
    pub fn swatch(&mut self, at: usize) {
        if let Some((_, hex)) = SWATCHES.get(at) {
            self.text = (*hex).to_owned();
        }
    }

    /// The colour in the field, written as `#rrggbb`, when it is one. A code may leave out the `#`.
    pub fn colour(&self) -> Option<String> {
        let text = self.text.trim();
        let hex = text.strip_prefix('#').unwrap_or(text);
        (hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())).then(|| format!("#{}", hex.to_lowercase()))
    }
}

/// Picking a folder of the server's computer: where it is, and the folders in it.
#[derive(Clone, PartialEq, Debug)]
pub struct FolderPick {
    pub key: String,
    pub label: String,
    /// The folder being looked at. Empty: where to start from.
    pub path: String,
    pub parent: Option<String>,
    /// Name and whole path of each folder in it.
    pub folders: Vec<(String, String)>,
    /// The folder has more than the list holds, so what is shown is cut off.
    pub more: bool,
    /// What was asked for hasn't come.
    pub loading: bool,
    pub note: Option<String>,
    /// How far the list is scrolled, as the last scene had it.
    pub scrolled: Option<f32>,
    pub fresh: bool,
}

impl FolderPick {
    /// What the server answered for the folder asked for.
    pub fn listed(&mut self, asked: &str, answer: Result<FolderListing, String>) {
        if asked != self.path {
            return;
        }
        self.loading = false;
        match answer {
            Ok(listing) => {
                self.parent = listing.parent.clone();
                // With no folder asked for there are only places, and they are the list. Otherwise only folders are
                // offered, in the order the server gave: folders first, by name.
                self.folders = if listing.path.is_empty() {
                    listing.places.iter().map(|place| (place.name.clone(), place.path.clone())).collect()
                } else {
                    listing.entries.iter().filter(|entry| entry.dir).map(|e| (e.name.clone(), e.path.clone())).collect()
                };
                self.more = listing.more == Some(true);
                self.note = None;
                self.scrolled = None;
                self.fresh = true;
            }
            Err(problem) => self.note = Some(problem),
        }
    }

    /// Goes to a folder, which has to be asked for.
    pub fn go(&mut self, path: &str) {
        // Down into a folder, the way back is the one it was in; if it can't be listed, that still holds.
        self.parent = path.starts_with(&self.path).then(|| self.path.clone());
        self.path = path.to_owned();
        self.loading = true;
        self.more = false;
        self.note = None;
    }
}

/// What is being picked, over the list of rows.
#[derive(Clone, PartialEq, Debug)]
pub enum Pick {
    Colour(ColourPick),
    Folder(FolderPick),
}

pub struct Form {
    pub module: String,
    /// The page's name.
    pub id: String,
    pub page: SettingsPage,
    /// What a choice's words stand for, by row, where that isn't the words themselves.
    pub choices: BTreeMap<String, Vec<(String, Value)>>,
    /// Whether the account runs the server.
    pub admin: bool,
    /// What each row holds, by key.
    values: BTreeMap<String, Value>,
    pub pick: Option<Pick>,
    /// What the server has kept for each row, to go back to when it refuses a change.
    saved: BTreeMap<String, Value>,
    /// A secret as it is being typed. What a secret holds is never shown, or sent here from the server.
    typed: BTreeMap<String, String>,
    /// Why the server refused a row's value, by key.
    pub refused: BTreeMap<String, String>,
    /// Something to say plainly, such as why the server didn't take a value.
    pub note: Option<String>,
    /// The page hasn't come.
    pub loading: bool,
    /// How far the list is scrolled, as the last scene had it.
    pub scrolled: Option<f32>,
    pub fresh: bool,
}

impl Form {
    pub fn open(module: &str, id: &str, admin: bool) -> Self {
        Self {
            module: module.to_owned(),
            id: id.to_owned(),
            page: SettingsPage::default(),
            choices: BTreeMap::new(),
            admin,
            values: BTreeMap::new(),
            pick: None,
            saved: BTreeMap::new(),
            typed: BTreeMap::new(),
            refused: BTreeMap::new(),
            note: None,
            loading: true,
            scrolled: None,
            fresh: true,
        }
    }

    /// The page came with the server's values and this account's. This device's are put in from what it keeps.
    pub fn arrived(&mut self, page: SettingsPage, values: Map<String, Value>, here: &Here) {
        self.loading = false;
        if page.admin && !self.admin {
            self.note = Some("Only an administrator can change these.".into());
            self.page = SettingsPage { title: page.title, ..SettingsPage::default() };
            return;
        }
        self.values = values.into_iter().collect();
        for row in page.groups.iter().flat_map(|group| &group.rows).filter(|row| row.scope == "device") {
            if let Some(kept) = here.get(&self.module, &row.key) {
                self.values.insert(row.key.clone(), kept.clone());
            }
        }
        self.saved = self.values.clone();
        self.page = page;
    }

    /// The server kept a value.
    pub fn kept(&mut self, key: &str) {
        self.refused.remove(key);
        if let Some(value) = self.values.get(key) {
            self.saved.insert(key.to_owned(), value.clone());
        }
    }

    /// The server refused a value, and said why. The row goes back to what the server has, and says why.
    pub fn refuse(&mut self, key: &str, why: String) {
        match self.saved.get(key) {
            Some(was) => self.values.insert(key.to_owned(), was.clone()),
            None => self.values.remove(key),
        };
        self.typed.remove(key);
        self.refused.insert(key.to_owned(), why);
    }

    /// What can be seen. A folder is only for an administrator, and so is anything an administrator's page has.
    pub fn rows(&self) -> Vec<(usize, &SettingRow)> {
        let known = ["bool", "enum", "int", "string", "secret", "colour", "folder", "info"];
        self.page
            .groups
            .iter()
            .enumerate()
            .flat_map(|(group, one)| one.rows.iter().map(move |row| (group, row)))
            .filter(|(_, row)| known.contains(&row.kind.as_str()) && (self.admin || row.kind != "folder"))
            .collect()
    }

    /// Whether this account may change the row.
    pub fn may(&self, row: &SettingRow) -> bool {
        row.kind != "info" && (self.admin || row.scope != "server")
    }

    /// What the row holds: what it was given, or else what it starts as.
    pub fn value(&self, row: &SettingRow) -> Value {
        if let Some(value) = self.values.get(&row.key) {
            return value.clone();
        }
        if let Some(value) = &row.default {
            return value.clone();
        }
        match row.kind.as_str() {
            "bool" => Value::Bool(false),
            "int" => Value::from(row.min.unwrap_or(0).max(0)),
            _ => Value::String(String::new()),
        }
    }

    /// How a row's value is told, in words.
    pub fn told(&self, row: &SettingRow) -> String {
        let value = self.value(row);
        match row.kind.as_str() {
            "bool" => (if value == Value::Bool(true) { "On" } else { "Off" }).to_owned(),
            "enum" => row
                .options
                .iter()
                .find(|option| Some(option.value.as_str()) == value.as_str())
                .map_or_else(String::new, |option| option.label.clone()),
            "int" => {
                let unit = if row.unit.is_empty() { String::new() } else { format!(" {}", row.unit) };
                format!("{}{unit}", value.as_i64().unwrap_or_default())
            }
            // A secret never says what it holds, only whether anything is there: the server says which.
            "secret" => if value == Value::Bool(true) { "Set" } else { "Not set" }.to_owned(),
            "folder" => {
                let text = value.as_str().unwrap_or_default();
                if text.is_empty() { "No folder chosen".to_owned() } else { text.to_owned() }
            }
            _ => value.as_str().unwrap_or_default().to_owned(),
        }
    }

    /// The buttons and fields of every row, in order.
    pub fn controls(&self) -> Vec<Control> {
        let mut out = Vec::new();
        for (at, (_, row)) in self.rows().into_iter().enumerate() {
            let works = self.may(row);
            let value = self.value(row);
            let label = &row.label;
            let mut add = |does: Do, words: &str, spoken: String, chosen: Option<bool>| {
                out.push(Control { row: at, does, words: words.to_owned(), spoken, chosen, works });
            };
            match row.kind.as_str() {
                "bool" => {
                    for on in [false, true] {
                        let words = if on { "On" } else { "Off" };
                        add(
                            Do::Set(Value::Bool(on)),
                            words,
                            format!("{label} {words}"),
                            Some(value == Value::Bool(on)),
                        );
                    }
                }
                "enum" => {
                    for option in &row.options {
                        let chosen = value.as_str() == Some(option.value.as_str());
                        add(
                            Do::Set(Value::from(option.value.clone())),
                            &option.label,
                            format!("{label} {}", option.label),
                            Some(chosen),
                        );
                    }
                }
                "int" => {
                    let now = value.as_i64().unwrap_or_default();
                    let (lower, higher) = (row.min.is_none_or(|min| now > min), row.max.is_none_or(|max| now < max));
                    add(Do::Step(-1), "−", format!("{label} down"), None);
                    add(Do::Step(1), "+", format!("{label} up"), None);
                    // A step that would go past the end does nothing.
                    let last = out.len();
                    out[last - 2].works = works && lower;
                    out[last - 1].works = works && higher;
                }
                "colour" => add(Do::Open, "Change", format!("Change {label}, now {}", self.told(row)), None),
                "folder" => add(Do::Open, "Choose", format!("Choose {label}, now {}", self.told(row)), None),
                "string" | "secret" => add(Do::Type, "", label.clone(), None),
                _ => {}
            }
        }
        out
    }

    /// Does what a button does. A value that changed comes back, for whoever keeps it.
    pub fn press(&mut self, control: &Control) -> Option<Change> {
        let row = self.rows().get(control.row).map(|(_, row)| (*row).clone())?;
        if !control.works {
            return None;
        }
        match &control.does {
            Do::Set(value) => self.set(&row, value.clone()),
            Do::Step(by) => {
                let now = self.value(&row).as_i64().unwrap_or_default();
                let mut next = now + by;
                if let Some(min) = row.min {
                    next = next.max(min);
                }
                if let Some(max) = row.max {
                    next = next.min(max);
                }
                self.set(&row, Value::from(next))
            }
            Do::Open => {
                let key = row.key.clone();
                let label = row.label.clone();
                self.pick = Some(if row.kind == "folder" {
                    let path = self.value(&row).as_str().unwrap_or_default().to_owned();
                    Pick::Folder(FolderPick {
                        key,
                        label,
                        path,
                        parent: None,
                        folders: Vec::new(),
                        more: false,
                        loading: true,
                        note: None,
                        scrolled: None,
                        fresh: true,
                    })
                } else {
                    let text = self.value(&row).as_str().unwrap_or_default().to_owned();
                    Pick::Colour(ColourPick { key, label, text })
                });
                None
            }
            Do::Type => None,
        }
    }

    /// Sets a row, if the value is one it takes.
    pub fn set(&mut self, row: &SettingRow, value: Value) -> Option<Change> {
        if let Err(problem) = check_setting(row, &value) {
            self.note = Some(problem);
            return None;
        }
        self.note = None;
        if self.values.get(&row.key) == Some(&value) {
            return None;
        }
        self.values.insert(row.key.clone(), value.clone());
        let scope = if row.scope.is_empty() { "server" } else { row.scope.as_str() };
        let meant =
            self.choices.get(&row.key).and_then(|all| all.iter().find(|(words, _)| value.as_str() == Some(words)));
        let value = meant.map_or(value, |(_, meant)| meant.clone());
        Some(Change { key: row.key.clone(), scope: scope.to_owned(), value })
    }

    /// The row with this key, if it can be seen.
    pub fn row(&self, key: &str) -> Option<SettingRow> {
        self.rows().into_iter().find(|(_, row)| row.key == key).map(|(_, row)| row.clone())
    }

    /// The text of a text row, as it is being typed.
    pub fn text(&self, row: &SettingRow) -> String {
        if row.kind == "secret" {
            return self.typed.get(&row.key).cloned().unwrap_or_default();
        }
        self.value(row).as_str().unwrap_or_default().to_owned()
    }

    /// Types into a text row, which is only kept when it is done. What isn't a text takes nothing.
    pub fn type_into(&mut self, at: usize, words: &str) {
        let Some(row) = self.rows().get(at).map(|(_, row)| (*row).clone()) else { return };
        if matches!(row.kind.as_str(), "string" | "secret") && self.may(&row) {
            let mut text = self.text(&row);
            text.push_str(words);
            self.store_text(&row, text);
        }
    }

    pub fn erase_from(&mut self, at: usize) {
        let Some(row) = self.rows().get(at).map(|(_, row)| (*row).clone()) else { return };
        if matches!(row.kind.as_str(), "string" | "secret") && self.may(&row) {
            let mut text = self.text(&row);
            text.pop();
            self.store_text(&row, text);
        }
    }

    fn store_text(&mut self, row: &SettingRow, text: String) {
        if row.kind == "secret" {
            self.typed.insert(row.key.clone(), text);
        } else {
            self.values.insert(row.key.clone(), Value::String(text));
        }
    }

    /// Keeps what was typed into a row. A secret is only sent when a new one was typed.
    pub fn done_typing(&mut self, at: usize) -> Option<Change> {
        let row = self.rows().get(at).map(|(_, row)| (*row).clone())?;
        let value = if row.kind == "secret" {
            let typed = self.typed.remove(&row.key).filter(|typed| !typed.is_empty())?;
            Value::String(typed)
        } else {
            self.value(&row)
        };
        if let Err(problem) = check_setting(&row, &value) {
            self.note = Some(problem);
            return None;
        }
        self.note = None;
        if row.kind == "secret" {
            // From now on it is set, and what was typed is gone.
            self.values.insert(row.key.clone(), Value::Bool(true));
        }
        let scope = if row.scope.is_empty() { "server" } else { row.scope.as_str() };
        Some(Change { key: row.key, scope: scope.to_owned(), value })
    }

    /// The colour or folder that was picked is used.
    pub fn use_pick(&mut self) -> Option<Change> {
        let (key, value) = match self.pick.as_ref()? {
            Pick::Colour(pick) => match pick.colour() {
                Some(colour) => (pick.key.clone(), colour),
                None => {
                    self.note = Some("A color is # and six letters or numbers, such as #3a7bd5.".into());
                    return None;
                }
            },
            Pick::Folder(pick) if pick.path.is_empty() => {
                self.note = Some("Open a folder first.".into());
                return None;
            }
            Pick::Folder(pick) => (pick.key.clone(), pick.path.clone()),
        };
        let row = self.row(&key)?;
        self.pick = None;
        self.set(&row, Value::String(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: &str, key: &str, scope: &str) -> SettingRow {
        SettingRow {
            kind: kind.into(),
            label: key.to_uppercase(),
            key: key.into(),
            scope: scope.into(),
            ..SettingRow::default()
        }
    }

    fn form(admin: bool) -> Form {
        let rows = vec![
            row("colour", "tint", "profile"),
            row("folder", "dir", "server"),
            SettingRow { min: Some(2), max: Some(4), default: Some(Value::from(3)), ..row("int", "rows", "device") },
        ];
        let page = SettingsPage {
            id: "main".into(),
            title: "Guide".into(),
            groups: vec![witty_screens::SettingsGroup { rows, ..Default::default() }],
            ..Default::default()
        };
        let mut form = Form::open("guide", "main", admin);
        form.arrived(page, Map::new(), &Here::default());
        form
    }

    #[test]
    fn a_folder_is_only_for_an_administrator() {
        let keys = |form: &Form| form.rows().iter().map(|(_, row)| row.key.clone()).collect::<Vec<_>>();
        assert_eq!(keys(&form(true)), ["tint", "dir", "rows"]);
        assert_eq!(keys(&form(false)), ["tint", "rows"]);
        // And nothing in the controls reaches it.
        assert!(form(false).controls().iter().all(|control| !control.spoken.contains("DIR")));
    }

    #[test]
    fn a_colour_is_six_digits_with_or_without_the_hash() {
        let mut pick = ColourPick { key: "tint".into(), label: "TINT".into(), text: "3A7BD5".into() };
        assert_eq!(pick.colour().as_deref(), Some("#3a7bd5"));
        pick.text = "#12345".into();
        assert_eq!(pick.colour(), None);
        pick.swatch(8);
        assert_eq!(pick.colour().as_deref(), Some("#1e88e5"));
        pick.swatch(99);
        assert_eq!(pick.text, "#1e88e5");
    }

    #[test]
    fn a_number_stops_at_its_ends() {
        let mut form = form(true);
        let steps =
            |form: &Form| form.controls().into_iter().filter(|c| matches!(c.does, Do::Step(_))).collect::<Vec<_>>();
        let up = steps(&form)[1].clone();
        assert_eq!(form.press(&up).map(|change| change.value), Some(Value::from(4)));
        assert!(!steps(&form)[1].works, "past the largest");
        assert!(form.press(&steps(&form)[1].clone()).is_none());
    }

    #[test]
    fn a_refused_value_goes_back_to_what_the_server_has_and_says_why() {
        let mut form = form(true);
        let rows = form.rows().into_iter().map(|(_, row)| row.clone()).collect::<Vec<_>>();
        let tint = rows[0].clone();
        let change = form.set(&tint, Value::from("#aa0000")).unwrap();
        assert_eq!(change.value, Value::from("#aa0000"));
        form.refuse("tint", "tint is a color such as #3a7bd5".into());
        assert_eq!(form.told(&tint), "");
        assert!(form.refused.contains_key("tint"));
        form.set(&tint, Value::from("#00aa00"));
        form.kept("tint");
        assert!(form.refused.is_empty());
        form.refuse("tint", "no".into());
        assert_eq!(form.told(&tint), "#00aa00", "back to what was kept");
    }

    #[test]
    fn a_page_for_administrators_is_not_shown_to_others() {
        let page = SettingsPage { id: "main".into(), title: "Hidden".into(), admin: true, ..Default::default() };
        let mut form = Form::open("guide", "main", false);
        form.arrived(page, Map::new(), &Here::default());
        assert!(form.rows().is_empty());
        assert!(form.note.is_some());
    }
}
