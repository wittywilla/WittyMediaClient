//! What the pages about people hold.

use witty_client_api::types::{Account, Picture, RatedKind, RatingSystem, Role, ScreenTime, ScreenTimeReason};

use super::avatar::{self, Avatar, COLOURS, SHAPES};
use super::limits::{self, AGES, Clock, Day, Draft, FEATURES, Genres, Kind, Named, Treat, age_words};
use super::titles;
use super::{Do, EXTRA, Line, Page, Read, Room, role_words, when};
use crate::settings::{Chip, Field, Item, LEAST_PASSWORD, Press, Tile, Tone};
use crate::settings_icons;

/// A crescent moon and a sun, for the page that says the time is up.
const MOON: &str = "M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a9 9 0 1 0 11 11z";
const SUN: &str = "M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10zM11 1h2v4h-2zM11 19h2v4h-2zM1 11h4v2H1zM19 11h4v2h-4z";
/// What a day's allowance can be, in minutes.
const ALLOWANCES: [i32; 8] = [0, 30, 60, 90, 120, 180, 240, 360];

fn quiet(words: impl Into<String>) -> Item {
    Item::Text(words.into(), Tone::Quiet)
}

fn heading(words: &str) -> Item {
    Item::Heading(words.to_owned())
}

fn chip(words: impl Into<String>, what: Do) -> Chip {
    Chip::new(words, Press::People(what))
}

fn row(label: &str, value: impl Into<String>, page: Page) -> Item {
    Item::Row { label: label.to_owned(), value: value.into(), press: Press::People(Do::Open(page)) }
}

fn switch(label: &str, on: bool, works: bool, what: Do) -> Item {
    Item::Switch { label: label.to_owned(), on, press: Press::People(what), works }
}

impl Room {
    fn line(&self, line: Line, label: &str) -> Item {
        Item::Field { field: Field::People(line), label: label.to_owned(), value: self.text(line) }
    }

    /// What a page holds. `idle`: nothing is being waited for, so what changes something works.
    pub fn items(&self, page: Page, idle: bool) -> Vec<Item> {
        match page {
            Page::List => self.list(),
            Page::New => self.new_page(idle),
            Page::Devices => self.devices(idle),
            Page::Report => {
                let (report, failed) = match &self.report {
                    Read::Waiting => (None, None),
                    Read::Failed(words) => (None, Some(words.as_str())),
                    Read::Here(report) => (Some(report), None),
                };
                let mut items: Vec<Item> = self.time.as_ref().into_iter().flat_map(today).map(quiet).collect();
                items.extend(super::report::items(report, failed, self.report_clears, idle));
                items
            }
            Page::Over => self.over(),
            Page::AskTitle => self.ask_title(idle),
            Page::Parent => self.parent(idle),
            Page::LeaveByPin => vec![
                quiet("This profile is kept on this device. A parent lets it go with the PIN."),
                self.line(Line::ParentPin, "Parents' PIN"),
                Item::Chips(vec![
                    chip("Leave this profile", Do::LeaveByPin).danger().works(idle),
                    chip("Switch profile", Do::SwitchProfile),
                ]),
            ],
            Page::History => {
                let (part, failed) = match &self.watched {
                    Read::Waiting => (None, None),
                    Read::Failed(words) => (None, Some(words.as_str())),
                    Read::Here(part) => (Some(part), None),
                };
                super::history::items(part, failed, self.days, self.clears, idle)
            }
            _ => {
                let Some(person) = self.person() else { return vec![quiet("This profile isn't there any more.")] };
                match page {
                    Page::Names => self.names_page(idle),
                    Page::Picture => self.picture_page(person, idle),
                    Page::Password => self.password_page(person, idle),
                    Page::Delete => delete_page(person, idle),
                    Page::One => self.one(person, idle),
                    _ => match &self.limits {
                        Read::Waiting => vec![quiet("Loading…")],
                        Read::Failed(words) => vec![Item::Text(words.clone(), Tone::Bad)],
                        Read::Here(draft) => self.limits_page(page, draft, idle),
                    },
                }
            }
        }
    }

