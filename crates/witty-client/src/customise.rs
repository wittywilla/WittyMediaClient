//! Arranging a page: which sections come first, which are hidden, how big their cards are and how close together things
//! sit. This is what is on the screen while someone does it. What the server keeps is WittyScreens' `Personal`.

use witty_client_api::types::PersonalFor;
use witty_screens::catalogue::{Preset, catalogue};
use witty_screens::{Document, Personal, PropsExt};

/// How big a section's cards are.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// What the server calls it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Small => "s",
            Self::Medium => "m",
            Self::Large => "l",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|size| size.word() == word)
    }
}

/// How close together things sit on the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Density {
    Compact,
    Comfortable,
    Spacious,
}

impl Density {
    pub const ALL: [Self; 3] = [Self::Compact, Self::Comfortable, Self::Spacious];

    pub fn word(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Comfortable => "comfortable",
            Self::Spacious => "spacious",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Comfortable => "Comfortable",
            Self::Spacious => "Spacious",
        }
    }

    fn from_word(word: &str) -> Self {
        Self::ALL.into_iter().find(|density| density.word() == word).unwrap_or(Self::Comfortable)
    }
}

/// One section of the page, as a line of the list.
#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub id: String,
    pub title: String,
    /// It can't be hidden or moved.
    pub locked: bool,
    /// There is nothing in it now.
    pub empty: bool,
    pub hidden: bool,
    pub pinned: bool,
    /// `None` when the section has no cards to size.
    pub size: Option<Size>,
}

/// What can be changed, and can be undone.
#[derive(Clone, PartialEq, Debug)]
pub struct Arrangement {
    pub rows: Vec<Line>,
    pub density: Density,
}

/// What the page lets a profile change.
#[derive(Clone, Copy, Default, Debug)]
pub struct Allow {
    pub reorder: bool,
    pub hide: bool,
    pub pin: bool,
    pub density: bool,
    pub card_size: bool,
}

pub struct Customise {
    /// The page's name, as the server knows it.
    pub page: String,
    pub title: String,
    pub allow: Allow,
    /// Whether an arrangement for everyone is offered.
    pub admin: bool,
    pub scope: PersonalFor,
    /// The whole-page presets that suit this kind of page: the stock ones, and what modules offer.
    presets: Vec<Preset>,
    /// The page as it is on the screen, for this person.
    shown: Arrangement,
    /// What this scope started from. Only what differs from it is a change.
    base: Arrangement,
    pub now: Arrangement,
    undo: Vec<Arrangement>,
    /// What the server keeps for this scope. What isn't changed here is sent back as it was.
    kept: Personal,
    /// Something to say plainly, such as why the server didn't do it.
    pub note: Option<String>,
    /// A call is on its way.
    pub busy: bool,
    /// What the server keeps for this scope hasn't come yet, so nothing is changed until it has.
    pub loading: bool,
    /// How far the list is scrolled, as the last scene had it.
    pub scrolled: Option<f32>,
    /// The list just changed, so what the last scene had is another list's.
    pub fresh: bool,
}

