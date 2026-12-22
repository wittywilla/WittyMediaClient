//! The boxes a code is typed into, and the pad that fills them for a remote that has no keyboard. What is pasted or typed
//! is read for the letters and digits a code can have, in order, and the rest (spaces, dashes) is let go.

/// How many characters a code that is typed on the device has.
pub const LENGTH: usize = 10;

/// The keys of the pad, in the order they are drawn: the server's codes leave out I, O, 0 and 1, which look alike.
pub const KEYS: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pad {
    typed: String,
}

impl Pad {
    /// Types a letter or digit. `false` when no code has it, or the boxes are full.
    pub fn push(&mut self, typed: char) -> bool {
        let typed = typed.to_ascii_uppercase();
        if !KEYS.contains(typed) || self.full() {
            return false;
        }
        self.typed.push(typed);
        true
    }

    /// Reads a code from what was typed or pasted. Returns how many were taken.
    pub fn paste(&mut self, text: &str) -> usize {
        text.chars().filter(|char| self.push(*char)).count()
    }

    pub fn erase(&mut self) {
        self.typed.pop();
    }

    pub fn clear(&mut self) {
        self.typed.clear();
    }

    /// Every box is filled: the code is ready to send.
    pub fn full(&self) -> bool {
        self.typed.len() >= LENGTH
    }

    pub fn text(&self) -> &str {
        &self.typed
    }

    /// One entry for each box: what is in it, or nothing.
    pub fn boxes(&self) -> Vec<Option<char>> {
        let mut chars = self.typed.chars();
        (0..LENGTH).map(|_| chars.next()).collect()
    }

    /// What a screen reader says of the boxes: what is in them, one at a time, and how many are filled.
    pub fn spoken(&self) -> String {
        if self.typed.is_empty() {
            return format!("empty, {LENGTH} letters and digits to type");
        }
        let said: Vec<String> = self.typed.chars().map(String::from).collect();
        format!("{}, {} of {LENGTH}", said.join(" "), self.typed.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_a_code_can_have_goes_in_and_only_as_much_as_there_are_boxes() {
        let mut pad = Pad::default();
        assert!(!pad.push('0') && !pad.push('i') && !pad.push(' '));
        assert_eq!(pad.paste("k7mp2-qrs4tz"), 10);
        assert!(pad.full());
        assert_eq!(pad.text(), "K7MP2QRS4T");
        assert!(!pad.push('9'));
        pad.erase();
        assert!(!pad.full());
        assert_eq!(pad.boxes()[8..], [Some('4'), None]);
        pad.clear();
        assert_eq!(pad.boxes(), [None; LENGTH]);
    }

    #[test]
    fn a_screen_reader_hears_the_characters_one_at_a_time() {
        let mut pad = Pad::default();
        assert_eq!(pad.spoken(), "empty, 10 letters and digits to type");
        pad.paste("k47");
        assert_eq!(pad.spoken(), "K 4 7, 3 of 10");
    }
}
