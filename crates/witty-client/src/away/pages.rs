//! What the screen of the private connection holds, as the settings pages' items: whether this device can reach the
//! server from away, the devices that may, inviting one, and a television's code. Before signing in it shows this
//! device's own code, or that the server is being looked for. Nothing here draws or does anything.

use witty_away::{Limits, Path};

use super::wire::{Device, Info, Invite};
use super::invite_pages::{Ending, Made};
use super::making::{Form, Lock};
use super::said;
use crate::settings::{Act, Chip, Item, Note, Press, Tone};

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
    /// Show this device's own code, for a phone beside it or a server that is somewhere else.
    ShowCode,
    /// A device goes, and every device it let in.
    RemoveAll(String),
    /// Back from this page.
    Leave,
    /// Choose an invitation's file.
    OpenFile,
    Unlock,
    /// Connect with the file that is open.
    Accept,
    /// Try the same invitation once more.
    Again,
    /// The answer to what a phone offers this device.
    Answer(bool),
    /// The page for inviting somebody.
    InvitePage,
    Hours(i32),
    Uses(i32),
    Asks(bool),
    Lock(Lock),
    MakeFile,
    SaveFile,
    LeaveFile,
    /// Which waiting device is being let in: the invitation's and its own ID.
    Answering(Option<(String, String)>),
    LetIn,
    TurnAway(String, String),
    /// Ask once more before an invitation is taken back, or not.
    Ending(Option<Ending>),
    End { id: String, devices: bool },
    EndAll,
    /// The page for setting up a television.
    SetUpTv,
    /// The same, to hand over the file that is open.
    GiveFile,
    /// Look for the television whose code was typed.
    Find,
    /// Whether the television shows the same picture.
    Same(bool),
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
    /// An invitation's file was opened.
    File,
    /// A server was shown an invitation, and hasn't let this device in yet.
    Asking,
    /// Inviting somebody.
    Invite,
    /// Setting up a television.
    Give,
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
    pub form: Form,
    pub made: Option<Made>,
    /// Whether to leave a file that was made and not saved is being asked.
    pub leaving: bool,
    pub file_password: String,
    pub answering: Option<(String, String)>,
    pub number: String,
    pub ending: Option<Ending>,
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
    pub can_copy: bool,
    /// A file can be put somewhere from here.
    pub can_save: bool,
    /// There is a camera to read a television's code with.
    pub can_scan: bool,
    pub can_share: bool,
}

#[cfg(test)]
impl Cx<'_> {
    pub fn empty() -> Self {
        Self {
            signed_in: false,
            admin: false,
            info: None,
            failed: None,
            on: false,
            path: None,
            limits: None,
            error: "",
            devices: &[],
            me: "",
            people: &[],
            can_copy: false,
            can_save: true,
            can_scan: false,
            can_share: false,
        }
    }
}

pub(super) fn chip(words: impl Into<String>, what: Do) -> Chip {
    Chip::new(words, Press::Away(what))
}

pub(super) fn quiet(words: impl Into<String>) -> Item {
    Item::Text(words.into(), Tone::Quiet)
}

pub(super) fn plain(words: impl Into<String>) -> Item {
    Item::Text(words.into(), Tone::Plain)
}

