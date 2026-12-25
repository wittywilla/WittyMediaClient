//! This device shows a code, and either a phone beside it hands over an invitation or somebody types the code into their
//! server. Nothing is taken without this device's person saying yes to exactly what they were shown.

use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::helper::{Answer, Gift, Heard};
use super::opening::{Offer, Pass, Used, sentence, shown};
use super::pictures;

/// What a phone offers.
pub enum Offered {
    File(Box<Offer>),
    /// A server at home, for one that isn't reached from away: its name, its address, and a code that works there once.
    Home {
        server: String,
        address: String,
        code: String,
    },
}

/// What is on the screen.
pub enum Now {
    /// The code, once there is one.
    Code,
    /// A phone knows the code: the person compares this with it.
    Compare { picture: String, digits: String },
    /// The phone's locked file is being opened with the password that came with it. The mark tells its answer from
    /// that of an earlier one.
    Opening(Arc<()>),
    /// What the phone offers, and what the person said to it.
    Offer { offered: Offered, said: Option<bool> },
    /// Nothing more comes of this code.
    Over,
}

/// What the person said yes to.
pub enum Taken {
    File(Pass),
    Home { address: String, code: String },
}

/// What the app does next.
pub enum Next {
    Nothing,
    /// Tell the helper no: what came can't be used.
    Refuse,
    /// Open the locked file away from the screen, then give the answer to [`Showing::opened`].
    Open(Box<Locking>),
    /// Go on with what was taken.
    Go(Taken),
    /// A server took the code that was typed there.
    Joined(Answer),
}

pub struct Showing {
    pub now: Now,
    pub code: String,
    pub link: String,
    /// What is said over the code.
    pub problem: String,
    /// Phones nearby are turned away: there were too many wrong codes.
    pub nearby_off: bool,
}

pub fn bytes_of(text: &str) -> Option<Vec<u8>> {
    // The longest a file may be, before any room is made for it.
    (text.len() <= wittyrelay_file::MOST.div_ceil(3) * 4).then(|| STANDARD.decode(text).ok()).flatten()
}

/// A locked file and its password, until the one has opened the other. Neither can be printed.
pub struct Locking {
    locked: wittyrelay_file::Locked,
    password: String,
    used: Vec<Used>,
    pub mark: Arc<()>,
}

impl Locking {
    /// Takes seconds on a slow television, and 64 MiB. The password is gone afterwards.
    pub fn open(self) -> Result<Offered, String> {
        let contents = self.locked.unlock(&self.password).map_err(|bad| bad.to_string())?;
        Offer::new(contents, &self.used).map(|offer| Offered::File(Box::new(offer)))
    }
}

/// What can be told of a gift at once, and what needs its password tried first.
enum Read {
    Ready(Offered),
    Locked(Box<Locking>),
}

const UNREADABLE: &str = "What the phone sent can't be read.";

fn read(gift: Gift, used: &[Used]) -> Result<Read, String> {
    if !gift.file.is_empty() {
        if !(gift.address.is_empty() && gift.code.is_empty()) {
            return Err(UNREADABLE.into());
        }
        let file = bytes_of(&gift.file).ok_or(UNREADABLE)?;
        return match wittyrelay_file::open(&file) {
            Ok(wittyrelay_file::Opened::Open(contents)) if gift.password.is_empty() => {
                Offer::new(*contents, used).map(|offer| Read::Ready(Offered::File(Box::new(offer))))
            }
            Ok(wittyrelay_file::Opened::Open(_)) => Err(UNREADABLE.into()),
            Ok(wittyrelay_file::Opened::Locked(_)) if gift.password.is_empty() => {
                Err("The phone sent a locked file without its password.".into())
            }
            Ok(wittyrelay_file::Opened::Locked(locked)) => Ok(Read::Locked(Box::new(Locking {
                locked,
                password: gift.password,
                used: used.to_vec(),
                mark: Arc::new(()),
            }))),
            Err(bad) => Err(bad.to_string()),
        };
    }
    if !gift.password.is_empty() {
        return Err(UNREADABLE.into());
    }
    let address = crate::address::normalise(&gift.address)
        .ok()
        .filter(|address| crate::address::at_home(address) && !super::only_away(address) && !gift.code.is_empty());
    let address = address.ok_or("What the phone sent isn't the address of a server at home.")?;
    let name = shown(&gift.server);
    let server = if name.is_empty() { crate::address::host_of(&address) } else { name };
    Ok(Read::Ready(Offered::Home { server, address, code: gift.code }))
}

