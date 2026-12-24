//! The profile's content filters, and what a title marks for a copy or a disc. What is done with them is in
//! `crate::video::filters`.

use witty_client_api::types::{PlaybackFilter, Preferences, PreferencesChange};

use super::Api;
use crate::video::filters::{self, Rule, Rules};

impl Api {
    /// The profile's content filters, as they were last read.
    pub fn filters(&self) -> Rules {
        *self.filters.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn filters_are(&self, rules: Rules) {
        *self.filters.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = rules;
    }

    /// The profile's own choices, its content filters among them. When they can't be read, a grown-up's filters stay as
    /// they were known; anyone else's aren't known any more, and every marked part is skipped.
    pub fn preferences(&self) -> Result<Preferences, String> {
        let read = self.call(async |client| client.get_my_preferences().await);
        match &read {
            Ok(kept) => self.filters_are(Rules::of(&kept.content_filters)),
            Err(problem) => {
                log::warn!("The content filters weren't read: {problem}");
                if !self.grown_up() {
                    self.filters_are(Rules::Unread);
                }
            }
        }
        read
    }

    /// Changes one kind of the profile's own filters.
    pub fn change_filter(&self, kind: usize, rule: Rule) -> Result<(), String> {
        let change = PreferencesChange { content_filters: Some(filters::change(kind, rule)), ..Default::default() };
        let kept = self.call(async |client| client.change_my_preferences(&change).await)?;
        self.filters_are(Rules::of(&kept.content_filters));
        Ok(())
    }

    /// What a title marks. The server only says it to whoever starts the title, so it is started, and ended at once.
    pub fn marks(&self, item: &str) -> Result<Vec<PlaybackFilter>, String> {
        let body = Self::playing(true);
        let playback = self.call(async |client| client.start_playback(item, &body).await)?;
        if let Err(problem) = self.stop(&playback.id) {
            log::info!("The server didn't hear that asking is over: {problem}");
        }
        // The part's words would tell what was hidden: they aren't kept.
        let bare = |mark: PlaybackFilter| PlaybackFilter { label: None, ..mark };
        Ok(playback.filters.unwrap_or_default().into_iter().map(bare).collect())
    }

    /// Whether starting an episode uses up one of the day's. Not knowing counts as yes.
    pub fn counts_episodes(&self) -> bool {
        self.limits().map_or(true, |limits| {
            limits.time.is_some_and(|time| time.episodes_a_day.is_some_and(|most| most > 0))
        })
    }

    /// Whether a title has parts this profile's filters hide or silence.
    pub fn hides_part_of(&self, item: &str) -> Result<bool, String> {
        if self.preferences().is_ok() && !self.filters().hides() {
            return Ok(false);
        }
        Ok(filters::hides_any(Some(&self.marks(item)?), &self.filters()))
    }
}
