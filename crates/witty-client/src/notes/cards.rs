//! The cards in the corner, where the system shows no notice: one at a time, several alike as one.

use std::time::{Duration, Instant};

use super::system::{Action, Button};
use super::{Note, over};

/// How long one stays.
const STAYS: Duration = Duration::from_secs(12);
/// The most that wait their turn. The rest are in the list.
const MOST: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub ids: Vec<i64>,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub page: Option<String>,
    pub actions: Vec<Button>,
    pub urgent: bool,
    pub expires: Option<String>,
    /// Set when it is first drawn.
    pub until: Option<Instant>,
}

#[derive(Default)]
pub struct Cards {
    waiting: Vec<Card>,
    /// The front one is on the screen.
    drawn: bool,
}

/// What several alike are called.
fn several(kind: &str, count: usize) -> String {
    let what = match kind {
        "episodes" => "new episodes",
        "titles" => "new titles",
        "invites" => "invitations",
        "signins" => "new sign-ins",
        "recordings" => "recording updates",
        "requests" => "updates on wishes",
        "modules" => "module updates",
        "scans" => "failed scans",
        _ => "new notifications",
    };
    format!("{count} {what}")
}

impl Cards {
    pub fn offer(&mut self, fresh: &[Note]) {
        for note in fresh {
            if note.show == "quiet" || note.show == "list" {
                continue;
            }
            // The same one again takes the place of what was there.
            self.withdraw(note.id);
            // Who asks to come in is said by itself, never counted in with others.
            let alone = |page: Option<&str>| super::is_invited(page);
            // Nor what matters: it keeps its own words, over a film too, and isn't counted as "finished".
            let matters = note.matters();
            let like = |card: &&mut Card| {
                card.kind == note.kind
                    && !matters
                    && !card.urgent
                    && !alone(card.page.as_deref())
                    && !alone(note.page())
            };
            if let Some(card) = self.waiting.iter_mut().find(like) {
                if card.ids.len() == 1 {
                    card.body = card.title.clone();
                }
                card.ids.push(note.id);
                card.body = format!("{}, {}", card.body, note.title);
                card.title = several(&card.kind, card.ids.len());
                (card.page, card.until) = (Some("/notifications".into()), None);
                card.actions.retain(|one| one.action == Action::Later);
                card.actions.insert(0, Button { action: Action::Open, label: "Open".into(), item: None, answer: None });
                continue;
            }
            if self.waiting.len() < MOST {
                self.waiting.push(Card {
                    ids: vec![note.id],
                    kind: note.kind.clone(),
                    title: note.title.clone(),
                    body: note.body.clone().unwrap_or_default(),
                    page: note.page().map(str::to_owned),
                    actions: note.actions.clone(),
                    expires: note.expires_at.clone(),
                    urgent: matters,
                    until: None,
                });
            }
        }
    }

    /// Drops what mustn't be over a film: it waits in the list.
    pub fn during_film(&mut self) {
        self.waiting.retain(|card| card.urgent);
    }

    /// The one to draw now.
    pub fn show(&mut self) -> Option<(&Card, bool)> {
        self.waiting.retain(|card| !over(card.expires.as_deref()));
        let first = !std::mem::replace(&mut self.drawn, !self.waiting.is_empty());
        let card = self.waiting.first_mut()?;
        card.until.get_or_insert_with(|| Instant::now() + STAYS);
        Some((card, first))
    }

    pub fn showing(&self) -> bool {
        self.drawn
    }

    pub fn hidden(&mut self) {
        self.drawn = false;
    }

    pub fn until(&self) -> Option<Instant> {
        self.waiting.first().filter(|_| self.drawn)?.until
    }

    /// Takes the front one away.
    pub fn close(&mut self) -> Option<Card> {
        self.drawn = false;
        (!self.waiting.is_empty()).then(|| self.waiting.remove(0))
    }

    /// It was looked at: it stays while it is.
    pub fn keep(&mut self) {
        if let Some(card) = self.waiting.first_mut() {
            card.until = Some(Instant::now() + STAYS);
        }
    }

    pub fn withdraw(&mut self, id: i64) {
        let front = self.waiting.first().map(|card| card.ids.clone());
        for card in &mut self.waiting {
            card.ids.retain(|one| *one != id);
            if card.ids.len() > 1 {
                card.title = several(&card.kind, card.ids.len());
            }
        }
        self.waiting.retain(|card| !card.ids.is_empty());
        if front
            .is_some_and(|front| self.waiting.first().is_none_or(|card| !front.iter().any(|id| card.ids.contains(id))))
        {
            self.drawn = false;
        }
    }
}
