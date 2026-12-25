//! What the pages about invitations hold: a file that was opened, being let in, this device's own code, inviting
//! somebody, and setting up a television. Nothing here draws or does anything.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use witty_client_api::types::{P2pInvitation, P2pInvitationState, P2pWay};

use super::giving::{Giving, Step};
use super::making::{self, Form, HOURS, Lock, USES};
use super::opening::{Entry, Offer, shown};
use super::pages::{CODE, Cx, Do, View, chip, plain, quiet, whose};
use super::showing::{Now, Offered, Showing};
use crate::settings::{Chip, Field, Item, Tone};

/// A line someone types into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Line {
    /// The password of a file that was opened.
    Unlock,
    /// Who a new invitation is for.
    Name,
    /// The person's own password for a new file.
    Own,
    /// The number that a waiting device shows.
    Number,
}

impl Line {
    pub fn secret(self) -> bool {
        matches!(self, Self::Unlock | Self::Own)
    }

    pub fn most(self) -> usize {
        match self {
            Self::Unlock | Self::Own => 256,
            Self::Name => making::LONGEST_NAME,
            Self::Number => 6,
        }
    }

    pub fn takes(self, letter: char) -> bool {
        if self == Self::Number { letter.is_ascii_digit() } else { !letter.is_control() }
    }
}

/// A file that was made. It is shown until the page is left and kept nowhere, so it can't be printed.
pub struct Made {
    pub file_name: String,
    pub file: Vec<u8>,
    pub password: Option<String>,
    /// The lock was the person's own password, so nobody shows it to them again.
    pub own: bool,
    pub until: String,
    pub saved: bool,
}

/// An invitation that is about to be taken back: one, or every open one, and whether whom it let in goes too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ending {
    pub id: Option<String>,
}

/// A file that was opened.
pub enum Opened {
    Reading,
    Locked { wrong: Option<String>, working: bool },
    Offer { offer: Box<Offer> },
    Refused(String),
}

fn bad(words: impl Into<String>) -> Item {
    Item::Text(words.into(), Tone::Bad)
}

fn line(line: Line, label: &str, value: &str) -> Item {
    Item::Field { field: Field::Invite(line), label: label.into(), value: value.into() }
}

/// A time as the clock and calendar here have it.
fn at(time: Timestamp, here: TimeZone) -> String {
    time.to_zoned_datetime(here).strftime("%-d %B %Y, %H:%M").to_string()
}

fn at_seconds(seconds: i64) -> String {
    Timestamp::from_second(seconds).map_or_else(|_| "a time that can't be read".into(), |time| at(time, TimeZone::system()))
}

fn at_words(time: &str) -> String {
    time.parse().map_or_else(|_| time.to_owned(), |time| at(time, TimeZone::system()))
}

/// What an invitation says of itself and of its server, before anybody says yes to it.
fn about(offer: &Offer) -> Vec<Item> {
    let mut out = Vec::new();
    if let Some(words) = offer.standing.warning() {
        out.push(if offer.standing.loud() { bad(words) } else { plain(words) });
    }
    if offer.administrator() {
        out.push(bad("This makes you an administrator there."));
    }
    out
}

/// It asks for a no unless the person knows better: the server isn't one of theirs, or it makes an administrator.
fn unsure(offer: &Offer) -> bool {
    offer.standing.warning().is_some() || offer.administrator()
}