    fn over(&self) -> Vec<Item> {
        let Some(time) = self.time.as_ref().filter(|time| !time.allowed) else {
            let mut items: Vec<Item> = self.time.iter().flat_map(today).map(quiet).collect();
            items.push(Item::Chips(vec![chip("Go on watching", Do::Leave).main()]));
            return items;
        };
        // A child is told with a picture and few words.
        let (outline, words) = match time.reason {
            Some(ScreenTimeReason::Early) => (SUN, "Not time yet"),
            _ => (MOON, "Good night"),
        };
        let mut items = vec![Item::Big { outline, words }];
        items.extend(time.message.clone().map(|message| Item::Text(message, Tone::Lead)));
        let next = time.next_at.as_deref().and_then(|at| when::clock(at, jiff::tz::TimeZone::system()));
        items.extend(next.map(|next| quiet(format!("Again from {next}."))));
        // More minutes don't add episodes.
        let asks = !matches!(time.reason, Some(ScreenTimeReason::Episodes));
        let asked = self.mine.time_asked.filter(|_| asks);
        items.extend(asked.map(|asked| {
            let length = limits::length;
            quiet(match asked.given {
                None => format!("You asked for {} more. No answer yet.", length(asked.minutes)),
                Some(0) => "The answer was no for now.".to_owned(),
                Some(given) => format!("You were given {} more.", length(given)),
            })
        }));
        let mut chips = vec![chip("Ask a parent", Do::Open(Page::Parent)).main()];
        if asks && asked.is_none_or(|asked| asked.given.is_some()) {
            chips.push(chip("Ask for more time", Do::AskMore));
        }
        // Only where the limits say a child may ask for a title.
        if self.mine.may_ask_for_titles() {
            chips.push(chip("Ask for a title", Do::Open(Page::AskTitle)));
        }
        chips.push(chip("Switch profile", Do::SwitchProfile));
        items.push(Item::Chips(chips));
        items
    }

    /// Asks a parent for one title. Nothing is offered unless the limits say a child may; what was asked is listed
    /// with its state, and a state that can't be read is shown as waiting, never as yes.
    fn ask_title(&self, idle: bool) -> Vec<Item> {
        if !self.mine.may_ask_for_titles() {
            return vec![quiet("Titles can't be asked for on this profile.")];
        }
        let mut items = vec![
            quiet("Say the title as you call it. A parent answers yes, no, or not in time."),
            self.line(Line::Words, "The title"),
            Item::Chips(vec![
                chip("Ask", Do::SendTitle).works(idle),
                chip("Check the answers", Do::CheckTitles).works(idle),
            ]),
        ];
        items.extend(self.asked_titles.iter().map(|one| quiet(format!("{}: {}", one.words, title_state(one)))));
        items
    }

    fn parent(&self, idle: bool) -> Vec<Item> {
        let minutes = EXTRA
            .iter()
            .map(|minutes| chip(limits::length(*minutes), Do::Minutes(*minutes)).chosen(self.minutes == *minutes));
        let mut items = vec![heading("How much more, today"), Item::Chips(minutes.collect())];
        if self.mine.parents_pin_set {
            items.push(heading("A parent says yes with"));
            items.push(Item::Chips(vec![
                chip("Name and password", Do::ByPin(false)).chosen(!self.by_pin),
                chip("The parents' PIN", Do::ByPin(true)).chosen(self.by_pin),
            ]));
        }
        if self.by_pin {
            items.push(self.line(Line::ParentPin, "Parents' PIN"));
        } else {
            items.push(self.line(Line::Parent, "A parent's name"));
            items.push(self.line(Line::ParentPassword, "Their password"));
            if self.code_needed {
                items.push(self.line(Line::ParentCode, "The code from their authenticator app"));
            }
            items.push(quiet("The parent is only asked: this device stays signed in as you."));
        }
        items.push(Item::Chips(vec![chip("Give the time", Do::Give).main().works(idle)]));
        items
    }

