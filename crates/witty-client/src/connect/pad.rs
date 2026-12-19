//! The boxes a code is typed into, and the number pad that fills them for a remote that has no keyboard. Digits only:
//! what is pasted or typed is read for its digits, in order, and the rest (spaces, dashes, letters) is let go.

/// How many digits a code that is typed on the device has.
pub const DIGITS: usize = 6;

/// The keys of the number pad, in the order they are drawn: three to a row, and the last row's middle is the 0.
pub const KEYS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pad {
    digits: String,
}

impl Pad {
    /// Types a digit. `false` when it isn't one, or the boxes are full.
    pub fn push(&mut self, digit: char) -> bool {
        if !digit.is_ascii_digit() || self.full() {
            return false;
        }
        self.digits.push(digit);
        true
    }

    /// Reads digits from what was typed or pasted. Returns how many were taken.
    pub fn paste(&mut self, text: &str) -> usize {
        text.chars().filter(|char| self.push(*char)).count()
    }

    pub fn erase(&mut self) {
        self.digits.pop();
    }

    pub fn clear(&mut self) {
        self.digits.clear();
    }

    /// Every box has its digit: the code is ready to send.
    pub fn full(&self) -> bool {
        self.digits.len() >= DIGITS
    }

    pub fn text(&self) -> &str {
        &self.digits
    }

    /// One entry for each box: the digit in it, or nothing.
    pub fn boxes(&self) -> Vec<Option<char>> {
        let mut chars = self.digits.chars();
        (0..DIGITS).map(|_| chars.next()).collect()
    }

    /// What a screen reader says of the boxes: how many are filled, and the digits one at a time.
    pub fn spoken(&self) -> String {
        if self.digits.is_empty() {
            return format!("empty, {DIGITS} digits to type");
        }
        let said: Vec<String> = self.digits.chars().map(String::from).collect();
        format!("{}, {} of {DIGITS}", said.join(" "), self.digits.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_digits_go_in_and_only_as_many_as_there_are_boxes() {
        let mut pad = Pad::default();
        assert!(!pad.push('a') && !pad.push(' '));
        assert_eq!(pad.paste("12 34-56 78"), 6);
        assert!(pad.full());
        assert_eq!(pad.text(), "123456");
        assert!(!pad.push('9'));
        pad.erase();
        assert!(!pad.full());
        assert_eq!(pad.boxes(), [Some('1'), Some('2'), Some('3'), Some('4'), Some('5'), None]);
        pad.clear();
        assert_eq!(pad.boxes(), [None; 6]);
    }

    #[test]
    fn a_screen_reader_hears_the_digits_one_at_a_time() {
        let mut pad = Pad::default();
        assert_eq!(pad.spoken(), "empty, 6 digits to type");
        pad.paste("407");
        assert_eq!(pad.spoken(), "4 0 7, 3 of 6");
    }
}
