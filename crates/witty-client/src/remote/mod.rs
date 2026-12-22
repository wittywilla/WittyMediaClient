//! Playing on other devices: this device as one that others play on and steer, and the others as this one sees them.
//!
//! [`channel`] keeps this device known to the server and hears what it is asked, on threads of its own. [`watch`] follows
//! the other devices while something shows them. [`rules`] is what both go by, and [`pages`] what the screen holds. The
//! app carries the commands out, in `app::remote`.

pub mod channel;
pub mod pages;
pub mod rules;
pub mod watch;
pub mod wire;