    fn list(&self) -> Vec<Item> {
        let people = match &self.people {
            Read::Waiting => return vec![quiet("Loading…")],
            Read::Failed(words) => {
                return vec![Item::Text(words.clone(), Tone::Bad), Item::Chips(vec![chip("Try again", Do::Again)])];
            }
            Read::Here(people) => people,
        };
        let me = self.me.as_ref().map(|me| me.id.as_str());
        let mut items = Vec::new();
        for person in people {
            let mut value = vec![role_words(&person.role).to_owned()];
            if Some(person.id.as_str()) == me {
                value.insert(0, "You".into());
            }
            if !person.has_password {
                value.push("no password".into());
            }
            items.push(Item::Person {
                avatar: Avatar::of(person),
                label: avatar::called(person).to_owned(),
                value: value.join(", "),
                press: Press::People(Do::Person(person.id.clone())),
            });
        }
        items.push(Item::Chips(vec![chip("Add a profile", Do::Open(Page::New)).main()]));
        items
    }

    fn new_page(&self, idle: bool) -> Vec<Item> {
        let role = self.fresh.role;
        let mut kinds = vec![(Role::Kids, "Kids"), (Role::Guest, "Guest")];
        if self.admin {
            kinds.extend([(Role::Adult, "Adult"), (Role::Admin, "Administrator")]);
        }
        let about = match role {
            Role::Kids => "Sees only what suits the age, and what you allow. You can set times too.",
            Role::Guest => "For visitors. What a guest watches isn't mixed with anybody else's.",
            Role::Adult => "Sees everything you don't limit, and may look after kids if the server allows it.",
            _ => "Runs the server: every setting, every library and every profile.",
        };
        let chips = kinds.into_iter().map(|(kind, words)| chip(words, Do::Role(kind)).chosen(kind == role)).collect();
        let mut items = vec![heading("Kind of profile"), Item::Chips(chips), quiet(about)];
        items.push(self.line(Line::Name, "Name"));
        items.push(self.line(Line::Shown, "Shown name (if it's another)"));
        items.extend(picture_choices(self.text(Line::Name).trim(), self.picture.as_ref()));
        if role == Role::Kids {
            items.push(heading("Age limit"));
            let ages = AGES.iter().filter_map(|(age, words)| Some((age.as_ref()?, words)));
            items.push(Item::Chips(
                ages.map(|(age, words)| chip(*words, Do::NewAge(*age)).chosen(self.fresh.age == *age)).collect(),
            ));
            items.push(quiet("Titles without a rating are hidden. You can change that afterward."));
        }
        items.push(heading("Password"));
        items.push(quiet(match role {
            Role::Kids | Role::Guest => {
                "Leave it empty to sign in with a tap at home. Away from home a password is \
                needed."
            }
            _ => "At least 8 characters.",
        }));
        items.push(self.line(Line::Password, "Password"));
        items.push(self.line(Line::Again, "Repeat the password"));
        items.push(Item::Chips(vec![chip("Add the profile", Do::Create).main().works(idle)]));
        items
    }

    fn one(&self, person: &Account, idle: bool) -> Vec<Item> {
        let mine = self.mine();
        let mut items = vec![Item::Avatar(Avatar::of(person), avatar::called(person).to_owned())];
        let mut about = role_words(&person.role).to_owned();
        if person.display_name.is_some() {
            about = format!("{about}. Signs in as {}.", person.name);
        }
        items.push(quiet(about));
        // The names are for whoever looks after the account; one's picture is one's own.
        if self.looks_after() {
            items.push(row("Name", avatar::called(person), Page::Names));
        }
        if !mine || self.mine.may("editProfile") {
            items.push(row("Picture", "", Page::Picture));
        }
        if mine {
            items.push(Item::Row {
                label: "Password".into(),
                value: String::new(),
                press: Press::Open(crate::settings::Page::Password),
            });
            items.push(row("Devices signed in", "", Page::Devices));
            items.push(row("History", "", Page::History));
            if let Some(time) = self.time.as_ref().filter(|time| super::over::limited(time)) {
                items.push(heading("Screen time"));
                items.extend(today(time).into_iter().map(quiet));
                items.push(Item::Chips(vec![chip("Ask a parent for more", Do::Open(Page::Parent))]));
            }
            return items;
        }
        items.push(row("Password", if person.has_password { "Set" } else { "None" }, Page::Password));
        if person.role != Role::Admin {
            items.push(heading("Limits"));
            match &self.limits {
                Read::Waiting => items.push(quiet("Loading…")),
                Read::Failed(words) => items.push(Item::Text(
                    format!("The limits couldn't be read, so they can't be changed. {words}"),
                    Tone::Bad,
                )),
                Read::Here(draft) => {
                    if let Some(words) = draft.newer().then(|| draft.problem()).flatten() {
                        items.push(Item::Text(words.into(), Tone::Bad));
                    }
                    items.push(row("What they see", draft.sees(), Page::Sees));
                    items.push(row("What they can do", draft.does(), Page::Does));
                    items.push(row("Screen time", draft.when(), Page::Time));
                    if draft.changed() || self.switches.here().is_some_and(|set| set.changed()) {
                        items.push(Item::Text("There are changes that aren't saved.".into(), Tone::Bad));
                    }
                    items.push(save(draft, idle, self.switches_changed()));
                }
            }
        }
        if person.role != Role::Admin {
            items.push(row("Report", "", Page::Report));
        }
        items.push(row("History", "", Page::History));
        let mut last = Vec::new();
        if self.admin && person.two_factor && person.role != Role::Admin {
            last.push(chip("Turn off their two-step sign-in", Do::ResetTwoStep).works(idle));
        }
        last.push(chip("Delete this profile", Do::Open(Page::Delete)).danger());
        items.push(heading("This profile"));
        items.push(Item::Chips(last));
        items
    }