impl Default for Showing {
    fn default() -> Self {
        Self { now: Now::Code, code: String::new(), link: String::new(), problem: String::new(), nearby_off: false }
    }
}

impl Showing {
    fn over(&mut self, words: String) -> Next {
        (self.now, self.problem) = (Now::Over, words);
        Next::Nothing
    }

    fn offer(&mut self, offered: Result<Offered, String>) -> Next {
        match offered {
            Ok(offered) => {
                self.now = Now::Offer { offered, said: None };
                Next::Nothing
            }
            Err(words) => {
                (self.now, self.problem) = (Now::Code, words);
                Next::Refuse
            }
        }
    }

    /// A locked file was opened, or wasn't. Nothing comes of one that is no longer waited for.
    pub fn opened(&mut self, mark: &Arc<()>, offered: Result<Offered, String>) -> Next {
        match &self.now {
            Now::Opening(waited) if Arc::ptr_eq(waited, mark) => self.offer(offered),
            _ => Next::Nothing,
        }
    }

    pub fn heard(&mut self, heard: Heard, used: &[Used]) -> Next {
        if matches!(self.now, Now::Over) {
            return Next::Nothing;
        }
        match heard {
            Heard::Code { code, link } => {
                (self.code, self.link) = (code, link);
                Next::Nothing
            }
            Heard::Compare { picture, digits, .. } => {
                self.problem.clear();
                // Without a picture there is nothing to compare, so the phone can't be let go on.
                if !pictures::known(&picture) || digits.is_empty() {
                    self.now = Now::Code;
                    self.problem = "This app is too old for that phone. Update it first.".into();
                    return Next::Nothing;
                }
                self.now = Now::Compare { picture, digits };
                Next::Nothing
            }
            // Only from a phone whose picture was shown here.
            Heard::Offered(gift) if matches!(self.now, Now::Compare { .. }) => match read(gift, used) {
                Ok(Read::Ready(offered)) => self.offer(Ok(offered)),
                Ok(Read::Locked(locking)) => {
                    self.now = Now::Opening(locking.mark.clone());
                    Next::Open(locking)
                }
                Err(words) => self.offer(Err(words)),
            },
            Heard::Offered(_) => Next::Refuse,
            Heard::Stopped {} => {
                if matches!(&self.now, Now::Opening(_) | Now::Offer { said: None | Some(true), .. }) {
                    self.problem = "That took too long, or the phone stopped. Start again on the phone.".into();
                }
                self.now = Now::Code;
                Next::Nothing
            }
            Heard::Taken {} => match std::mem::replace(&mut self.now, Now::Over) {
                Now::Offer { offered, said: Some(true) } => match offered {
                    Offered::File(offer) => match offer.accept() {
                        Some(pass) => Next::Go(Taken::File(pass)),
                        None => self.over("What the phone sent can't be read.".into()),
                    },
                    Offered::Home { address, code, .. } => Next::Go(Taken::Home { address, code }),
                },
                // Nobody here said yes to that.
                _ => self.over("Something went wrong with the phone. Show a new code.".into()),
            },
            Heard::NearbyOff {} => {
                self.nearby_off = true;
                Next::Nothing
            }
            Heard::Joined(answer) => {
                self.now = Now::Over;
                Next::Joined(answer)
            }
            Heard::Error { message, .. } if message == "expired" => {
                self.over("The code ran out. Show a new one.".into())
            }
            Heard::Error { .. } => {
                self.over("No code could be made. Check this device's network, then try again.".into())
            }
            Heard::Over => self.over("The code ended. Show a new one.".into()),
            _ => Next::Nothing,
        }
    }

    /// The person's answer to what is offered. `Some` is what the helper is told, once.
    pub fn answer(&mut self, ok: bool) -> Option<bool> {
        let Now::Offer { said, .. } = &mut self.now else { return None };
        said.is_none().then(|| *said.insert(ok))
    }
}

/// Why a server didn't take a code that was typed there.
pub fn refused(answer: &Answer) -> String {
    let words = sentence(&answer.error);
    if words.is_empty() { super::refusal(&answer.reason) } else { words }
}

#[cfg(test)]
mod tests {
    use super::super::opening::tests::{file, key};
    use super::*;

    fn gift() -> Gift {
        Gift { file: STANDARD.encode(file(&key(1), None)), ..Gift::default() }
    }

    fn compare() -> Heard {
        Heard::Compare { picture: "drum".into(), digits: "0561".into(), name: String::new() }
    }

    fn offered(gift: Gift) -> Showing {
        let mut showing = Showing::default();
        assert!(matches!(showing.heard(compare(), &[]), Next::Nothing));
        assert!(matches!(showing.heard(Heard::Offered(gift), &[]), Next::Nothing));
        showing
    }

