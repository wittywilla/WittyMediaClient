// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! A module's settings (`getModuleSettings`, `saveModuleSettings`). The server answers one scope at a time, each with
//! the schema of its settings and the pages they are laid out on; an administrator's screen has both scopes on it.
//! What comes is turned into the rows the app draws ([`witty_screens::SettingsPage`]). A secret is never sent here,
//! only whether one is set.

use std::collections::BTreeMap;
use std::time::Instant;

use serde_json::{Map, Value};
use witty_client_api::types::{
    GetModuleSettingsQuery, ModuleSettings, ModuleSettingsChange, ModuleSettingsScope, SaveModuleSettingsQuery,
};
use witty_screens::{EnumOption, SettingRow, SettingsGroup, SettingsPage};

use super::Api;

/// A settings page and what it holds.
#[derive(Debug, Default)]
pub struct Loaded {
    pub page: SettingsPage,
    pub values: Map<String, Value>,
    /// What a choice's words stand for, by row: a choice that is a number is sent back as a number.
    pub choices: BTreeMap<String, Vec<(String, Value)>>,
}

impl Api {
    /// A module's settings page: the account's own settings, and for an administrator the server's too.
    pub fn module_settings(&self, module: &str, page: &str) -> Result<Loaded, String> {
        let mut out = Loaded::default();
        out.page.id = page.to_owned();
        let person = self.module_sheet(module, ModuleSettingsScope::Person)?;
        add(&mut out, &person, "profile");
        if self.admin() {
            let server = self.module_sheet(module, ModuleSettingsScope::Server)?;
            add(&mut out, &server, "server");
        }
        if out.page.title.is_empty() {
            out.page.title = "Settings".into();
        }
        Ok(out)
    }

    /// The account's own settings of a module, every one with its default.
    pub fn own_settings(&self, module: &str) -> Result<Map<String, Value>, String> {
        Ok(self.module_sheet(module, ModuleSettingsScope::Person)?.values)
    }

    fn module_sheet(&self, module: &str, scope: ModuleSettingsScope) -> Result<ModuleSettings, String> {
        let query = GetModuleSettingsQuery { scope };
        self.call(async |client| client.get_module_settings(module, &query).await)
    }

    /// Whether a module has anything for this person to set: their own, and for an administrator the server's too.
    /// One not answered by `until` is taken to have nothing.
    pub fn module_sets(&self, module: &str, until: Instant) -> bool {
        let filled = |sheet: ModuleSettings| {
            let properties = sheet.page.get("schema").and_then(|schema| schema["properties"].as_object());
            let pages = sheet.page.get("pages").and_then(Value::as_array);
            properties.is_some_and(|properties| !properties.is_empty())
                || pages.into_iter().flatten().any(|page| page["notes"].as_array().is_some_and(|notes| !notes.is_empty()))
        };
        let scopes = [Some(ModuleSettingsScope::Person), self.admin().then_some(ModuleSettingsScope::Server)];
        scopes.into_iter().flatten().any(|scope| {
            let (query, left) = (GetModuleSettingsQuery { scope }, until.saturating_duration_since(Instant::now()));
            let sheet = self.attempt_within(left, async |client| client.get_module_settings(module, &query).await);
            !left.is_zero() && sheet.is_ok_and(filled)
        })
    }

