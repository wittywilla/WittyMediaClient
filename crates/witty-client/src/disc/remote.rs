//! The keys of a disc player's remote: which there are, which of them work now, and which key of a keyboard or a
//! television's remote is which. The remote on the screen and the keys both end up here.

use witty_shell::{Key as Pressed, NamedKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Eject,
    TopMenu,
    Menu,
    Return,
    Up,
    Down,
    Left,
    Right,
    Enter,
    Audio,
    Subtitle,
    Angle,
    Previous,
    Next,
    Rewind,
    Forward,
    Play,
    Pause,
    Stop,
    Red,
    Green,
    Yellow,
    Blue,
    Digit(u8),
}

/// The remote, in the order its keys are reached. The first page is what most discs need; the numbers and the colours
/// are on the second.
pub const FIRST: [Key; 19] = [
    Key::Eject,
    Key::TopMenu,
    Key::Menu,
    Key::Return,
    Key::Up,
    Key::Left,
    Key::Enter,
    Key::Right,
    Key::Down,
    Key::Audio,
    Key::Subtitle,
    Key::Angle,
    Key::Previous,
    Key::Rewind,
    Key::Play,
    Key::Pause,
    Key::Stop,
    Key::Forward,
    Key::Next,
];
pub const SECOND: [Key; 14] = [
    Key::Digit(1),
    Key::Digit(2),
    Key::Digit(3),
    Key::Digit(4),
    Key::Digit(5),
    Key::Digit(6),
    Key::Digit(7),
    Key::Digit(8),
    Key::Digit(9),
    Key::Digit(0),
    Key::Red,
    Key::Green,
    Key::Yellow,
    Key::Blue,
];

const DIGITS: [&str; 10] =
    ["digit0", "digit1", "digit2", "digit3", "digit4", "digit5", "digit6", "digit7", "digit8", "digit9"];
const NUMBERS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

impl Key {
    /// What is on the key, and what a screen reader calls it.
    pub const fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Eject => ("Eject", "Eject: stop the disc"),
            Self::TopMenu => ("Top menu", "Top menu"),
            Self::Menu => ("Menu", "Menu"),
            Self::Return => ("Return", "Return"),
            Self::Up => ("↑", "Up"),
            Self::Down => ("↓", "Down"),
            Self::Left => ("←", "Left"),
            Self::Right => ("→", "Right"),
            Self::Enter => ("OK", "OK"),
            Self::Audio => ("Audio", "Audio and language"),
            Self::Subtitle => ("Subtitle", "Subtitles"),
            Self::Angle => ("Angle", "Camera angle"),
            Self::Previous => ("Prev", "Previous chapter"),
            Self::Next => ("Next", "Next chapter"),
            Self::Rewind => ("−10 s", "Back 10 seconds"),
            Self::Forward => ("+30 s", "Forward 30 seconds"),
            Self::Play => ("Play", "Play"),
            Self::Pause => ("Pause", "Pause"),
            Self::Stop => ("Stop", "Stop"),
            Self::Red => ("Red", "Red"),
            Self::Green => ("Green", "Green"),
            Self::Yellow => ("Yellow", "Yellow"),
            Self::Blue => ("Blue", "Blue"),
            Self::Digit(digit) => (NUMBERS[digit as usize % 10], NUMBERS[digit as usize % 10]),
        }
    }

    /// The name a disc's own programs know the key by. `None` for one that is the player's.
    pub const fn java(self) -> Option<&'static str> {
        Some(match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
            Self::Enter => "enter",
            Self::Menu => "menu",
            Self::Red => "red",
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Blue => "blue",
            Self::Digit(digit) => DIGITS[digit as usize % 10],
            _ => return None,
        })
    }
}

/// What a key of the keyboard, or of a television's remote, asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Key(Key),
    /// Play, or pause.
    Toggle,
    /// The remote on the screen, or away with it.
    Remote,
    Fullscreen,
}

