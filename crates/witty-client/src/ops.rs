//! What the settings screens ask of the server, and what comes back. [`crate::api::Api::run`] carries them out.

use witty_client_api::Secret;
use witty_client_api::types::{
    Account, LookChoice, Network, RecoveryCodes, Settings, SettingsChange, TwoFactor, TwoFactorSetup,
};

use crate::looks::{Appearance, Scope};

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
    /// Puts the look back to what the server has.
    ResetLook(Scope),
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
