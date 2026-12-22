//! The file a sign-in's secret goes in where the system keeps no secrets: sealed (ChaCha20-Poly1305, from `ring`) with a
//! key of this device. On Android that key is in the system's Keystore and never leaves it. Elsewhere it is made from a
//! file of random bytes and the number the system gives this machine, so what is copied off the device can't be read
//! there. It isn't more than that: whoever can run programs as this person can read what the app can.

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::path::Path;

use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::hkdf::{HKDF_SHA256, Salt};

/// The random half of the key, in the app's folder.
pub const KEY: &str = "device.key";
const LONG: usize = 32;
/// The first byte says what sealed the rest.
const OWN: u8 = 1;
#[cfg(target_os = "android")]
const KEYSTORE: u8 = 2;

/// Writes a file only its owner can read, whole beside it and then moved over, so a stop half way leaves the old one.
pub fn write(file: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let part = file.with_extension("part");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut open = options.open(&part)?;
    open.write_all(bytes)?;
    open.sync_all()?;
    std::fs::rename(part, file)
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|error| Error::other(error.to_string()))?;
    Ok(bytes)
}

/// The number the system gives this machine, where it gives one to every program.
fn machine() -> Vec<u8> {
    ["/etc/machine-id", "/var/lib/dbus/machine-id", "/etc/hostid"]
        .iter()
        .find_map(|file| {
            let mut id = Vec::new();
            std::fs::File::open(file).ok()?.take(256).read_to_end(&mut id).ok()?;
            (!id.is_empty()).then_some(id)
        })
        .unwrap_or_default()
}

/// The key of this device. `make`: a new one when there is none. What the old one sealed can't be read any more then.
fn key(folder: &Path, make: bool) -> Result<LessSafeKey> {
    let file = folder.join(KEY);
    let half = match std::fs::read(&file) {
        Ok(half) if half.len() == LONG => half,
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ if !make => return Err(ErrorKind::NotFound.into()),
        _ => {
            let half = random::<LONG>()?;
            write(&file, &half)?;
            half.to_vec()
        }
    };
    let salt = Salt::new(HKDF_SHA256, &machine());
    let made = salt.extract(&half);
    let made = made.expand(&[b"WittyMediaClient sign-in"], &CHACHA20_POLY1305).map_err(|_| Error::other("no key"))?;
    Ok(LessSafeKey::new(UnboundKey::from(made)))
}

/// Seals a secret for the server it is for: what is sealed for one is nothing for another.
pub fn seal(folder: &Path, server: &str, secret: &str) -> Result<Vec<u8>> {
    #[cfg(target_os = "android")]
    if let Some(sealed) = witty_webview::android::seal(secret.as_bytes(), server.as_bytes()) {
        return Ok([&[KEYSTORE], sealed.as_slice()].concat());
    }
    let nonce = random::<NONCE_LEN>()?;
    let mut bytes = secret.as_bytes().to_vec();
    key(folder, true)?
        .seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(server.as_bytes()), &mut bytes)
        .map_err(|_| Error::other("it couldn't be sealed"))?;
    Ok([&[OWN], nonce.as_slice(), &bytes].concat())
}

/// What was sealed for this server on this device, or nothing for anything else.
pub fn open(folder: &Path, server: &str, sealed: &[u8]) -> Option<String> {
    let (kind, rest) = sealed.split_first()?;
    let secret = match *kind {
        OWN => {
            let (nonce, words) = rest.split_at_checked(NONCE_LEN)?;
            let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
            let mut words = words.to_vec();
            let key = key(folder, false).ok()?;
            key.open_in_place(nonce, Aad::from(server.as_bytes()), &mut words).ok()?.to_vec()
        }
        #[cfg(target_os = "android")]
        KEYSTORE => witty_webview::android::unseal(rest, server.as_bytes())?,
        _ => return None,
    };
    String::from_utf8(secret).ok().filter(|secret| !secret.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_sealed_is_only_read_on_this_device_and_for_the_same_server() {
        let folder = std::env::temp_dir().join(format!("witty-sealed-test-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&folder));
        let mut sealed = seal(&folder, "http://a", "made-up-secret").unwrap();
        assert!(!sealed.windows(7).any(|part| part == b"made-up"), "the file doesn't say it");
        assert_eq!(open(&folder, "http://a", &sealed).as_deref(), Some("made-up-secret"));
        assert_eq!(open(&folder, "http://b", &sealed), None);
        let last = sealed.len() - 1;
        sealed[last] ^= 1;
        assert_eq!(open(&folder, "http://a", &sealed), None, "one that was changed is nothing");
        let sealed = seal(&folder, "http://a", "made-up-secret").unwrap();
        // Another device has another key.
        std::fs::write(folder.join(KEY), [7; LONG]).unwrap();
        assert_eq!(open(&folder, "http://a", &sealed), None);
        std::fs::remove_file(folder.join(KEY)).unwrap();
        assert_eq!(open(&folder, "http://a", &sealed), None);
        assert!(!folder.join(KEY).exists(), "reading makes no key");
        assert_eq!(open(&folder, "http://a", b""), None);
        assert_eq!(open(&folder, "http://a", b"made-up-secret"), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
