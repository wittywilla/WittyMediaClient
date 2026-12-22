//! What the screen of the private connection holds, as the settings pages' items: whether this device can reach the
//! server from away, the devices that may, inviting one, and a television's code. Before signing in it shows this
//! device's own code, or that the server is being looked for. Nothing here draws or does anything.

use witty_away::{Limits, Path};

use super::wire::{Device, Info, Invite};
use super::said;
use crate::settings::{Act, Chip, Field, Item, Note, Press, Tone};

/// A television's code is this many letters and digits.
pub const CODE: usize = 8;

/// What a button of the screen asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    Show,
    Connect,
    /// Ask once more before this device is taken off the server's list, or not.
    Stopping(bool),
    Stop,
    /// Ask once more before a device is removed, or not.
    Removing(Option<String>),
    Remove(String),
    /// Who an invite or a television's code signs in: a place in the list of accounts.
    Whose(usize),
    Invite,
    Copy,
    Share,
    /// Sign in the television whose code was typed.
    Join,
    /// Read a television's code with the camera.
    Scan,
    /// Show this device's own code, for a server that is somewhere else.
    ShowCode,
    /// Don't wait for the server any longer.
    GiveUp,
}

/// What the screen is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum For {
    #[default]
    Settings,
    /// The server doesn't answer at home, and is looked for from away.
    Reaching,
    /// An invite's server is being reached for the first time.
    Joining,
    /// This device shows a code.
    Code,
}

#[derive(Default)]
pub struct View {
    pub what: For,
    pub stopping: bool,
    pub removing: Option<String>,
    pub password: String,
    pub second: String,
    pub code: String,
    pub whose: usize,
    pub invite: Option<Invite>,
    pub busy: bool,
    pub note: Option<Note>,
    pub scrolled: Option<f32>,
    pub fresh: bool,
    pub drawn: Vec<Act>,
}

impl View {
    pub fn new(what: For) -> Self {
        Self { what, fresh: true, ..Self::default() }
    }

    /// Takes what was typed of a television's code.
    pub fn typed_code(&mut self, words: &str) {
        let more = words.chars().filter(char::is_ascii_alphanumeric).map(|letter| letter.to_ascii_uppercase());
        self.code = self.code.chars().chain(more).take(CODE).collect();
    }
}

/// Someone an invite can sign in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub name: String,
}

/// What the app knows that the screen shows.
pub struct Cx<'a> {
    pub signed_in: bool,
    pub admin: bool,
    /// `None` until the server said.
    pub info: Option<&'a Info>,
    pub failed: Option<&'a str>,
    /// This device may reach the server from away: it has a key that is on the list.
    pub on: bool,
    /// How the server is reached from away now. `None` at home.
    pub path: Option<Path>,
    /// What a relay allows, when the node said.
    pub limits: Option<Limits>,
    /// Why it isn't reached.
    pub error: &'a str,
    pub devices: &'a [Device],
    /// The id of this device's key.
    pub me: &'a str,
    /// This person first, then whom they look after. Empty for who may not invite.
    pub people: &'a [Person],
    pub server: &'a str,
    /// The code this device shows.
    pub code: Option<&'a str>,
    pub can_copy: bool,
    /// There is a camera to read a television's code with.
    pub can_scan: bool,
    pub can_share: bool,
}

fn chip(words: impl Into<String>, what: Do) -> Chip {
    Chip::new(words, Press::Away(what))
}

fn quiet(words: impl Into<String>) -> Item {
    Item::Text(words.into(), Tone::Quiet)
}

fn plain(words: impl Into<String>) -> Item {
    Item::Text(words.into(), Tone::Plain)
}

pub fn title(view: &View) -> &'static str {
    match view.what {
        For::Settings => "Away from home",
        For::Reaching => "Reaching your server away from home",
        For::Joining => "Connecting to your server",
        For::Code => "Sign in with a server somewhere else",
    }
}