pub fn opened(opened: &Opened, view: &View, cx: &Cx<'_>) -> Vec<Item> {
    match opened {
        Opened::Reading => vec![quiet("Reading the file…")],
        Opened::Refused(words) => vec![bad(words.clone()), Item::Chips(vec![chip("Close", Do::Leave).main()])],
        Opened::Locked { wrong, working } => {
            let mut out = vec![plain("This file is locked. Type the password that came with it.")];
            out.push(line(Line::Unlock, "Password of the file", &view.file_password));
            if let Some(words) = wrong {
                out.push(bad(words.clone()));
            }
            if *working {
                out.push(quiet("Opening the file. This takes a moment."));
            }
            let ready = !working && !view.file_password.is_empty();
            out.push(Item::Chips(vec![chip("Open", Do::Unlock).works(ready).main(), chip("Cancel", Do::Leave)]));
            out
        }
        Opened::Offer { offer } => {
            let mut out = vec![plain(format!(
                "Only open files from someone you know. This one is from {}, sent by {}.",
                offer.server(),
                offer.from()
            ))];
            out.extend(about(offer));
            let profile = offer.profile();
            if !profile.is_empty() {
                out.push(plain(format!("This device signs in as {profile}.")));
            }
            out.push(quiet(format!("It works until {}.", at_seconds(offer.until()))));
            let mut chips = Vec::new();
            let unsure = unsure(offer);
            if cx.signed_in {
                out.push(quiet("You are signed in to a server. To use this here, choose another server first."));
            } else {
                let yes = chip("Connect", Do::Accept).spoken(format!("Connect to {}", offer.server()));
                chips.push(if unsure { yes } else { yes.main() });
            }
            chips.push(chip("Set up a TV with it", Do::GiveFile));
            let no = chip("Cancel", Do::Leave);
            chips.push(if unsure { no.main() } else { no });
            out.push(Item::Chips(chips));
            out
        }
    }
}

/// Being let in by a server, once it was reached or wasn't. While it is being reached that is drawn as steps.
pub fn asking(entry: &Entry, from: &str) -> Vec<Item> {
    match entry {
        Entry::Reaching => Vec::new(),
        Entry::Waiting(number) => vec![
            plain(format!("Read this number to {from}. They let you in with it.")),
            Item::Digits(halves(number, ' ')),
            quiet("Keep this open. It goes on by itself once they have said yes."),
            Item::Chips(vec![chip("Cancel", Do::Leave)]),
        ],
        Entry::Failed { words, again } => {
            let mut chips = Vec::new();
            if *again {
                chips.push(chip("Try again", Do::Again).main());
            }
            chips.push(chip("Close", Do::Leave));
            vec![bad(words.clone()), Item::Chips(chips)]
        }
    }
}

/// A code as people read it out: in halves.
pub fn halves(code: &str, between: char) -> String {
    let code: String = code.chars().filter(char::is_ascii_alphanumeric).collect();
    match code.split_at_checked(code.len() / 2) {
        Some((first, second)) if !first.is_empty() => format!("{first}{between}{second}"),
        _ => code,
    }
}

/// This device shows a code, and what comes of that.
pub fn code(showing: &Showing) -> Vec<Item> {
    match &showing.now {
        Now::Over => vec![
            bad(showing.problem.clone()),
            Item::Chips(vec![chip("Show a new code", Do::ShowCode).main(), chip("Close", Do::Leave)]),
        ],
        Now::Code if showing.code.is_empty() => vec![quiet("Making a code…")],
        Now::Code => {
            let mut out = vec![Item::Heading("With your phone beside you".into())];
            if !showing.problem.is_empty() {
                out.push(bad(showing.problem.clone()));
            }
            if showing.nearby_off {
                out.push(bad("Too many wrong codes. Show a new one."));
                out.push(Item::Chips(vec![chip("Show a new code", Do::ShowCode).main()]));
            } else {
                out.push(plain("In the app on your phone: Set up a TV. Scan this, or type the code."));
                if !showing.link.is_empty() {
                    out.push(Item::Code(showing.link.clone(), "A QR code that sets up this device from a phone"));
                }
            }
            out.push(Item::Heading("The code".into()));
            out.push(Item::Digits(halves(&showing.code, '-')));
            out.push(plain(
                "No phone here? On any device that is signed in to the server, open Settings, then Away from home, then \
                 Set up a TV, and type this code.",
            ));
            out.push(quiet("The code works once, for a quarter of an hour, and only while this is open."));
            out
        }
        Now::Compare { picture, digits } => vec![
            plain("Answer on your phone."),
            Item::Compare { picture: picture.clone(), digits: digits.clone() },
        ],
        Now::Opening(_) => vec![quiet("Opening the file. This takes a moment.")],
        Now::Offer { said: Some(true), .. } => vec![quiet("Finishing on the phone…")],
        Now::Offer { said: Some(false), .. } => vec![quiet("Turned down. Telling the phone…")],
        Now::Offer { offered, said: None } => {
            let mut out = Vec::new();
            let refuses = match offered {
                Offered::File(offer) => {
                    let profile = match offer.profile() {
                        profile if profile.is_empty() => String::new(),
                        profile => format!(", as {profile}"),
                    };
                    out.push(plain(format!("Connect to {}{profile}? Sent by {}.", offer.server(), offer.from())));
                    out.extend(about(offer));
                    unsure(offer)
                }
                Offered::Home { server, address, .. } => {
                    out.push(plain(format!("Connect to {server}, at {address}?")));
                    true
                }
            };
            let (yes, no) = (chip("Connect", Do::Answer(true)), chip("No", Do::Answer(false)));
            out.push(Item::Chips(if refuses { vec![yes, no.main()] } else { vec![yes.main(), no] }));
            out
        }
    }
}

