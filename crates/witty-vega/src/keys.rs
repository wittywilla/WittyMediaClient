//! The remote, keyboards and controllers, from the names the system has for their keys.

use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{Key, KeyCode, KeyLocation, ModifiersState, NamedKey, NativeKeyCode, PhysicalKey};
use witty_shell::Held;

/// What a key does, by its name. `None` for the keys the system keeps to itself, and those the app has no use for.
fn named(name: &str) -> Option<NamedKey> {
    Some(match name {
        "UP" => NamedKey::ArrowUp,
        "DOWN" => NamedKey::ArrowDown,
        "LEFT" => NamedKey::ArrowLeft,
        "RIGHT" => NamedKey::ArrowRight,
        "OK" | "SELECT" | "ENTER" | "KPENTER" => NamedKey::Enter,
        "BACK" | "EXIT" | "CANCEL" => NamedKey::GoBack,
        "ESC" => NamedKey::Escape,
        "MENU" | "CONTEXT_MENU" | "OPTION" | "COMPOSE" => NamedKey::ContextMenu,
        "PLAYPAUSE" | "PLAY" | "PLAYCD" | "PAUSE" | "PAUSECD" => NamedKey::MediaPlayPause,
        "STOP" | "STOPCD" => NamedKey::MediaStop,
        "NEXT" | "NEXTSONG" => NamedKey::MediaNextTrack,
        "PREVIOUS" | "PREVIOUSSONG" => NamedKey::MediaPreviousTrack,
        "FASTFORWARD" => NamedKey::MediaFastForward,
        "REWIND" => NamedKey::MediaRewind,
        "RECORD" => NamedKey::MediaRecord,
        "SUBTITLE" => NamedKey::ClosedCaptionToggle,
        "CHANNELUP" => NamedKey::ChannelUp,
        "CHANNELDOWN" => NamedKey::ChannelDown,
        "LAST" => NamedKey::LastChannel,
        "EPG" | "PROGRAM" | "APP_LIVETV" => NamedKey::Guide,
        "INFO" => NamedKey::Info,
        "RED" => NamedKey::ColorF0Red,
        "GREEN" => NamedKey::ColorF1Green,
        "YELLOW" => NamedKey::ColorF2Yellow,
        "BLUE" => NamedKey::ColorF3Blue,
        "TAB" => NamedKey::Tab,
        "BACKSPACE" => NamedKey::Backspace,
        "DELETE" => NamedKey::Delete,
        "INSERT" => NamedKey::Insert,
        "HOME" => NamedKey::Home,
        "END" => NamedKey::End,
        "PAGEUP" => NamedKey::PageUp,
        "PAGEDOWN" => NamedKey::PageDown,
        "LEFTSHIFT" | "RIGHTSHIFT" => NamedKey::Shift,
        "LEFTCTRL" | "RIGHTCTRL" => NamedKey::Control,
        "LEFTALT" | "RIGHTALT" => NamedKey::Alt,
        "F1" => NamedKey::F1,
        "F2" => NamedKey::F2,
        "F3" => NamedKey::F3,
        "F4" => NamedKey::F4,
        "F5" => NamedKey::F5,
        "F6" => NamedKey::F6,
        "F7" => NamedKey::F7,
        "F8" => NamedKey::F8,
        "F9" => NamedKey::F9,
        "F10" => NamedKey::F10,
        "F11" => NamedKey::F11,
        "F12" => NamedKey::F12,
        _ => return None,
    })
}

/// What a key of a keyboard writes, alone and with Shift. The system says nothing of layouts, so it is the American one.
fn written(name: &str) -> Option<(char, char)> {
    if let Some(digit) = name.strip_prefix("NUMERIC_").or_else(|| name.strip_prefix("KP")) {
        return match digit {
            "STAR" | "ASTERISK" => Some(('*', '*')),
            "POUND" => Some(('#', '#')),
            "PLUS" => Some(('+', '+')),
            "MINUS" => Some(('-', '-')),
            "DOT" => Some(('.', '.')),
            "SLASH" => Some(('/', '/')),
            digit if digit.len() == 1 => digit.chars().next().filter(char::is_ascii_digit).map(|digit| (digit, digit)),
            _ => None,
        };
    }
    let mut letters = name.chars();
    if let (Some(one), None) = (letters.next(), letters.next()) {
        const OVER: [char; 10] = [')', '!', '@', '#', '$', '%', '^', '&', '*', '('];
        return match one {
            'A'..='Z' => Some((one.to_ascii_lowercase(), one)),
            '0'..='9' => Some((one, OVER[one as usize - '0' as usize])),
            _ => None,
        };
    }
    Some(match name {
        "SPACE" => (' ', ' '),
        "MINUS" => ('-', '_'),
        "EQUAL" => ('=', '+'),
        "LEFTBRACE" => ('[', '{'),
        "RIGHTBRACE" => (']', '}'),
        "SEMICOLON" => (';', ':'),
        "APOSTROPHE" => ('\'', '"'),
        "GRAVE" => ('`', '~'),
        "BACKSLASH" => ('\\', '|'),
        "COMMA" => (',', '<'),
        "DOT" => ('.', '>'),
        "SLASH" => ('/', '?'),
        _ => return None,
    })
}

