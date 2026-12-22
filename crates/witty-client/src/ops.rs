//! What the settings screens ask of the server, and what comes back. [`crate::api::Api::run`] carries them out.

use bytes::Bytes;
use witty_client_api::Secret;
use witty_client_api::types::{
    Account, LookChoice, Network, PersonalFor, RecoveryCodes, Settings, SettingsChange, ThemeMade, TwoFactor, TwoFactorSetup,
};

use crate::looks::{Appearance, Sample, Scope, Trial};

/// One thing asked of the server. Kept whole, so one that the server wants a confirmed password for can be tried again
/// once the password has been given.
#[derive(Clone, Debug)]
pub enum Op {
    Me,
    TwoFactor,
    StartTwoFactor,
    TurnOnTwoFactor(String),
    TurnOffTwoFactor,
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
    ChooseLook(LookChoice),
    /// A look and theme drawn on a made-up Home, to see before choosing.
    Sample(Trial),
    /// Puts the look back to what the server has.
    ResetLook(Scope),
    MakeTheme(ThemeMade),
    /// A theme file, for one person or for everyone.
    AddTheme(PersonalFor, Bytes),
    DeleteTheme(String),
    /// The server's logo, by what kind of picture it is.
    SetLogo(&'static str, Bytes),
    RemoveLogo,
}

/// What the server answered.
#[derive(Debug)]
pub enum Answer {
    Me(Account),
    TwoFactor(TwoFactor),
    Setup(TwoFactorSetup),
    Codes(RecoveryCodes),
    Settings(Box<Settings>),
    Network(Network),
    Looks(Box<Appearance>),
    Sample(Box<Sample>),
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