fn state(cx: &Cx<'_>) -> &'static str {
    match (cx.info, cx.path) {
        (_, Some(path)) if path.through() => "Away: on",
        (_, Some(_)) => "No way to connect yet",
        (Some(info), None) if !info.enabled => "Not set up on this server",
        (_, None) if cx.on => "Ready. At home now.",
        _ => "Off",
    }
}

pub fn items(view: &View, cx: &Cx<'_>) -> Vec<Item> {
    match view.what {
        For::Settings => settings(view, cx),
        For::Reaching | For::Joining => {
            let mut out = vec![plain(if view.what == For::Reaching {
                format!("{} doesn't answer on this network, so it is being reached from away.", cx.server)
            } else {
                format!("{} is being reached. This can take a minute the first time.", cx.server)
            })];
            let how = cx.path.map_or_else(|| super::words(Path::Connecting).to_owned(), |path| said(path, cx.limits));
            out.push(quiet(how));
            if !cx.error.is_empty() {
                out.push(quiet(cx.error));
            }
            out.push(Item::Chips(vec![chip("Stop waiting", Do::GiveUp)]));
            out
        }
        For::Code => match cx.code {
            Some(code) => vec![
                plain(
                    "On a device that is signed in to the server, open Settings, then Away from home, and type this code.",
                ),
                Item::Code(super::code_link(code)),
                Item::Mono(vec![shown(code)]),
                quiet("The code works once, for a quarter of an hour."),
            ],
            None if !cx.error.is_empty() => vec![
                Item::Text(cx.error.to_owned(), Tone::Bad),
                Item::Chips(vec![chip("Try again", Do::ShowCode).main()]),
            ],
            None => vec![quiet("Making a code…")],
        },
    }
}

/// A code as people read it out: in halves.
fn shown(code: &str) -> String {
    let code: String = code.chars().filter(char::is_ascii_alphanumeric).collect();
    match code.split_at_checked(code.len() / 2) {
        Some((first, second)) if !first.is_empty() => format!("{first}-{second}"),
        _ => code,
    }
}

fn settings(view: &View, cx: &Cx<'_>) -> Vec<Item> {
    if !cx.signed_in {
        return vec![quiet("Sign in to a server first.")];
    }
    let mut out = vec![plain(state(cx))];
    if let Some(path) = cx.path {
        out.push(quiet(said(path, cx.limits)));
        if !cx.error.is_empty() {
            out.push(quiet(cx.error));
        }
    }
    match cx.info {
        None => out.push(match cx.failed {
            Some(words) => Item::Text(words.to_owned(), Tone::Bad),
            None => quiet("Asking the server…"),
        }),
        Some(info) if !info.enabled => out.push(quiet(if cx.admin {
            "Private connections are turned off on this server. You can turn them on in the server's settings."
        } else {
            "Private connections are turned off on this server. An administrator can turn them on in its settings."
        })),
        Some(_) => {}
    }
    let allowed = cx.info.is_some_and(|info| info.enabled);
    if cx.on {
        out.push(quiet(
            "This device can reach its server from away, with nothing set up on the router. At home it uses the server's \
             own address, and it goes back to that by itself.",
        ));
        if view.stopping {
            out.push(plain("Stop connecting from away? This device is taken off the server's list."));
            out.push(Item::Chips(vec![
                chip("Stop", Do::Stop).spoken("Stop connecting from away").works(!view.busy).danger(),
                chip("Keep it", Do::Stopping(false)),
            ]));
        } else {
            out.push(Item::Chips(vec![chip("Stop connecting from away", Do::Stopping(true)).works(!view.busy)]));
        }
    } else if allowed {
        out.push(quiet(
            "Use this server away from home without opening it to the internet. The connection goes straight to your \
             server, or through a relay that can't read it.",
        ));
        out.push(Item::Chips(vec![chip("Connect away from home", Do::Connect).works(!view.busy).main()]));
    }
    if !allowed {
        return out;
    }
    devices(view, cx, &mut out);
    if !cx.people.is_empty() {
        invite(view, cx, &mut out);
    }
    out
}

fn devices(view: &View, cx: &Cx<'_>, out: &mut Vec<Item>) {
    if cx.devices.is_empty() {
        return;
    }
    out.push(Item::Heading("Devices that may connect from away".into()));
    for device in cx.devices {
        let mine = if device.id == cx.me { " (this device)" } else { "" };
        let how = match (device.connected, device.path.as_deref()) {
            (true, Some("local")) => "Connected on the same network",
            (true, Some("relayed")) => "Connected through a relay",
            (true, _) => "Connected",
            (false, _) if device.pending => "Hasn't connected yet",
            (false, _) => device.why.as_deref().filter(|why| !why.is_empty()).unwrap_or("Not connected now"),
        };
        out.push(plain(format!("{}{mine} · {how}", device.name)));
        if view.removing.as_ref() == Some(&device.id) {
            out.push(Item::Chips(vec![
                chip("Remove", Do::Remove(device.id.clone()))
                    .spoken(format!("Remove {} from the list", device.name))
                    .works(!view.busy)
                    .danger(),
                chip("Keep it", Do::Removing(None)),
            ]));
        } else {
            let ask = Do::Removing(Some(device.id.clone()));
            out.push(Item::Chips(vec![chip("Remove…", ask).spoken(format!("Remove {}", device.name))]));
        }
    }
}

fn invite(view: &View, cx: &Cx<'_>, out: &mut Vec<Item>) {
    out.push(Item::Heading("Invite a device".into()));
    if let Some(invite) = &view.invite {
        out.push(Item::Code(invite.link.clone()));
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
        return;
    }
    out.push(quiet("Only people you invite can join. You can remove a device at any time."));
    if cx.people.len() > 1 {
        out.push(plain("The device signs in as"));
        let person = |(at, person): (usize, &Person)| {
            let words = if at == 0 { format!("{} (you)", person.name) } else { person.name.clone() };
            chip(words, Do::Whose(at)).chosen(view.whose == at)
        };
        out.push(Item::Chips(cx.people.iter().enumerate().map(person).collect()));
    }
    if cx.admin && view.whose == 0 {
        out.push(quiet("The device will be an administrator, so your password is asked again."));
        out.push(Item::Field {
            field: Field::AwayPassword,
            label: "Your password".into(),
            value: view.password.clone(),
        });
        out.push(Item::Field {
            field: Field::AwaySecond,
            label: "Code from your authenticator app, if you use one".into(),
            value: view.second.clone(),
        });
    }
    out.push(Item::Chips(vec![chip("Create the invite", Do::Invite).works(!view.busy).main()]));
    out.push(Item::Heading("A TV that shows a code".into()));
    out.push(quiet("Type only a code that you can see on your own device."));
    out.push(Item::Field { field: Field::AwayCode, label: "Code on the TV".into(), value: view.code.clone() });
    let whole = view.code.chars().count() == CODE;
    let mut chips = vec![chip("Sign the TV in", Do::Join).works(!view.busy && whole)];
    if cx.can_scan {
        chips.push(chip("Scan its code", Do::Scan).spoken("Scan the TV's code with the camera"));
    }
    out.push(Item::Chips(chips));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cx<'a>(info: Option<&'a Info>, people: &'a [Person]) -> Cx<'a> {
        Cx {
            signed_in: true,
            admin: true,
            info,
            failed: None,
            on: true,
            path: None,
            limits: None,
            error: "",
            devices: &[],
            me: "",
            people,
            server: "Home",
            code: None,
            can_copy: true,
            can_scan: false,
            can_share: false,
        }
    }

    fn on() -> Info {
        serde_json::from_value(serde_json::json!({"enabled": true})).expect("an answer")
    }

    fn presses(items: &[Item]) -> Vec<Do> {
        let asks = crate::settings::acts_of(items).into_iter();
        asks.filter_map(|act| if let Act::Press(Press::Away(what)) = act { Some(what) } else { None }).collect()
    }

    #[test]
    fn stopping_and_removing_ask_first() {
        let info = on();
        let device = serde_json::json!({"id": "d", "accountId": "1", "name": "Phone", "platform": "android",
            "how": "signed-in", "createdAt": "2026-01-01T00:00:00Z", "connected": false, "pending": false,
            "mine": true});
        let devices: [Device; 1] = [serde_json::from_value(device).expect("a device")];
        let cx = Cx { devices: &devices, ..cx(Some(&info), &[]) };
        let mut view = View::new(For::Settings);
        let all = presses(&items(&view, &cx));
        assert!(!all.contains(&Do::Stop) && !all.contains(&Do::Remove("d".into())));
        (view.stopping, view.removing) = (true, Some("d".into()));
        let all = presses(&items(&view, &cx));
        assert!(all.contains(&Do::Stop) && all.contains(&Do::Remove("d".into())));
    }

    #[test]
    fn only_who_may_invite_is_offered_it_and_an_administrator_proves_who_they_are() {
        let info = on();
        let view = View::new(For::Settings);
        assert!(!presses(&items(&view, &cx(Some(&info), &[]))).contains(&Do::Invite));
        let people = [Person { id: "1".into(), name: "Ada".into() }, Person { id: "2".into(), name: "Kit".into() }];
        let fields = |view: &View| {
            let all = items(view, &cx(Some(&info), &people));
            all.iter().filter(|item| matches!(item, Item::Field { field: Field::AwayPassword, .. })).count()
        };
        assert_eq!((fields(&view), fields(&View { whose: 1, ..View::new(For::Settings) })), (1, 0));
    }

    #[test]
    fn a_televisions_code_is_tidied_and_shown_in_halves() {
        let mut view = View::new(For::Settings);
        view.typed_code("k7qm-2xhd9");
        assert_eq!(view.code, "K7QM2XHD");
        assert_eq!(shown("K7QM-2XHD"), "K7QM-2XHD");
    }
}