/// The arrows, Enter and Back aren't here: the window moves focus with them, and what it doesn't use comes to the player
/// as events of their own.
pub fn command(key: &Pressed) -> Option<Command> {
    let key = match key {
        Pressed::Char(char) => match char {
            'k' => return Some(Command::Toggle),
            'r' => return Some(Command::Remote),
            'f' => return Some(Command::Fullscreen),
            'm' => Key::Menu,
            't' => Key::TopMenu,
            'a' => Key::Audio,
            's' => Key::Subtitle,
            'n' => Key::Next,
            'p' => Key::Previous,
            digit => Key::Digit(digit.to_digit(10)? as u8),
        },
        Pressed::Named(named) => match named {
            NamedKey::Space | NamedKey::MediaPlayPause => return Some(Command::Toggle),
            NamedKey::ContextMenu => Key::Menu,
            // A television's remote has a key for it, and none for the player's own remote on the screen.
            NamedKey::Info => return Some(Command::Remote),
            NamedKey::ClosedCaptionToggle => Key::Subtitle,
            NamedKey::PageDown | NamedKey::MediaNextTrack => Key::Next,
            NamedKey::PageUp | NamedKey::MediaPreviousTrack => Key::Previous,
            NamedKey::MediaStop => Key::Stop,
            NamedKey::MediaRewind => Key::Rewind,
            NamedKey::MediaFastForward => Key::Forward,
            NamedKey::Red | NamedKey::F1 => Key::Red,
            NamedKey::Green | NamedKey::F2 => Key::Green,
            NamedKey::Yellow | NamedKey::F3 => Key::Yellow,
            NamedKey::Blue | NamedKey::F4 => Key::Blue,
            _ => return None,
        },
    };
    Some(Command::Key(key))
}

/// What is on the screen, for the keys that depend on it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Now {
    pub bluray: bool,
    /// A menu's buttons are there to choose from, or a pop-up menu is open.
    pub in_menu: bool,
    pub bdj: bool,
    /// The film carries a pop-up menu.
    pub popup: bool,
    pub has_menus: bool,
    /// A clip or music, not a still picture.
    pub playing: bool,
    pub audio: usize,
    pub subtitles: usize,
    pub angles: i64,
}

/// Whether a key does anything now. One that doesn't stays on the remote, dimmed.
pub fn works(key: Key, now: &Now) -> bool {
    match key {
        Key::Up | Key::Down | Key::Left | Key::Right | Key::Enter => now.in_menu || now.bdj,
        Key::Red | Key::Green | Key::Yellow | Key::Blue => now.bluray && now.bdj,
        Key::Audio => now.audio > 1,
        Key::Subtitle => now.subtitles > 0,
        Key::Angle => now.angles > 1,
        Key::Rewind | Key::Forward | Key::Play | Key::Pause | Key::Stop => now.playing,
        Key::TopMenu => now.has_menus || now.bdj,
        Key::Menu => now.has_menus || now.popup || now.bdj,
        Key::Eject | Key::Return | Key::Previous | Key::Next | Key::Digit(_) => true,
    }
}

