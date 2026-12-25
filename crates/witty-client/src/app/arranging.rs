//! Arranging a page or the menu (`crate::customise`): opening it, what its buttons do, and what the server is asked for.

use super::*;
use crate::customise::{load_mine, save_mine};
use crate::screens::{CARRY, GROUPED, MINE, MINE_IMPORT, MINE_KEEP, REDO, RESET_ALL, SCROLLS, TAB, TOP};

/// A section being dragged by its "Move" button.
#[derive(Clone, Copy)]
pub(super) struct Drag {
    at: usize,
    /// How tall its card is, and where the drag stood when it last moved.
    card: f32,
    from: Option<f32>,
    moved: bool,
}

impl Client {
    /// Starts arranging the page on screen. `false` when it can't be arranged.
    pub(super) fn customise(&mut self) -> bool {
        if !matches!(self.screen, Screen::Page) {
            return false;
        }
        let admin = self.api.as_ref().is_some_and(Api::admin);
        let Some(view) = self.page().and_then(|page| Customise::open(page.document(), admin, &[])) else {
            return false;
        };
        self.open_arranging(view);
        true
    }

    /// Starts arranging the menu: its order, what is in it, and on a television the libraries added to it.
    pub(super) fn arrange_the_menu(&mut self) -> bool {
        let admin = self.api.as_ref().is_some_and(Api::admin);
        let Some(view) = self.menu.as_ref().and_then(|menu| Customise::open_menu(menu, admin)) else { return false };
        self.open_arranging(view);
        true
    }

    fn open_arranging(&mut self, mut view: Customise) {
        view.mine = self.arrangements().map(|folder| load_mine(&folder)).unwrap_or_default();
        self.screen = Screen::Customise(Box::new(view));
        self.fetch_kept();
    }

    /// Where this device keeps the arrangements of this server.
    fn arrangements(&self) -> Option<PathBuf> {
        Some(crate::keep::server_folder(self.folder.as_deref()?, self.api.as_ref()?.server()))
    }

    fn keep_arrangements(&mut self) {
        let Some(folder) = self.arrangements() else { return };
        let Screen::Customise(view) = &mut self.screen else { return };
        if let Err(problem) = save_mine(&folder, &view.mine) {
            view.note = Some(problem);
        }
    }

    /// The "Move" button of a section can also be dragged: the section goes a place for each card's height moved.
    pub(super) fn arrange_grabs(&self, scene: &Scene, id: NodeId) -> bool {
        let Screen::Customise(view) = &self.screen else { return false };
        let Some(at) = (0..view.now.rows.len())
            .find(|at| screens::row_name(CARRY, *at).is_some_and(|name| NodeId::of(name) == id))
        else {
            return false;
        };
        let card = scene.node(NodeId::of(&format!("customise/row/{at}"))).map_or(96.0, |card| card.rect.h);
        self.dragging.set(Some(Drag { at, card, from: None, moved: false }));
        true
    }

    /// Where the finger or the mouse is now. Let go without having moved, it was a press.
    pub(super) fn arrange_dragged(&mut self, id: NodeId, y: f32, done: bool, ask: &mut Ask) -> bool {
        let (Screen::Customise(view), Some(mut drag)) = (&mut self.screen, self.dragging.get()) else { return false };
        let from = *drag.from.get_or_insert(y);
        let far = y - from;
        if far.abs() >= drag.card * 0.6 && (view.carrying() == Some(drag.at) || view.pick_up(drag.at)) {
            let to = view.step(drag.at, far < 0.0);
            if to != drag.at {
                (drag.at, drag.from, drag.moved) = (to, Some(y), true);
                let title = &view.now.rows[to].title;
                ask.announce(format!("{title} is now number {} of {}", to + 1, view.now.rows.len()));
            }
        }
        self.dragging.set((!done).then_some(drag));
        if done && drag.moved {
            view.put_down(true);
            ask.announce("Put down");
        } else if done && let Some(name) = screens::row_name(CARRY, drag.at) {
            // The id is the button that was pressed.
            debug_assert_eq!(NodeId::of(name), id);
            self.arranging(name, ask);
        }
        ask.refresh();
        true
    }

