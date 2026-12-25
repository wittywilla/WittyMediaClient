//! The panel of share links, over a photo or a photo library: how long a link works, whether it lets people download,
//! making it, and the person's own links with a way to take each back.

use witty_shell::system as around;

use super::*;
use witty_client_api::types::Share;

use crate::api::What;
use crate::downloads::epoch_secs;
use crate::readers::sheet::{self, Line};

/// How long a link may work: days, and what the choice is called.
const SPANS: [(i32, &str); 4] = [(1, "A day"), (7, "A week"), (30, "A month"), (0, "Until taken back")];

pub(super) struct Sharing {
    what: What,
    days: i32,
    download: bool,
    /// The person's own links, once the server said them.
    links: Option<Result<Vec<Share>, String>>,
    /// The link that is asked about: nothing is taken back before the question is answered.
    taking: Option<(String, String)>,
    making: bool,
    /// The address of the link that was made, which is said this once.
    made: Option<Secret>,
}

pub(super) enum Told {
    Links(Result<Vec<Share>, String>),
    Made(Result<Secret, String>),
    Gone(Result<(), String>),
}

impl Sharing {
    fn of(what: What) -> Self {
        Self { what, days: 7, download: false, links: None, taking: None, making: false, made: None }
    }

    fn lines(&self, now: u64) -> (&'static str, Vec<Line>) {
        if let Some((_, title)) = &self.taking {
            let words = format!("Take back the link to “{title}”? Whoever has it can't open it any more.");
            let lines =
                vec![Line::Words(words), Line::row("Keep it", "share/keep"), Line::row("Take it back", "share/gone")];
            return ("Take back a link", lines);
        }
        let mut lines = vec![Line::Words("Whoever has the link can open it, without signing in.".into())];
        if let Some(address) = &self.made {
            lines.push(Line::Title("The new link".into()));
            lines.push(Line::Words(address.expose().to_owned()));
            lines.push(Line::row(if around::can_share() { "Send it" } else { "Copy it" }, "share/send"));
        }
        // Nothing is offered before the server said that this person may.
        match &self.links {
            None => lines.push(Line::Words("Getting your links…".into())),
            Some(Err(words)) => {
                lines.push(Line::Words(words.clone()));
                lines.push(Line::row("Try again", "share/again"));
            }
            Some(Ok(_)) => {}
        }
        let Some(Ok(links)) = &self.links else { return ("Share links", lines) };
        lines.push(Line::Chips {
            label: "It works for".into(),
            options: SPANS.map(|(days, words)| (words.into(), format!("share/days/{days}"), self.days == days)).into(),
        });
        lines.push(Line::Chips {
            label: "They may download".into(),
            options: vec![
                ("No".into(), "share/download/off".into(), !self.download),
                ("Yes".into(), "share/download/on".into(), self.download),
            ],
        });
        lines.push(Line::row(if self.making { "Making the link…" } else { "Make a link" }, "share/make"));
        lines.push(Line::Title("Your links".into()));
        if links.is_empty() {
            lines.push(Line::Words("You have no links.".into()));
        }
        lines.extend(links.iter().map(|link| Line::Row {
            label: name(link),
            note: note(link, now),
            part: format!("share/take/{}", link.id),
            on: false,
            inset: 0,
            more: vec![("Take back", format!("share/take/{}", link.id))],
        }));
        ("Share links", lines)
    }
}

/// What a link is called. The server leaves the title out when its one photo can't be seen any more.
fn name(link: &Share) -> String {
    link.title.clone().filter(|title| !title.is_empty()).unwrap_or_else(|| "A photo".into())
}

/// How often a link was opened, and how long it still works.
fn note(link: &Share, now: u64) -> String {
    let opened = match link.opened {
        ..=0 => "Not opened yet".to_owned(),
        1 => "Opened once".to_owned(),
        times => format!("Opened {times} times"),
    };
    let left = match link.expires_at.as_deref().and_then(epoch_secs).map(|end| end.saturating_sub(now)) {
        None => "works until taken back".to_owned(),
        Some(0) => "has ended".to_owned(),
        Some(left) if left < 86_400 => "ends within a day".to_owned(),
        Some(left) => match left.div_ceil(86_400) {
            1 => "1 day left".to_owned(),
            days => format!("{days} days left"),
        },
    };
    format!("{opened}, {left}")
}

impl Client {
    pub(super) fn share_open(&mut self, what: What) {
        self.sharing = Some(Sharing::of(what));
        self.share_ask();
    }

