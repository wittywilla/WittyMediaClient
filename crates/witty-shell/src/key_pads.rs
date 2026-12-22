//! Game controllers on Android, whose buttons come as keys. The D-pad of a controller is that controller's, and a
//! remote's stays the keys it is.

use std::collections::HashMap;
use std::hash::Hash;

use crate::Held;

/// Android's numbers for a controller's buttons, and where each is in the web's order.
const BUTTONS: [(u32, usize); 13] = [
    (96, 0),
    (97, 1),
    (99, 2),
    (100, 3),
    (102, 4),
    (103, 5),
    (104, 6),
    (105, 7),
    (109, 8),
    (108, 9),
    (106, 10),
    (107, 11),
    (110, 16),
];

/// The controllers whose buttons have been seen.
pub(crate) struct KeyPads<D>(HashMap<D, Held>);

impl<D> Default for KeyPads<D> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<D: Eq + Hash> KeyPads<D> {
    /// A key went down or up. `true` when it is a controller's.
    pub fn key(&mut self, device: D, native: Option<u32>, code: &str, down: bool) -> bool {
        let next = self.0.len();
        let button = native.and_then(|native| BUTTONS.iter().find(|(key, _)| *key == native)).map(|(_, at)| *at);
        let (at, held) = match button {
            Some(at) => {
                let new = || Held { id: next, name: "Controller".into(), ..Held::default() };
                (at, self.0.entry(device).or_insert_with(new))
            }
            None => {
                let at = match code {
                    "ArrowUp" => 12,
                    "ArrowDown" => 13,
                    "ArrowLeft" => 14,
                    "ArrowRight" => 15,
                    _ => return false,
                };
                let Some(held) = self.0.get_mut(&device) else { return false };
                (at, held)
            }
        };
        held.buttons[at] = f32::from(u8::from(down));
        true
    }

    pub fn all(&self) -> Vec<Held> {
        let mut all: Vec<Held> = self.0.values().cloned().collect();
        all.sort_by_key(|held| held.id);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remotes_arrows_stay_keys_and_a_controllers_are_its_own() {
        let mut pads = KeyPads::default();
        assert!(!pads.key(1, None, "ArrowUp", true));
        assert!(pads.key(2, Some(96), "", true));
        assert!(pads.key(2, None, "ArrowUp", true));
        assert!(!pads.key(1, None, "ArrowUp", true));
        let all = pads.all();
        assert_eq!((all.len(), all[0].buttons[0], all[0].buttons[12]), (1, 1.0, 1.0));
    }
}
