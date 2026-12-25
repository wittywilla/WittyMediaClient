//! The people of the server: their profiles, what each may see and do, their time, and the devices they are signed in on.
//! These pages are part of the app's settings ([`crate::settings`] draws them and asks for the password again when the
//! server wants it), and what they hold and do is here, without a window.
//!
//! Limits fail closed: nothing about them can be changed before they have been read, a new Kids profile never exists
//! without its limits, and what this app can't read it never saves over.

pub mod avatar;
pub mod history;
pub mod limits;
pub mod mine;
pub mod over;
mod pages;
pub mod report;
pub mod switches;
#[cfg(test)]
mod tests;
pub mod titles;
pub mod when;

use witty_client_api::Secret;
use witty_client_api::types::{
    Account, AccountInput, Activity, LimitFeature, Limits, NewAccount, Picture, PictureColour, PictureShape,
    RatingSystem, Role, ScreenTime, Session,
};

use crate::settings::LEAST_PASSWORD;
use limits::{Clock, Day, Draft, Genres, KIDS_AGE, Kind, Named, Treat};

/// The most minutes given at once.
const EXTRA: [i32; 4] = [15, 30, 60, 120];
/// How much a child asks for from the page that says the time is up.
const ASKED: i32 = 30;

/// A page about people.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// Everyone this person looks after, and themself.
    List,
    New,
    One,
    Names,
    Picture,
    Password,
    Sees,
    Libraries,
    Genres,
    Titles,
    Does,
    Time,
    Delete,
    /// The devices this account is signed in on.
    Devices,
    /// One's own time is over.
    Over,
    /// A parent gives more, here.
    Parent,
    /// What was watched.
    History,
    /// The parents' PIN, to leave a profile that is kept on its device.
    LeaveByPin,
    /// What a profile with limits watched and was refused.
    Report,
    /// A child asks a parent for one title, and sees what became of it.
    AskTitle,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Self::List => "People and parental limits",
            Self::New => "New profile",
            Self::One => "Profile",
            Self::Names => "Name",
            Self::Picture => "Picture",
            Self::Password => "Password",
            Self::Sees => "What they see",
            Self::Libraries => "Libraries",
            Self::Genres => "Genres and tags",
            Self::Titles => "Titles and collections",
            Self::Does => "What they can do",
            Self::Time => "Screen time",
            Self::Delete => "Delete this profile",
            Self::Devices => "Devices signed in",
            Self::Over => "No more for now",
            Self::Parent => "Ask a parent",
            Self::History => "History",
            Self::LeaveByPin => "Leave this profile",
            Self::Report => "Report",
            Self::AskTitle => "Ask for a title",
        }
    }

    /// Whether the page is about the limits, which have to be read first.
    fn limits(self) -> bool {
        matches!(self, Self::Sees | Self::Libraries | Self::Genres | Self::Titles | Self::Does | Self::Time)
    }
}

/// A line somebody types into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Line {
    Name,
    Shown,
    Password,
    Again,
    Tags,
    Genre,
    Find,
    /// The title a child asks a parent for.
    Words,
    /// The parent's name, password and code, and the parents' PIN.
    Parent,
    ParentPassword,
    ParentCode,
    ParentPin,
}

impl Line {
    pub fn secret(self) -> bool {
        matches!(self, Self::Password | Self::Again | Self::ParentPassword | Self::ParentPin)
    }

    pub fn takes(self, letter: char) -> bool {
        match self {
            Self::ParentPin => letter.is_ascii_digit(),
            Self::ParentCode => letter.is_ascii_alphanumeric() || letter == '-',
            _ => !letter.is_control(),
        }
    }

    pub fn most(self) -> usize {
        match self {
            Self::Name | Self::Shown | Self::Parent => 64,
            Self::Password | Self::Again | Self::ParentPassword => 256,
            Self::ParentCode => 32,
            Self::ParentPin => 12,
            Self::Tags => 1000,
            Self::Genre => 60,
            Self::Find => 100,
            Self::Words => 200,
        }
    }
}

