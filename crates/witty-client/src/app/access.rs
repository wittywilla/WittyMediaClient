//! Accessibility over the whole app: what is done to every screen as it is drawn, and what the system's caption and
//! description settings mean for the player.

use witty_scene::Ease;

use super::*;
use crate::habits::Subtitles;

/// The words a track that describes the picture says of itself.
const DESCRIBES: &str = "descri";

impl Client {
    /// Names, chosen marks, solid panels, forced colours and lines made to fit, for any screen.
    pub(super) fn ease(&mut self, scene: &mut Scene, viewport: &Viewport, text: &mut Text) {
        let comfort = viewport.comfort;
        let ease = Ease {
            mark: self.theme.text,
            reduce_transparency: comfort.reduce_transparency,
            forced: comfort.forced,
        };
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
