//! The calls of the pages about how the app looks: colours, themes, the frame's layout, the menu, what an
//! administrator requires, and the server's logo.

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use witty_client_api::types::{
    AddThemeQuery, Colours, FormFactor, GetColoursQuery, GetMenuPersonalQuery, GetPlacementsQuery, PersonalChange,
    PersonalFor, PlacementsChange, ResetColoursQuery, ResetMenuPersonalQuery, ResetPlacementsQuery,
    SaveMenuPersonalQuery, SavePlacementsQuery, SetColoursQuery, ThemeMade,
};
use witty_screens::Personal;

use super::{Api, Failed};
use crate::looks::Appearance;
use crate::style::{Ask, Told, Where, hard_words};

/// JSON's object of something that is one.
fn object(value: &impl serde::Serialize) -> Map<String, Value> {
    match serde_json::to_value(value) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// The frame of everyone goes by the look, one's own by the kind of device.
fn place(at: &Where) -> (Option<FormFactor>, Option<String>) {
    match at.whose {
        PersonalFor::Everyone => (None, Some(at.look.clone())),
        _ => (Some(at.form), None),
    }
}

impl Api {
    fn appearance(&self) -> Result<Appearance, Failed> {
        self.attempt(async |client| {
            let list = client.list_looks().await?;
            Ok(Appearance { list, themes: client.list_themes().await?.themes })
        })
    }

    /// What an address the generated calls only name answers, read as what it should be.
    fn read_as<T: DeserializeOwned>(&self, path: Result<String, Failed>) -> Result<T, Failed> {
        let bytes = self.exchange_raw(ureq::http::Request::get(path?), bytes::Bytes::new())?;
        serde_json::from_slice(&bytes).map_err(|error| {
            log::warn!("An answer that can't be read: {error}");
            Failed {
                words: "The server's answer can't be read. The server or this app may need an update.".into(),
                status: 0,
                code: String::new(),
                field: None,
                current: None,
            }
        })
    }

    pub(super) fn style(&self, ask: &Ask) -> Result<Told, Failed> {
        let done = match ask {
            Ask::Colours(whose) => {
                let query = GetColoursQuery { r#for: *whose, module: None };
                let colours = self.attempt(async |client| client.get_colours(&query).await)?.colours;
                let texts = colours.into_iter().filter_map(|(token, colour)| Some((token, colour.as_str()?.to_owned())));
                return Ok(Told::Colours(texts.collect(), Box::new(self.appearance()?)));
            }
            Ask::SetColours(whose, colours) => {
                let query = SetColoursQuery { r#for: *whose, module: None };
                let body = Colours { colours: object(colours) };
                let set = self.attempt(async |client| client.set_colours(&query, &body).await)?;
                let words = set.warnings.iter().filter_map(|one| {
                    let text = |name: &str| one.get(name)?.as_str();
                    let number = |name: &str| one.get(name)?.as_f64();
                    Some(hard_words(text("text")?, text("surface")?, number("ratio")?, number("need")?))
                });
                return Ok(Told::ColoursSet(words.collect()));
            }
            Ask::ResetColours(whose) => {
                let query = ResetColoursQuery { r#for: *whose, module: None };
                self.attempt(async |client| client.reset_colours(&query).await)
            }
            Ask::Make(whose, made) => {
                let body = ThemeMade { r#for: *whose, theme: object(made), scale: None };
                let theme = self.attempt(async |client| client.make_theme(&body).await)?;
                return Ok(Told::Theme(Box::new(theme)));
            }
            Ask::Bring(whose, name, data) => {
                let query = AddThemeQuery { r#for: *whose, name: Some(name.clone()) };
                let theme =
                    self.attempt(async |client| client.add_theme(&query, "application/zip", data.clone()).await)?;
                return Ok(Told::Theme(Box::new(theme)));
            }
            Ask::Delete(id) => self.attempt(async |client| client.delete_theme(id).await),
            Ask::Regions(form) => {
                let query = GetPlacementsQuery { form_factor: *form };
                let path = self.attempt(async |client| client.get_placements_path(&query));
                return self.read_as(path).map(|regions| Told::Regions(Box::new(regions)));
            }
            Ask::SaveRegions(at, placements) => {
                let (form_factor, look) = place(at);
                let query = SavePlacementsQuery { r#for: at.whose, form_factor, look };
                let body = PlacementsChange { placements: object(placements) };
                self.attempt(async |client| client.save_placements(&query, &body).await)
            }
            Ask::ResetRegions(at) => {
                let (form_factor, look) = place(at);
                let query = ResetPlacementsQuery { r#for: at.whose, form_factor, look };
                self.attempt(async |client| client.reset_placements(&query).await)
            }
            Ask::Menu(whose) => {
                let query = GetMenuPersonalQuery { r#for: *whose, form_factor: None };
                let path = self.attempt(async |client| client.get_menu_personal_path(&query));
                return self.read_as::<Personal>(path).map(|personal| Told::Menu(Box::new(personal)));
            }
            Ask::SaveMenu(whose, personal) => {
                let query = SaveMenuPersonalQuery { r#for: *whose, form_factor: None };
                let body = PersonalChange { personal: object(personal) };
                self.attempt(async |client| client.save_menu_personal(&query, &body).await)
            }
            Ask::ResetMenu(whose) => {
                let query = ResetMenuPersonalQuery { r#for: *whose, form_factor: None };
                self.attempt(async |client| client.reset_menu_personal(&query).await)
            }
            Ask::Policy => {
                let path = self.attempt(async |client| client.get_look_policy_path());
                let policy = self.read_as(path)?;
                let people = self.attempt(async |client| client.list_accounts().await)?.accounts;
                return Ok(Told::Policy(Box::new(policy), Box::new(self.appearance()?), people));
            }
            Ask::SavePolicy(policy) => self.attempt(async |client| client.set_look_policy(policy).await),
            Ask::Logo(kind, data) => {
                self.attempt(async |client| client.upload_server_logo(kind, data.clone()).await)
            }
            Ask::NoLogo => self.attempt(async |client| client.remove_server_logo().await),
        };
        done.map(|()| Told::Done)
    }
}