    fn names_page(&self, idle: bool) -> Vec<Item> {
        vec![
            self.line(Line::Name, "Name to sign in with"),
            self.line(Line::Shown, "Name to show, if it's another one"),
            switch("Show the name to sign in with too", self.show_username, idle, Do::ShowUsername),
            Item::Chips(vec![chip("Save", Do::SaveNames).main().works(idle)]),
        ]
    }

    fn picture_page(&self, person: &Account, idle: bool) -> Vec<Item> {
        let now = self.picture.as_ref();
        let mut items = picture_choices(avatar::called(person), now);
        items.push(Item::Chips(vec![
            chip("Save", Do::SavePicture).main().works(idle && person.picture.as_ref() != now),
        ]));
        items
    }

    fn password_page(&self, person: &Account, idle: bool) -> Vec<Item> {
        let mut items = vec![
            quiet(format!(
                "A new password of at least {LEAST_PASSWORD} characters, for somebody who forgot theirs. They're \
                 signed out everywhere."
            )),
            self.line(Line::Password, "New password"),
            self.line(Line::Again, "Repeat the new password"),
            Item::Chips(vec![chip("Set the password", Do::SavePassword).main().works(idle)]),
        ];
        if person.has_password && matches!(person.role, Role::Kids | Role::Guest) {
            items.push(heading("Without a password"));
            items.push(quiet("A tap signs in at home. Away from home this profile then can't sign in at all."));
            items.push(Item::Chips(vec![chip("Remove the password", Do::NoPassword).danger().works(idle)]));
        }
        items
    }

    fn devices(&self, idle: bool) -> Vec<Item> {
        let sessions = match &self.sessions {
            Read::Waiting => return vec![quiet("Loading…")],
            Read::Failed(words) => return vec![Item::Text(words.clone(), Tone::Bad)],
            Read::Here(sessions) => sessions,
        };
        let now = jiff::Timestamp::now();
        let mut items = vec![quiet(
            "Every device that is signed in as you. Sign out one you don't know, and change your password.",
        )];
        // This device first, on a card of its own; each of the others has its own button under it.
        let (mine, others): (Vec<_>, Vec<_>) = sessions.iter().partition(|session| session.current);
        let others_at = mine.len();
        for (place, session) in mine.into_iter().chain(others).enumerate() {
            if place == others_at && others_at > 0 {
                items.push(heading("Other devices"));
            }
            let used = when::ago(&session.last_seen_at, now).map(|ago| format!("Used {ago}."));
            let since = when::ago(&session.created_at, now).map(|ago| format!("Signed in {ago}."));
            let at = match session.place.as_str() {
                "machine" => Some("On the server itself."),
                "home" => Some("On your home network."),
                "vpn" => Some("Over a VPN."),
                "internet" => Some("Over the internet."),
                _ => None,
            };
            let words: Vec<String> = used.into_iter().chain(since).chain(at.map(String::from)).collect();
            items.push(Item::Tile(Tile {
                icon: settings_icons::named("Devices"),
                tint: "#7f46b8".into(),
                label: session.device.clone(),
                detail: words.join(" "),
                here: session.current,
                ..Tile::default()
            }));
            if !session.current {
                let words = format!("Sign out {}", session.device);
                items.push(Item::Chips(vec![
                    chip("Sign out", Do::SignOutDevice(session.id.clone())).danger().spoken(words).works(idle),
                ]));
            }
        }
        if self.others().count() > 1 {
            items.push(heading("All of them"));
            items.push(Item::Chips(vec![chip("Sign out every other device", Do::SignOutOthers).danger().works(idle)]));
        }
        items
    }

