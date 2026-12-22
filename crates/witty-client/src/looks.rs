//! The look and the theme the server has for this person: which are in force on this kind of device, and what choosing
//! another asks for. The look comes drawn into every page and the menu; the theme's colours, corners and weights are
//! read here, by the same rules the server reads them with.

use witty_client_api::types::{FormFactor, LookChoice, LookChosen, LookInfo, LookList, PersonalFor, ThemeSummary};
use witty_screens::{Document, Menu};

/// What there is to choose from, and what is chosen.
#[derive(Clone, Debug)]
pub struct Appearance {
    pub list: LookList,
    pub themes: Vec<ThemeSummary>,
}

/// Whom a choice is for, and where: on one kind of device, or (`None`) on every device that has no choice of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    pub whose: PersonalFor,
    pub device: Option<FormFactor>,
}

/// A look and theme to be tried on.
#[derive(Clone, Debug, PartialEq)]
pub struct Trial {
    pub choice: LookChoice,
    /// The theme it is worn in: the one chosen, or the look's own.
    pub theme: Option<String>,
    pub form: FormFactor,
    /// The window it is drawn for. The app fills it in.
    pub size: (f32, f32),
}

/// What a trial looks like: a page and a menu with made-up titles, and the colours.
#[derive(Debug)]
pub struct Sample {
    pub document: Document,
    pub menu: Menu,
    pub theme: witty_screens::scene::Theme,
}

/// The choice kept for exactly this.
pub fn kept(list: &LookList, scope: Scope) -> Option<&LookChosen> {
    list.chosen.iter().find(|chosen| chosen.r#for == scope.whose && chosen.form_factor == scope.device)
}

/// The choice that counts on a device: the one for its kind, then the one for every kind.
fn counts(list: &LookList, whose: PersonalFor, form: FormFactor) -> Option<&LookChosen> {
    kept(list, Scope { whose, device: Some(form) }).or_else(|| kept(list, Scope { whose, device: None }))
}

pub fn info<'a>(list: &'a LookList, look: &str) -> Option<&'a LookInfo> {
    list.looks.iter().find(|info| info.id == look)
}

/// The theme in force on this kind of device, where `look` is the look the server drew with: the one an administrator
/// requires, the one chosen together with the look, or the look's own. `None` when the server knows no such look.
pub fn theme(list: &LookList, look: &str, form: FormFactor) -> Option<String> {
    if let Some(required) = &list.required_theme {
        return Some(required.value.clone());
    }
    [PersonalFor::Me, PersonalFor::Everyone]
        .into_iter()
        .filter_map(|whose| counts(list, whose, form))
        .find(|chosen| chosen.look == look)
        .and_then(|chosen| chosen.theme.clone())
        .or_else(|| info(list, look).and_then(|info| info.theme.clone()))
        .filter(|theme| !theme.is_empty())
}

impl Appearance {
    /// The look a scope has, or the one in force when it has none.
    pub fn look<'a>(&'a self, scope: Scope, in_force: &'a str) -> &'a str {
        kept(&self.list, scope).map_or(in_force, |chosen| &chosen.look)
    }

    /// Whether a look may be chosen for a scope. What is required of a person doesn't bind what an administrator picks
    /// for everyone.
    pub fn may_look(&self, scope: Scope, look: &LookInfo) -> bool {
        look.allowed || scope.whose == PersonalFor::Everyone && self.list.required_look.is_some()
    }

    pub fn may_theme(&self, scope: Scope, theme: Option<&str>) -> bool {
        let required = self.list.required_theme.as_ref().filter(|_| scope.whose == PersonalFor::Me);
        required.is_none_or(|required| theme == Some(&required.value))
    }

    /// Another look, in its own theme.
    pub fn choose_look(scope: Scope, look: &str) -> LookChoice {
        LookChoice { look: look.to_owned(), theme: None, r#for: scope.whose, form_factor: scope.device }
    }

    /// Another theme, or (`None`) the look's own, in the look the scope has.
    pub fn choose_theme(&self, scope: Scope, in_force: &str, theme: Option<String>) -> LookChoice {
        LookChoice { theme, ..Self::choose_look(scope, self.look(scope, in_force)) }
    }

    /// A choice as it is tried on. `form` is what this device is.
    pub fn trial(&self, choice: LookChoice, form: FormFactor) -> Trial {
        let own = || info(&self.list, &choice.look).and_then(|info| info.theme.clone());
        let theme = choice.theme.clone().or_else(own).filter(|theme| !theme.is_empty());
        Trial { form: choice.form_factor.unwrap_or(form), theme, choice, size: (0.0, 0.0) }
    }
}

/// The theme to wear on a device that is dark or light: the chosen one when it is that, else the plainest one that is.
pub fn by_light(themes: &[ThemeSummary], chosen: &str, dark: bool) -> String {
    let wanted = if dark { "dark" } else { "light" };
    let fits = |theme: &&ThemeSummary| theme.scheme == wanted;
    let named = |id: &str| themes.iter().filter(fits).find(|theme| theme.id == id);
    named(chosen)
        .or_else(|| named(if dark { "witty" } else { "light" }))
        .or_else(|| themes.iter().filter(fits).find(|theme| theme.builtin))
        .map_or_else(|| chosen.to_owned(), |theme| theme.id.clone())
}

/// The colour a theme is told by: its accent.
pub fn accent(theme: &ThemeSummary) -> Option<&str> {
    theme.design.get("colors")?.get("accent")?.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(chosen: serde_json::Value, required: Option<&str>) -> LookList {
        serde_json::from_value(serde_json::json!({
            "looks": [
                {"id": "one", "name": "One", "tagline": "", "icon": "", "allowed": true, "theme": "dawn"},
                {"id": "two", "name": "Two", "tagline": "", "icon": "", "allowed": true, "theme": "dusk"},
            ],
            "chosen": chosen,
            "requiredTheme": required.map(|value| serde_json::json!({"value": value, "scope": "everyone"})),
        }))
        .unwrap()
    }

    #[test]
    fn the_theme_is_the_required_one_then_the_one_chosen_with_the_look_then_the_looks_own() {
        let chosen = serde_json::json!([
            {"for": "everyone", "look": "two", "theme": "noon"},
            {"for": "me", "look": "one"},
            {"for": "me", "formFactor": "tv", "look": "one", "theme": "midnight"},
        ]);
        let both = list(chosen.clone(), None);
        assert_eq!(theme(&both, "one", FormFactor::Tv).as_deref(), Some("midnight"));
        assert_eq!(theme(&both, "one", FormFactor::Desktop).as_deref(), Some("dawn"));
        // The server drew its own look, since the person's isn't allowed any more: that choice's theme goes with it.
        assert_eq!(theme(&both, "two", FormFactor::Tv).as_deref(), Some("noon"));
        assert_eq!(theme(&both, "gone", FormFactor::Tv), None);
        assert_eq!(theme(&list(chosen, Some("noon")), "one", FormFactor::Tv).as_deref(), Some("noon"));
    }

    #[test]
    fn a_theme_is_chosen_with_the_look_the_scope_has() {
        let list = list(serde_json::json!([{"for": "everyone", "look": "two"}]), None);
        let there = Appearance { list, themes: Vec::new() };
        let scope = |whose| Scope { whose, device: None };
        let choice = there.choose_theme(scope(PersonalFor::Everyone), "one", Some("noon".into()));
        assert_eq!((choice.look.as_str(), choice.theme.as_deref()), ("two", Some("noon")));
        assert_eq!(there.choose_theme(scope(PersonalFor::Me), "one", None).look, "one");
    }
}
