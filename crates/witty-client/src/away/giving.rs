//! Setting up a television from this device: its code is typed or scanned, both screens show the same picture, and only
//! once the person has said so is anything made or handed over.

use super::helper::{Gift, Heard};
use super::opening::{sentence, shown};
use super::pictures;

/// The television's code.
#[derive(Clone, PartialEq, Eq)]
pub enum Code {
    Typed(String),
    /// What the app's own camera read, and the code in it.
    Scanned {
        link: String,
        code: String,
    },
}

impl Code {
    /// What a television's QR code held. Only for what the app's own camera read: a link that was opened anywhere else
    /// may come from anyone.
    pub fn scanned(read: &str) -> Option<Self> {
        let (_, code, _) = wms_connect::tv::read_link(read)?;
        Some(Self::Scanned { link: read.trim().to_owned(), code })
    }

    pub fn code(&self) -> &str {
        match self {
            Self::Typed(code) | Self::Scanned { code, .. } => code,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The television is looked for on this network.
    Looking,
    Compare {
        picture: String,
        digits: String,
    },
    /// They are the same, and the invitation is being made.
    Making,
    /// The television has it, and its person presses OK there.
    Handed,
    Done,
    /// It isn't on this network: the server is given its code.
    Asking,
    /// The server has the code, and waits for the television.
    Waiting,
    Failed(String),
}

/// What the app does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Nothing,
    /// Make an invitation for it, or take the person's own file.
    Make,
    /// Give the television's code to the server.
    Ask,
}

pub struct Giving {
    pub step: Step,
    /// What the television calls itself.
    pub name: String,
    /// The server may be given the code when the television isn't on this network: this device is signed in there, it is
    /// reached from away, and it is that server's invitation which is given.
    server_too: bool,
    /// A file with a password was handed over. It is no longer held here, so it can't be given again.
    pub spent: bool,
}

impl Giving {
    pub fn new(server_too: bool) -> Self {
        Self { step: Step::Looking, name: "the TV".into(), server_too, spent: false }
    }

    fn fail(&mut self, words: &str) -> Next {
        self.step = Step::Failed(words.to_owned());
        Next::Nothing
    }

    /// It has ended, one way or another.
    pub fn over(&self) -> bool {
        matches!(self.step, Step::Done | Step::Waiting | Step::Failed(_))
    }

    pub fn heard(&mut self, heard: Heard) -> Next {
        match (heard, &self.step) {
            (Heard::Compare { picture, digits, name }, Step::Looking) => {
                let name = shown(&name);
                if !name.is_empty() {
                    self.name = name;
                }
                if !pictures::known(&picture) || digits.is_empty() {
                    return self.fail("This app is too old for that TV. Update it first.");
                }
                self.step = Step::Compare { picture, digits };
                Next::Nothing
            }
            (Heard::Handed {}, Step::Making) => {
                self.step = Step::Handed;
                Next::Nothing
            }
            (Heard::Done {}, Step::Handed) => {
                self.step = Step::Done;
                Next::Nothing
            }
            (Heard::Error { reason, .. }, Step::Looking) if reason == "notFound" && self.server_too => {
                self.step = Step::Asking;
                Next::Ask
            }
            // The program has done its part by then.
            (_, Step::Asking | Step::Waiting | Step::Done | Step::Failed(_)) => Next::Nothing,
            (Heard::Error { message, .. }, _) => {
                let words = sentence(&message);
                self.fail(if words.is_empty() { "That didn't work. Try again." } else { &words })
            }
            (Heard::Over, _) => self.fail("The connection to the TV ended. Try again."),
            _ => Next::Nothing,
        }
    }

    /// Whether both screens show the same.
    pub fn compared(&mut self, same: bool) -> Next {
        if !matches!(self.step, Step::Compare { .. }) {
            return Next::Nothing;
        }
        if same {
            self.step = Step::Making;
            return Next::Make;
        }
        self.fail("Then that wasn't your TV, and nothing was sent to it. Look at the code on the TV again.")
    }