/// The line on a remote whose menu keys can't work.
pub fn note(now: &Now) -> Option<&'static str> {
    (!now.has_menus && !now.popup && !now.bdj).then_some("This disc has no menus")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(key: NamedKey) -> Option<Command> {
        command(&Pressed::Named(key))
    }

    fn typed(key: char) -> Option<Command> {
        command(&Pressed::Char(key))
    }

    #[test]
    fn keys_play_open_menus_step_scenes_change_tracks_and_work_from_media_remotes() {
        for key in [typed('k'), named(NamedKey::Space), named(NamedKey::MediaPlayPause)] {
            assert_eq!(key, Some(Command::Toggle));
        }
        for (keys, does) in [
            (vec![typed('m'), named(NamedKey::ContextMenu)], Key::Menu),
            (vec![typed('t')], Key::TopMenu),
            (vec![typed('a')], Key::Audio),
            (vec![typed('s')], Key::Subtitle),
            (vec![typed('n'), named(NamedKey::PageDown), named(NamedKey::MediaNextTrack)], Key::Next),
            (vec![typed('p'), named(NamedKey::PageUp), named(NamedKey::MediaPreviousTrack)], Key::Previous),
            (vec![named(NamedKey::MediaStop)], Key::Stop),
            (vec![named(NamedKey::MediaRewind)], Key::Rewind),
            (vec![named(NamedKey::MediaFastForward)], Key::Forward),
            (vec![typed('7')], Key::Digit(7)),
        ] {
            assert!(keys.iter().all(|key| *key == Some(Command::Key(does))), "{does:?}: {keys:?}");
        }
        assert_eq!((typed('r'), typed('f')), (Some(Command::Remote), Some(Command::Fullscreen)));
        assert_eq!((typed('q'), named(NamedKey::Home)), (None, None));
    }

    #[test]
    fn a_java_program_gets_the_arrows_enter_menu_the_numbers_and_f1_to_f4_as_colours() {
        let java = |key: Option<Command>| match key {
            Some(Command::Key(key)) => key.java(),
            _ => None,
        };
        assert_eq!([Key::Left.java(), Key::Enter.java()], [Some("left"), Some("enter")]);
        assert_eq!([java(typed('m')), java(typed('3')), java(typed('k'))], [Some("menu"), Some("digit3"), None]);
        assert_eq!([java(named(NamedKey::F1)), java(named(NamedKey::F4))], [Some("red"), Some("blue")]);
        let colours = [NamedKey::Red, NamedKey::Green, NamedKey::Yellow, NamedKey::Blue].map(|key| java(named(key)));
        assert_eq!(colours, [Some("red"), Some("green"), Some("yellow"), Some("blue")], "a television's remote");
        assert_eq!(Key::Audio.java(), None, "the player's own");
    }

    #[test]
    fn the_remote_has_every_key_once() {
        let all: Vec<Key> = FIRST.into_iter().chain(SECOND).collect();
        for (at, key) in all.iter().enumerate() {
            assert!(!all[..at].contains(key), "{key:?} is there twice");
        }
        assert_eq!(all.len(), 23 + 10);
    }

    #[test]
    fn a_key_with_nothing_to_do_is_dimmed_and_the_rest_work() {
        let film = Now { has_menus: true, playing: true, audio: 2, subtitles: 1, angles: 1, ..Now::default() };
        for key in [Key::Audio, Key::Subtitle, Key::Play, Key::Stop, Key::TopMenu, Key::Menu, Key::Eject, Key::Digit(3)]
        {
            assert!(works(key, &film), "{key:?}");
        }
        for key in [Key::Angle, Key::Up, Key::Enter, Key::Red] {
            assert!(!works(key, &film), "{key:?}");
        }
        assert!(!works(Key::Audio, &Now { audio: 1, ..film }) && works(Key::Angle, &Now { angles: 2, ..film }));
        assert!(works(Key::Enter, &Now { in_menu: true, ..film }));
        let java = Now { bdj: true, bluray: true, ..Now::default() };
        assert!(works(Key::Up, &java) && works(Key::Blue, &java) && works(Key::Menu, &java));
        assert!(!works(Key::Play, &java), "a still picture has nothing to play");
    }

    #[test]
    fn a_disc_with_no_menus_says_so_on_its_remote() {
        let bare = Now { playing: true, ..Now::default() };
        assert_eq!(note(&bare), Some("This disc has no menus"));
        assert!(!works(Key::TopMenu, &bare) && !works(Key::Menu, &bare));
        assert_eq!(note(&Now { popup: true, ..bare }), None);
        assert!(works(Key::Menu, &Now { popup: true, ..bare }));
    }
}
