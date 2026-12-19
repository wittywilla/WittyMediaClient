//! Whether a server is the one that was used before. Anyone on a network can announce a server's name and answer at its
//! old address; the server's key can't be copied that way. What a server shows of its key (a short fingerprint, and
//! where it can sign a challenge its public key) is remembered the first time, and every connection after that is checked
//! against it before anything is sent.

use std::collections::BTreeMap;
use std::path::Path;

use base64::prelude::{BASE64_STANDARD, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};

const FILE: &str = "trusted.json";
/// The words a server's signature is over, with its id and the nonce: the server's CLIENT-API.md, "Server identity".
const SIGNED: &str = "WittyMediaServer identity v1";

/// What is remembered about a server that was trusted.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Pin {
    pub name: String,
    pub fingerprint: String,
    /// The public key, in base64, when the server could prove it holds it. Empty when it only said its fingerprint.
    #[serde(default)]
    pub key: String,
}

/// What a server offers of its key now.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Offered {
    pub fingerprint: String,
    pub key: String,
}

/// What came of looking at a server against what is remembered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The server has no key to show, so there is nothing to check. It's said so where its details are.
    Unchecked,
    /// It is the one remembered.
    Same,
    /// A server not seen before: its fingerprint is shown to be compared, once.
    New,
    /// It has the same id as one remembered and another key.
    Changed { was: Pin },
}

/// The servers trusted, by their id.
#[derive(Default, Debug, PartialEq, Eq, Clone)]
pub struct Trusted {
    pins: BTreeMap<String, Pin>,
}

impl Trusted {
    pub fn load(folder: &Path) -> Self {
        let pins = std::fs::read(folder.join(FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self { pins: pins.unwrap_or_default() }
    }

    pub fn save(&self, folder: &Path) {
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(folder)?;
            let part = folder.join(format!("{FILE}.part"));
            std::fs::write(&part, serde_json::to_vec(&self.pins)?)?;
            std::fs::rename(part, folder.join(FILE))
        };
        if let Err(error) = write() {
            log::warn!("What is trusted wasn't kept: {error}");
        }
    }

    pub fn pin(&self, id: &str) -> Option<&Pin> {
        self.pins.get(id)
    }

    /// Looks at a server that said who it is, against what is remembered.
    pub fn check(&self, id: &str, offered: Option<&Offered>) -> Verdict {
        let Some(offered) = offered.filter(|offered| !offered.fingerprint.is_empty()) else {
            return Verdict::Unchecked;
        };
        match self.pins.get(id) {
            None => Verdict::New,
            Some(pin) if same(pin, offered) => Verdict::Same,
            Some(pin) => Verdict::Changed { was: pin.clone() },
        }
    }

    /// Trusts a server, replacing what was remembered for its id.
    pub fn trust(&mut self, id: &str, name: &str, offered: &Offered) {
        self.pins.insert(
            id.to_owned(),
            Pin { name: name.to_owned(), fingerprint: offered.fingerprint.clone(), key: offered.key.clone() },
        );
    }

    /// Forgets a server.
    pub fn forget(&mut self, id: &str) {
        self.pins.remove(id);
    }
}

/// The same key: the public key when both have one, otherwise the fingerprint. A server that is first seen without a
/// way to prove its key and later offers one is the same server when the fingerprint is.
fn same(pin: &Pin, offered: &Offered) -> bool {
    if !pin.key.is_empty() && !offered.key.is_empty() {
        return pin.key == offered.key;
    }
    pin.fingerprint.eq_ignore_ascii_case(&offered.fingerprint)
}

/// What a server answered to a challenge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    pub server_id: String,
    pub key: String,
    pub fingerprint: String,
    pub signature: String,
}

/// A nonce to send: 24 random bytes, in base64.
pub fn nonce() -> String {
    let mut bytes = [0_u8; 24];
    if getrandom::fill(&mut bytes).is_err() {
        // A device that can't make random bytes can't prove anything: the challenge then fails closed.
        return String::new();
    }
    BASE64_STANDARD.encode(bytes)
}