    /// What was made for the television. `Some` is what is handed over: nothing, unless it is still wanted.
    pub fn made(&mut self, made: Result<Gift, String>) -> Option<Gift> {
        if self.step != Step::Making {
            return None;
        }
        match made {
            Ok(gift) => Some(gift),
            Err(words) => {
                self.fail(&words);
                None
            }
        }
    }

    /// What the server said to the television's code.
    pub fn asked(&mut self, result: Result<(), String>) {
        if self.step == Step::Asking {
            self.step = result.map_or_else(Step::Failed, |()| Step::Waiting);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(server_too: bool) -> Giving {
        Giving::new(server_too)
    }

    fn compare() -> Heard {
        Heard::Compare { picture: "drum".into(), digits: "0561".into(), name: "TV".into() }
    }

    fn gift() -> Gift {
        Gift { file: "abc".into(), ..Gift::default() }
    }

    fn error(reason: &str) -> Heard {
        Heard::Error { reason: reason.into(), message: "No.".into(), fatal: false }
    }

    #[test]
    fn nothing_is_made_or_given_before_the_person_said_the_pictures_are_the_same() {
        let mut giving = typed(true);
        assert_eq!(giving.compared(true), Next::Nothing);
        assert!(giving.made(Ok(gift())).is_none());
        assert_eq!(giving.heard(compare()), Next::Nothing);
        assert!(giving.made(Ok(gift())).is_none());
        assert_eq!(giving.compared(true), Next::Make);
        assert_eq!(giving.compared(true), Next::Nothing, "it is asked for once");
        assert!(giving.made(Ok(gift())).is_some());
        giving.heard(Heard::Handed {});
        assert_eq!(giving.step, Step::Handed);
        giving.heard(Heard::Done {});
        assert_eq!(giving.step, Step::Done);
    }

    #[test]
    fn a_no_or_a_picture_that_is_not_known_ends_it() {
        let mut giving = typed(true);
        giving.heard(compare());
        assert_eq!(giving.compared(false), Next::Nothing);
        assert!(giving.over() && giving.compared(true) == Next::Nothing);
        assert!(giving.made(Ok(gift())).is_none());
        let mut giving = typed(true);
        giving.heard(Heard::Compare { picture: "dragon".into(), digits: "1".into(), name: String::new() });
        assert!(matches!(giving.step, Step::Failed(_)));
    }

    #[test]
    fn the_server_gets_the_code_only_when_no_tv_was_found_and_it_may() {
        let mut giving = typed(true);
        assert_eq!(giving.heard(error("notFound")), Next::Ask);
        // The program ends by itself then.
        assert_eq!((giving.heard(Heard::Over), giving.step.clone()), (Next::Nothing, Step::Asking));
        giving.asked(Ok(()));
        assert_eq!(giving.step, Step::Waiting);
        assert_eq!(typed(false).heard(error("notFound")), Next::Nothing);
        for reason in ["wrong", "busy", "closed", "refused", "broken", "code"] {
            let mut giving = typed(true);
            assert_eq!(giving.heard(error(reason)), Next::Nothing, "{reason}");
            assert_eq!(giving.step, Step::Failed("No.".into()));
        }
    }

    #[test]
    fn only_a_televisions_own_link_is_one() {
        let id = super::super::opening::tests::id_of(&super::super::opening::tests::key(3));
        let link = format!("wittymedia://tv/{id}?code=K7QM2XHD&a=/ip4/192.168.1.9/tcp/4001");
        let code = Code::scanned(&link).expect("a code");
        assert_eq!(code.code(), "K7QM2XHD");
        assert!(Code::scanned("wittymedia://tv/nobody?code=K7QM2XHD").is_none());
        assert!(Code::scanned(&format!("wittymedia://p2p/{id}?code=K7QM2XHD")).is_none());
        // Opened from anywhere else it leads nowhere.
        assert!(crate::system::links::read(&link).is_none());
    }
}