    fn limits_page(&self, page: Page, draft: &Draft, idle: bool) -> Vec<Item> {
        let mut items = match page {
            Page::Sees => self.sees(draft),
            Page::Libraries => self.libraries(draft),
            Page::Genres => self.genres(draft),
            Page::Titles => self.titles(draft, idle),
            Page::Does => {
                let mut items = does(draft);
                items.extend(self.module_switches(draft));
                items
            }
            _ => self.time_page(draft, idle),
        };
        if let Some(words) = draft.problem() {
            items.push(Item::Text(words.into(), Tone::Bad));
        }
        items.push(save(draft, idle, self.switches_changed()));
        items
    }

    fn switches_changed(&self) -> bool {
        self.switches.here().is_some_and(|set| set.changed())
    }

    /// A section for each module that has switches. Ones that couldn't be read say so, and nothing of them is changed.
    fn module_switches(&self, draft: &Draft) -> Vec<Item> {
        let set = match &self.switches {
            Read::Waiting => return vec![heading("Modules"), quiet("Loading…")],
            Read::Failed(words) => {
                let words = format!("What the modules may do couldn't be read, so it isn't changed. {words}");
                return vec![heading("Modules"), Item::Text(words, Tone::Bad)];
            }
            Read::Here(set) => set,
        };
        set.show();
        let mut items = Vec::new();
        for module in set.modules.iter().filter(|module| !module.switches.is_empty()) {
            items.push(heading(&module.name));
            if !module.enabled {
                items.push(quiet("This module is turned off on the server."));
            }
            for one in &module.switches {
                let label = if one.new { format!("{} · New", one.label) } else { one.label.clone() };
                let works = module.enabled && !draft.newer();
                items.push(switch(&label, !set.off(one), works, Do::Module(one.id.clone())));
            }
        }
        items
    }

    fn sees(&self, draft: &Draft) -> Vec<Item> {
        let kind = self.age_of;
        let mut of = vec![chip("Everything", Do::AgeOf(None)).chosen(kind.is_none())];
        of.extend(Kind::ALL.iter().map(|one| {
            let words = match draft.age(Some(*one)) {
                Some(limit) => format!("{}: {}", one.words(), age_words(Some(limit))),
                None => one.words().to_owned(),
            };
            chip(words, Do::AgeOf(Some(*one))).chosen(kind == Some(*one))
        }));
        let now = draft.age(kind);
        let mut ages: Vec<Chip> = AGES
            .iter()
            .map(|(age, words)| {
                let words = if kind.is_some() && age.is_none() { "As for everything" } else { words };
                chip(words, Do::Age(kind, *age)).chosen(now.map(|limit| limit.age) == *age)
            })
            .collect();
        // An age set somewhere else that isn't one of the steps is shown too, or nothing would look chosen.
        if let Some(limit) = now.filter(|limit| !AGES.iter().any(|(age, _)| *age == Some(limit.age))) {
            ages.push(chip(age_words(Some(limit)), Do::Age(kind, Some(limit.age))).chosen(true));
        }
        let mut items = vec![heading("Age limit for"), Item::Chips(of), heading("Ages"), Item::Chips(ages)];
        if let Some(limit) = now {
            let through = lets_through(&self.ratings, kind, limit.age);
            if !through.is_empty() {
                items.push(quiet(format!("Lets through up to: {through}")));
            }
            items.push(switch("Show titles without a rating", limit.unrated, true, Do::Unrated(!limit.unrated)));
        }
        items.push(heading("More"));
        let libraries = draft.now.library_ids.as_ref().map_or("All".to_owned(), |ids| ids.len().to_string());
        items.push(row("Libraries", libraries, Page::Libraries));
        let named = draft.genres_named().count() + draft.now.blocked_tags.as_ref().map_or(0, Vec::len);
        items.push(row("Genres and tags", if named == 0 { String::new() } else { named.to_string() }, Page::Genres));
        let named = draft.named().len();
        items.push(row(
            "Titles and collections",
            if named == 0 { String::new() } else { named.to_string() },
            Page::Titles,
        ));
        let channels = draft.channels();
        items.push(heading("Channels"));
        items.push(switch(
            "Channels made from the libraries",
            channels.library,
            true,
            Do::LibraryChannels(!channels.library),
        ));
        items.push(switch("Channels from a TV tuner", channels.tuner, true, Do::TunerChannels(!channels.tuner)));
        items
    }

