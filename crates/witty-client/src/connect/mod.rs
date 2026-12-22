//! Connecting to a server: what it is, whether it is the one that was used before, and every way into it that isn't a
//! name and a password. The screens are `screens::reaching`, and what the app does with them is `app::connecting`.

pub mod backoff;
pub mod camera;
pub mod details;
pub mod elapsed;
pub mod guard;
pub mod pad;
pub mod prove;
pub mod reach;
pub mod scan;
pub mod trust;

/// How far connecting has got, for the list of steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Asking the server what it is.
    Reaching,
    /// Checking it is the one that was used before.
    Identity,
    /// Signing in, or asking for or checking a code.
    Entering,
}