/// Which key it is on a keyboard, for games.
fn place(name: &str) -> PhysicalKey {
    const LETTERS: [KeyCode; 26] = [
        KeyCode::KeyA,
        KeyCode::KeyB,
        KeyCode::KeyC,
        KeyCode::KeyD,
        KeyCode::KeyE,
        KeyCode::KeyF,
        KeyCode::KeyG,
        KeyCode::KeyH,
        KeyCode::KeyI,
        KeyCode::KeyJ,
        KeyCode::KeyK,
        KeyCode::KeyL,
        KeyCode::KeyM,
        KeyCode::KeyN,
        KeyCode::KeyO,
        KeyCode::KeyP,
        KeyCode::KeyQ,
        KeyCode::KeyR,
        KeyCode::KeyS,
        KeyCode::KeyT,
        KeyCode::KeyU,
        KeyCode::KeyV,
        KeyCode::KeyW,
        KeyCode::KeyX,
        KeyCode::KeyY,
        KeyCode::KeyZ,
    ];
    const DIGITS: [KeyCode; 10] = [
        KeyCode::Digit0,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    if let [one] = name.as_bytes() {
        match one {
            b'A'..=b'Z' => return PhysicalKey::Code(LETTERS[usize::from(one - b'A')]),
            b'0'..=b'9' => return PhysicalKey::Code(DIGITS[usize::from(one - b'0')]),
            _ => {}
        }
    }
    PhysicalKey::Code(match name {
        "UP" => KeyCode::ArrowUp,
        "DOWN" => KeyCode::ArrowDown,
        "LEFT" => KeyCode::ArrowLeft,
        "RIGHT" => KeyCode::ArrowRight,
        "ENTER" | "OK" | "SELECT" => KeyCode::Enter,
        "SPACE" => KeyCode::Space,
        "ESC" => KeyCode::Escape,
        "TAB" => KeyCode::Tab,
        "BACKSPACE" => KeyCode::Backspace,
        "LEFTSHIFT" => KeyCode::ShiftLeft,
        "RIGHTSHIFT" => KeyCode::ShiftRight,
        "LEFTCTRL" => KeyCode::ControlLeft,
        "RIGHTCTRL" => KeyCode::ControlRight,
        "LEFTALT" => KeyCode::AltLeft,
        "RIGHTALT" => KeyCode::AltRight,
        _ => return PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
    })
}

/// The keyboard's keys that change the others.
#[derive(Default)]
pub struct Keyboard {
    held: ModifiersState,
}

impl Keyboard {
    /// What is held now, when this key changed it.
    pub fn changes(&mut self, name: &str, down: bool) -> Option<ModifiersState> {
        let which = match name {
            "LEFTSHIFT" | "RIGHTSHIFT" => ModifiersState::SHIFT,
            "LEFTCTRL" | "RIGHTCTRL" => ModifiersState::CONTROL,
            "LEFTALT" | "RIGHTALT" => ModifiersState::ALT,
            _ => return None,
        };
        self.held.set(which, down);
        Some(self.held)
    }

    /// Nothing is held any more.
    pub fn let_go(&mut self) {
        self.held = ModifiersState::empty();
    }

    pub fn event(&self, name: &str, down: bool, repeat: bool) -> Option<KeyEvent> {
        let (key, text) = match named(name) {
            Some(named) => (Key::Named(named), None),
            None => {
                let (alone, over) = written(name)?;
                let letter = if self.held.contains(ModifiersState::SHIFT) { over } else { alone };
                let text = letter.to_string();
                let writes = !self.held.intersects(ModifiersState::CONTROL | ModifiersState::ALT);
                (Key::Character(text.as_str().into()), writes.then_some(text))
            }
        };
        let text = text.filter(|_| down).map(|text| text.as_str().into());
        Some(KeyEvent {
            physical_key: place(name),
            logical_key: key.clone(),
            text: text.clone(),
            location: KeyLocation::Standard,
            state: if down { ElementState::Pressed } else { ElementState::Released },
            repeat,
            text_with_all_modifiers: text,
            key_without_modifiers: key,
        })
    }
}

/// The controller. The system says what one did, not which of several, so all are one.
#[derive(Default)]
pub struct Pad {
    held: Option<Held>,
}

impl Pad {
    fn held(&mut self) -> &mut Held {
        self.held.get_or_insert_with(|| Held { name: "Controller".into(), ..Held::default() })
    }

    pub fn added(&mut self, vendor: i32, product: i32) {
        let model = u16::try_from(vendor).ok().zip(u16::try_from(product).ok()).filter(|(maker, _)| *maker != 0);
        self.held().model = model;
        self.tell();
    }

    /// `false` for a button the app has no place for.
    pub fn button(&mut self, name: &str, down: bool) {
        let place = match name {
            "BTN_A" => 0,
            "BTN_B" => 1,
            "BTN_X" => 2,
            "BTN_Y" => 3,
            "BTN_TL" => 4,
            "BTN_TR" => 5,
            "BTN_TL2" => 6,
            "BTN_TR2" => 7,
            "BTN_SELECT" => 8,
            "BTN_START" => 9,
            "BTN_THUMBL" => 10,
            "BTN_THUMBR" => 11,
            "BTN_DPAD_UP" => 12,
            "BTN_DPAD_DOWN" => 13,
            "BTN_DPAD_LEFT" => 14,
            "BTN_DPAD_RIGHT" => 15,
            _ => return,
        };
        self.held().buttons[place] = f32::from(u8::from(down));
        self.tell();
    }

    pub fn axis(&mut self, name: &str, value: f32) {
        let held = self.held();
        match name {
            "ABS_X" => held.axes[0] = value,
            "ABS_Y" => held.axes[1] = value,
            "ABS_RX" => held.axes[2] = value,
            "ABS_RY" => held.axes[3] = value,
            // A D-pad that comes as an axis: each half is a button.
            "ABS_HAT0X" => (held.buttons[14], held.buttons[15]) = ((-value).max(0.0).round(), value.max(0.0).round()),
            "ABS_HAT0Y" => (held.buttons[12], held.buttons[13]) = ((-value).max(0.0).round(), value.max(0.0).round()),
            "ABS_HAT2X" => held.buttons[7] = value,
            "ABS_HAT2Y" => held.buttons[6] = value,
            _ => return,
        }
        self.tell();
    }

    /// Nobody says what is let go while the app is out of sight.
    pub fn let_go(&mut self) {
        if let Some(held) = &mut self.held {
            (held.buttons, held.axes) = Default::default();
            self.tell();
        }
    }

    fn tell(&self) {
        witty_shell::host::hold(self.held.iter().cloned().collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_and_a_keyboard_say_what_they_do() {
        let mut keyboard = Keyboard::default();
        let back = keyboard.event("BACK", true, false).unwrap();
        assert_eq!((back.logical_key, back.text), (Key::Named(NamedKey::GoBack), None));
        assert_eq!(keyboard.event("A", true, false).unwrap().text.as_deref(), Some("a"));
        assert_eq!(keyboard.changes("LEFTSHIFT", true), Some(ModifiersState::SHIFT));
        assert_eq!(keyboard.event("2", true, false).unwrap().text.as_deref(), Some("@"));
        assert_eq!(keyboard.event("NUMERIC_7", true, false).unwrap().text.as_deref(), Some("7"));
        // The names the players and live television listen for.
        for (name, key) in [("LAST", NamedKey::LastChannel), ("NEXT", NamedKey::MediaNextTrack)] {
            assert_eq!(keyboard.event(name, true, false).unwrap().logical_key, Key::Named(key));
        }
        assert!(keyboard.event("VOLUMEUP", true, false).is_none(), "the system does the volume");
        assert!(keyboard.event("HOMEPAGE", true, false).is_none());
    }
}