    fn libraries(&self, draft: &Draft) -> Vec<Item> {
        let Some(choices) = &self.choices else { return vec![quiet("Loading…")] };
        let every = draft.now.library_ids.is_none();
        let mut items = vec![
            switch("Every library", every, true, Do::EveryLibrary(!every)),
            quiet("With this on, libraries that are added later are seen too."),
        ];
        if !every {
            items.push(heading("Only these"));
            items.extend(
                choices
                    .libraries
                    .iter()
                    .map(|(id, name)| switch(name, draft.library(id), true, Do::Library(id.clone()))),
            );
        }
        items
    }

    fn genres(&self, draft: &Draft) -> Vec<Item> {
        let mut names: Vec<String> = self.choices.iter().flat_map(|choices| choices.genres.clone()).collect();
        names.extend(draft.genres_named().cloned());
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        let hide = draft.genres == Genres::Hide;
        let mut items = vec![
            heading("Genres"),
            Item::Chips(vec![
                chip("Hide these", Do::GenresAre(Genres::Hide)).chosen(hide),
                chip("Show only these", Do::GenresAre(Genres::Only)).chosen(!hide),
            ]),
        ];
        if self.choices.is_none() {
            items.push(quiet("Loading…"));
        }
        for name in names {
            let on = draft.genre(&name);
            items.push(switch(&name, on, true, Do::Genre(name.clone())));
        }
        items.push(self.line(Line::Genre, "Another genre"));
        items.push(Item::Chips(vec![chip("Add", Do::AddGenre)]));
        items.push(heading("Tags"));
        items.push(self.line(Line::Tags, "Hide videos with these tags, with commas between them"));
        items
    }

    fn titles(&self, draft: &Draft, idle: bool) -> Vec<Item> {
        let mut items = vec![quiet("What is named here counts more than the age, the libraries and the genres.")];
        let treats = |items: &mut Vec<Item>, named: Named, id: &str, name: &str| {
            let now = draft.treats(named, id);
            items.push(Item::Heading(name.to_owned()));
            items.push(Item::Chips(
                [Treat::ByRating, Treat::Always, Treat::Never]
                    .into_iter()
                    .map(|treat| {
                        let what = Do::Treat(named, id.to_owned(), treat);
                        chip(treat.words(), what).chosen(treat == now).spoken(format!("{name}: {}", treat.words()))
                    })
                    .collect(),
            ));
        };
        let called = |named: Named, id: &str| {
            let known = self.choices.iter().flat_map(|choices| &choices.titles);
            known
                .chain(self.found.iter().flatten())
                .find(|(kind, known, _)| *kind == named && known == id)
                .map_or_else(|| "A title that isn't there any more".to_owned(), |(.., name)| name.clone())
        };
        for (named, id) in draft.named() {
            treats(&mut items, named, &id, &called(named, &id));
        }
        items.push(heading("Add a title"));
        items.push(self.line(Line::Find, "Its name"));
        items.push(Item::Chips(vec![chip("Find", Do::Find).works(idle)]));
        for (named, id, name) in self.found.iter().flatten() {
            if draft.treats(*named, id) == Treat::ByRating {
                treats(&mut items, *named, id, name);
            }
        }
        if let Some(choices) = self.choices.as_ref().filter(|choices| !choices.collections.is_empty()) {
            items.push(heading("Collections"));
            for (id, name) in &choices.collections {
                treats(&mut items, Named::Collection, id, name);
            }
        }
        items
    }