/// What a button does.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    ShowUsername,
    Open(Page),
    /// The page of one person.
    Person(String),
    // A new profile, and a changed one.
    Role(Role),
    NewAge(i32),
    Create,
    SaveNames,
    Shape(PictureShape),
    Colour(PictureColour),
    /// The first letter in place of a picture.
    Letter,
    SavePicture,
    SavePassword,
    NoPassword,
    ResetTwoStep,
    Delete,
    // Limits.
    Age(Option<Kind>, Option<i32>),
    /// Which kind of title the ages are chosen for.
    AgeOf(Option<Kind>),
    Unrated(bool),
    EveryLibrary(bool),
    Library(String),
    GenresAre(Genres),
    Genre(String),
    AddGenre,
    Treat(Named, String, Treat),
    Find,
    LibraryChannels(bool),
    TunerChannels(bool),
    May(LimitFeature, bool),
    /// Turns one of a module's switches.
    Module(String),
    KeptOnDevice(bool),
    Allowance(Day, i32),
    /// How many different episodes may be started a day.
    Episodes(i32),
    Move(Clock, i32),
    NoClock(Clock),
    SaveLimits,
    UndoLimits,
    Extra(i32),
    // Devices.
    SignOutDevice(String),
    SignOutOthers,
    Again,
    // One's own time.
    /// A parent says yes with the PIN, and not with a name and password.
    ByPin(bool),
    Minutes(i32),
    Give,
    /// Asks whoever looks after this profile for more time, from where they are.
    AskMore,
    /// Sends the title typed on the ask-for-a-title page.
    SendTitle,
    /// Reads the answers to what was asked for.
    CheckTitles,
    SwitchProfile,
    HistoryDays(i32),
    HistoryMore,
    /// Deleting it is asked about first.
    HistoryClear(bool),
    HistoryClearGo,
    /// Leaves the profile, with the PIN that was typed.
    LeaveByPin,
    ReportAgain,
    /// Clearing the report is asked about first.
    ReportClear(bool),
    ReportClearGo,
    /// Done with the page that says the time is over.
    Leave,
}

/// What is asked of the server.
#[derive(Clone, Debug)]
pub enum Ask {
    List,
    /// A new profile, with its limits put on it before anybody can use it, and the name it is shown by.
    Create(Box<NewAccount>, Option<Box<Limits>>, Option<String>),
    /// The server's rating systems, for saying what an age lets through.
    Ratings,
    Change(String, Box<AccountInput>),
    MyPicture(Option<Picture>),
    SetPassword(String, Secret),
    NoPassword(String),
    ResetTwoStep(String),
    Delete(String),
    Limits(String),
    SetLimits(String, Box<Limits>),
    Switches(String),
    /// Each switch by its id, and whether it is off.
    SetSwitches(String, Vec<(String, bool)>),
    /// What limits can be about: libraries, collections, genres, and what the titles named in them are called.
    Choices(Vec<(Named, String)>),
    Find(String),
    ScreenTime(String),
    Extra(String, i32),
    /// Asks those who look after this profile for more time today.
    Request(i32),
    /// What this profile has asked a parent for, one title at a time.
    TitleRequests,
    /// Asks a parent for one title, by the words it is called and the title the app means, when it knows one.
    RequestTitle(String, Option<String>),
    Sessions,
    SignOut(Vec<String>),
    /// A parent who is here gives this account more time.
    More {
        whose: String,
        minutes: i32,
        parent: Parent,
    },
    /// What this account may do.
    Mine,
    History(history::Want),
    /// Deletes what was watched: one's own, or an account's.
    ClearHistory(Option<String>),
    /// Ends the sign-in of a profile that is kept on its device, with the parents' PIN.
    LeaveByPin(Secret),
    Activity(String),
    ClearActivity(String),
}

/// How a parent who is here says who they are.
#[derive(Clone, Debug)]
pub enum Parent {
    Account { name: String, password: Secret, code: Option<String> },
    Pin(Secret),
}

/// What there is to choose from in limits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices {
    pub libraries: Vec<(String, String)>,
    pub collections: Vec<(String, String)>,
    pub genres: Vec<String>,
    /// What the titles named one by one are called.
    pub titles: Vec<(Named, String, String)>,
}

/// What the server said.
#[derive(Debug)]
pub enum Told {
    People(Vec<Account>),
    Person(Box<Account>),
    Limits(Box<Limits>),
    Switches(Box<switches::Answer>),
    Choices(Box<Choices>),
    Ratings(Vec<RatingSystem>),
    /// Titles found by name: what each is, its id and its name.
    Found(Vec<(Named, String, String)>),
    ScreenTime(Box<ScreenTime>),
    Sessions(Vec<Session>),
    /// The parent's account wants a code as well.
    CodeNeeded,
    Asked(mine::Asked),
    Titles(Vec<titles::Request>),
    TitleAsked(titles::Request),
    Mine(mine::Mine),
    History(history::Part),
    Activity(Box<Activity>),
    Done,
}

/// What comes of a press or an answer.
#[derive(Debug)]
pub enum Turn {
    None,
    Ask(Ask),
    Go(Page),
    /// Back to the page before, with something to say.
    Back(String),
    Say(String, bool),
    /// Who's watching?
    Switch,
    /// Out of the settings.
    Leave,
    /// The server let the profile go: its sign-in is over.
    Left,
}

fn say(words: &str) -> Turn {
    Turn::Say(words.to_owned(), true)
}

/// A new profile while it is filled in.
#[derive(Clone, Debug, PartialEq)]
struct Fresh {
    role: Role,
    age: i32,
}

/// How far something read from the server is.
#[derive(Clone, Debug, PartialEq)]
enum Read<T> {
    Waiting,
    Here(T),
    Failed(String),
}

impl<T> Read<T> {
    fn here(&self) -> Option<&T> {
        if let Self::Here(there) = self { Some(there) } else { None }
    }
}

