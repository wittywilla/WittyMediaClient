//! What each page of the diagnostics screen holds, as the settings pages' items, so it is drawn and read by a screen reader
//! the way every other page of the app's own is. Nothing here draws or does anything: [`items`] says what is shown, and
//! `View::press` what a press asks for.

use super::check::{Report, StepState};
use super::crash::Crash;
use super::{Choices, Do, Page, What, clock};
use crate::settings::{Chip, Item, Press, Tone};

/// Everything a page is drawn from.
pub struct Cx<'a> {
    pub choices: Choices,
    /// A server is signed in to, so reports can go to it.
    pub signed_in: bool,
    pub can_copy: bool,
    pub can_share: bool,
    pub can_folder: bool,
    pub crashes: &'a [Crash],
    pub has_folder: bool,
    /// What the app is used with, for the words of the help.
    pub hands: Hands,
    /// Everything the check's report says is shown.
    pub details: bool,
    /// Where the server's help pages are, for anyone, signed in or not.
    pub help_at: Option<String>,
}

/// What a person holds the app with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hands {
    /// A keyboard and a mouse.
    #[default]
    Keys,
    Touch,
    /// A television's remote or a controller.
    Remote,
}

fn go(page: Page) -> Press {
    Press::Diagnostics(Do::Show(page))
}

fn row(label: &str, value: impl Into<String>, page: Page) -> Item {
    Item::Row { label: label.into(), value: value.into(), press: go(page) }
}

fn chip(words: &str, what: Do) -> Chip {
    Chip::new(words, Press::Diagnostics(what))
}

/// The buttons that put words somewhere, on the systems that can.
fn outlets(cx: &Cx<'_>, what: &What) -> Vec<Chip> {
    let mut chips = Vec::new();
    if cx.can_copy {
        chips.push(chip("Copy", Do::Copy(what.clone())));
    }
    // A phone hands it to the share sheet; a computer saves a file in the app's own folder and shows it.
    if cx.has_folder && (cx.can_share || cx.can_folder) {
        chips.push(chip(if cx.can_share { "Share" } else { "Save as a file" }, Do::Share(what.clone())));
    }
    chips
}

