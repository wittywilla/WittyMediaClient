//! What the player presses, as the module reads it. Everything is little-endian.

/// The buttons of the module's pad, by bit.
pub type Buttons = u16;

/// The most players of one game.
pub const PORTS: usize = 8;

/// One player's pad as it is held now. Sticks go from -32767 (left, up) to 32767.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pad {
    pub buttons: Buttons,
    /// Left x, left y, right x, right y.
    pub sticks: [i16; 4],
    /// The left and the right trigger.
    pub triggers: [u8; 2],
}

impl Pad {
    /// 13 bytes: the port, the buttons, the sticks, the triggers.
    pub fn message(&self, port: u8) -> Vec<u8> {
        let mut out = Vec::with_capacity(13);
        out.push(port);
        out.extend(self.buttons.to_le_bytes());
        for stick in self.sticks {
            out.extend(stick.to_le_bytes());
        }
        out.extend(self.triggers);
        out
    }
}

/// A finger or a pen on the game's own touch screen, or a light gun's aim: the picture's corners are -32767 and 32767.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointer {
    pub pressed: bool,
    pub x: i16,
    pub y: i16,
}

impl Pointer {
    pub fn message(&self) -> Vec<u8> {
        let mut out = vec![0xff, u8::from(self.pressed)];
        out.extend(self.x.to_le_bytes());
        out.extend(self.y.to_le_bytes());
        out
    }
}

/// How a controller is moved: the player, what it feels in g (at rest one upwards), and how fast it turns, in degrees a
/// second. X is to the right, Y up and Z towards the player.
pub(crate) fn motion(port: u8, accel: [f32; 3], gyro: [f32; 3]) -> Vec<u8> {
    let mut out = vec![0xe1, port];
    for (values, scale) in [(accel, 4096.0), (gyro, 16.0)] {
        for value in values {
            // A cast of a number that is too large, or none, is the nearest there is.
            out.extend(((value * scale) as i16).to_le_bytes());
        }
    }
    out
}

/// Asks how long the way there and back is: the module sends the number back.
pub(crate) fn ping(now: f64) -> Vec<u8> {
    let mut out = vec![0xf1];
    out.extend(now.to_le_bytes());
    out
}

/// The number a pong brings back.
pub(crate) fn pong(data: &[u8]) -> Option<f64> {
    let [0xf2, rest @ ..] = data else { return None };
    Some(f64::from_le_bytes(rest.get(..8)?.try_into().ok()?))
}

/// How frames are to be paced: 0 as fast as they come, 1 balanced, 2 steady.
pub(crate) fn pace(mode: u8) -> Vec<u8> {
    vec![0xf5, mode]
}

/// Asks for a whole picture, after one was lost.
pub(crate) const KEYFRAME: [u8; 1] = [0xf7];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pad_is_thirteen_bytes_as_the_module_reads_them() {
        let pad = Pad { buttons: 0x0108, sticks: [-32767, 32767, 0, 1], triggers: [9, 255] };
        assert_eq!(pad.message(1), [1, 0x08, 0x01, 0x01, 0x80, 0xff, 0x7f, 0, 0, 1, 0, 9, 255]);
    }

    #[test]
    fn a_pointer_says_whether_it_is_down_and_where() {
        assert_eq!(Pointer { pressed: true, x: 1, y: -1 }.message(), [0xff, 1, 1, 0, 0xff, 0xff]);
    }

    #[test]
    fn motion_is_fourteen_bytes_in_the_modules_units() {
        let out = motion(1, [1.0, 0.0, -0.5], [90.0, 0.0, 1e9]);
        assert_eq!(out, [0xe1, 1, 0, 0x10, 0, 0, 0, 0xf8, 0xa0, 5, 0, 0, 0xff, 0x7f]);
    }

    #[test]
    fn a_pong_brings_the_number_back() {
        let mut back = ping(12.5);
        back[0] = 0xf2;
        back.extend([0; 8]);
        assert_eq!(pong(&back), Some(12.5));
        assert_eq!(pong(&back[..5]), None);
    }
}