/// Everything these pages know.
pub struct Room {
    admin: bool,
    pub me: Option<Account>,
    people: Read<Vec<Account>>,
    /// Whose page is open.
    whose: Option<String>,
    fresh: Fresh,
    picture: Option<Picture>,
    /// Whether the name to sign in with shows beside the one that is shown.
    show_username: bool,
    limits: Read<Draft>,
    switches: Read<switches::Set>,
    choices: Option<Choices>,
    /// Empty until the server has said.
    ratings: Vec<RatingSystem>,
    age_of: Option<Kind>,
    found: Option<Vec<(Named, String, String)>>,
    time: Option<ScreenTime>,
    sessions: Read<Vec<Session>>,
    minutes: i32,
    by_pin: bool,
    code_needed: bool,
    /// What this account may do: nothing, until the server has said.
    pub mine: mine::Mine,
    watched: Read<history::Part>,
    days: i32,
    report: Read<Activity>,
    /// Whether the report is being asked about clearing.
    report_clears: bool,
    /// Whether deleting the history was asked for, and not yet meant.
    clears: bool,
    texts: std::collections::BTreeMap<Line, String>,
    /// The titles this profile has asked for, newest first, as the server last said.
    asked_titles: Vec<titles::Request>,
}

impl Room {
    pub fn new(admin: bool) -> Self {
        Self {
            admin,
            me: None,
            people: Read::Waiting,
            whose: None,
            fresh: Fresh { role: Role::Kids, age: KIDS_AGE },
            picture: None,
            show_username: false,
            limits: Read::Waiting,
            switches: Read::Waiting,
            choices: None,
            ratings: Vec::new(),
            age_of: None,
            found: None,
            time: None,
            sessions: Read::Waiting,
            minutes: EXTRA[0],
            by_pin: false,
            code_needed: false,
            mine: mine::Mine::default(),
            watched: Read::Waiting,
            days: history::FIRST,
            clears: false,
            report: Read::Waiting,
            report_clears: false,
            texts: Default::default(),
            asked_titles: Vec::new(),
        }
    }

    /// Opened because this profile's time is over.
    pub fn time_over(&mut self, time: ScreenTime) {
        self.time = Some(time);
    }

    /// Whether this person looks after others at all: the server says no to a child or a guest.
    pub fn looks_after(&self) -> bool {
        self.admin || self.me.as_ref().is_some_and(|me| matches!(me.role, Role::Adult | Role::Admin))
    }

    fn person(&self) -> Option<&Account> {
        let id = self.whose.as_deref()?;
        let listed = self.people.here().and_then(|people| people.iter().find(|one| one.id == id));
        listed.or_else(|| self.me.as_ref().filter(|me| me.id == id))
    }

    fn mine(&self) -> bool {
        self.me.as_ref().is_some_and(|me| self.whose.as_deref() == Some(me.id.as_str()))
    }

    pub fn text(&self, line: Line) -> String {
        self.texts.get(&line).cloned().unwrap_or_default()
    }

    pub fn store(&mut self, line: Line, text: String) {
        self.texts.insert(line, text);
    }

    /// Nothing typed is kept when a page is left.
    pub fn forget_typed(&mut self) {
        self.texts.clear();
    }

    /// A page is opened: what it needs from the server.
    pub fn enter(&mut self, page: Page) -> Option<Ask> {
        self.texts.clear();
        match page {
            Page::List => {
                self.whose = None;
                Some(Ask::List)
            }
            Page::New => {
                self.fresh = Fresh { role: Role::Kids, age: KIDS_AGE };
                self.picture = None;
                None
            }
            Page::Names => {
                let (name, shown) = self
                    .person()
                    .map(|person| (person.name.clone(), person.display_name.clone().unwrap_or_default()))?;
                self.store(Line::Name, name);
                self.store(Line::Shown, shown);
                self.show_username = self.person().is_some_and(|person| person.show_username);
                None
            }
            Page::Picture => {
                self.picture = self.person().and_then(|person| person.picture.clone());
                None
            }
            Page::One => {
                (self.limits, self.time, self.found) = (Read::Waiting, None, None);
                self.switches = Read::Waiting;
                let person = self.person()?;
                // A child sees how their own time stands.
                if self.mine() && !matches!(person.role, Role::Admin) {
                    return Some(Ask::ScreenTime(person.id.clone()));
                }
                // One's own limits aren't one's own to see, and an administrator has none.
                let limited = !self.mine() && person.role != Role::Admin;
                limited.then(|| Ask::Limits(person.id.clone()))
            }
            Page::Genres => {
                let tags = self.limits.here().map(Draft::tags).unwrap_or_default();
                self.store(Line::Tags, tags);
                self.want_choices()
            }
            Page::Libraries | Page::Titles => self.want_choices(),
            Page::AskTitle => self.mine.may_ask_for_titles().then_some(Ask::TitleRequests),
            Page::Time => {
                self.time = None;
                self.whose.clone().map(Ask::ScreenTime)
            }
            Page::Devices => {
                self.sessions = Read::Waiting;
                Some(Ask::Sessions)
            }
            Page::Parent => {
                (self.minutes, self.code_needed) = (EXTRA[0], false);
                self.by_pin &= self.mine.parents_pin_set;
                None
            }
            Page::History => {
                (self.watched, self.days, self.clears) = (Read::Waiting, history::FIRST, false);
                Some(self.want_history(None))
            }
            Page::LeaveByPin => None,
            Page::Report => {
                (self.report, self.report_clears, self.time) = (Read::Waiting, false, None);
                self.whose.clone().map(Ask::Activity)
            }
            // Asked for once, so that what was turned is still there when the page is come back to.
            Page::Does => {
                if self.switches.here().is_some() {
                    return None;
                }
                self.switches = Read::Waiting;
                self.whose.clone().map(Ask::Switches)
            }
            Page::Sees => self.ratings.is_empty().then_some(Ask::Ratings),
            Page::Password | Page::Delete | Page::Over => None,
        }
    }