/// Which button has the focus first, where that isn't simply the first one: never the yes to something that is new.
pub fn starts_on(showing: Option<&Showing>, giving: Option<&Giving>, file: Option<&Opened>) -> Option<Do> {
    match (showing.map(|showing| &showing.now), giving.map(|giving| &giving.step), file) {
        (Some(Now::Offer { offered: Offered::File(offer), said: None }), ..) => unsure(offer).then_some(Do::Answer(false)),
        (Some(Now::Offer { said: None, .. }), ..) => Some(Do::Answer(false)),
        (_, Some(Step::Compare { .. }), _) => Some(Do::Same(false)),
        (_, _, Some(Opened::Offer { offer, .. })) => unsure(offer).then_some(Do::Leave),
        _ => None,
    }
}

/// The password again, for whom an administrator's own profile is given away.
fn proof(view: &View, out: &mut Vec<Item>, words: &str) {
    out.push(quiet(words));
    out.push(Item::Field { field: Field::AwayPassword, label: "Your password".into(), value: view.password.clone() });
    out.push(Item::Field {
        field: Field::AwaySecond,
        label: "Code from your authenticator app, if you use one".into(),
        value: view.second.clone(),
    });
}

fn enabled(cx: &Cx<'_>) -> bool {
    cx.info.is_some_and(|info| info.enabled)
}

/// Setting up a television from here.
pub fn give(giving: Option<&Giving>, view: &View, cx: &Cx<'_>, own: bool) -> Vec<Item> {
    let Some(giving) = giving else { return find(view, cx, own) };
    let name = &giving.name;
    match &giving.step {
        Step::Looking => vec![
            plain("Looking for the TV on this network…"),
            Item::Chips(vec![chip("Cancel", Do::Leave)]),
        ],
        Step::Compare { picture, digits } => vec![
            plain(format!("Does {name} show this too?")),
            Item::Compare { picture: picture.clone(), digits: digits.clone() },
            Item::Chips(vec![chip("Yes, the same", Do::Same(true)).main(), chip("No", Do::Same(false))]),
        ],
        Step::Making => vec![quiet("They are the same. Making an invitation for it…")],
        Step::Handed => vec![
            Item::Text("Now choose Connect on the TV.".into(), Tone::Lead),
            Item::Chips(vec![chip("Cancel", Do::Leave)]),
        ],
        Step::Done => {
            let mut chips = vec![chip("Done", Do::Leave).main()];
            if !giving.spent {
                chips.push(chip("Set up another", Do::SetUpTv));
            }
            vec![Item::Text(format!("{} is set up.", capital(name)), Tone::Lead), Item::Chips(chips)]
        }
        Step::Asking => vec![quiet("The TV isn't on this network. Giving its code to the server…")],
        Step::Waiting => vec![
            plain("The TV isn't on this network, so the server has its code now and waits for it. It signs in by itself."),
            Item::Chips(vec![chip("Done", Do::Leave).main(), chip("Set up another", Do::SetUpTv)]),
        ],
        Step::Failed(words) if giving.spent => vec![
            bad(words.clone()),
            plain(
                "A TV with an older app can't open a file with a password. Update the app on the TV, then open the file \
                 here again.",
            ),
            Item::Chips(vec![chip("Close", Do::Leave).main()]),
        ],
        Step::Failed(words) => vec![
            bad(words.clone()),
            Item::Chips(vec![chip("Try again", Do::SetUpTv).main(), chip("Close", Do::Leave)]),
        ],
    }
}

fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

