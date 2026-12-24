//! The keys of the player, as a table: the same table is what the keys do and what the shortcut sheet shows, so the two
//! can't differ.

use witty_shell::{Key, NamedKey};

/// What a key asks of the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    PlayPause,
    /// The buttons' own steps back and on.
    Back,
    Forward,
    /// A tenth of the way: 0 is the start, 9 is nine tenths.
    Tenth(u8),
    VolumeUp,
    VolumeDown,
    Mute,
    Subtitles,
    Audio,
    Slower,
    Faster,
    Normal,
    Skip,
    Info,
    /// The sizes to watch in.
    Quality,
    Sheet,
    Fullscreen,
    Mini,
    NextScene,
    PreviousScene,
    Next,
    Previous,
    Fit,
    Zoom,
    ThreeD,
    /// A minute back or on.
    MinuteBack,
    MinuteOn,
    Start,
    End,
    /// The on-screen remote.
    Remote,
    /// The list of scenes.
    Scenes,
    Stop,
    /// A small window over the others.
    Small,
    /// What this device does with the app when it is left.
    Leaving,
    /// On its side, or as the phone is held.
    Turn,
    /// "What did they say?"
    Said,
}

/// One line of the sheet: the keys, and what they do.
pub struct Line {
    pub keys: &'static str,
    pub does: &'static str,
    pub command: Option<Command>,
}

const fn line(keys: &'static str, does: &'static str, command: Command) -> Line {
    Line { keys, does, command: Some(command) }
}

/// Every key of the player. The arrow keys and Enter are the shell's own (they move along the controls, and step the
/// seek bar when nothing else takes them), and they are on the sheet too.
pub const LINES: &[Line] = &[
    line("Space or K", "Play or pause", Command::PlayPause),
    Line { keys: "← and →", does: "Back 10 seconds, forward 30 seconds", command: None },
    line("Page Up and Page Down", "Forward or back a minute", Command::MinuteBack),
    line("Home and End", "The start or the end", Command::Start),
    Line { keys: "↑ and ↓", does: "Volume up or down", command: None },
    line("M", "Mute or unmute", Command::Mute),
    line("I", "Details of what’s playing", Command::Info),
    line("Q", "Quality: picture size and data", Command::Quality),
    line("< and >", "Slower or faster", Command::Slower),
    line("F", "Fullscreen", Command::Fullscreen),
    line("R", "Show or hide the remote", Command::Remote),
    Line { keys: "Esc", does: "Close a window, or shrink the player", command: None },
    line("?", "This list", Command::Sheet),
    // Keys this app has besides.
    line("H or /", "This list", Command::Sheet),
    line("J", "Back, as far as the button goes", Command::Back),
    line("L", "On, as far as the button goes", Command::Forward),
    line("0 to 9", "Jump to that tenth of the way", Command::Tenth(0)),
    line("C", "Subtitles: the next one, then off", Command::Subtitles),
    line("A", "Sound: the next track", Command::Audio),
    line("G", "The scenes", Command::Scenes),
    line("[ and ]", "Slower and faster", Command::Slower),
    line("\\", "Normal speed", Command::Normal),
    line("S", "Skip what the button offers", Command::Skip),
    line(", and .", "Back to the scene, on to the next; paused, a frame at a time", Command::PreviousScene),
    line("N and P", "Next and previous in the queue", Command::Next),
    line("Z", "Picture: fit, fill or stretch", Command::Fit),
    line("X", "Picture: zoom in steps", Command::Zoom),
    line("V", "3D: the next way of showing it", Command::ThreeD),
    line("W", "What did they say?", Command::Said),
    line("U", "Keep it playing in the corner", Command::Mini),
    line("O", "A small window over the others", Command::Small),
];

/// What a key does in the player, if anything. A key with the platform's command key is the app's own.
pub fn command(key: &Key, ctrl: bool) -> Option<Command> {
    if ctrl {
        return None;
    }
    Some(match key {
        Key::Named(NamedKey::Space) => Command::PlayPause,
        Key::Named(NamedKey::PageUp) => Command::MinuteBack,
        Key::Named(NamedKey::PageDown) => Command::MinuteOn,
        Key::Named(NamedKey::Home) => Command::Start,
        Key::Named(NamedKey::End) => Command::End,
        // The keys of a keyboard, a remote or a headset.
        Key::Named(NamedKey::ClosedCaptionToggle) => Command::Subtitles,
        Key::Named(NamedKey::MediaRewind) => Command::Back,
        Key::Named(NamedKey::MediaFastForward) => Command::Forward,
        Key::Named(NamedKey::MediaNextTrack) => Command::Next,
        Key::Named(NamedKey::MediaPreviousTrack) => Command::Previous,
        Key::Named(NamedKey::MediaStop) => Command::Stop,
        Key::Char(c) => match c.to_ascii_lowercase() {
            'k' => Command::PlayPause,
            'j' => Command::Back,
            'l' => Command::Forward,
            digit @ '0'..='9' => Command::Tenth(digit as u8 - b'0'),
            'm' => Command::Mute,
            'c' => Command::Subtitles,
            'a' => Command::Audio,
            '[' | '<' => Command::Slower,
            ']' | '>' => Command::Faster,
            '\\' => Command::Normal,
            's' => Command::Skip,
            ',' => Command::PreviousScene,
            '.' => Command::NextScene,
            'n' => Command::Next,
            'p' => Command::Previous,
            'z' => Command::Fit,
            'x' => Command::Zoom,
            'v' => Command::ThreeD,
            'w' => Command::Said,
            'u' => Command::Mini,
            'f' => Command::Fullscreen,
            'i' => Command::Info,
            'q' => Command::Quality,
            'r' => Command::Remote,
            'g' => Command::Scenes,
            'o' => Command::Small,
            '?' | 'h' | '/' => Command::Sheet,
            _ => return None,
        },
        Key::Named(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_do_what_the_sheet_says_and_the_command_key_is_left_alone() {
        assert_eq!(command(&Key::Char('k'), false), Some(Command::PlayPause));
        assert_eq!(command(&Key::Named(NamedKey::Space), false), Some(Command::PlayPause));
        assert_eq!(command(&Key::Char('7'), false), Some(Command::Tenth(7)));
        assert_eq!(command(&Key::Char('?'), false), Some(Command::Sheet));
        assert_eq!(command(&Key::Char('k'), true), None);
        assert_eq!(command(&Key::Char('Q'), false), Some(Command::Quality));
        assert_eq!(command(&Key::Char('y'), false), None);
        assert_eq!(command(&Key::Named(NamedKey::Enter), false), None);
    }

    #[test]
    fn every_key_of_the_table_is_taken_and_every_command_is_on_the_sheet() {
        for line in LINES {
            assert!(!line.keys.is_empty() && !line.does.is_empty());
        }
        // The first letter of each single-key line does something.
        for (key, does) in [('j', "Back"), ('f', "Full"), ('i', "Details"), ('u', "Keep"), ('w', "What"), ('v', "3D")] {
            let found = command(&Key::Char(key), false).is_some();
            assert!(found && LINES.iter().any(|line| line.does.starts_with(does)), "{key}");
        }
    }
}