    /// Whose history the page is about. `None`: one's own.
    fn watcher(&self) -> Option<String> {
        self.whose.clone().filter(|_| !self.mine())
    }

    fn want_history(&self, cursor: Option<String>) -> Ask {
        Ask::History(history::Want { whose: self.watcher(), days: self.days, cursor })
    }

    fn want_choices(&self) -> Option<Ask> {
        self.choices.is_none().then(|| Ask::Choices(self.limits.here().map(Draft::named).unwrap_or_default()))
    }

    /// The limits, for something that changes them: only once they've been read, and never those of a newer server.
    fn draft(&mut self) -> Option<&mut Draft> {
        match &mut self.limits {
            Read::Here(draft) if !draft.newer() => Some(draft),
            _ => None,
        }
    }

    pub fn press(&mut self, what: Do) -> Turn {
        let changes = |room: &mut Self, change: &mut dyn FnMut(&mut Draft)| {
            if let Some(draft) = room.draft() {
                change(draft);
                return Turn::None;
            }
            match &room.limits {
                Read::Here(draft) => say(draft.problem().unwrap_or("These limits can't be changed here.")),
                _ => say("The limits couldn't be read, so they can't be changed."),
            }
        };
        match what {
            Do::Open(page) if page.limits() && self.limits.here().is_none() => {
                return say("The limits couldn't be read. Go back and open the profile again.");
            }
            Do::Open(page) => return Turn::Go(page),
            Do::Person(id) => {
                self.whose = Some(id);
                self.choices = None;
                return Turn::Go(Page::One);
            }
            Do::Role(role) => self.fresh.role = role,
            Do::NewAge(age) => self.fresh.age = age,
            Do::Create => return self.create(),
            Do::SaveNames => return self.save_names(),
            Do::ShowUsername => self.show_username = !self.show_username,
            Do::Shape(shape) => {
                let colour = self.picture.as_ref().map_or(PictureColour::Blue, |picture| picture.colour);
                self.picture = Some(Picture { shape, colour });
            }
            Do::Colour(colour) => {
                let shape = self.picture.as_ref().map_or(PictureShape::Star, |picture| picture.shape);
                self.picture = Some(Picture { shape, colour });
            }
            Do::Letter => self.picture = None,
            Do::SavePicture => {
                if self.mine() {
                    return Turn::Ask(Ask::MyPicture(self.picture.clone()));
                }
                let Some(person) = self.person() else { return Turn::None };
                let input = AccountInput {
                    name: person.name.clone(),
                    display_name: person.display_name.clone(),
                    picture: self.picture.clone(),
                    show_username: Some(person.show_username),
                };
                return Turn::Ask(Ask::Change(person.id.clone(), Box::new(input)));
            }
            Do::SavePassword => {
                let Some(id) = self.whose.clone() else { return Turn::None };
                return match self.typed_password() {
                    Ok(Some(password)) => Turn::Ask(Ask::SetPassword(id, password)),
                    Ok(None) => say("Type the new password."),
                    Err(words) => Turn::Say(words, true),
                };
            }
            Do::NoPassword => return self.about(Ask::NoPassword),
            Do::ResetTwoStep => return self.about(Ask::ResetTwoStep),
            Do::Delete => return self.about(Ask::Delete),
            Do::AgeOf(kind) => self.age_of = kind,
            Do::Age(kind, age) => return changes(self, &mut |draft| draft.set_age(kind, age)),
            Do::Unrated(on) => {
                let kind = self.age_of;
                return changes(self, &mut |draft| draft.set_unrated(kind, on));
            }
            Do::EveryLibrary(every) => {
                let Some(choices) = &self.choices else { return say("The libraries aren't here yet.") };
                let all: Vec<String> = choices.libraries.iter().map(|(id, _)| id.clone()).collect();
                return changes(self, &mut |draft| draft.every_library(every, &all));
            }
            Do::Library(id) => return changes(self, &mut |draft| draft.turn_library(&id)),
            Do::GenresAre(genres) => return changes(self, &mut |draft| draft.genres = genres),
            Do::Genre(name) => return changes(self, &mut |draft| draft.turn_genre(&name)),
            Do::AddGenre => {
                let name = self.text(Line::Genre).trim().to_owned();
                if name.is_empty() {
                    return say("Type a genre.");
                }
                // Only the names the server has: one it doesn't know would hide nothing.
                let known = self
                    .choices
                    .iter()
                    .flat_map(|choices| &choices.genres)
                    .find(|one| one.to_lowercase() == name.to_lowercase());
                let Some(name) = known.cloned() else { return say("No title on this server has that genre.") };
                self.texts.remove(&Line::Genre);
                return changes(self, &mut |draft| {
                    if !draft.genre(&name) {
                        draft.turn_genre(&name);
                    }
                });
            }
            Do::Treat(named, id, treat) => {
                // A title found just now is remembered by its name, for as long as the page is open.
                let found = self.found.iter().flatten().find(|(kind, known, _)| *kind == named && *known == id);
                if let (Some(found), Some(choices)) = (found.cloned(), &mut self.choices)
                    && !choices.titles.contains(&found)
                {
                    choices.titles.push(found);
                }
                return changes(self, &mut |draft| draft.treat(named, &id, treat));
            }
            Do::SendTitle => {
                let words = self.text(Line::Words).trim().to_owned();
                if !titles::words_fit(&words) {
                    return say("Type the title in up to 200 letters.");
                }
                if !self.mine.may_ask_for_titles() {
                    return say("Titles can't be asked for on this profile.");
                }
                return Turn::Ask(Ask::RequestTitle(words, None));
            }
            Do::CheckTitles => return Turn::Ask(Ask::TitleRequests),
            Do::Find => {
                let words = self.text(Line::Find).trim().to_owned();
                if words.is_empty() {
                    return say("Type the name of a title.");
                }
                return Turn::Ask(Ask::Find(words));
            }
            Do::LibraryChannels(on) => {
                return changes(self, &mut |draft| {
                    let mut channels = draft.channels();
                    channels.library = on;
                    draft.now.channels = Some(channels);
                });
            }
            Do::TunerChannels(on) => {
                return changes(self, &mut |draft| {
                    let mut channels = draft.channels();
                    channels.tuner = on;
                    draft.now.channels = Some(channels);
                });
            }
            Do::May(feature, may) => return changes(self, &mut |draft| draft.set_may(feature, may)),
            Do::Module(id) => {
                // Only for limits that are known and may be changed here.
                if self.draft().is_none() {
                    return say("The limits couldn't be read, so they can't be changed.");
                }
                if let Read::Here(set) = &mut self.switches {
                    set.turn(&id);
                }
            }
            Do::KeptOnDevice(on) => return changes(self, &mut |draft| draft.now.kept_on_device = Some(on)),
            Do::Allowance(day, minutes) => return changes(self, &mut |draft| draft.set_allowance(day, minutes)),
            Do::Episodes(most) => return changes(self, &mut |draft| draft.set_episodes(most)),
            Do::Move(clock, steps) => return changes(self, &mut |draft| draft.move_clock(clock, steps)),
            Do::NoClock(clock) => return changes(self, &mut |draft| draft.no_clock(clock)),
            Do::SaveLimits => return self.save_limits(),
            Do::UndoLimits => {
                if let Read::Here(draft) = &mut self.limits {
                    draft.undo();
                    let tags = draft.tags();
                    self.store(Line::Tags, tags);
                }
                if let Read::Here(set) = &mut self.switches {
                    set.undo();
                }
            }
            Do::AskMore => return Turn::Ask(Ask::Request(ASKED)),
            Do::Extra(minutes) => return self.about(|id| Ask::Extra(id, minutes)),
            Do::SignOutDevice(id) => return Turn::Ask(Ask::SignOut(vec![id])),
            Do::SignOutOthers => {
                let others: Vec<String> = self.others().map(|session| session.id.clone()).collect();
                if others.is_empty() {
                    return Turn::Say("No other device is signed in.".into(), false);
                }
                return Turn::Ask(Ask::SignOut(others));
            }
            Do::ByPin(on) => {
                self.by_pin = on;
                self.texts.clear();
            }
            Do::Minutes(minutes) => self.minutes = minutes,
            Do::Give => return self.give(),
            Do::SwitchProfile => return Turn::Switch,
            Do::HistoryDays(days) => {
                (self.watched, self.days, self.clears) = (Read::Waiting, days, false);
                return Turn::Ask(self.want_history(None));
            }
            Do::HistoryMore => {
                let next = self.watched.here().and_then(|part| part.next.clone());
                return next.map_or(Turn::None, |next| Turn::Ask(self.want_history(Some(next))));
            }
            Do::HistoryClear(asked) => self.clears = asked,
            Do::HistoryClearGo if self.clears => return Turn::Ask(Ask::ClearHistory(self.watcher())),
            Do::HistoryClearGo => {}
            Do::LeaveByPin => {
                let pin = self.text(Line::ParentPin);
                if pin.is_empty() {
                    return say("Type the parents' PIN.");
                }
                return Turn::Ask(Ask::LeaveByPin(Secret::new(pin)));
            }
            Do::Leave => return Turn::Leave,
            Do::ReportAgain => {
                self.report = Read::Waiting;
                return self.about(Ask::Activity);
            }
            Do::ReportClear(asked) => self.report_clears = asked,
            Do::ReportClearGo if self.report_clears => return self.about(Ask::ClearActivity),
            Do::ReportClearGo => {}
            Do::Again => {
                self.people = Read::Waiting;
                return Turn::Ask(Ask::List);
            }
        }
        Turn::None
    }