impl Customise {
    /// The page's own rows and what it allows, or `None` for a page that can't be arranged.
    ///
    /// `more` are whole-page presets from somewhere else, such as a module's; the stock ones are always offered. Only
    /// those that suit this kind of page are.
    pub fn open(document: &Document, admin: bool, more: &[Preset]) -> Option<Self> {
        let info = document.personal.as_ref().filter(|info| info.editable)?;
        let has = |what: &str| info.allow.iter().any(|allowed| allowed == what);
        let allow = Allow {
            reorder: has("reorder"),
            hide: has("hide"),
            pin: has("pin"),
            density: has("density"),
            card_size: has("cardSize"),
        };
        let sized = |id: &str| {
            let node = document.root.children.iter().find(|node| node.id == id)?;
            Size::from_word(node.props.text("cardSize")).filter(|_| allow.card_size)
        };
        let rows: Vec<Line> = info
            .sections
            .iter()
            .map(|section| Line {
                id: section.id.clone(),
                title: section.title.clone(),
                locked: section.locked,
                empty: section.empty,
                hidden: section.hidden,
                pinned: section.pinned,
                size: sized(&section.id),
            })
            .collect();
        if rows.is_empty() || !(allow.reorder || allow.hide || allow.pin || allow.density || allow.card_size) {
            return None;
        }
        let shown = Arrangement { rows, density: Density::from_word(&info.density) };
        Some(Self {
            page: document.page.id.clone(),
            title: document.page.title.clone(),
            presets: catalogue()
                .presets
                .iter()
                .chain(more)
                .filter(|preset| suits(preset, &document.page.kind))
                .cloned()
                .collect(),
            allow,
            admin,
            scope: PersonalFor::Me,
            base: shown.clone(),
            now: shown.clone(),
            shown,
            undo: Vec::new(),
            kept: Personal::default(),
            note: None,
            busy: false,
            loading: true,
            scrolled: None,
            fresh: true,
        })
    }

    /// The presets this page is offered, in the order they are listed. They change how the sections sit; they can't add
    /// a section the page doesn't have.
    pub fn presets(&self) -> &[Preset] {
        &self.presets
    }

    /// Whether choosing a preset would change anything here: the page must allow sections to be moved or hidden.
    pub fn can_preset(&self) -> bool {
        self.allow.reorder || self.allow.hide
    }

    /// Arranges the page as a preset does: its sections in its order, and the others hidden. This is the same change
    /// as moving and hiding by hand, so it can be undone and is kept the same way. What the preset has that the page
    /// doesn't can't be added by arranging, and is said. Returns how many sections that was, or `None` if there is no
    /// such preset or the page lets nothing be moved or hidden.
    pub fn apply_preset(&mut self, at: usize) -> Option<usize> {
        let preset = self.presets.get(at).filter(|_| self.can_preset())?;
        let wanted: Vec<String> =
            preset.page.iter().flat_map(|page| page.sections.iter().map(|section| section.id.clone())).collect();
        let words = preset.label.clone();
        let missing = wanted.iter().filter(|id| !self.now.rows.iter().any(|row| &row.id == *id)).count();
        let (reorder, hide, pin) = (self.allow.reorder, self.allow.hide, self.allow.pin);
        self.change(|now| {
            let rank = |at: usize, row: &Line| (wanted.iter().position(|id| *id == row.id).unwrap_or(usize::MAX), at);
            if reorder {
                let rows = &mut now.rows;
                let mut free: Vec<(usize, Line)> =
                    rows.iter().enumerate().filter(|(_, row)| !row.locked).map(|(at, row)| (at, row.clone())).collect();
                free.sort_by_key(|(at, row)| rank(*at, row));
                let mut free = free.into_iter().map(|(_, row)| row);
                for row in rows.iter_mut().filter(|row| !row.locked) {
                    *row = free.next().expect("one for each that isn't locked");
                }
            }
            for row in now.rows.iter_mut().filter(|row| !row.locked) {
                if hide {
                    row.hidden = !wanted.contains(&row.id);
                }
                // A page of its own has no pins.
                if pin {
                    row.pinned = false;
                }
            }
        });
        self.note = (missing > 0).then(|| {
            let sections = if missing == 1 { "section" } else { "sections" };
            format!("{words} has {missing} {sections} this page doesn't have, so they aren't added.")
        });
        Some(missing)
    }

