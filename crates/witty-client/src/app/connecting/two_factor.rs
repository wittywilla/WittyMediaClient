//! The six digits of an authenticator app, or a recovery code instead: what is typed or pressed, how often it was wrong,
//! and the shake of the boxes that says so.

use super::*;
use crate::screens::codes::{self, DIGITS, TwoFactor};

/// How long the boxes shake, and how often in that time they are drawn.
const SHAKE: Duration = Duration::from_millis(420);
const FRAME: Duration = Duration::from_millis(16);

impl State {
    /// A code was asked for: again, when the last one was wrong. What is said of that, with how many were.
    pub(in crate::app) fn tried(&mut self, wrong: bool) -> Option<String> {
        if !wrong {
            (self.tries, self.recovery) = (0, false);
            return None;
        }
        self.tries += 1;
        self.shook = Some(Instant::now());
        Some(match self.tries {
            1 => "That code was wrong, or it had already been used. Try again.".to_owned(),
            tries => format!(
                "That code was wrong, or it had already been used. That was {tries} wrong tries. Check that the time on the device with the authenticator app is right."
            ),
        })
    }

    /// How far to the side the boxes are now. They stand still for whoever asked for less motion.
    pub(super) fn aside(&mut self, still: bool) -> f32 {
        let Some(since) = self.shook else { return 0.0 };
        let done = since.elapsed().as_secs_f32() / SHAKE.as_secs_f32();
        if still || done >= 1.0 {
            self.shook = None;
            return 0.0;
        }
        (done * std::f32::consts::TAU * 3.0).sin() * (1.0 - done) * 0.35
    }

    /// When the boxes are to be drawn again.
    pub(super) fn shakes(&self) -> Option<Instant> {
        self.shook.map(|_| Instant::now() + FRAME)
    }
}

impl Client {
    pub(super) fn shaking(&mut self, ask: &mut Ask) {
        if self.connect.shook.is_some() {
            if !matches!(self.screen, Screen::Enter(_) | Screen::Code { .. }) {
                self.connect.shook = None;
            }
            ask.refresh();
        }
    }

    pub(in crate::app) fn code_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let aside = self.connect.aside(viewport.comfort.reduce_motion);
        let Screen::Code { problem, busy, .. } = &self.screen else {
            unreachable!("only the page of a code comes here")
        };
        let view = TwoFactor { value: &self.code, problem: problem.as_deref(), busy: *busy, aside };
        let recovery = self.connect.recovery;
        let scene = screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            if recovery {
                codes::recovery(viewport, theme, text, &view)
            } else {
                codes::two_factor(viewport, theme, text, &view)
            }
        });
        reaching::fits(viewport, before, scene)
    }

    /// Something was typed in the boxes. `None` when it isn't for them.
    pub(super) fn code_typing(&mut self, field: NodeId, words: Option<&str>) -> Option<bool> {
        let Screen::Code { busy, problem, .. } = &mut self.screen else { return None };
        if field != NodeId::of(CODE) || self.connect.recovery {
            return None;
        }
        if *busy {
            return Some(true);
        }
        *problem = None;
        match words {
            Some(words) => {
                let room = DIGITS.saturating_sub(self.code.len());
                self.code.extend(words.chars().filter(char::is_ascii_digit).take(room));
                self.verify_if_full();
            }
            None => drop(self.code.pop()),
        }
        Some(true)
    }

    fn verify_if_full(&mut self) {
        if self.code.len() >= DIGITS {
            self.verify();
        }
    }

    pub(super) fn code_pressed(&mut self, name: &str, ask: &mut Ask) -> bool {
        let Screen::Code { busy, problem, .. } = &mut self.screen else { return false };
        let digit = screens::numbered_by(name, codes::DIGIT);
        match name {
            // The boxes are a field. A code that isn't whole isn't sent by pressing OK on them.
            CODE if !self.connect.recovery => {}
            codes::DIGIT_ERASE | codes::OTHER_WAY if *busy => {}
            codes::DIGIT_ERASE => drop(self.code.pop()),
            codes::OTHER_WAY => {
                self.connect.recovery = !self.connect.recovery;
                *problem = None;
                self.code.clear();
                ask.focus(NodeId::of(CODE));
            }
            _ => {
                let Some(digit) = digit.filter(|digit| *digit < 10) else { return false };
                if !*busy && self.code.len() < DIGITS {
                    *problem = None;
                    self.code.push_str(&digit.to_string());
                    ask.announce(format!("{digit}, {} of {DIGITS}", self.code.len()));
                    self.verify_if_full();
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrong_codes_are_counted_and_a_new_question_starts_over() {
        let mut state = State::default();
        assert_eq!(state.tried(false), None);
        assert!(!state.tried(true).unwrap().contains("tries"));
        assert!(state.tried(true).unwrap().contains("2 wrong tries"));
        assert!(state.shook.is_some());
        assert_eq!(state.aside(true).to_bits(), 0.0_f32.to_bits(), "nothing moves for who asked for that");
        assert_eq!(state.shook, None);
        assert_eq!(state.tried(false), None);
        assert!(!state.tried(true).unwrap().contains("tries"));
    }
}