    /// Typing in the field for a name, and the arrows while a section is carried.
    pub(super) fn arrange_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let Screen::Customise(view) = &mut self.screen else { return false };
        let field = NodeId::of(screens::MINE);
        match event {
            Event::Type(id, words) if *id == field => view.typed.push_str(words),
            Event::Erase(id) if *id == field => drop(view.typed.pop()),
            Event::Up | Event::Down => {
                let Some(at) = view.carrying() else { return false };
                let to = view.step(at, *event == Event::Up);
                let title = &view.now.rows[to].title;
                ask.announce(format!("{title} is now number {} of {}", to + 1, view.now.rows.len()));
                if let Some(name) = screens::row_name(CARRY, to) {
                    ask.focus(NodeId::of(name));
                }
            }
            Event::Back if view.carrying().is_some() => {
                view.put_down(false);
                ask.announce("Put back where it was");
            }
            _ => return false,
        }
        ask.refresh();
        true
    }

    /// While a section is carried, up and down move it and not the focus.
    pub(super) fn arrange_keeps(&self, from: NodeId, direction: Direction) -> bool {
        let Screen::Customise(view) = &self.screen else { return false };
        matches!(direction, Direction::Up | Direction::Down)
            && view.carrying().and_then(|at| screens::row_name(CARRY, at)).is_some_and(|name| NodeId::of(name) == from)
    }

    /// Puts every page of the menu, this one and the menu itself back as the server has them.
    fn reset_all(&mut self) {
        let (Screen::Customise(view), Some(api)) = (&mut self.screen, self.api.clone()) else { return };
        (view.busy, view.note) = (true, None);
        let scope = view.scope;
        let mut pages: Vec<String> = vec!["home".into()];
        pages.extend((!view.is_menu()).then(|| view.page.clone()));
        pages.extend(self.menu.iter().flat_map(|menu| &menu.items).map(|entry| entry.page.clone()));
        pages.retain(|page| !page.is_empty());
        pages.sort();
        pages.dedup();
        self.work.start(move || {
            // All are tried, and the first that didn't work is said.
            let mut done = api.put_menu_back(scope);
            for page in pages {
                done = done.and(api.put_back(&page, scope));
            }
            Done::Arranged(done)
        });
    }

    /// Asks how the page is arranged now, for who is being arranged for.
    fn fetch_kept(&mut self) {
        let (Screen::Customise(view), Some(api)) = (&self.screen, self.api.clone()) else { return };
        let (page, scope) = (view.page.clone(), view.scope);
        let tv = self.viewport.is_some_and(|viewport| viewport.tv);
        self.work.start(move || {
            let kept = if page.is_empty() {
                api.menu_personal(scope).map(|kept| (kept, if tv { api.libraries() } else { Vec::new() }))
            } else {
                api.personal(&page, scope).map(|kept| (kept, Vec::new()))
            };
            Done::Kept(page, scope, kept)
        });
    }

    /// Something in the arranging was pressed. `false` when it isn't from there.
    pub(super) fn arranging(&mut self, name: &str, ask: &mut Ask) -> bool {
        let (Screen::Customise(view), Some(api)) = (&mut self.screen, self.api.clone()) else { return false };
        match name {
            FOR_ME | FOR_EVERYONE => {
                let scope = if name == FOR_ME { PersonalFor::Me } else { PersonalFor::Everyone };
                view.choose_scope(scope);
                ask.announce(if name == FOR_ME { "Arranging for you" } else { "Arranging for everyone" });
                self.fetch_kept();
            }
            UNDO => {
                view.undo();
                ask.announce("Undone");
            }
            REDO => {
                view.redo();
                ask.announce("Done again");
            }
            GROUPED => view.turn_grouped(),
            SCROLLS => view.turn_scrolls(),
            RESET_ALL if view.sure => self.reset_all(),
            RESET_ALL => {
                view.sure = true;
                ask.announce("Press again to put every page and the menu back");
            }
            // Return in the field keeps it, or takes the shared one that was pasted.
            MINE | MINE_KEEP | MINE_IMPORT => {
                let shared = name == MINE_IMPORT || name == MINE && view.typed.trim_start().starts_with('{');
                match if shared { view.import() } else { view.keep_mine() } {
                    Ok(name) => {
                        ask.announce(format!("{name} is kept on this device"));
                        self.keep_arrangements();
                    }
                    Err(problem) => view.note = Some(problem),
                }
            }
            RESET => {
                (view.busy, view.note) = (true, None);
                let (page, scope) = (view.page.clone(), view.scope);
                self.work.start(move || {
                    Done::Arranged(if page.is_empty() { api.put_menu_back(scope) } else { api.put_back(&page, scope) })
                });
            }
            // What is carried is where it is meant to be.
            DONE if {
                view.put_down(true);
                !view.changed()
            } =>
            {
                self.settle()
            }
            DONE => {
                (view.busy, view.note) = (true, None);
                let (page, scope, personal) = (view.page.clone(), view.scope, view.personal());
                self.work.start(move || {
                    Done::Arranged(if page.is_empty() {
                        api.arrange_menu(scope, &personal)
                    } else {
                        api.arrange(&page, scope, &personal)
                    })
                });
            }
            _ => {
                if let Some(at) = screens::numbered_by(name, screens::PRESET) {
                    let Some(words) = view.presets().get(at).map(|preset| preset.label.clone()) else { return false };
                    if view.apply_preset(at).is_none() {
                        return false;
                    }
                    ask.announce(format!("Arranged like {words}"));
                } else if let Some(density) =
                    Density::ALL.into_iter().find(|density| screens::density_key(*density) == name)
                {
                    view.density(density);
                    ask.announce(format!("{} density", density.label()));
                } else if let Some((kind, at)) = screens::MINE_KINDS
                    .iter()
                    .enumerate()
                    .find_map(|(kind, prefix)| Some((kind, screens::numbered_by(name, prefix)?)))
                {
                    return self.arrangement(kind, at, ask);
                } else if let Some((kind, at)) = screens::row_button(name) {
                    return Self::arrange_row(view, kind, at, ask);
                } else {
                    return false;
                }
            }
        }
        true
    }

    /// One of the buttons of a kept arrangement: use it, share it or delete it.
    fn arrangement(&mut self, kind: usize, at: usize, ask: &mut Ask) -> bool {
        let Screen::Customise(view) = &mut self.screen else { return false };
        match kind {
            0 => {
                let Some(name) = view.use_mine(at) else { return false };
                ask.announce(format!("Arranged like {name}"));
            }
            1 => {
                let Some(words) = view.share(at) else { return false };
                if witty_shell::system::can_copy() {
                    ask.copy(words);
                    let words = "Copied. Send it to anyone who uses this app.";
                    ask.announce(words);
                    view.note = Some(words.into());
                } else {
                    view.note = Some("This device can't copy. Share it from a phone or a computer.".into());
                }
            }
            _ => {
                if at >= view.mine.len() {
                    return false;
                }
                let gone = view.mine.remove(at);
                ask.announce(format!("{} is deleted", gone.name));
                self.keep_arrangements();
            }
        }
        true
    }

    /// One of the buttons on a section's line.
    fn arrange_row(view: &mut Customise, kind: usize, at: usize, ask: &mut Ask) -> bool {
        let Some(title) = view.now.rows.get(at).map(|row| row.title.clone()) else { return false };
        // Focus goes with the section, to the same button if it can be used again.
        let mut follow = |view: &Customise, kind: usize, to: usize| {
            let again = match kind {
                UP => view.can_step(to, true),
                DOWN => view.can_step(to, false),
                _ => true,
            };
            let kind = match (again, kind) {
                (true, kind) => kind,
                (false, UP) => DOWN,
                (false, DOWN) => UP,
                (false, kind) => kind,
            };
            let kind = if kind == UP && !view.can_step(to, true) { HIDE } else { kind };
            if let Some(name) = screens::row_name(kind, to) {
                ask.focus(NodeId::of(name));
            }
        };
        let total = view.now.rows.len();
        let told = match kind {
            UP | DOWN => {
                let to = view.step(at, kind == UP);
                follow(view, kind, to);
                format!("{title} is now number {} of {total}", to + 1)
            }
            HIDE => {
                view.hide(at);
                follow(view, HIDE, at);
                let hidden = view.now.rows.get(at).is_some_and(|row| row.hidden);
                format!("{title} {}", if hidden { "hidden" } else { "shown" })
            }
            PIN => {
                let to = view.pin(at);
                follow(view, PIN, to);
                let pinned = view.now.rows.get(to).is_some_and(|row| row.pinned);
                format!("{title} {}", if pinned { "pinned to the top" } else { "unpinned" })
            }
            CARRY if view.carrying() == Some(at) => {
                view.put_down(true);
                format!("{title} is put down at number {} of {total}", at + 1)
            }
            CARRY => {
                if !view.pick_up(at) {
                    return false;
                }
                format!("{title} is picked up. Move it with up and down, OK puts it down, Back puts it back.")
            }
            TAB => {
                view.next_tab(at);
                let row = &view.now.rows[at];
                let tab = row.tab.as_ref().and_then(|tab| row.tabs.iter().find(|(id, _)| id == tab));
                format!("{title} opens on {}", tab.map_or("the tab the page says", |(_, label)| label.as_str()))
            }
            TOP => {
                view.turn_top(at);
                let on = matches!(view.now.rows[at].top, Some((_, true)));
                format!("{title} is {} the top menu", if on { "in" } else { "not in" })
            }
            _ => {
                let Some(size) = Size::ALL.get(kind - SIZES) else { return false };
                view.size(at, *size);
                follow(view, kind, at);
                format!("{title} cards {}", size.label().to_lowercase())
            }
        };
        ask.announce(told);
        true
    }
}