    fn time_page(&self, draft: &Draft, idle: bool) -> Vec<Item> {
        let mut items = vec![heading("Today")];
        match &self.time {
            None => items.push(quiet("Loading…")),
            Some(time) => {
                items.extend(today(time).into_iter().map(quiet));
                items.push(Item::Chips(
                    EXTRA
                        .iter()
                        .map(|minutes| {
                            chip(format!("{} more", limits::length(*minutes)), Do::Extra(*minutes)).works(idle)
                        })
                        .collect(),
                ));
            }
        }
        for (day, words) in [(Day::School, "On a school day"), (Day::Weekend, "On a weekend day")] {
            let now = draft.allowance(day);
            items.push(heading(words));
            let mut chips: Vec<Chip> = ALLOWANCES
                .iter()
                .map(|minutes| chip(limits::length(*minutes), Do::Allowance(day, *minutes)).chosen(now == *minutes))
                .collect();
            if !ALLOWANCES.contains(&now) {
                chips.push(chip(limits::length(now), Do::Allowance(day, now)).chosen(true));
            }
            items.push(Item::Chips(chips));
        }
        items.push(heading("Episodes a day"));
        let now = draft.episodes();
        let mut most: Vec<i32> = vec![0, 1, 2, 3, 5, 10];
        if !most.contains(&now) {
            most.push(now);
        }
        let chips = most.into_iter().map(|one| {
            let words = if one == 0 { "No limit".to_owned() } else { one.to_string() };
            chip(words, Do::Episodes(one)).chosen(now == one).spoken(match one {
                0 => "Episodes a day: no limit".to_owned(),
                _ => format!("Episodes a day: {one}"),
            })
        });
        items.push(Item::Chips(chips.collect()));
        for (clock, words) in [
            (Clock::From, "Not before"),
            (Clock::SchoolNight, "Bedtime before a school day"),
            (Clock::Weekend, "Bedtime on other nights"),
        ] {
            items.push(heading(words));
            let now = draft.clock(clock);
            items.push(Item::Text(now.map_or("No time set".into(), str::to_owned), Tone::Plain));
            items.push(Item::Chips(vec![
                chip("Earlier", Do::Move(clock, -1)).spoken(format!("{words}: earlier")),
                chip("Later", Do::Move(clock, 1)).spoken(format!("{words}: later")),
                chip("No time", Do::NoClock(clock)).spoken(format!("{words}: no time")).works(now.is_some()),
            ]));
        }
        items
    }
}

fn save(draft: &Draft, idle: bool, switched: bool) -> Item {
    // What is typed and not in the limits yet (the tags) is saved with them, so Save always works.
    Item::Chips(vec![
        chip("Save the limits", Do::SaveLimits).main().works(idle && draft.problem().is_none()),
        chip("Undo changes", Do::UndoLimits).works(draft.changed() || switched),
    ])
}

fn does(draft: &Draft) -> Vec<Item> {
    let mut items: Vec<Item> = FEATURES
        .iter()
        .map(|(feature, words)| {
            let may = draft.may(feature);
            switch(words, may, true, Do::May(*feature, !may))
        })
        .collect();
    let kept = draft.now.kept_on_device == Some(true);
    items.push(heading("On this profile's own device"));
    items.push(switch("Only a parent can sign out or switch profile", kept, true, Do::KeptOnDevice(!kept)));
    items.push(quiet("Leaving this profile then takes the parents' PIN."));
    items
}