fn find(view: &View, cx: &Cx<'_>, own: bool) -> Vec<Item> {
    let mut out = vec![plain(
        "On the TV, open the app and choose Show a code. Then type that code here, or scan it. Use only a code that you \
         can see on your own TV.",
    )];
    if !own {
        match cx.info {
            None => {
                out.push(match cx.failed {
                    Some(words) => bad(words),
                    None => quiet("Asking the server…"),
                });
                return out;
            }
            Some(info) if !info.enabled => out.push(quiet(
                "Away from home is off on this server, so the TV has to be on this network, and works only at home.",
            )),
            Some(_) => {}
        }
        whose(view, cx, "The TV signs in as", &mut out);
    }
    out.push(Item::Field { field: Field::AwayCode, label: "Code on the TV".into(), value: view.code.clone() });
    if !own && cx.admin && view.whose == 0 {
        proof(view, &mut out, "The TV will be an administrator, so your password is asked again.");
    }
    let whole = view.code.chars().count() == CODE;
    let mut chips = vec![chip("Set up the TV", Do::Find).works(!view.busy && whole).main()];
    if cx.can_scan {
        chips.push(chip("Scan its code", Do::Scan).spoken("Scan the TV's code with the camera"));
    }
    out.push(Item::Chips(chips));
    out
}

/// The page for inviting somebody.
pub fn invite(view: &View, cx: &Cx<'_>, list: Option<&[P2pInvitation]>) -> Vec<Item> {
    if !cx.signed_in {
        return vec![quiet("Sign in to a server first.")];
    }
    if let Some(made) = &view.made {
        return made_file(made, view);
    }
    if !enabled(cx) {
        return vec![match (cx.info, cx.failed) {
            (Some(_), _) => quiet("Private connections are turned off on this server, so nobody can be invited from here."),
            (None, Some(words)) => bad(words),
            (None, None) => quiet("Asking the server…"),
        }];
    }
    if cx.people.is_empty() {
        return vec![quiet("Only adults can invite somebody.")];
    }
    let mut out = Vec::new();
    // Somebody who waits comes first: they stand there with a number on their screen.
    waiting(view, list.unwrap_or_default(), &mut out);
    let administrator = cx.admin && view.whose == 0;
    out.push(Item::Heading("Who it is for".into()));
    out.push(quiet("Only people you invite can join. You can remove a device at any time."));
    whose(view, cx, "The device signs in as", &mut out);
    if administrator {
        out.push(bad("This makes someone an administrator. They could change everything on your server."));
        proof(view, &mut out, "Your password is asked again for that.");
    }
    out.push(Item::Heading("With a link or a QR code".into()));
    link(view, cx, &mut out);
    if cx.can_save {
        out.push(Item::Heading("With a file".into()));
        file(&view.form, administrator, view, &mut out);
    }
    invitations(view, list, &mut out);
    out
}

fn link(view: &View, cx: &Cx<'_>, out: &mut Vec<Item>) {
    let Some(invite) = &view.invite else {
        out.push(quiet("For somebody beside you, or to send now. It works once, for a few minutes."));
        out.push(Item::Chips(vec![chip("Create the invite", Do::Invite).works(!view.busy).main()]));
        return;
    };
    out.push(Item::Code(invite.link.clone(), "A QR code that joins your server"));
    let minutes = (invite.expires_in_sec / 60).max(1);
    out.push(plain(format!("Works once, for {minutes} minutes. Send it the way you'd send a password.")));
    if !invite.id_ending.is_empty() {
        out.push(quiet(format!("The server's ID ends in {}.", invite.id_ending)));
    }
    let mut chips = Vec::new();
    if cx.can_copy {
        chips.push(chip("Copy the invite", Do::Copy));
    }
    if cx.can_share {
        chips.push(chip("Share the invite", Do::Share));
    }
    if !chips.is_empty() {
        out.push(Item::Chips(chips));
    }
}