    fn share_ask(&mut self) {
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || Done::Shared(Told::Links(api.share_links())));
    }

    /// Back closes the question, then the panel.
    pub(super) fn share_back(&mut self) -> bool {
        if !matches!(self.screen, Screen::Photo(_) | Screen::Gallery(_)) {
            self.sharing = None;
            return false;
        }
        match &mut self.sharing {
            Some(sharing) if sharing.taking.is_some() => sharing.taking = None,
            Some(_) => self.sharing = None,
            None => return false,
        }
        true
    }

    pub(super) fn share_act(&mut self, part: &str, ask: &mut Ask) -> bool {
        if self.sharing.is_some() && part == "close" {
            self.sharing = None;
            ask.refresh();
            return true;
        }
        let Some(part) = part.strip_prefix("share/") else { return false };
        ask.refresh();
        let Some(api) = self.api.clone() else { return true };
        if part == "photo" {
            if let Screen::Photo(photo) = &mut self.screen {
                photo.options = false;
                let item = photo.item.clone();
                self.share_open(What::One(item));
            }
            return true;
        }
        let Some(sharing) = &mut self.sharing else { return true };
        match part.split_once('/').unwrap_or((part, "")) {
            ("days", days) => {
                if let Some((days, _)) = SPANS.into_iter().find(|(span, _)| span.to_string() == days) {
                    sharing.days = days;
                }
            }
            ("download", on) => sharing.download = on == "on",
            ("again", _) => {
                sharing.links = None;
                self.share_ask();
            }
            ("make", _) if !sharing.making && matches!(sharing.links, Some(Ok(_))) => {
                sharing.making = true;
                let (what, days, download) = (sharing.what.clone(), sharing.days, sharing.download);
                self.work.start(move || Done::Shared(Told::Made(api.share_link(&what, days, download))));
            }
            ("send", _) => {
                if let Some(address) = sharing.made.clone() {
                    self.share_send(address.expose(), ask);
                }
            }
            ("take", id) => {
                let links = sharing.links.iter().flatten().flatten();
                sharing.taking = links
                    .into_iter()
                    .find(|link| link.id == id)
                    .map(|link| (link.id.clone(), name(link)));
            }
            ("keep", _) => sharing.taking = None,
            ("gone", _) => {
                // Only from the question.
                if let Some((id, _)) = sharing.taking.take() {
                    self.work.start(move || Done::Shared(Told::Gone(api.unshare(&id))));
                }
            }
            _ => {}
        }
        true
    }

    /// Hands the link to the system's share sheet, or puts it on the clipboard.
    fn share_send(&mut self, address: &str, ask: &mut Ask) {
        let done = if around::can_share() {
            around::share("WittyMediaClient", address).map(|()| None)
        } else {
            around::copy(address).map(|()| Some("The link is on the clipboard."))
        };
        let (words, bad) = match done {
            Ok(None) => return,
            Ok(Some(words)) => (words, false),
            Err(problem) => {
                log::info!("Sharing: {problem}");
                ("This device can't send it: the link is in the panel.", true)
            }
        };
        ask.announce(words);
        self.toast = Some((words.into(), bad, Instant::now() + TOAST));
    }

    pub(super) fn share_said(&mut self, told: Told, ask: &mut Ask) {
        ask.refresh();
        let Some(sharing) = &mut self.sharing else { return };
        let words = match told {
            Told::Links(links) => {
                sharing.links = Some(links);
                return;
            }
            Told::Made(Ok(address)) => {
                (sharing.making, sharing.made) = (false, Some(address));
                Ok("The link is made.")
            }
            Told::Made(Err(words)) => {
                sharing.making = false;
                Err(words)
            }
            Told::Gone(Ok(())) => Ok("The link is taken back."),
            Told::Gone(Err(words)) => Err(words),
        };
        if words.is_ok() {
            self.share_ask();
        }
        let (words, bad) = words.map_or_else(|words| (words, true), |words| (words.to_owned(), false));
        ask.announce(words.clone());
        self.toast = Some((words, bad, Instant::now() + TOAST));
    }

    /// Draws the panel over what is there. It takes the arrows.
    pub(super) fn share_panel(&self, scene: &mut Scene, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) {
        let Some(sharing) = &self.sharing else { return };
        for node in &mut scene.nodes {
            node.focus = None;
        }
        let links = sharing.links.as_ref().map(Result::is_ok);
        let state = (sharing.taking.is_some(), sharing.made.is_some(), links);
        scene.id = NodeId::of(&format!("Share links/{state:?}"));
        let (title, lines) = sharing.lines(now() / 1000);
        let size = crate::readers::letters(viewport);
        sheet::draw(scene, viewport, before, text, &self.theme, size, title, &lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(sharing: &Sharing) -> Vec<String> {
        let rows = sharing.lines(0).1.into_iter();
        rows.filter_map(|line| if let Line::Row { part, .. } = line { Some(part) } else { None }).collect()
    }

    fn share() -> Share {
        serde_json::from_value(serde_json::json!({"id": "9", "kind": "photos", "title": "Made up", "items": 2,
            "allowDownload": false, "createdAt": "1970-01-01T00:00:00Z", "opened": 2, "by": {"id": "1", "name": "Sam"}}))
        .unwrap()
    }

    #[test]
    fn nothing_is_offered_until_the_server_said_this_person_may() {
        let mut sharing = Sharing::of(What::One("1".into()));
        assert!(parts(&sharing).is_empty());
        sharing.links = Some(Err("No.".into()));
        assert_eq!(parts(&sharing), ["share/again"]);
        sharing.links = Some(Ok(Vec::new()));
        assert_eq!(parts(&sharing), ["share/make"]);
    }

    #[test]
    fn a_link_is_only_taken_back_by_its_own_button_after_the_question() {
        let mut sharing = Sharing::of(What::One("1".into()));
        sharing.links = Some(Ok(vec![share()]));
        assert!(parts(&sharing).contains(&"share/take/9".to_owned()));
        assert!(!parts(&sharing).contains(&"share/gone".to_owned()));
        sharing.taking = Some(("9".into(), "Made up".into()));
        assert_eq!(parts(&sharing), ["share/keep", "share/gone"], "keeping it comes first");
    }

    #[test]
    fn a_link_says_how_long_it_still_works() {
        let mut link = share();
        assert_eq!(note(&link, 0), "Opened 2 times, works until taken back");
        link.expires_at = Some("1970-01-04T00:00:00Z".into());
        assert_eq!(note(&link, 0), "Opened 2 times, 3 days left");
        assert_eq!(note(&link, 86_400 * 9), "Opened 2 times, has ended");
    }
}
