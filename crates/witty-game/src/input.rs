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

/// What a game on a PC is sent: the messages of the PC's own protocol, as the module's page writes them.
pub mod pc {
    use super::{Pad, Pointer};

    /// The most controllers a PC is given.
    pub(crate) const PADS: usize = 4;

    /// The PC's bit for each bit of our pad.
    const BUTTONS: [u32; 16] = [
        0x1000, 0x4000, 0x0020, 0x0010, 0x0001, 0x0002, 0x0004, 0x0008, 0x2000, 0x8000, 0x0100, 0x0200, 0, 0, 0x0040,
        0x0080,
    ];

    /// A controller's whole state. `mask` has a bit for every controller there is.
    pub(crate) fn pad(port: u8, mask: u16, pad: Pad) -> Vec<u8> {
        let buttons = BUTTONS.iter().enumerate().filter(|(at, _)| pad.buttons >> at & 1 == 1);
        let buttons = buttons.fold(0u32, |all, (_, bit)| all | bit);
        let mut out = vec![65, port, 0];
        out.extend(mask.to_le_bytes());
        out.extend(buttons.to_le_bytes());
        out.extend(pad.triggers);
        // Up is above zero there, and below it here.
        let [lx, ly, rx, ry] = pad.sticks;
        for stick in [lx, ly.saturating_neg(), rx, ry.saturating_neg()] {
            out.extend(stick.to_le_bytes());
        }
        out
    }

    /// Where the mouse is on the picture.
    pub(crate) fn position(pointer: Pointer) -> Vec<u8> {
        let part = |at: i16| ((i32::from(at) + 32767) / 2) as i16;
        let mut out = vec![72];
        for value in [part(pointer.x), part(pointer.y), i16::MAX, i16::MAX] {
            out.extend(value.to_le_bytes());
        }
        out
    }

    /// The left button.
    pub(crate) fn button(down: bool) -> Vec<u8> {
        vec![67, if down { 7 } else { 8 }, 1]
    }

    pub(crate) fn key(code: u16, down: bool, mods: u8) -> Vec<u8> {
        let [low, _] = code.to_le_bytes();
        vec![68, low, 0x80, if down { 3 } else { 4 }, mods]
    }

    /// The PC's virtual key for a physical key, as a browser names it, and whether it is one of those that share a code.
    pub fn virtual_key(code: &str) -> Option<(u16, bool)> {
        let one = |from: u16, text: &str, first: u8| {
            let byte = *text.as_bytes().first().filter(|_| text.len() == 1)?;
            Some(from + u16::from(byte.checked_sub(first)?))
        };
        let key = if let Some(letter) = code.strip_prefix("Key") {
            one(65, letter, b'A')?
        } else if let Some(digit) = code.strip_prefix("Digit") {
            one(48, digit, b'0')?
        } else if let Some(digit) = code.strip_prefix("Numpad").filter(|digit| digit.len() == 1) {
            one(0x60, digit, b'0')?
        } else if let Some(number) = code.strip_prefix('F').and_then(|number| number.parse::<u16>().ok()) {
            (1..=24).contains(&number).then_some(0x6f + number)?
        } else {
            match code {
                "Backspace" => 0x08,
                "Tab" => 0x09,
                "Enter" | "NumpadEnter" => 0x0d,
                "ShiftLeft" => 0xa0,
                "ShiftRight" => 0xa1,
                "ControlLeft" => 0xa2,
                "ControlRight" => 0xa3,
                "AltLeft" => 0xa4,
                "AltRight" => 0xa5,
                "Pause" => 0x13,
                "CapsLock" => 0x14,
                "Escape" => 0x1b,
                "Space" => 0x20,
                "PageUp" => 0x21,
                "PageDown" => 0x22,
                "End" => 0x23,
                "Home" => 0x24,
                "ArrowLeft" => 0x25,
                "ArrowUp" => 0x26,
                "ArrowRight" => 0x27,
                "ArrowDown" => 0x28,
                "PrintScreen" => 0x2c,
                "Insert" => 0x2d,
                "Delete" => 0x2e,
                "MetaLeft" => 0x5b,
                "MetaRight" => 0x5c,
                "ContextMenu" => 0x5d,
                "NumpadMultiply" => 0x6a,
                "NumpadAdd" => 0x6b,
                "NumpadSubtract" => 0x6d,
                "NumpadDecimal" => 0x6e,
                "NumpadDivide" => 0x6f,
                "NumLock" => 0x90,
                "ScrollLock" => 0x91,
                "Semicolon" => 0xba,
                "Equal" => 0xbb,
                "Comma" => 0xbc,
                "Minus" => 0xbd,
                "Period" => 0xbe,
                "Slash" => 0xbf,
                "Backquote" => 0xc0,
                "BracketLeft" => 0xdb,
                "Backslash" => 0xdc,
                "BracketRight" => 0xdd,
                "Quote" => 0xde,
                "IntlBackslash" => 0xe2,
                _ => return None,
            }
        };
        let extended = matches!(
            code,
            "NumpadEnter"
                | "NumpadDivide"
                | "ArrowLeft"
                | "ArrowUp"
                | "ArrowRight"
                | "ArrowDown"
                | "Insert"
                | "Delete"
                | "Home"
                | "End"
                | "PageUp"
                | "PageDown"
                | "ControlRight"
                | "AltRight"
        );
        Some((key, extended))
    }
}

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