    /// Whether something was changed since this scope began.
    pub fn changed(&self) -> bool {
        self.now != self.base
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Changes whose arrangement is being made. What was changed is thrown away.
    pub fn choose_scope(&mut self, scope: PersonalFor) {
        self.scope = scope;
        self.undo.clear();
        self.base = self.shown.clone();
        self.now = self.shown.clone();
        self.kept = Personal::default();
        self.note = None;
        self.loading = true;
        self.fresh = true;
    }

    /// What the server keeps for the scope came.
    pub fn kept(&mut self, scope: PersonalFor, kept: Personal) {
        if scope != self.scope {
            return;
        }
        // The page on screen is already this person's, so only everyone's is put on it.
        if scope == PersonalFor::Everyone {
            apply(&mut self.base, &kept, self.allow);
            self.now = self.base.clone();
        }
        self.kept = kept;
    }

    fn change(&mut self, change: impl FnOnce(&mut Arrangement)) {
        let before = self.now.clone();
        change(&mut self.now);
        if self.now == before {
            return;
        }
        self.undo.push(before);
        self.note = None;
    }

    pub fn undo(&mut self) {
        if let Some(before) = self.undo.pop() {
            self.now = before;
            self.note = None;
        }
    }

    /// The row a section moved to, which may be where it was.
    pub fn step(&mut self, at: usize, up: bool) -> usize {
        let mut to = at;
        self.change(|now| {
            if let Some(next) =
                neighbour(&now.rows, at, up).filter(|next| now.rows[*next].pinned == now.rows[at].pinned)
            {
                now.rows.swap(at, next);
                to = next;
            }
        });
        to
    }

    /// Whether a section can move that way now.
    pub fn can_step(&self, at: usize, up: bool) -> bool {
        let rows = &self.now.rows;
        self.allow.reorder
            && rows.get(at).is_some_and(|row| !row.locked)
            && neighbour(rows, at, up).is_some_and(|next| rows[next].pinned == rows[at].pinned)
    }

    pub fn hide(&mut self, at: usize) {
        self.change(|now| {
            if let Some(row) = now.rows.get_mut(at).filter(|row| !row.locked) {
                row.hidden = !row.hidden;
            }
        });
    }

    /// Pins a section, which puts it after the others that are pinned, or lets it go.
    pub fn pin(&mut self, at: usize) -> usize {
        let mut to = at;
        self.change(|now| {
            let Some(row) = now.rows.get_mut(at).filter(|row| !row.locked) else { return };
            row.pinned = !row.pinned;
            if !row.pinned {
                return;
            }
            while let Some(next) = neighbour(&now.rows, to, true).filter(|next| !now.rows[*next].pinned) {
                now.rows.swap(to, next);
                to = next;
            }
        });
        to
    }

    pub fn size(&mut self, at: usize, size: Size) {
        self.change(|now| {
            if let Some(row) = now.rows.get_mut(at).filter(|row| row.size.is_some()) {
                row.size = Some(size);
            }
        });
    }

    pub fn density(&mut self, density: Density) {
        self.change(|now| now.density = density);
    }

    /// What to send to keep it.
    pub fn personal(&self) -> Personal {
        let mut out = self.kept.clone();
        let now = &self.now;
        let ids =
            |keep: &dyn Fn(&Line) -> bool| now.rows.iter().filter(|row| keep(row)).map(|row| row.id.clone()).collect();
        if self.allow.reorder {
            out.order = ids(&|_| true);
        }
        if self.allow.hide {
            out.hidden = ids(&|row| row.hidden);
        }
        if self.allow.pin {
            out.pinned = ids(&|row| row.pinned);
        }
        if self.allow.density {
            out.density = now.density.word().to_owned();
        }
        if self.allow.card_size {
            for row in &now.rows {
                let started =
                    self.base.rows.iter().find(|started| started.id == row.id).and_then(|started| started.size);
                if let (Some(size), true) = (row.size, row.size != started) {
                    out.card_size.insert(row.id.clone(), size.word().to_owned());
                }
            }
        }
        out
    }
}

/// Whether a preset is a whole page, and one for this kind of page.
fn suits(preset: &Preset, kind: &str) -> bool {
    preset.kind == "page"
        && preset.page.is_some()
        && (preset.page_kinds.is_empty() || preset.page_kinds.iter().any(|one| one == kind))
}

/// The nearest row that isn't locked, up or down from one.
fn neighbour(rows: &[Line], at: usize, up: bool) -> Option<usize> {
    let mut candidates: Box<dyn Iterator<Item = usize>> =
        if up { Box::new((0..at).rev()) } else { Box::new(at + 1..rows.len()) };
    candidates.find(|next| !rows[*next].locked)
}

/// Puts an arrangement onto the page as it is: the same rules the server's pages follow.
fn apply(arrangement: &mut Arrangement, personal: &Personal, allow: Allow) {
    let place = |list: &[String], id: &str| list.iter().position(|one| one == id);
    let rank = |at: usize, row: &Line| match (
        place(&personal.pinned, &row.id).filter(|_| allow.pin),
        place(&personal.order, &row.id).filter(|_| allow.reorder),
    ) {
        (Some(pin), _) => (0, pin, at),
        (None, Some(put)) => (1, put, at),
        (None, None) => (2, at, at),
    };
    let rows = &mut arrangement.rows;
    let mut free: Vec<(usize, Line)> =
        rows.iter().enumerate().filter(|(_, row)| !row.locked).map(|(at, row)| (at, row.clone())).collect();
    free.sort_by_key(|(at, row)| rank(*at, row));
    let mut free = free.into_iter().map(|(_, row)| row);
    for row in rows.iter_mut().filter(|row| !row.locked) {
        *row = free.next().expect("one for each that isn't locked");
        row.hidden = allow.hide && personal.hidden.contains(&row.id);
        row.pinned = allow.pin && personal.pinned.contains(&row.id);
        if let (Some(size), true) =
            (personal.card_size.get(&row.id).and_then(|word| Size::from_word(word)), allow.card_size)
        {
            row.size = row.size.map(|_| size);
        }
    }
    if allow.density && !personal.density.is_empty() {
        arrangement.density = Density::from_word(&personal.density);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str) -> Line {
        Line {
            id: id.into(),
            title: id.to_uppercase(),
            locked: false,
            empty: false,
            hidden: false,
            pinned: false,
            size: Some(Size::Medium),
        }
    }

    fn page(ids: &[&str]) -> Customise {
        let shown = Arrangement { rows: ids.iter().map(|id| row(id)).collect(), density: Density::Comfortable };
        Customise {
            page: "home".into(),
            title: "Home".into(),
            presets: catalogue().presets.iter().filter(|preset| suits(preset, "home")).cloned().collect(),
            allow: Allow { reorder: true, hide: true, pin: true, density: true, card_size: true },
            admin: false,
            scope: PersonalFor::Me,
            base: shown.clone(),
            now: shown.clone(),
            shown,
            undo: Vec::new(),
            kept: Personal::default(),
            note: None,
            busy: false,
            loading: false,
            scrolled: None,
            fresh: true,
        }
    }

    fn order(page: &Customise) -> Vec<&str> {
        page.now.rows.iter().map(|row| row.id.as_str()).collect()
    }

    #[test]
    fn sections_move_and_undo_puts_them_back() {
        let mut page = page(&["a", "b", "c"]);
        assert_eq!(page.step(0, false), 1);
        assert_eq!(order(&page), ["b", "a", "c"]);
        // Nowhere to go past the end.
        assert_eq!(page.step(2, false), 2);
        assert_eq!(page.undo.len(), 1);
        page.undo();
        assert_eq!(order(&page), ["a", "b", "c"]);
        assert!(!page.changed());
    }

    #[test]
    fn pinning_puts_a_section_after_the_pinned_ones_and_keeps_the_classes_apart() {
        let mut page = page(&["a", "b", "c"]);
        assert_eq!(page.pin(2), 0);
        assert_eq!(page.pin(2), 1);
        assert_eq!(order(&page), ["c", "b", "a"]);
        // A pinned one can't pass an unpinned one.
        assert!(!page.can_step(1, false));
        assert!(page.can_step(0, false));
        let sent = page.personal();
        assert_eq!(
            (sent.pinned, sent.order),
            (vec!["c".to_owned(), "b".to_owned()], vec!["c".into(), "b".into(), "a".into()])
        );
    }

    #[test]
    fn a_locked_section_stays_and_the_others_go_round_it() {
        let mut page = page(&["a", "b", "c"]);
        page.now.rows[1].locked = true;
        assert!(!page.can_step(1, true));
        assert_eq!(page.step(0, false), 2);
        assert_eq!(order(&page), ["c", "b", "a"]);
    }

    #[test]
    fn only_what_changed_is_a_card_size() {
        let mut page = page(&["a", "b"]);
        page.size(1, Size::Large);
        page.density(Density::Spacious);
        let sent = page.personal();
        assert_eq!(sent.card_size.len(), 1);
        assert_eq!(sent.card_size.get("b").map(String::as_str), Some("l"));
        assert_eq!(sent.density, "spacious");
    }

    fn module_preset(id: &str, kinds: &[&str], sections: &[&str]) -> Preset {
        let page = witty_screens::Page {
            kind: kinds.first().copied().unwrap_or("home").into(),
            sections: sections
                .iter()
                .map(|id| witty_screens::Section { id: (*id).into(), ..Default::default() })
                .collect(),
            ..Default::default()
        };
        Preset {
            id: id.into(),
            label: id.to_uppercase(),
            kind: "page".into(),
            page_kinds: kinds.iter().map(|kind| (*kind).into()).collect(),
            page: Some(page),
            ..Default::default()
        }
    }

    #[test]
    fn a_page_preset_suits_only_the_kinds_it_names_and_arranges_like_it() {
        let own = module_preset("mine", &["home"], &["c", "a", "extra"]);
        assert!(suits(&own, "home") && !suits(&own, "detail"));
        // No kinds named: any page. A section preset is never a page.
        assert!(suits(&module_preset("any", &[], &["a"]), "library"));
        assert!(!suits(&Preset { kind: "section".into(), ..own.clone() }, "home"));

        let mut page = page(&["a", "b", "c"]);
        page.presets = vec![own];
        page.now.rows[1].pinned = true;
        // `c` and `a` come first, in the preset's order, `b` isn't in it and is hidden, and nothing is pinned.
        assert_eq!(page.apply_preset(0), Some(1));
        assert_eq!(order(&page), ["c", "a", "b"]);
        assert_eq!(page.now.rows.iter().map(|row| row.hidden).collect::<Vec<_>>(), [false, false, true]);
        assert!(page.now.rows.iter().all(|row| !row.pinned));
        assert!(page.note.as_deref().is_some_and(|note| note.contains("1 section")));
        let sent = page.personal();
        assert_eq!((sent.order, sent.hidden), (vec!["c".to_owned(), "a".into(), "b".into()], vec!["b".to_owned()]));
        page.undo();
        assert_eq!(order(&page), ["a", "b", "c"]);
        // A page that lets nothing be moved or hidden can't take one.
        page.allow.reorder = false;
        page.allow.hide = false;
        assert_eq!(page.apply_preset(0), None);
    }

    #[test]
    fn what_everyone_has_goes_onto_the_page() {
        let mut page = page(&["a", "b", "c"]);
        page.choose_scope(PersonalFor::Everyone);
        let kept = Personal { order: vec!["c".into()], hidden: vec!["a".into()], ..Personal::default() };
        page.kept(PersonalFor::Everyone, kept);
        assert_eq!(order(&page), ["c", "a", "b"]);
        assert!(page.now.rows[1].hidden);
        // What was kept comes back with a change, and an arrangement that came for the other scope is ignored.
        page.hide(2);
        assert_eq!(page.personal().hidden, ["a", "b"]);
        page.kept(PersonalFor::Me, Personal::default());
        assert_eq!(page.personal().hidden, ["a", "b"]);
    }
}