/// The words of a page's state: whether reports are on.
fn reports_words(cx: &Cx<'_>) -> &'static str {
    match cx.choices.send_reports {
        Some(true) => "On",
        Some(false) => "Off",
        None => "Not asked yet",
    }
}

pub fn items(
    page: &Page,
    cx: &Cx<'_>,
    lines: &[String],
    connecting_only: bool,
    check: Option<&Report>,
    crash: Option<&str>,
) -> Vec<Item> {
    match page {
        Page::Home => home(cx),
        Page::Log => log(cx, lines, connecting_only),
        Page::Check => check_page(cx, check),
        Page::Crashes => crashes(cx),
        Page::Crash(id) => crash_page(cx, id, crash),
        Page::Reports => reports(cx),
        Page::Help => help(cx.hands, cx.help_at.as_deref()),
    }
}

fn home(cx: &Cx<'_>) -> Vec<Item> {
    let waiting = cx.crashes.iter().filter(|crash| !crash.sent).count();
    let mut items = vec![Item::Text(
        format!(
            "WittyMediaClient {} on {} {}.",
            crate::built::SHOWN,
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
        Tone::Quiet,
    )];
    if waiting > 0 {
        items.push(Item::Text(
            "The app stopped unexpectedly last time. Its report is under Crash reports.".into(),
            Tone::Bad,
        ));
    }
    items.push(Item::Heading("Help".into()));
    items.push(row("How to use this app", String::new(), Page::Help));
    items.push(Item::Chips(vec![chip("What this device does with the app", Do::ThisApp)]));
    items.push(Item::Heading("When something goes wrong".into()));
    items.push(row("This app's log", String::new(), Page::Log));
    items.push(row("Connection check", String::new(), Page::Check));
    items.push(row(
        "Crash reports",
        match (cx.crashes.len(), waiting) {
            (0, _) => "None".to_owned(),
            (_, 0) => format!("{}, sent", cx.crashes.len()),
            (_, waiting) => format!("{waiting} waiting"),
        },
        Page::Crashes,
    ));
    items.push(row("Error reports", reports_words(cx), Page::Reports));
    let mut chips = Vec::new();
    if cx.can_copy {
        chips.push(chip("Copy diagnostic info", Do::Copy(What::Info)));
    }
    if cx.can_folder && cx.has_folder {
        chips.push(chip("Open logs folder", Do::OpenFolder));
    }
    if !chips.is_empty() {
        items.push(Item::Chips(chips));
    }
    items
}

fn log(cx: &Cx<'_>, lines: &[String], connecting_only: bool) -> Vec<Item> {
    let mut items = vec![Item::Text(
        "The last lines this app wrote on this device, newest first. Nothing leaves the device unless you send it. Keys and \
         passwords are taken out."
            .into(),
        Tone::Quiet,
    )];
    let mut chips = vec![
        chip("Read it again", Do::Refresh),
        chip(
            if connecting_only { "Show everything" } else { "Show only connecting" },
            Do::Connecting(!connecting_only),
        ),
    ];
    chips.extend(outlets(cx, &What::Log));
    if cx.can_folder && cx.has_folder {
        chips.push(chip("Open logs folder", Do::OpenFolder));
    }
    items.push(Item::Chips(chips));
    if cx.signed_in {
        let on = cx.choices.send_reports == Some(true);
        let send = if on {
            chip("Send to the server", Do::SendLog)
        } else {
            chip("Send to the server…", Do::Show(Page::Reports))
        };
        items.push(Item::Chips(vec![send]));
    }
    if lines.is_empty() {
        items.push(Item::Text(
            if connecting_only {
                "Nothing has been logged about connecting yet."
            } else {
                "Nothing has been logged yet."
            }
            .into(),
            Tone::Plain,
        ));
    }
    items.extend(lines.iter().rev().map(|line| Item::Text(line.clone(), Tone::Plain)));
    items
}

fn check_page(cx: &Cx<'_>, check: Option<&Report>) -> Vec<Item> {
    let mut items = vec![Item::Text(
        "Follows the way from this device to the server, one step at a time, and says where it stops and what to try."
            .into(),
        Tone::Quiet,
    )];
    let Some(report) = check else {
        items.push(Item::Chips(vec![chip("Run the check", Do::CheckAgain).main()]));
        return items;
    };
    items.push(Item::Text(
        report.verdict(),
        if report.failed().is_some() {
            Tone::Bad
        } else if report.done {
            Tone::Good
        } else {
            Tone::Quiet
        },
    ));
    for (number, step) in report.steps.iter().enumerate() {
        let tone = match step.state {
            StepState::Passed => Tone::Good,
            StepState::Failed => Tone::Bad,
            StepState::Waiting | StepState::Skipped => Tone::Quiet,
            StepState::Now => Tone::Plain,
        };
        let took =
            step.took_ms.filter(|_| step.state != StepState::Now).map(|ms| format!(" ({ms} ms)")).unwrap_or_default();
        let found = if step.found.is_empty() { String::new() } else { format!(". {}", step.found) };
        items.push(Item::Text(
            format!("{}. {}: {}{took}{found}", number + 1, step.id.words(), step.state.words()),
            tone,
        ));
        if let Some((reason, next)) = &step.why {
            items.push(Item::Text(format!("What went wrong: {reason}"), Tone::Bad));
            items.push(Item::Text(format!("What to try: {next}"), Tone::Plain));
        }
    }
    let mut chips = vec![chip("Try again", Do::CheckAgain).works(report.done)];
    if report.done {
        chips.extend(outlets(cx, &What::Check));
    }
    if report.done && !cx.signed_in {
        chips.push(chip("Choose a server", Do::ChooseServer));
    }
    chips.push(chip(
        if cx.details { "Hide technical details" } else { "Technical details" },
        Do::Details(!cx.details),
    ));
    items.push(Item::Chips(chips));
    if cx.details {
        items.push(Item::Heading("Technical details".into()));
        items.extend(
            report.text().lines().filter(|line| !line.is_empty()).map(|line| Item::Text(line.to_owned(), Tone::Quiet)),
        );
    } else {
        items.push(Item::Text("No keys, tokens or passwords are in the report.".into(), Tone::Quiet));
    }
    items
}

fn crashes(cx: &Cx<'_>) -> Vec<Item> {
    let mut items = Vec::new();
    if cx.crashes.is_empty() {
        items.push(Item::Text("No crash has been recorded on this device.".into(), Tone::Plain));
        return items;
    }
    items.push(Item::Text(
        "Written when the app stopped unexpectedly. Open one to read it, copy it, or send it to your server.".into(),
        Tone::Quiet,
    ));
    for crash in cx.crashes {
        let state = if crash.sent { "sent" } else { "not sent" };
        items.push(Item::Row {
            label: clock(crash.when_ms),
            value: state.into(),
            press: go(Page::Crash(crash.id.clone())),
        });
        items.push(Item::Text(crash.what.clone(), Tone::Quiet));
    }
    items.push(Item::Chips(vec![chip("Delete all", Do::DeleteCrashes).danger()]));
    items
}

fn crash_page(cx: &Cx<'_>, id: &str, text: Option<&str>) -> Vec<Item> {
    let Some(text) = text else {
        return vec![Item::Text("That report is gone.".into(), Tone::Plain)];
    };
    let mut chips = outlets(cx, &What::Crash(id.to_owned()));
    if cx.signed_in && !id.ends_with(".sent.txt") {
        chips.push(chip("Send to the server", Do::SendCrash(id.to_owned())));
    }
    chips.push(chip("Delete", Do::DeleteCrash(id.to_owned())).danger());
    let mut items = vec![Item::Chips(chips)];
    items.extend(text.lines().map(|line| Item::Text(line.to_owned(), Tone::Plain)));
    items
}

fn reports(cx: &Cx<'_>) -> Vec<Item> {
    let on = cx.choices.send_reports == Some(true);
    let mut items = vec![
        Item::Text(
            "When the app logs an error, or stops unexpectedly, it can tell the server you are signed in to, so whoever runs it \
             can see the problem beside the server's own log. It goes to that server only, with keys, passwords and sign-in \
             tokens taken out, and no more than a few a minute."
                .into(),
            Tone::Plain,
        ),
        Item::Switch {
            label: "Send error reports to this server".into(),
            on,
            press: Press::Diagnostics(Do::SendReports(!on)),
            works: true,
        },
        Item::Text(
            match (cx.choices.send_reports, cx.signed_in) {
                (Some(true), true) => "On. Reports are sent while you are signed in.",
                (Some(true), false) => "On. Nothing is sent until you sign in to a server.",
                (Some(false), _) => "Off. Nothing is sent.",
                (None, _) => "You haven't chosen yet. Nothing is sent until you turn it on.",
            }
            .into(),
            Tone::Quiet,
        ),
    ];
    if on && cx.signed_in {
        items.push(Item::Chips(vec![chip("Send the last of the log now", Do::SendLog)]));
    }
    items
}

fn help(hands: Hands, at: Option<&str>) -> Vec<Item> {
    let text = |words: &str| Item::Text(words.into(), Tone::Plain);
    let moving: &[&str] = match hands {
        Hands::Touch => &[
            "Tap to open or press. Hold a finger on something to see what else can be done with it.",
            "Swipe to scroll. Swipe in from the left edge, or press Back, to go back one step.",
            "While something plays, tap the picture for the controls.",
            "A screen reader describes every button and line.",
        ],
        Hands::Remote => &[
            "Use the direction pad to move, and Select to press what has focus. Hold Select for what else can be done.",
            "Back or Menu goes back one step. On the first page it leaves the app.",
            "Play/Pause plays and pauses. Hold Menu to arrange the page you are on.",
            "A controller does the same, and the line at the bottom says what its buttons do.",
        ],
        Hands::Keys => &[
            "Click, or move with the arrow keys and press Enter.",
            "Escape or Back goes back one step. C arranges the page you are on.",
            "Space plays and pauses. A screen reader describes every button and line.",
        ],
    };
    let mut items = vec![Item::Heading("Moving around".into())];
    items.extend(moving.iter().map(|words| text(words)));
    // A television has no browser to open them in: its code is read with a phone.
    if let Some(at) = at {
        items.push(Item::Heading("More help".into()));
        items.push(text(&format!("Your server has help pages at {at}")));
        items.push(Item::Code(at.to_owned(), "A QR code for your server's help pages"));
        if hands != Hands::Remote {
            items.push(Item::Chips(vec![chip("Open the help pages", Do::OpenHelp(at.to_owned()))]));
        }
    }
    items.extend([
        Item::Heading("When it doesn't work".into()),
        text("Connection check follows the way to your server one step at a time and says what to try."),
        text("This app's log has what the app wrote about itself. It stays on this device until you send or share it."),
        text("If the app stopped unexpectedly, its report is under Crash reports."),
        Item::Heading("Licenses".into()),
        text("The licenses of everything this app ships are in Settings, under About and licenses."),
    ]);
    items
}
