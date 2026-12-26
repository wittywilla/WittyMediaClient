//! What the settings screens ask of the server, and what comes back. [`crate::api::Api::run`] carries them out.

use witty_client_api::Secret;
use witty_client_api::types::{
    Account, LookChoice, Network, Preferences, PreferencesChange, RecoveryCodes, Settings, SettingsChange, TwoFactor,
    TwoFactorSetup,
};

use crate::looks::{Appearance, Sample, Scope, Trial};
use crate::{notes, people, style};

/// One thing asked of the server. Kept whole, so one that the server wants a confirmed password for can be tried again
/// once the password has been given.
#[derive(Clone, Debug)]
pub enum Op {
    Me,
    /// The installed modules, and what each has for this person.
    Modules,
    TwoFactor,
    StartTwoFactor,
    TurnOnTwoFactor(String),
    TurnOffTwoFactor,
    /// Recovery codes in place of the ones there are.
    NewCodes {
        password: Secret,
        code: Secret,
    },
    ChangePassword {
        current: Secret,
        new: Secret,
    },
    Settings,
    SaveSettings(Box<SettingsChange>),
    Network,
    ChangePort(i32),
    Restart,
    Looks,
    /// What the account chose about watching, kept on the server.
    Preferences,
    ChangePreferences(Box<PreferencesChange>),
    ChooseLook(LookChoice),
    /// A look and theme drawn on a made-up Home, to see before choosing.
    Sample(Trial),
    /// Puts the look back to what the server has.
    ResetLook(Scope),
    /// Every other device of this account; this one signs itself out after.
    SignOutEverywhere,
    /// Something the pages about people ask.
    People(people::Ask),
    /// The kinds a profile is told about.
    NoteChoices,
    SetNoteChoices(Vec<notes::Choice>),
    /// Quiet hours, the locked screen and this device's choices.
    NoteMore,
    PutNotes(bool, serde_json::Value),
    /// The notifications, after something was done to them.
    Notes(notes::Ask),
    /// Something the pages about how the app looks ask.
    Style(style::Ask),
    /// The pages of the libraries, and making one.
    Library(crate::libraries::Ask),
}

/// What the server answered.
#[derive(Debug)]
pub enum Answer {
    Me(Account),
    /// Empty when the server gave no answer that can be read.
    Modules(Vec<crate::settings_home::ModuleHere>),
    TwoFactor(TwoFactor),
    Setup(TwoFactorSetup),
    Codes(RecoveryCodes),
    Settings(Box<Settings>),
    Network(Network),
    Looks(Box<Appearance>),
    /// Nothing when the server has no such choices.
    Preferences(Option<Box<Preferences>>),
    Sample(Box<Sample>),
    People(people::Told),
    Style(style::Told),
    Library(crate::libraries::Told),
    /// Nothing when the server has no such choices.
    NoteChoices(Option<Vec<notes::Choice>>),
    /// `{"person": …, "device": …}`, or nothing from a server without them.
    NoteMore(Option<serde_json::Value>),
    Notes(notes::List),
    Done,
}

/// Why it wasn't done.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// The server wants the password again first (403 `confirm_needed`): for ten minutes after, on this device, it takes
    /// what it wanted.
    Confirm,
    /// What went wrong, in words for the screen.
    Words(String),
}

/// Why a password wasn't taken as confirmation.
#[derive(Debug, PartialEq, Eq)]
pub struct Why {
    pub words: String,
    /// The account has two-factor sign-in, and a code goes with the password.
    pub code_needed: bool,
}