    /// Something done to whoever's page is open.
    fn about(&self, make: impl FnOnce(String) -> Ask) -> Turn {
        self.whose.clone().map_or(Turn::None, |id| Turn::Ask(make(id)))
    }

    fn others(&self) -> impl Iterator<Item = &Session> {
        self.sessions.here().into_iter().flatten().filter(|session| !session.current)
    }

    /// The password that was typed twice, or none when both lines are empty.
    fn typed_password(&self) -> Result<Option<Secret>, String> {
        let (password, again) = (self.text(Line::Password), self.text(Line::Again));
        if password.is_empty() && again.is_empty() {
            return Ok(None);
        }
        if password.chars().count() < LEAST_PASSWORD {
            return Err(format!("A password needs at least {LEAST_PASSWORD} characters."));
        }
        if password != again {
            return Err("The two passwords are different.".into());
        }
        Ok(Some(Secret::new(password)))
    }

    fn create(&mut self) -> Turn {
        let name = self.text(Line::Name).trim().to_owned();
        if name.is_empty() {
            return say("Type a name for the profile.");
        }
        let role = self.fresh.role;
        let password = match self.typed_password() {
            Ok(password) => password,
            Err(words) => return Turn::Say(words, true),
        };
        if password.is_none() && !matches!(role, Role::Kids | Role::Guest) {
            return say("This profile needs a password. Only Kids and Guest profiles can do without one.");
        }
        let limits = (role == Role::Kids).then(|| {
            let mut draft = Draft::new(Limits::default());
            draft.set_age(None, Some(self.fresh.age));
            Box::new(draft.tidy())
        });
        let shown = Some(self.text(Line::Shown).trim().to_owned()).filter(|shown| !shown.is_empty());
        let new = NewAccount { name, password, role, picture: self.picture.clone() };
        Turn::Ask(Ask::Create(Box::new(new), limits, shown))
    }