/// A picture and what it can be: the first letter or a shape, and the shape's colour.
fn picture_choices(name: &str, now: Option<&Picture>) -> Vec<Item> {
    let mut shapes = vec![chip("First letter", Do::Letter).chosen(now.is_none())];
    shapes.extend(SHAPES.iter().map(|(shape, words, outline)| {
        let chosen = now.is_some_and(|now| now.shape == *shape);
        chip(*words, Do::Shape(*shape)).chosen(chosen).shape(outline)
    }));
    let described = if name.is_empty() { "The new picture".to_owned() } else { format!("{name}'s picture") };
    let mut items = vec![Item::Avatar(Avatar::new(name, now), described), heading("Picture"), Item::Chips(shapes)];
    if let Some(now) = now {
        items.push(heading("Color"));
        let colours = COLOURS.iter().map(|(colour, words, _)| {
            chip(*words, Do::Colour(*colour)).chosen(now.colour == *colour).swatch(&avatar::hex(colour))
        });
        items.push(Item::Chips(colours.collect()));
    }
    items
}

/// The highest rating of each system that an age lets through, such as "PG-13, 12A, FSK 12". For one kind of title,
/// or for films and shows when the age is for everything.
fn lets_through(systems: &[RatingSystem], kind: Option<Kind>, age: i32) -> String {
    let kinds: &[RatedKind] = match kind {
        None => &[RatedKind::Film, RatedKind::Tv],
        Some(Kind::Films) => &[RatedKind::Film],
        Some(Kind::Shows) => &[RatedKind::Tv],
        Some(Kind::Games) => &[RatedKind::Game],
        Some(Kind::Music) => &[RatedKind::Music],
        Some(Kind::Books) => &[RatedKind::Book],
    };
    let mut labels: Vec<&str> = Vec::new();
    for system in systems.iter().filter(|system| system.kinds.iter().any(|one| kinds.contains(one))) {
        if let Some(top) = system.ratings.iter().rfind(|step| step.age <= age)
            && !labels.contains(&top.label.as_str())
        {
            labels.push(&top.label);
        }
    }
    labels.join(", ")
}

fn delete_page(person: &Account, idle: bool) -> Vec<Item> {
    let name = avatar::called(person);
    vec![
        Item::Text(
            format!(
                "{name}'s profile is deleted, with what was watched, the lists, the notes and the settings that were \
                 kept for it. This can't be undone."
            ),
            Tone::Bad,
        ),
        Item::Chips(vec![chip(format!("Delete {name}"), Do::Delete).danger().works(idle)]),
    ]
}

/// The seconds of something as minutes, told whole.
fn told(seconds: i64) -> String {
    match i32::try_from(seconds.max(0) / 60).unwrap_or(i32::MAX) {
        0 => "less than a minute".to_owned(),
        minutes => limits::length(minutes),
    }
}

/// How somebody's screen time stands today.
pub fn today(time: &ScreenTime) -> Vec<String> {
    // Nothing is said of a time too short to count.
    let watched = (time.used_seconds >= 60).then(|| format!("Watched today: {}.", told(time.used_seconds)));
    let mut words: Vec<String> = watched.into_iter().collect();
    if let Some(left) = time.remaining_seconds.filter(|_| time.allowed) {
        words.push(format!("Left: {}.", told(left)));
    }
    if time.extra_seconds > 0 {
        words.push(format!("Extra given today: {}.", told(time.extra_seconds)));
    }
    let clock = |at: &Option<String>| when::clock(at.as_deref()?, jiff::tz::TimeZone::system());
    if time.allowed {
        if let Some(until) = clock(&time.until) {
            words.push(format!("Until {until}."));
        }
    } else {
        words.extend(
            match time.reason {
                // The server's own words above say it.
                Some(ScreenTimeReason::Episodes) => None,
                reason => Some(match reason {
                    Some(ScreenTimeReason::Allowance) => "Today's time is used up.",
                    Some(ScreenTimeReason::Bedtime) => "It's past bedtime.",
                    Some(ScreenTimeReason::Early) => "It's too early in the day.",
                    _ => "Watching isn't allowed now.",
                }),
            }
            .map(str::to_owned),
        );
        if let Some(next) = clock(&time.next_at) {
            words.push(format!("Again from {next}."));
        }
    }
    words
}

/// What a request for a title says, in the child's words.
fn title_state(one: &titles::Request) -> &'static str {
    match one.state {
        titles::State::Yes if one.once == Some(true) => "yes, for one viewing",
        titles::State::Yes => "yes",
        titles::State::No => "no, not this time",
        titles::State::Ended => "ended, nobody answered in time",
        titles::State::Waiting | titles::State::Unknown => "waiting for a parent",
    }
}