pub fn title(view: &View) -> &'static str {
    match view.what {
        For::Settings => "Away from home",
        For::Reaching => "Reaching your server away from home",
        For::Joining => "Connecting to your server",
        For::Code => "Set up this device with a code",
        For::File => "An invitation",
        For::Asking => "Joining a server",
        For::Invite => "Invite someone",
        For::Give => "Set up a TV",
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

/// The last letters of a device's ID, enough to tell it from the others on a list.
fn ending(id: &str) -> &str {
    let from = id.char_indices().rev().nth(5).map_or(0, |(at, _)| at);
    &id[from..]
}

/// The page of the settings about being away from home.
pub fn settings(view: &View, cx: &Cx<'_>) -> Vec<Item> {
    if !cx.signed_in {
        return vec![quiet("Sign in to a server first.")];
    }
    // Pressing it asks the server again.
    let mut out = vec![Item::Row { label: state(cx).into(), value: "Check again".into(), press: Press::Away(Do::Show) }];
    if !cx.me.is_empty() {
        out.push(quiet(format!("This device's ID ends in {}", ending(cx.me))));
    }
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
    if !cx.people.is_empty() && cx.info.is_some() {
        let row = |label: &str, value: &str, what| Item::Row {
            label: label.into(),
            value: value.into(),
            press: Press::Away(what),
        };
        if allowed {
            out.push(row("Invite someone", "", Do::InvitePage));
        }
        out.push(row("Set up a TV", "", Do::SetUpTv));
    }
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
        if cx.info.is_some_and(|info| info.enrolled == Some(false)) {
            out.push(plain(
                "This device isn't on the server's list for this profile. Connect it again to reach the server from away.",
            ));
        }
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
                chip("And everyone it let in", Do::RemoveAll(device.id.clone()))
                    .spoken(format!("Remove {} and every device it let in", device.name))
                    .works(!view.busy)
                    .danger(),
                chip("Keep it", Do::Removing(None)),
            ]));
            out.push(quiet("Lost or stolen? Then remove everyone it let in too."));
        } else {
            let ask = Do::Removing(Some(device.id.clone()));
            out.push(Item::Chips(vec![chip("Remove…", ask).spoken(format!("Remove {}", device.name))]));
        }
    }
}

/// Who a new device signs in as, where there is a choice.
pub(super) fn whose(view: &View, cx: &Cx<'_>, words: &str, out: &mut Vec<Item>) {
    if cx.people.len() < 2 {
        return;
    }
    out.push(plain(words));
    let person = |(at, person): (usize, &Person)| {
        let words = if at == 0 { format!("{} (you)", person.name) } else { person.name.clone() };
        chip(words, Do::Whose(at)).chosen(view.whose == at)
    };
    out.push(Item::Chips(cx.people.iter().enumerate().map(person).collect()));
}

#[cfg(test)]
mod tests {
    use super::super::invite_pages::{halves, invite};
    use crate::settings::Field;
    use super::*;

    fn cx<'a>(info: Option<&'a Info>, people: &'a [Person]) -> Cx<'a> {
        Cx {
            signed_in: true,
            admin: true,
            info,
            on: true,
            people,
            can_copy: true,
            ..Cx::empty()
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
    fn the_connection_can_be_checked_again_and_this_device_says_how_its_id_ends() {
        let info = on();
        let cx = Cx { me: "abcdefghij", ..cx(Some(&info), &[]) };
        let items = settings(&View::new(For::Settings), &cx);
        assert_eq!(presses(&items).first(), Some(&Do::Show));
        assert!(items.contains(&quiet("This device's ID ends in efghij")));
        assert_eq!(ending("ab"), "ab");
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
        let all = presses(&settings(&view, &cx));
        assert!(!all.contains(&Do::Stop) && !all.contains(&Do::Remove("d".into())));
        assert!(!all.contains(&Do::RemoveAll("d".into())));
        (view.stopping, view.removing) = (true, Some("d".into()));
        let all = presses(&settings(&view, &cx));
        assert!(all.contains(&Do::Stop) && all.contains(&Do::Remove("d".into())));
    }

    #[test]
    fn only_who_may_invite_is_offered_it_and_an_administrator_proves_who_they_are() {
        let info = on();
        let view = View::new(For::Invite);
        assert!(!presses(&invite(&view, &cx(Some(&info), &[]), None)).contains(&Do::Invite));
        let people = [Person { id: "1".into(), name: "Ada".into() }, Person { id: "2".into(), name: "Kit".into() }];
        let fields = |view: &View| {
            let all = invite(view, &cx(Some(&info), &people), None);
            all.iter().filter(|item| matches!(item, Item::Field { field: Field::AwayPassword, .. })).count()
        };
        assert_eq!((fields(&view), fields(&View { whose: 1, ..View::new(For::Invite) })), (1, 0));
    }

    #[test]
    fn a_televisions_code_is_tidied_and_shown_in_halves() {
        let mut view = View::new(For::Settings);
        view.typed_code("k7qm-2xhd9");
        assert_eq!(view.code, "K7QM2XHD");
        assert_eq!(halves("K7QM-2XHD", '-'), "K7QM-2XHD");
    }
}
