//! The rooms, all drawn by us: made of simple shapes when they are first needed, so there is no file to load.

use serde::{Deserialize, Serialize};

/// Where the person sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A small dark theatre with rows of seats.
    #[default]
    Theatre,
    /// A living room in the evening, with a sofa, a lamp and a window.
    Living,
    /// A quiet hill under the stars.
    Night,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Theatre, Self::Living, Self::Night];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Theatre => "Dark theatre",
            Self::Living => "Living room",
            Self::Night => "Night sky",
        }
    }
}
