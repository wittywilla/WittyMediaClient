//! The first time somebody uses the app on a server: which look, then which theme, each drawn as it would be on this
//! device. Asked once on a device, and not of somebody who chose before. What an administrator requires isn't asked.

use std::sync::Arc;

use witty_client_api::types::{FormFactor, LookChoice, LookList, PersonalFor};
use witty_scene::Scene;

use crate::looks::{self, Appearance, Sample, Scope, Trial};

/// One of the drawings: what it is of, what the server sent for it, and it made small.
#[derive(Debug)]
struct Shown {
    choice: LookChoice,
    /// Gone once it's drawn: there may be many of them.
    sample: Option<Box<Sample>>,
    scene: Option<Arc<Scene>>,
}

/// What is picked so far.
#[derive(Debug)]
pub struct First {
    pub there: Appearance,
    pub look: String,
    /// `None`: the look's own.
    pub theme: Option<String>,
    form: FormFactor,
    shown: Vec<Shown>,
}

/// Whether there is something to ask: the person never chose, and may.
pub fn asks(there: &Appearance) -> bool {
    let LookList { chosen, required_theme, .. } = &there.list;
    !chosen.iter().any(|chosen| chosen.r#for == PersonalFor::Me)
        && (picks_look(&there.list) || required_theme.is_none() && there.themes.len() > 1)
}

/// Whether there is more than one look to pick from.
pub fn picks_look(list: &LookList) -> bool {
    list.required_look.is_none() && list.looks.iter().filter(|look| look.allowed).count() > 1
}

impl First {
    /// `look`: the one the server draws with now.
    pub fn new(there: Appearance, look: &str, form: FormFactor) -> Self {
        let theme = looks::theme(&there.list, look, form);
        let mut first = Self { there, look: look.to_owned(), theme, form, shown: Vec::new() };
        first.theme = first.theme.take().filter(|theme| first.own().as_deref() != Some(theme));
        first
    }

    /// The theme the look brings.
    fn own(&self) -> Option<String> {
        looks::info(&self.there.list, &self.look).and_then(|info| info.theme.clone())
    }

    pub fn picks_theme(&self) -> bool {
        self.there.list.required_theme.is_none() && self.there.themes.len() > 1
    }

    /// The theme that is worn with what is picked.
    pub fn worn(&self) -> Option<String> {
        let required = self.there.list.required_theme.as_ref().map(|required| required.value.clone());
        required.or_else(|| self.theme.clone()).or_else(|| self.own())
    }

    /// Another look is worn in its own theme, until one is picked.
    pub fn pick_look(&mut self, look: String) {
        if self.look != look {
            (self.look, self.theme) = (look, None);
        }
    }

    pub fn pick_theme(&mut self, theme: String) {
        self.theme = Some(theme).filter(|theme| self.own().as_ref() != Some(theme));
    }

    fn choice(&self, look: &str, theme: Option<String>) -> LookChoice {
        LookChoice { theme, ..Appearance::choose_look(Scope { whose: PersonalFor::Me, device: None }, look) }
    }

    /// What is kept: for every device, as the other ones have nothing chosen either.
    pub fn picked(&self) -> LookChoice {
        self.choice(&self.look, self.theme.clone())
    }

    fn look_card(&self, look: &str) -> LookChoice {
        let required = self.there.list.required_theme.as_ref().map(|required| required.value.clone());
        self.choice(look, required)
    }

    fn theme_card(&self, theme: &str) -> LookChoice {
        self.choice(&self.look, Some(theme.to_owned()))
    }

    fn drawing(&self, choice: &LookChoice) -> Option<Arc<Scene>> {
        self.shown.iter().find(|shown| shown.choice == *choice).and_then(|shown| shown.scene.clone())
    }

    /// A look in its own theme.
    pub fn of_look(&self, look: &str) -> Option<Arc<Scene>> {
        self.drawing(&self.look_card(look))
    }

    /// The look that is picked, in a theme.
    pub fn of_theme(&self, theme: &str) -> Option<Arc<Scene>> {
        self.drawing(&self.theme_card(theme))
    }

    /// The next drawing to ask the server for, on the page of the looks or the one of the themes. One at a time, so
    /// that a small server isn't asked for all of them at once.
    pub fn next(&self, themes: bool) -> Option<Trial> {
        let wanted: Vec<LookChoice> = if themes {
            self.there.themes.iter().map(|theme| self.theme_card(&theme.id)).collect()
        } else {
            let looks = self.there.list.looks.iter().filter(|look| look.allowed);
            looks.map(|look| self.look_card(&look.id)).collect()
        };
        let missing = wanted.into_iter().find(|choice| !self.shown.iter().any(|shown| shown.choice == *choice))?;
        Some(self.there.trial(missing, self.form))
    }

    /// A drawing came, or (`None`) couldn't be made: then its card has only words.
    pub fn came(&mut self, choice: LookChoice, sample: Option<Box<Sample>>) {
        if !self.shown.iter().any(|shown| shown.choice == choice) {
            self.shown.push(Shown { choice, sample, scene: None });
        }
    }

    /// Makes the ones that came small.
    pub fn draw(&mut self, mut draw: impl FnMut(&Sample) -> Scene) {
        for shown in &mut self.shown {
            if let Some(sample) = shown.sample.take() {
                shown.scene = Some(Arc::new(draw(&sample)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there(chosen: &serde_json::Value, look: Option<&str>, theme: Option<&str>) -> Appearance {
        let required =
            |value: Option<&str>| value.map(|value| serde_json::json!({"value": value, "scope": "everyone"}));
        let list = serde_json::from_value(serde_json::json!({
            "looks": [
                {"id": "one", "name": "One", "tagline": "", "icon": "", "allowed": true, "theme": "dawn"},
                {"id": "two", "name": "Two", "tagline": "", "icon": "", "allowed": true, "theme": "dusk"},
            ],
            "chosen": chosen, "requiredLook": required(look), "requiredTheme": required(theme),
        }))
        .unwrap();
        let theme = |id: &str| {
            serde_json::from_value(serde_json::json!({"id": id, "name": id, "scheme": "dark", "builtin": true,
                "own": false, "size": 0, "design": {}}))
            .unwrap()
        };
        Appearance { list, themes: vec![theme("dawn"), theme("dusk")] }
    }

    #[test]
    fn who_chose_before_or_may_not_choose_is_not_asked() {
        let none = serde_json::json!([]);
        assert!(asks(&there(&none, None, None)));
        assert!(asks(&there(&none, Some("one"), None)), "a theme is left to pick");
        assert!(asks(&there(&none, None, Some("dawn"))), "a look is left to pick");
        assert!(!asks(&there(&none, Some("one"), Some("dawn"))));
        assert!(!asks(&there(&serde_json::json!([{"for": "me", "look": "two"}]), None, None)));
        assert!(asks(&there(&serde_json::json!([{"for": "everyone", "look": "two"}]), None, None)));
    }

    #[test]
    fn another_look_is_in_its_own_theme_and_each_drawing_is_asked_for_once() {
        let mut first = First::new(there(&serde_json::json!([]), None, None), "one", FormFactor::Desktop);
        assert_eq!((first.theme.clone(), first.worn().as_deref()), (None, Some("dawn")));
        first.pick_theme("dusk".into());
        first.pick_look("two".into());
        assert_eq!((first.theme.clone(), first.worn().as_deref()), (None, Some("dusk")));
        first.pick_theme("dawn".into());
        assert_eq!(first.picked().theme.as_deref(), Some("dawn"));
        assert_eq!(first.picked().form_factor, None);

        let mut asked = Vec::new();
        while let Some(trial) = first.next(false) {
            asked.push(trial.choice.look.clone());
            first.came(trial.choice, None);
        }
        assert_eq!(asked, ["one", "two"]);
        while let Some(trial) = first.next(true) {
            asked.push(trial.theme.clone().unwrap());
            first.came(trial.choice, None);
        }
        assert_eq!(asked[2..], ["dawn", "dusk"]);
    }
}