fn file(form: &Form, administrator: bool, view: &View, out: &mut Vec<Item>) {
    out.push(quiet("To send, or to put on a USB stick."));
    out.push(line(Line::Name, "Who it is for (optional)", &form.name));
    out.push(plain("It works for"));
    let hours = HOURS.map(|hours| chip(capital(&making::long(hours)), Do::Hours(hours)).chosen(form.hours == hours));
    out.push(Item::Chips(hours.into()));
    // An administrator's works once and always asks.
    if !administrator {
        out.push(plain("How many devices"));
        let uses = USES.map(|uses| {
            chip(uses.to_string(), Do::Uses(uses)).spoken(making::devices(uses)).chosen(form.uses == uses)
        });
        out.push(Item::Chips(uses.into()));
        out.push(Item::Switch {
            label: "Ask before a device gets in".into(),
            on: form.asks,
            press: crate::settings::Press::Away(Do::Asks(!form.asks)),
            works: true,
        });
        out.push(quiet("The device shows a number, and you let it in here with that number."));
    }
    if form.hours > 24 || (form.uses > 1 && !administrator) {
        let (long, devices) = (making::long(form.hours), making::devices(if administrator { 1 } else { form.uses }));
        out.push(plain(format!(
            "This file works for {long}, for up to {devices}. You can take it back any time under Away from home."
        )));
    }
    out.push(plain("Its password"));
    let lock = form.lock(administrator);
    if form.needs_words(administrator) {
        out.push(quiet("The server makes one of six words, because this file is worth more to whoever finds it."));
    } else {
        let choice = |words: &str, of: Lock| chip(words, Do::Lock(of)).chosen(lock == of);
        out.push(Item::Chips(vec![
            choice("Made for you", Lock::Made),
            choice("My own", Lock::Own),
            choice("None", Lock::Without),
        ]));
    }
    let make = |words: &str| chip(words, Do::MakeFile).works(!view.busy);
    match lock {
        Lock::Made => out.push(Item::Chips(vec![make("Make the file").main()])),
        Lock::Own => {
            out.push(quiet(
                "Choose one you don't use anywhere else. Anyone with this file and its password can ask to join your \
                 server.",
            ));
            out.push(line(Line::Own, "Password for the file, 12 characters or more", &form.own));
            out.push(Item::Chips(vec![make("Make the file").main()]));
        }
        Lock::Without => {
            out.push(bad(
                "Anyone who gets this file can use it until it runs out or is used. Only do this if you hand it over \
                 yourself.",
            ));
            out.push(Item::Chips(vec![
                chip("Add a password", Do::Lock(Lock::Made)).main(),
                make("Make it without a password"),
            ]));
        }
    }
}

fn made_file(made: &Made, view: &View) -> Vec<Item> {
    let mut out = vec![plain(format!("The file {} is ready. It works until {}.", shown(&made.file_name), at_words(&made.until)))];
    if let Some(password) = &made.password {
        out.push(plain("Its password. It is shown only now, so write it down:"));
        out.push(Item::Mono(vec![password.clone()]));
    }
    let save = chip(if made.saved { "Save it again" } else { "Save the file" }, Do::SaveFile);
    if view.leaving {
        out.push(bad("The file hasn't been saved. If you leave now it is gone, and you'd have to make a new one."));
        out.push(Item::Chips(vec![save.main(), chip("Leave without it", Do::LeaveFile).danger()]));
        return out;
    }
    if made.password.is_some() || made.own {
        if made.saved {
            out.push(plain(
                "Send the password another way than the file, for example by phone. Don't put both in one message.",
            ));
        }
        out.push(quiet("Lost the password? It can't be recovered. Take this file back and make a new one."));
    }
    out.push(Item::Chips(if made.saved {
        vec![chip("Done", Do::LeaveFile).main(), save]
    } else {
        vec![save.main(), chip("Done", Do::Leave)]
    }));
    out
}

fn waiting(view: &View, list: &[P2pInvitation], out: &mut Vec<Item>) {
    if list.iter().all(|one| one.waiting.is_empty()) {
        return;
    }
    out.push(Item::Heading("Waiting to be let in".into()));
    for one in list {
        for device in &one.waiting {
            let name = shown(&device.name);
            out.push(plain(format!("{name} wants in, as {}. It used “{}”.", shown(&one.user), called(one))));
            out.push(quiet(format!("{}. Asked {}.", system(&device.platform), at_words(&device.at))));
            let who = (one.id.clone(), device.id.clone());
            if view.answering.as_ref() == Some(&who) {
                out.push(quiet("Ask whoever has it for the number on its screen. Let nobody in who can't tell you."));
                out.push(line(Line::Number, "Number on the device", &view.number));
                let whole = view.number.len() == 6 && !view.busy;
                out.push(Item::Chips(vec![
                    chip("Let it in", Do::LetIn).spoken(format!("Let {name} in")).works(whole).main(),
                    chip("Not now", Do::Answering(None)),
                ]));
            } else {
                // The no comes first.
                let away = Do::TurnAway(who.0.clone(), who.1.clone());
                out.push(Item::Chips(vec![
                    chip("Turn it away", away).spoken(format!("Turn {name} away")).works(!view.busy).danger(),
                    chip("Let it in…", Do::Answering(Some(who))).spoken(format!("Let {name} in")),
                ]));
            }
        }
    }
}