    /// A parent who is here says yes to more time.
    fn give(&mut self) -> Turn {
        let Some(whose) = self.me.as_ref().map(|me| me.id.clone()) else { return Turn::None };
        let parent = if self.by_pin {
            let pin = self.text(Line::ParentPin);
            if pin.is_empty() {
                return say("Type the parents' PIN.");
            }
            Parent::Pin(Secret::new(pin))
        } else {
            let (name, password) = (self.text(Line::Parent).trim().to_owned(), self.text(Line::ParentPassword));
            if name.is_empty() || password.is_empty() {
                return say("Type a parent's name and password.");
            }
            let code = Some(self.text(Line::ParentCode)).filter(|code| self.code_needed && !code.is_empty());
            if self.code_needed && code.is_none() {
                return say("Type the code from the parent's authenticator app.");
            }
            Parent::Account { name, password: Secret::new(password), code }
        };
        Turn::Ask(Ask::More { whose, minutes: self.minutes, parent })
    }

    fn save_names(&mut self) -> Turn {
        let (name, shown) = (self.text(Line::Name).trim().to_owned(), self.text(Line::Shown).trim().to_owned());
        if name.is_empty() {
            return say("A profile needs a name to sign in with.");
        }
        let Some(person) = self.person() else { return Turn::None };
        let input = AccountInput {
            name,
            display_name: Some(shown).filter(|shown| !shown.is_empty()),
            picture: person.picture.clone(),
            show_username: Some(self.show_username),
        };
        Turn::Ask(Ask::Change(person.id.clone(), Box::new(input)))
    }

    fn save_limits(&mut self) -> Turn {
        let Some(id) = self.whose.clone() else { return Turn::None };
        let typed = self.texts.get(&Line::Tags).cloned();
        let Read::Here(draft) = &mut self.limits else {
            return say("The limits couldn't be read, so nothing was saved.");
        };
        if let Some(words) = draft.problem() {
            return say(words);
        }
        if let Some(typed) = typed {
            draft.set_tags(&typed);
        }
        Turn::Ask(Ask::SetLimits(id, Box::new(draft.tidy())))
    }

