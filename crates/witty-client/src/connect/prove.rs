//! Signing in with a code that was typed, when the app may know several servers and the code doesn't say which made it.
//! The code is never sent. Both ends turn it into two keys: one says which code is meant, the other proves knowing it.
//! The server proves it first, so one that didn't make the code learns nothing it could use, and the device answers only
//! a server that did. The sums are the contract's: `challengeInvite` in the server's client API.

use argon2::{Algorithm, Argon2, Params, Version};
use ring::hmac;

const SALT: &[u8] = b"wittymediaserver invite 1";
const LABEL: &[u8] = b"wittymediaserver invite proof 1";
/// What a nonce, a key and a proof are long.
const LONG: usize = 32;

/// What a code becomes. Neither part is ever written to a log.
pub struct Keys {
    find: [u8; LONG],
    proof: hmac::Key,
}

/// Who proves knowing a code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Whose {
    Server,
    Device,
}

/// The device's random bytes for one question to one server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nonce([u8; LONG]);

impl Nonce {
    /// New random bytes. `None` on a device that can't make them, which then proves nothing.
    pub fn new() -> Option<Self> {
        let mut bytes = [0; LONG];
        getrandom::fill(&mut bytes).ok()?;
        Some(Self(bytes))
    }

    pub fn hex(&self) -> String {
        hex(&self.0)
    }
}

impl Keys {
    /// The keys of a code. It takes 32 MiB and some tens of milliseconds, so it is for a thread of its own.
    pub fn of(code: &str) -> Option<Self> {
        let code = super::scan::tidy(code)?;
        let params = Params::new(32 * 1024, 2, 1, Some(2 * LONG)).ok()?;
        let mut out = [0; 2 * LONG];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(code.as_bytes(), SALT, &mut out)
            .ok()?;
        let mut find = [0; LONG];
        find.copy_from_slice(&out[..LONG]);
        let proof = hmac::Key::new(hmac::HMAC_SHA256, &out[LONG..]);
        out.fill(0);
        Some(Self { find, proof })
    }

    /// The key a server looks the code up by.
    pub fn find(&self) -> String {
        hex(&self.find)
    }

    /// Whether the server's proof is one that only a server that knows the code can make, for this one question and under
    /// the id this device knows it by. Compared in constant time; anything that can't be read proves nothing.
    pub fn server_proves(&self, device: &Nonce, server_nonce: &str, id: &str, proof: &str) -> bool {
        let (Some(nonce), Some(proof)) = (unhex(server_nonce), unhex(proof)) else { return false };
        !id.is_empty() && hmac::verify(&self.proof, &message(Whose::Server, device, &nonce, id), &proof).is_ok()
    }

    /// This device's proof for that server, to give only once the server's own was right.
    pub fn device_proof(&self, device: &Nonce, server_nonce: &str, id: &str) -> Option<String> {
        let nonce = unhex(server_nonce)?;
        Some(hex(hmac::sign(&self.proof, &message(Whose::Device, device, &nonce, id)).as_ref()))
    }
}

/// What a proof is over: each part after its length, so that no two lots of parts are the same bytes.
fn message(whose: Whose, device: &Nonce, server: &[u8; LONG], id: &str) -> Vec<u8> {
    let whose: &[u8] = match whose {
        Whose::Server => b"server",
        Whose::Device => b"device",
    };
    let mut out = Vec::new();
    for part in [LABEL, whose, &device.0, server, id.as_bytes()] {
        out.extend(u32::try_from(part.len()).unwrap_or(u32::MAX).to_be_bytes());
        out.extend(part);
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<[u8; LONG]> {
    if text.len() != 2 * LONG || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0; LONG];
    for (at, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * at..2 * at + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Worked out with other programs than this one, for the code K7MP2-QRS4T.
    const FIND: &str = "7d856b6f1dbc7118aaf73653452fb4db7930e4fc7b127f21d7c3a131435064db";
    const SERVER: &str = "e0c2d063165e72cff29fc4fb3be0e64ece5400f50b92e87c3e9ba58c966d33e7";
    const DEVICE: &str = "13606c2b0279185243e8775a6c62931689f393914fa2796cee08dac8baea4ac3";

    #[test]
    fn the_sums_are_the_contracts() {
        let keys = Keys::of("k7mp2-qrs4t").unwrap();
        let (device, server) = (Nonce([1; LONG]), hex(&[2; LONG]));
        assert_eq!(keys.find(), FIND);
        assert!(keys.server_proves(&device, &server, "server-1", SERVER));
        assert_eq!(keys.device_proof(&device, &server, "server-1").as_deref(), Some(DEVICE));
    }

    #[test]
    fn a_proof_is_good_for_one_question_one_server_and_one_end_only() {
        let keys = Keys::of("K7MP2QRS4T").unwrap();
        let (device, server) = (Nonce([1; LONG]), hex(&[2; LONG]));
        assert!(!keys.server_proves(&Nonce([3; LONG]), &server, "server-1", SERVER), "another question");
        assert!(!keys.server_proves(&device, &hex(&[4; LONG]), "server-1", SERVER));
        assert!(!keys.server_proves(&device, &server, "server-2", SERVER), "another server passing it on");
        assert!(!keys.server_proves(&device, &server, "server-1", DEVICE), "the device's own proof sent back");
        assert!(!Keys::of("ABCDEFGHJK").unwrap().server_proves(&device, &server, "server-1", SERVER));
        for nothing in ["", "zz", &SERVER[..62], &format!("{SERVER}00")] {
            assert!(!keys.server_proves(&device, &server, "server-1", nothing));
        }
        assert!(!keys.server_proves(&device, "", "server-1", SERVER));
        assert!(!keys.server_proves(&device, &server, "", SERVER), "a server with no id");
    }

    #[test]
    fn every_question_has_its_own_random_bytes_and_no_code_has_no_keys() {
        assert_ne!(Nonce::new(), Nonce::new());
        assert!(Keys::of(" - ").is_none());
    }
}
