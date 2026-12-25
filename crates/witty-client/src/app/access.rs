//! Accessibility over the whole app: what is done to every screen as it is drawn, and what the system's caption and
//! description settings mean for the player.

use witty_scene::{Ease, Role};

use super::*;
use crate::habits::Subtitles;

/// The words a track that describes the picture says of itself.
const DESCRIBES: &str = "descri";

/// What has been said already of what changes by itself.
#[derive(Default)]
pub(super) struct Spoken {
    pub(super) toast: Option<String>,
    party: Option<(String, Vec<(String, String)>)>,
}

impl Client {
    /// The one way a change nobody here made is told: a notice that came up, somebody joining or leaving a party.
    pub(super) fn speak_new(&mut self, ask: &mut Ask) {
        let toast = self.toast.as_ref().map(|(words, ..)| words.clone());
        if toast != self.spoken.toast {
            if let Some(words) = &toast {
                ask.announce(words.clone());
            }
            self.spoken.toast = toast;
        }
        let party = self.party.others();
        if let (Some((room, now)), Some((before_room, before))) = (&party, &self.spoken.party)
            && room == before_room
        {
            let new = now.iter().filter(|(id, _)| !before.iter().any(|(old, _)| old == id));
            let gone = before.iter().filter(|(id, _)| !now.iter().any(|(there, _)| there == id));
            let mut said: Vec<String> = new.map(|(_, name)| format!("{name} joined the watch party")).collect();
            said.extend(gone.map(|(_, name)| format!("{name} left the watch party")));
            if !said.is_empty() {
                ask.announce(said.join(". "));
            }
        }
        self.spoken.party = party;
    }

    /// The titles the app's own screens go by inside, said as what they are when a screen reader comes to them.
    fn say_title(scene: &mut Scene) {
        const INSIDE: [&str; 16] = [
            "Who",
            "Pair",
            "Connect",
            "Servers",
            "Customize",
            "Settings",
            "PickColour",
            "PickFolder",
            "KeepSizes",
            "WittyMediaClient",
            "Player",
            "Photo",
            "Reader",
            "Book",
            "Comic",
            "Disc",
        ];
        if !INSIDE.contains(&scene.title.as_str()) {
            return;
        }
        let of = |role: Role| {
            let mut all = scene.nodes.iter().filter_map(|node| node.access.as_ref());
            all.find(|access| access.role == role && !access.label.is_empty()).map(|access| access.label.clone())
        };
        if let Some(words) = of(Role::Heading).or_else(|| of(Role::Alert)).or_else(|| of(Role::Status)) {
            scene.title = words;
        }
    }

    /// Names, chosen marks, solid panels, forced colours and lines made to fit, for any screen.
    pub(super) fn ease(&mut self, scene: &mut Scene, viewport: &Viewport, text: &mut Text) {
        let comfort = viewport.comfort;
        let ease =
            Ease { mark: self.theme.text, reduce_transparency: comfort.reduce_transparency, forced: comfort.forced };
        Self::say_title(scene);
        scene.ease(&ease, text);
    }

    /// Where the device asks for described sound or for captions, and nothing was chosen here, the film starts so.
    pub(super) fn access_apply(&mut self) {
        let Some(comfort) = self.viewport.as_ref().map(|viewport| viewport.comfort) else { return };
        let mut quiet = Ask::default();
        if comfort.described {
            let audio = self.audio_choices();
            let language = self.habits.audio.clone();
            let described = audio.iter().filter(|choice| choice.label.to_lowercase().contains(DESCRIBES));
            let in_mine = |choice: &&tracks::Choice| {
                choice.language.as_deref().zip(language.as_deref()).is_some_and(|(a, b)| crate::languages::same(a, b))
            };
            let found = described.clone().find(in_mine).or_else(|| described.clone().next());
            if let Some(choice) = found.filter(|choice| !choice.chosen && !choice.asks).cloned() {
                self.pick_track(Kind::Audio, Some(&choice), true, &mut quiet);
            }
        }
        if comfort.captions && self.habits.subtitles == Subtitles::Server {
            let subtitles = self.subtitle_choices();
            if subtitles.iter().any(|choice| choice.chosen) {
                return;
            }
            let audio = self.audio_choices();
            let heard = audio.iter().find(|choice| choice.chosen).and_then(|choice| choice.language.clone());
            let wanted = self.habits.recent_subtitles.first().cloned().or(heard);
            let found = wanted
                .and_then(|language| tracks::speaking(&subtitles, &language))
                .or_else(|| subtitles.iter().find(|choice| !choice.forced));
            if let Some(choice) = found.filter(|choice| !choice.asks).cloned() {
                self.pick_track(Kind::Subtitles, Some(&choice), true, &mut quiet);
            }
        }
    }
}