/// Whether the server holds the key it says: its signature over the id and the nonce, as sent, checks against `key`.
pub fn proves(proof: &Proof, id: &str, nonce: &str) -> bool {
    if nonce.is_empty() || proof.server_id != id {
        return false;
    }
    let Ok(key) = BASE64_STANDARD.decode(&proof.key) else { return false };
    let Ok(key) = <[u8; 32]>::try_from(key.as_slice()) else { return false };
    let Ok(key) = VerifyingKey::from_bytes(&key) else { return false };
    let Ok(signature) = BASE64_STANDARD.decode(&proof.signature) else { return false };
    let Ok(signature) = Signature::from_slice(&signature) else { return false };
    let message = format!("{SIGNED}\n{id}\n{nonce}");
    key.verify_strict(message.as_bytes(), &signature).is_ok()
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signer, SigningKey};

    use super::*;

    fn offered(print: &str, key: &str) -> Offered {
        Offered { fingerprint: print.into(), key: key.into() }
    }

    #[test]
    fn a_server_is_new_then_the_same_then_changed_when_its_key_is_not() {
        let mut trusted = Trusted::default();
        let first = offered("AAAA-BBBB-CCCC", "");
        assert_eq!(trusted.check("id", Some(&first)), Verdict::New);
        trusted.trust("id", "Den", &first);
        assert_eq!(trusted.check("id", Some(&first)), Verdict::Same);
        assert_eq!(trusted.check("id", Some(&offered("aaaa-bbbb-cccc", ""))), Verdict::Same);
        let was = trusted.pin("id").unwrap().clone();
        assert_eq!(trusted.check("id", Some(&offered("1111-2222-3333", ""))), Verdict::Changed { was });
        // Another server is its own.
        assert_eq!(trusted.check("other", Some(&first)), Verdict::New);
        trusted.forget("id");
        assert_eq!(trusted.check("id", Some(&first)), Verdict::New);
    }

    #[test]
    fn a_server_with_no_key_has_nothing_to_check() {
        let trusted = Trusted::default();
        assert_eq!(trusted.check("id", None), Verdict::Unchecked);
        assert_eq!(trusted.check("id", Some(&offered("", ""))), Verdict::Unchecked);
    }

    #[test]
    fn the_public_key_decides_when_both_have_one() {
        let mut trusted = Trusted::default();
        trusted.trust("id", "Den", &offered("AAAA-BBBB-CCCC", "key-one"));
        assert_eq!(trusted.check("id", Some(&offered("AAAA-BBBB-CCCC", "key-one"))), Verdict::Same);
        assert!(matches!(trusted.check("id", Some(&offered("AAAA-BBBB-CCCC", "key-two"))), Verdict::Changed { .. }));
        // The key is learned later by a server that first only had its fingerprint.
        let mut later = Trusted::default();
        later.trust("id", "Den", &offered("AAAA-BBBB-CCCC", ""));
        assert_eq!(later.check("id", Some(&offered("AAAA-BBBB-CCCC", "key-one"))), Verdict::Same);
    }

    #[test]
    fn what_is_trusted_is_kept_between_starts() {
        let folder = std::env::temp_dir().join(format!("witty-trust-test-{}", std::process::id()));
        let mut trusted = Trusted::default();
        trusted.trust("id", "Den", &offered("AAAA-BBBB-CCCC", "k"));
        trusted.save(&folder);
        assert_eq!(Trusted::load(&folder), trusted);
        let _ = std::fs::remove_dir_all(&folder);
    }

    fn signed(id: &str, nonce: &str) -> Proof {
        let key = SigningKey::from_bytes(&[7; 32]);
        let message = format!("{SIGNED}\n{id}\n{nonce}");
        Proof {
            server_id: id.into(),
            key: BASE64_STANDARD.encode(key.verifying_key().to_bytes()),
            fingerprint: "AAAA-BBBB-CCCC".into(),
            signature: BASE64_STANDARD.encode(key.sign(message.as_bytes()).to_bytes()),
        }
    }

    #[test]
    fn a_signature_over_the_id_and_the_nonce_proves_the_key() {
        let proof = signed("server-1", "bm9uY2U=");
        assert!(proves(&proof, "server-1", "bm9uY2U="));
        // Another nonce, another id, or a signature from another key prove nothing.
        assert!(!proves(&proof, "server-1", "b3RoZXI="));
        assert!(!proves(&proof, "server-2", "bm9uY2U="));
        let stranger = BASE64_STANDARD.encode(SigningKey::from_bytes(&[8; 32]).verifying_key().to_bytes());
        let other = Proof { key: stranger, ..proof.clone() };
        assert!(!proves(&other, "server-1", "bm9uY2U="));
        assert!(!proves(&Proof { signature: "AAAA".into(), ..proof }, "server-1", "bm9uY2U="));
        assert!(!proves(&signed("server-1", ""), "server-1", ""));
    }

    #[test]
    fn nonces_are_new_each_time() {
        assert_ne!(nonce(), nonce());
        assert!(!nonce().is_empty());
    }
}