    /// What Return in a line does: what it ends, or nothing, for the next line.
    pub fn enter_line(&mut self, page: Page, line: Line) -> Option<Turn> {
        Some(match (page, line) {
            (Page::New, Line::Again) => self.press(Do::Create),
            (Page::Password, Line::Again) => self.press(Do::SavePassword),
            (Page::Names, Line::Shown) => self.press(Do::SaveNames),
            (Page::Parent, Line::ParentPin | Line::ParentCode) => self.press(Do::Give),
            (Page::LeaveByPin, Line::ParentPin) => self.press(Do::LeaveByPin),
            (Page::Parent, Line::ParentPassword) if !self.code_needed => self.press(Do::Give),
            (_, Line::Find) => self.press(Do::Find),
            (Page::AskTitle, Line::Words) => self.press(Do::SendTitle),
            (_, Line::Genre) => self.press(Do::AddGenre),
            (_, Line::Tags) => self.press(Do::SaveLimits),
            _ => return None,
        })
    }

    /// What the server couldn't or wouldn't do.
    pub fn refused(&mut self, ask: &Ask, words: &str) -> Turn {
        match ask {
            Ask::List => self.people = Read::Failed(words.to_owned()),
            // Never "no limits": they aren't known.
            Ask::Limits(id) if self.whose.as_ref() == Some(id) => self.limits = Read::Failed(words.to_owned()),
            Ask::Sessions => self.sessions = Read::Failed(words.to_owned()),
            // The ages are offered without the ratings' names.
            Ask::Ratings => return Turn::None,
            Ask::Activity(id) => {
                if self.whose.as_ref() == Some(id) {
                    self.report = Read::Failed(words.to_owned());
                }
                return Turn::None;
            }
            // Said on the page, where the switches would be.
            Ask::Switches(id) => {
                if self.whose.as_ref() == Some(id) {
                    self.switches = Read::Failed(words.to_owned());
                }
                return Turn::None;
            }
            Ask::SetSwitches(..) => {
                return Turn::Say(format!("The limits are saved, but the module switches aren't. {words}"), true);
            }
            // Nothing is said of it: what it doesn't know, it doesn't offer.
            Ask::Mine => {
                self.mine = mine::Mine::default();
                return Turn::None;
            }
            Ask::History(want) if want.whose == self.watcher() && want.cursor.is_none() => {
                self.watched = Read::Failed(words.to_owned());
                return Turn::None;
            }
            // A wrong password isn't left there to be tried again by somebody else.
            Ask::More { .. } | Ask::LeaveByPin(_) => {
                for line in [Line::ParentPassword, Line::ParentCode, Line::ParentPin] {
                    self.texts.remove(&line);
                }
            }
            _ => {}
        }
        Turn::Say(words.to_owned(), true)
    }