/// What kind of device asks, by what it says of itself.
fn system(platform: &str) -> String {
    match platform {
        "ios" => "An iPhone or iPad".into(),
        "android" => "An Android device".into(),
        "macos" => "A Mac".into(),
        "windows" => "A Windows computer".into(),
        "linux" => "A Linux computer".into(),
        "tvos" => "An Apple TV".into(),
        "" => "A device that doesn't say what it is".into(),
        other => format!("Its system: {}", shown(other)),
    }
}

/// Where the focus starts while somebody waits: on turning the first of them away, never on letting in.
pub fn starts_on_waiting(view: &View, list: &[P2pInvitation]) -> Option<Do> {
    if view.answering.is_some() || view.made.is_some() {
        return None;
    }
    list.iter().find_map(|one| one.waiting.first().map(|device| Do::TurnAway(one.id.clone(), device.id.clone())))
}

/// What an invitation goes by in the list.
fn called(one: &P2pInvitation) -> String {
    let name = shown(&one.name);
    if !name.is_empty() {
        return name;
    }
    match one.way {
        P2pWay::Link => "A link",
        P2pWay::Code => "A code",
        P2pWay::File => "A file",
        _ => "An invitation",
    }
    .into()
}

fn invitations(view: &View, list: Option<&[P2pInvitation]>, out: &mut Vec<Item>) {
    out.push(Item::Heading("Invitations you can take back".into()));
    let Some(list) = list else { return out.push(quiet("Asking the server…")) };
    if list.is_empty() {
        return out.push(quiet("There are none."));
    }
    let open = |one: &&P2pInvitation| one.state == P2pInvitationState::Open;
    for one in list {
        let name = called(one);
        let state = match one.state {
            P2pInvitationState::Open => format!("works until {}", at_words(&one.until)),
            P2pInvitationState::Used => "used".into(),
            P2pInvitationState::Expired => "ran out".into(),
            _ => "over".into(),
        };
        out.push(plain(format!("{name} · for {} · {state} · let in {} of {}", shown(&one.user), one.used, one.uses)));
        let mut names: Vec<String> = one.devices.iter().map(|device| shown(&device.name)).collect();
        if one.others > 0 {
            names.push(format!("{} more", one.others));
        }
        if !names.is_empty() {
            out.push(quiet(format!("Let in: {}.", names.join(", "))));
        }
        let mine = Ending { id: Some(one.id.clone()) };
        if view.ending.as_ref() == Some(&mine) {
            let mut chips: Vec<Chip> = Vec::new();
            if open(&one) {
                let end = Do::End { id: one.id.clone(), devices: false };
                chips.push(chip("Take it back", end).spoken(format!("Take {name} back")).works(!view.busy).danger());
            }
            if !names.is_empty() {
                let end = Do::End { id: one.id.clone(), devices: true };
                let words = format!("Take {name} back and remove the devices it let in");
                chips.push(chip("And remove its devices", end).spoken(words).works(!view.busy).danger());
            }
            chips.push(chip("Keep it", Do::Ending(None)));
            out.push(Item::Chips(chips));
        } else if open(&one) || !names.is_empty() {
            out.push(Item::Chips(vec![
                chip("Take back…", Do::Ending(Some(mine))).spoken(format!("Take {name} back")),
            ]));
        }
    }
    if list.iter().filter(open).count() > 1 {
        if view.ending == Some(Ending { id: None }) {
            out.push(plain("Take back every invitation that still works? Devices that are in stay in."));
            out.push(Item::Chips(vec![
                chip("Take all back", Do::EndAll).works(!view.busy).danger(),
                chip("Keep them", Do::Ending(None)),
            ]));
        } else {
            out.push(Item::Chips(vec![chip("Take all back…", Do::Ending(Some(Ending { id: None })))]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::opening::tests::{contents, file as wittyrelay, key};
    use super::super::opening::{Standing, Used};
    use super::super::pages::{For, Person};
    use super::super::wire::Info;
    use super::*;
    use crate::settings::{Act, Press, acts_of};

    fn presses(items: &[Item]) -> Vec<Do> {
        let asks = acts_of(items).into_iter();
        asks.filter_map(|act| if let Act::Press(Press::Away(what)) = act { Some(what) } else { None }).collect()
    }

    fn words(items: &[Item]) -> String {
        let all = items.iter().filter_map(|item| if let Item::Text(words, _) = item { Some(words.as_str()) } else { None });
        all.collect::<Vec<_>>().join("\n")
    }

    fn offer(used: &[Used]) -> Box<Offer> {
        Box::new(super::super::opening::tests::opened(&wittyrelay(&key(1), None), used).ok().expect("an offer"))
    }

    #[test]
    fn a_file_is_only_connected_to_by_the_button_that_says_so() {
        let view = View::new(For::File);
        let cx = Cx::empty();
        for shut in [
            Opened::Reading,
            Opened::Locked { wrong: None, working: false },
            Opened::Refused("No.".into()),
        ] {
            assert!(!presses(&opened(&shut, &view, &cx)).contains(&Do::Accept));
        }
        let mine = Opened::Offer { offer: offer(&[]) };
        let items = opened(&mine, &view, &cx);
        assert!(presses(&items).contains(&Do::Accept));
        assert!(words(&items).contains("This is a new server for you."));
        assert_eq!(starts_on(None, None, Some(&mine)), Some(Do::Leave));
        // Signed in it can only go to a television.
        let cx = Cx { signed_in: true, ..Cx::empty() };
        let all = presses(&opened(&mine, &view, &cx));
        assert!(!all.contains(&Do::Accept) && all.contains(&Do::GiveFile));
    }

    #[test]
    fn a_file_with_a_password_is_given_once() {
        let view = View::new(For::Give);
        let mut giving = Giving::new(false);
        for spent in [false, true] {
            giving.spent = spent;
            for step in [Step::Done, Step::Failed("No.".into())] {
                giving.step = step;
                let again = presses(&give(Some(&giving), &view, &Cx::empty(), true)).contains(&Do::SetUpTv);
                assert_eq!(again, !spent);
            }
        }
    }

    #[test]
    fn a_familiar_name_and_an_administrator_are_said_loudly() {
        let mut contents = contents(&key(1));
        contents.invite.as_mut().expect("an invitation").administrator = true;
        let used = [Used { name: "Den".into(), id: Some("another".into()) }];
        let offer = Offer::new(contents, &used).ok().expect("an offer");
        assert_eq!(offer.standing, Standing::NotYours("Den".into()));
        let loud = about(&offer);
        assert!(loud.iter().all(|item| matches!(item, Item::Text(_, Tone::Bad))) && loud.len() == 2);
    }

    #[test]
    fn a_television_starts_on_no_and_a_phone_too() {
        let mut showing = Showing { now: Now::Offer { offered: Offered::File(offer(&[])), said: None }, ..Showing::default() };
        assert_eq!(starts_on(Some(&showing), None, None), Some(Do::Answer(false)));
        assert!(presses(&code(&showing)).contains(&Do::Answer(true)));
        showing.answer(true);
        assert!(presses(&code(&showing)).is_empty());
        let mut giving = Giving::new(true);
        giving.step = Step::Compare { picture: "drum".into(), digits: "0561".into() };
        assert_eq!(starts_on(None, Some(&giving), None), Some(Do::Same(false)));
    }

    #[test]
    fn a_server_that_is_new_or_only_looks_familiar_is_drawn_with_the_no_filled_and_in_focus() {
        use crate::settings::{Act, acts_of};
        let (theme, names) = (witty_page::app_theme(&names()), names());
        let mut text = witty_paint::Text::default();
        let alike = [Used { name: "Den".into(), id: Some("another".into()) }];
        let known = [Used { name: "Den".into(), id: Some(super::super::opening::tests::id_of(&key(1))) }];
        for (used, refuses) in [(&[][..], true), (&alike[..], true), (&known[..], false)] {
            let showing =
                Showing { now: Now::Offer { offered: Offered::File(offer(used)), said: None }, ..Showing::default() };
            let file = Opened::Offer { offer: offer(used) };
            let view = View::new(super::super::pages::For::File);
            let pages = [
                (code(&showing), starts_on(Some(&showing), None, None), Do::Answer(true), Do::Answer(false)),
                (opened(&file, &view, &Cx::empty()), starts_on(None, None, Some(&file)), Do::Accept, Do::Leave),
            ];
            for (tv, (items, starts, yes, no)) in [(true, &pages[0]), (false, &pages[0]), (true, &pages[1]), (false, &pages[1])] {
                let main: Vec<Do> = items
                    .iter()
                    .filter_map(|item| if let Item::Chips(chips) = item { Some(chips) } else { None })
                    .flatten()
                    .filter(|chip| chip.main)
                    .filter_map(|chip| if let Press::Away(what) = &chip.press { Some(what.clone()) } else { None })
                    .collect();
                let wanted = if refuses { no } else { yes };
                assert_eq!(main, std::slice::from_ref(wanted));
                let viewport = witty_shell::Viewport {
                    size: if tv { (960.0, 540.0) } else { (393.0, 852.0) },
                    scale: 1.0,
                    insets: witty_scene::Insets::default(),
                    tv,
                    comfort: witty_shell::Comfort::default(),
                };
                let show = crate::settings_screens::Show {
                    title: "Connect to this server?",
                    items,
                    note: None,
                    busy: false,
                    scrolled: None,
                    fresh: true,
                    names: &names,
                    over: "",
                    leaving: "Back",
                };
                let mut scene = crate::settings_screens::page(&viewport, &theme, &mut text, &show);
                crate::settings_screens::start_on(&mut scene, items, starts.clone().map(Press::Away));
                let at = acts_of(items).iter().position(|act| *act == Act::Press(Press::Away(wanted.clone())));
                let name = at.and_then(crate::settings_screens::act_name).expect("the button");
                assert_eq!(scene.default_focus, Some(witty_scene::NodeId::of(name)));
                assert!(scene.node(witty_scene::NodeId::of(name)).is_some_and(|node| node.action.is_some()));
            }
        }
    }

    fn names() -> witty_screens::scene::Theme {
        witty_screens::scene::Theme::named("default").expect("a built-in theme")
    }

    #[test]
    fn letting_somebody_in_needs_the_whole_number() {
        let list: Vec<P2pInvitation> = serde_json::from_value(serde_json::json!([{
            "id": "i", "way": "file", "name": "", "user": "Kim", "by": "Sam", "madeAt": "2030-01-01T12:00:00Z",
            "until": "2030-01-02T12:00:00Z", "uses": 1, "used": 0, "asks": true, "state": "open", "others": 0,
            "devices": [], "waiting": [{"id": "d", "name": "Phone", "platform": "ios", "at": "2030-01-01T12:00:00Z"}],
        }]))
        .expect("a list");
        let info: Info = serde_json::from_value(serde_json::json!({"enabled": true})).expect("an answer");
        let people = [Person { id: "1".into(), name: "Ada".into() }];
        let cx = Cx { signed_in: true, info: Some(&info), people: &people, ..Cx::empty() };
        let mut view = View::new(For::Invite);
        assert!(!presses(&invite(&view, &cx, Some(&list))).contains(&Do::LetIn));
        assert_eq!(starts_on_waiting(&view, &list), Some(Do::TurnAway("i".into(), "d".into())));
        view.answering = Some(("i".into(), "d".into()));
        let works = |view: &View| {
            let items = invite(view, &cx, Some(&list));
            items.iter().any(|item| {
                matches!(item, Item::Chips(chips) if chips.iter().any(|one| one.press == Press::Away(Do::LetIn) && one.works))
            })
        };
        view.number = "12345".into();
        assert!(!works(&view));
        view.number = "123456".into();
        assert!(works(&view));
        assert!(Line::Number.takes('7') && !Line::Number.takes('x'));
    }
}