    /// Keeps one value of the server's (`server`) or of this account's. A device's values are never sent.
    pub fn keep_setting(&self, module: &str, scope: &str, key: &str, value: &Value) -> Result<(), String> {
        let scope = if scope == "server" { ModuleSettingsScope::Server } else { ModuleSettingsScope::Person };
        let query = SaveModuleSettingsQuery { scope };
        let body = ModuleSettingsChange { values: Map::from_iter([(key.to_owned(), value.clone())]) };
        self.call(async |client| client.save_module_settings(module, &query, &body).await).map(drop)
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// A value as a row shows it.
fn written(value: &Value) -> String {
    value.as_str().map_or_else(|| if value.is_null() { String::new() } else { value.to_string() }, str::to_owned)
}

/// The values a setting may have, each with what is read for it.
fn options(property: &Value) -> Vec<(Value, String)> {
    let label = |value: &Value| {
        let written = written(value);
        property["x-witty-enum-labels"][&written].as_str().map_or(written, str::to_owned)
    };
    if let Some(all) = property["enum"].as_array() {
        return all.iter().map(|value| (value.clone(), label(value))).collect();
    }
    let titled = property["oneOf"].as_array().into_iter().flatten().filter(|one| one.get("const").is_some());
    titled
        .map(|one| {
            let title = text(one, "title");
            (one["const"].clone(), if title.is_empty() { written(&one["const"]) } else { title.to_owned() })
        })
        .collect()
}

/// The type of a setting, which may also be null.
fn type_of(property: &Value) -> &str {
    match &property["type"] {
        Value::Array(types) => types.iter().filter_map(Value::as_str).find(|one| *one != "null").unwrap_or_default(),
        one => one.as_str().unwrap_or_default(),
    }
}

/// One setting as a row, or none for one no control here holds (an object, a list of objects): its module has a page
/// of its own for that.
fn row(key: &str, property: &Value, value: Option<&Value>, scope: &str) -> Option<SettingRow> {
    let title = text(property, "title");
    let mut row = SettingRow {
        key: key.to_owned(),
        label: if title.is_empty() { key } else { title }.to_owned(),
        help: text(property, "description").to_owned(),
        // A module's schema says person or server; a value a device keeps for itself says so too.
        scope: if property["x-witty-scope"] == "device" { "device" } else { scope }.to_owned(),
        default: property.get("default").filter(|value| !value.is_null()).cloned(),
        min: property["minimum"].as_i64(),
        max: property["maximum"].as_i64(),
        max_length: property["maxLength"].as_u64().and_then(|most| usize::try_from(most).ok()).unwrap_or_default(),
        ..SettingRow::default()
    };
    let choices = options(property);
    let whole = |value: Option<&Value>| value.is_none_or(|value| value.is_null() || value.as_i64().is_some());
    row.kind = if property["x-witty-secret"] == true || property["writeOnly"] == true {
        "secret"
    } else if !choices.is_empty() {
        row.options = choices
            .iter()
            .map(|(value, label)| EnumOption { value: written(value), label: label.clone(), ..EnumOption::default() })
            .collect();
        row.default = row.default.map(|value| Value::String(written(&value)));
        "enum"
    } else {
        match type_of(property) {
            "boolean" => "bool",
            "integer" => "int",
            "number" if whole(value) && whole(row.default.as_ref()) => "int",
            "number" => "info",
            "string" if text(property, "format") == "folder" => "folder",
            "string" if matches!(text(property, "format"), "color" | "colour") => "colour",
            "string" => "string",
            // A list of words is shown, not changed: the app has no field of several lines.
            "array" if type_of(&property["items"]) == "string" => "info",
            _ => return None,
        }
    }
    .to_owned();
    Some(row)
}

/// Puts one scope's half onto the page.
fn add(out: &mut Loaded, sheet: &ModuleSettings, scope: &str) {
    let pages = sheet.page.get("pages").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    // A setting that names no page is on the first, and a module with no pages has one.
    let first = pages.first().map_or("", |page| text(page, "id"));
    let wanted = out.page.id.clone();
    if let Some(page) = pages.iter().find(|page| text(page, "id") == wanted) {
        if out.page.title.is_empty() {
            out.page.title = text(page, "title").to_owned();
        }
        out.page.admin |= page["admin"] == true;
        for (at, note) in page["notes"].as_array().into_iter().flatten().enumerate() {
            let key = format!("note:{at}");
            if out.values.contains_key(&key) {
                continue;
            }
            out.values.insert(key.clone(), Value::String(text(note, "text").to_owned()));
            let label = text(note, "label").to_owned();
            let row = SettingRow { kind: "info".into(), key, label, ..SettingRow::default() };
            put(&mut out.page.groups, "", row);
        }
    }
    let schema = sheet.page.get("schema").unwrap_or(&Value::Null);
    for (key, property) in schema["properties"].as_object().into_iter().flatten() {
        let on = property["x-witty-page"].as_str().unwrap_or(first);
        if !pages.is_empty() && on != wanted {
            continue;
        }
        let value = sheet.values.get(key);
        let Some(row) = row(key, property, value, scope) else { continue };
        match row.kind.as_str() {
            "secret" => {
                let set = sheet.set.iter().any(|one| one == key);
                out.values.insert(key.clone(), Value::Bool(set));
            }
            "enum" => {
                let all = options(property);
                out.choices.insert(key.clone(), all.iter().map(|(value, _)| (written(value), value.clone())).collect());
                if let Some(value) = value {
                    out.values.insert(key.clone(), Value::String(written(value)));
                }
            }
            "info" => {
                let words = value.and_then(Value::as_array).map_or_else(
                    || value.map(written).unwrap_or_default(),
                    |all| all.iter().map(written).collect::<Vec<_>>().join(", "),
                );
                out.values.insert(key.clone(), Value::String(words));
            }
            _ => {
                if let Some(value) = value.filter(|value| !value.is_null()) {
                    out.values.insert(key.clone(), value.clone());
                }
            }
        }
        put(&mut out.page.groups, text(property, "x-witty-group"), row);
    }
}

/// Puts a row into the group of this title, making it where it first appears.
fn put(groups: &mut Vec<SettingsGroup>, title: &str, row: SettingRow) {
    match groups.iter_mut().find(|group| group.title == title) {
        Some(group) => group.rows.push(row),
        None => groups.push(SettingsGroup { title: title.to_owned(), rows: vec![row], ..SettingsGroup::default() }),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn sheet(properties: Value, values: Value, set: &[&str]) -> ModuleSettings {
        let page = json!({
            "schema": {"type": "object", "properties": properties},
            "pages": [{"id": "main", "title": "Made up"}],
        });
        ModuleSettings {
            page: page.as_object().cloned().unwrap_or_default(),
            values: values.as_object().cloned().unwrap_or_default(),
            set: set.iter().map(|one| (*one).to_owned()).collect(),
        }
    }

    #[test]
    fn a_secret_only_says_whether_it_is_set_and_a_numbered_choice_keeps_its_number() {
        let mut out = Loaded::default();
        out.page.id = "main".into();
        let properties = json!({
            "key": {"type": "string", "x-witty-secret": true},
            "size": {"type": "integer", "enum": [1, 2], "default": 1},
        });
        add(&mut out, &sheet(properties, json!({"size": 2}), &["key"]), "server");
        assert_eq!(out.values["key"], json!(true));
        assert_eq!(out.values["size"], json!("2"));
        assert_eq!(out.choices["size"][1], ("2".to_owned(), json!(2)));
        assert!(out.page.groups.iter().flat_map(|group| &group.rows).all(|row| row.scope == "server"));
    }

    #[test]
    fn a_setting_of_another_page_is_not_on_this_one() {
        let mut out = Loaded::default();
        out.page.id = "main".into();
        let properties = json!({"here": {"type": "boolean"}, "there": {"type": "boolean", "x-witty-page": "other"}});
        add(&mut out, &sheet(properties, json!({}), &[]), "profile");
        let keys: Vec<_> = out.page.groups.iter().flat_map(|group| &group.rows).map(|row| row.key.as_str()).collect();
        assert_eq!(keys, ["here"]);
    }
}