    pub fn told(&mut self, ask: Ask, told: Told) -> Turn {
        match (ask, told) {
            (Ask::List, Told::People(people)) => {
                if let Some(me) = &self.me
                    && let Some(mine) = people.iter().find(|one| one.id == me.id)
                {
                    self.me = Some(mine.clone());
                }
                self.people = Read::Here(people);
            }
            (Ask::Create(..), Told::Person(person)) => {
                self.texts.clear();
                let name = avatar::called(&person).to_owned();
                self.put(*person);
                return Turn::Back(format!("{name} is added."));
            }
            (Ask::Change(..), Told::Person(person)) => {
                self.put(*person);
                return Turn::Back("Saved.".into());
            }
            (Ask::MyPicture(_), Told::Person(person)) => {
                self.put(*person);
                return Turn::Back("Your picture is changed.".into());
            }
            (Ask::SetPassword(id, _), Told::Done) => {
                self.texts.clear();
                self.having(&id, |person| person.has_password = true);
                return Turn::Back("The password is set. They're signed out everywhere.".into());
            }
            (Ask::NoPassword(id), Told::Done) => {
                self.having(&id, |person| person.has_password = false);
                return Turn::Back("No password any more: a tap signs in at home.".into());
            }
            (Ask::ResetTwoStep(id), Told::Done) => {
                self.having(&id, |person| person.two_factor = false);
                return Turn::Say("Two-step sign-in is off for them. They're signed out everywhere.".into(), false);
            }
            (Ask::Delete(id), Told::Done) => {
                if let Read::Here(people) = &mut self.people {
                    people.retain(|person| person.id != id);
                }
                self.whose = None;
                return Turn::Back("The profile is deleted.".into());
            }
            // An answer about somebody whose page isn't open any more is no use.
            (Ask::Limits(id), Told::Limits(limits)) if self.whose.as_ref() == Some(&id) => {
                self.limits = Read::Here(Draft::new(*limits));
            }
            (Ask::SetLimits(id, _), Told::Limits(limits)) if self.whose.as_ref() == Some(&id) => {
                let genres = self.limits.here().map(|draft| draft.genres);
                let mut draft = Draft::new(*limits);
                draft.genres = genres.unwrap_or(draft.genres);
                self.store(Line::Tags, draft.tags());
                self.limits = Read::Here(draft);
                // The modules' switches go after the limits.
                if let Some(sent) = self.switches.here().and_then(switches::Set::to_send) {
                    return Turn::Ask(Ask::SetSwitches(id, sent));
                }
                return Turn::Say("The limits are saved.".into(), false);
            }
            (Ask::Switches(id), Told::Switches(answer)) if self.whose.as_ref() == Some(&id) => {
                self.switches = Read::Here(switches::Set::new(*answer));
            }
            (Ask::SetSwitches(id, _), Told::Switches(answer)) if self.whose.as_ref() == Some(&id) => {
                self.switches = Read::Here(switches::Set::new(*answer));
                return Turn::Say("The limits are saved.".into(), false);
            }
            (Ask::Activity(id), Told::Activity(report)) if self.whose.as_ref() == Some(&id) => {
                self.time = Some(report.screen_time.clone());
                self.report = Read::Here(*report);
            }
            (Ask::ClearActivity(id), Told::Done) if self.whose.as_ref() == Some(&id) => {
                self.report_clears = false;
                self.report = Read::Waiting;
                return Turn::Ask(Ask::Activity(id));
            }
            (Ask::Choices(_), Told::Choices(choices)) => self.choices = Some(*choices),
            (Ask::Ratings, Told::Ratings(systems)) => self.ratings = systems,
            (Ask::Find(_), Told::Found(found)) => {
                let none = found.is_empty();
                self.found = Some(found);
                if none {
                    return Turn::Say("Nothing has that name.".into(), false);
                }
            }
            (Ask::ScreenTime(id), Told::ScreenTime(time)) if self.whose.as_ref() == Some(&id) => {
                self.time = Some(*time);
            }
            (Ask::Extra(id, minutes), Told::ScreenTime(time)) if self.whose.as_ref() == Some(&id) => {
                self.time = Some(*time);
                return Turn::Say(format!("{} more today.", limits::length(minutes)), false);
            }
            (Ask::More { .. }, Told::CodeNeeded) => {
                self.code_needed = true;
                return Turn::Say("That account wants a code from its authenticator app as well.".into(), false);
            }
            (Ask::More { minutes, .. }, Told::ScreenTime(time)) => {
                self.texts.clear();
                self.time = Some(*time);
                return Turn::Back(format!("{} more today.", limits::length(minutes)));
            }
            (Ask::Mine, Told::Mine(mine)) => self.mine = mine,
            (Ask::TitleRequests, Told::Titles(list)) => self.asked_titles = list,
            (Ask::RequestTitle(..), Told::TitleAsked(one)) => {
                self.store(Line::Words, String::new());
                self.asked_titles.insert(0, one);
                return Turn::Say("Asked. A parent will answer.".into(), false);
            }
            // Nothing is given by asking: the time stays as the server says.
            (Ask::Request(_), Told::Asked(asked)) => {
                self.mine.time_asked = Some(asked);
                return Turn::Say("Asked.".into(), false);
            }
            // An answer about other days, or about somebody else, came too late.
            (Ask::History(want), Told::History(part)) if want.whose == self.watcher() && want.days == self.days => {
                match (&mut self.watched, want.cursor) {
                    (Read::Here(there), Some(after)) => {
                        if there.next.as_ref() == Some(&after) {
                            there.entries.extend(part.entries);
                            there.next = part.next;
                        }
                    }
                    (watched, None) => *watched = Read::Here(part),
                    _ => {}
                }
            }
            (Ask::ClearHistory(whose), Told::Done) if whose == self.watcher() => {
                (self.watched, self.clears) = (Read::Here(history::Part::default()), false);
                return Turn::Say("The history is deleted.".into(), false);
            }
            (Ask::LeaveByPin(_), Told::Done) => {
                self.texts.clear();
                return Turn::Left;
            }
            (Ask::Sessions, Told::Sessions(sessions)) => self.sessions = Read::Here(sessions),
            (Ask::SignOut(ids), Told::Sessions(sessions)) => {
                self.sessions = Read::Here(sessions);
                let words =
                    if ids.len() == 1 { "That device is signed out." } else { "The other devices are signed out." };
                return Turn::Say(words.into(), false);
            }
            _ => {}
        }
        Turn::None
    }

    fn put(&mut self, person: Account) {
        if self.me.as_ref().is_some_and(|me| me.id == person.id) {
            self.me = Some(person.clone());
        }
        if let Read::Here(people) = &mut self.people {
            match people.iter_mut().find(|one| one.id == person.id) {
                Some(one) => *one = person,
                None => people.push(person),
            }
        }
    }

    fn having(&mut self, id: &str, change: impl Fn(&mut Account)) {
        let listed = match &mut self.people {
            Read::Here(people) => people.iter_mut().find(|one| one.id == id),
            _ => None,
        };
        for person in listed.into_iter().chain(self.me.as_mut().filter(|me| me.id == id)) {
            change(person);
        }
    }
}

/// What a profile is called by what it may do.
pub fn role_words(role: &Role) -> &'static str {
    match role {
        Role::Admin => "Administrator",
        Role::Adult => "Adult",
        Role::Kids => "Kids",
        Role::Guest => "Guest",
        Role::Unknown => "Profile",
    }
}