    #[test]
    fn what_a_phone_offers_is_taken_only_after_a_yes() {
        let mut showing = offered(gift());
        assert_eq!(showing.answer(true), Some(true));
        assert_eq!(showing.answer(true), None, "it is said once");
        assert!(matches!(showing.heard(Heard::Taken {}, &[]), Next::Go(Taken::File(_))));
        for said in [None, Some(false)] {
            let mut showing = offered(gift());
            if let Some(said) = said {
                showing.answer(said);
            }
            assert!(matches!(showing.heard(Heard::Taken {}, &[]), Next::Nothing), "{said:?}");
            assert!(matches!(showing.now, Now::Over));
        }
    }

    #[test]
    fn a_yes_is_for_what_was_shown_and_not_for_what_comes_after_it() {
        let mut showing = offered(gift());
        showing.answer(true);
        showing.heard(Heard::Stopped {}, &[]);
        showing.heard(compare(), &[]);
        showing.heard(Heard::Offered(gift()), &[]);
        assert!(matches!(showing.heard(Heard::Taken {}, &[]), Next::Nothing));
    }

    const WORDS: &str = "six made up words go here";

    fn locked(password: &str) -> Gift {
        Gift { file: STANDARD.encode(file(&key(1), Some(WORDS))), password: password.into(), ..Gift::default() }
    }

    fn locking(showing: &mut Showing, password: &str) -> Box<Locking> {
        showing.heard(compare(), &[]);
        let Next::Open(locking) = showing.heard(Heard::Offered(locked(password)), &[]) else { panic!("not locked") };
        locking
    }

    #[test]
    fn a_locked_file_is_offered_only_with_its_password() {
        let mut showing = Showing::default();
        let right = locking(&mut showing, WORDS);
        assert_eq!(showing.answer(true), None, "there is nothing to say yes to yet");
        let mark = right.mark.clone();
        assert!(matches!(showing.opened(&mark, right.open()), Next::Nothing));
        assert!(matches!(showing.now, Now::Offer { said: None, .. }));
        let mut showing = Showing::default();
        let wrong = locking(&mut showing, "not those words");
        let mark = wrong.mark.clone();
        assert!(matches!(showing.opened(&mark, wrong.open()), Next::Refuse));
        assert!(matches!(showing.now, Now::Code) && !showing.problem.is_empty());
    }

    #[test]
    fn a_file_that_is_no_longer_waited_for_offers_nothing() {
        let mut showing = Showing::default();
        let first = locking(&mut showing, WORDS);
        showing.heard(Heard::Stopped {}, &[]);
        let second = locking(&mut showing, WORDS);
        let mark = first.mark.clone();
        assert!(matches!(showing.opened(&mark, first.open()), Next::Nothing));
        assert!(matches!(showing.now, Now::Opening(_)));
        showing.heard(Heard::Stopped {}, &[]);
        let mark = second.mark.clone();
        showing.opened(&mark, second.open());
        assert!(matches!(showing.now, Now::Code));
    }

    #[test]
    fn what_was_not_asked_for_or_cannot_be_read_is_refused() {
        // No picture was compared.
        assert!(matches!(Showing::default().heard(Heard::Offered(gift()), &[]), Next::Refuse));
        let secret = |file: String| Gift { file, password: "made up".into(), ..Gift::default() };
        let home = |address: &str, code: &str| Gift { address: address.into(), code: code.into(), ..Gift::default() };
        for bad in [
            locked(""),
            secret(gift().file),
            secret(String::new()),
            Gift { password: "made up".into(), ..home("http://192.168.1.2:9000", "abc") },
            Gift { file: "?".into(), ..Gift::default() },
            Gift { address: "http://192.168.1.2:9000".into(), code: "abc".into(), ..gift() },
            Gift::default(),
            home("http://192.168.1.2:9000", ""),
            home("https://media.example", "abc"),
            home("http://p2p-abc.localhost", "abc"),
        ] {
            let mut showing = Showing::default();
            showing.heard(compare(), &[]);
            assert!(matches!(showing.heard(Heard::Offered(bad), &[]), Next::Refuse));
            assert!(matches!(showing.now, Now::Code) && !showing.problem.is_empty());
        }
        assert!(matches!(offered(home("http://192.168.1.2:9000", "abc")).now, Now::Offer { .. }));
        let mut showing = Showing::default();
        showing.heard(Heard::Compare { picture: "dragon".into(), digits: "1".into(), name: String::new() }, &[]);
        assert!(matches!(showing.now, Now::Code));
    }
}
