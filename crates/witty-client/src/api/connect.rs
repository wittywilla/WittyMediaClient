//! The calls of connecting: asking a server what it is (and why it can't be used yet when it can't), proving its identity,
//! signing in with a code that was typed, approving another device, and its logo. Hand-written where the contract has no
//! call yet; each such call names the route the server needs.

use std::io::Read;
use std::time::Duration;

use bytes::Bytes;
use serde::Deserialize;
use ureq::http::Request;
use witty_client_api::Secret;
use witty_client_api::types::{InviteCode, NewDeviceInvite, PairingAnswer, PairingCode, PairingRequest};

use super::{Api, Failed, LARGEST};
use crate::connect::reach::{self, Seen, Trouble};
use crate::connect::trust::{self, Offered, Proof};
use crate::device;

/// How long a server has to say what it is before it counts as not answering.
const PROBE: Duration = Duration::from_secs(6);

/// The server's answer to a challenge, as `POST /api/v2/identity` gives it.
#[derive(Deserialize)]
struct Signed {
    #[serde(rename = "serverId")]
    server_id: String,
    #[serde(rename = "publicKey")]
    public_key: String,
    #[serde(default)]
    fingerprint: String,
    signature: String,
}

/// What came of typing a code a server gave.
#[derive(Debug, PartialEq, Eq)]
pub enum Redeemed {
    /// This device is signed in.
    SignedIn,
    /// Not a code that works: wrong, used, or older than ten minutes.
    Wrong,
    /// Too many wrong codes: wait.
    Slow,
    Said(String),
}

/// What came of approving or refusing another device.
#[derive(Debug, PartialEq, Eq)]
pub enum Answered {
    Done,
    /// The server wants the password again first.
    Confirm,
    Said(String),
}

/// What the server has for its logo.
pub enum Logo {
    /// The logo kept here is the one the server has.
    Same,
    /// A logo, and the tag that says which version of it this is.
    New(Vec<u8>, String),
    /// The server has none.
    None,
}

impl Api {
    /// Asks the server what it is, without signing in, and says why not when it can't be used. A server older than
    /// the contract is told from the first contract's own answers.
    pub fn probe(&self) -> Result<Seen, Trouble> {
        let (status, body) = self.ask("/api/v2/server", &[]).map_err(|error| reach::unanswered(&error))?;
        reach::judge(status, &body)
    }

    /// Notes who the server said it is, for the list of servers used before.
    pub fn known(&self, id: &str, name: &str) {
        let _ = self.identity.set((id.to_owned(), name.to_owned()));
    }

    /// One plain request, with no sign-in: the status and the whole body.
    fn ask(&self, path: &str, headers: &[(&str, &str)]) -> Result<(u16, Vec<u8>), ureq::Error> {
        let mut request = self.agent.get(self.url(path)).header("Accept", "application/json");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut answer = request.config().timeout_global(Some(PROBE)).build().call()?;
        let mut body = Vec::new();
        answer.body_mut().as_reader().take(LARGEST).read_to_end(&mut body)?;
        Ok((answer.status().as_u16(), body))
    }

    /// Makes the server prove it holds its key: `POST /api/v2/identity {nonce}` answers its id, public key, fingerprint
    /// and a signature over the id and the nonce. An answer that doesn't check out is an error: nothing may be sent
    /// to that server.
    pub fn challenge(&self, id: &str) -> Result<Offered, String> {
        let nonce = trust::nonce();
        let body = serde_json::json!({ "nonce": nonce });
        let bytes = self.send_open("POST", "/api/v2/identity", &body).map_err(|failed| failed.words)?;
        let said: Signed = serde_json::from_slice(&bytes).map_err(|error| {
            log::warn!("An identity answer that can't be read: {error}");
            "The server's proof of who it is can't be read.".to_owned()
        })?;
        let proof = Proof {
            server_id: said.server_id,
            key: said.public_key.clone(),
            fingerprint: said.fingerprint.clone(),
            signature: said.signature,
        };
        if !trust::proves(&proof, id, &nonce) {
            return Err("The server couldn't prove it holds the key it showed. Nothing was sent to it.".into());
        }
        Ok(Offered { fingerprint: said.fingerprint, key: said.public_key })
    }

    /// A call with a JSON body and no sign-in.
    fn send_open(&self, method: &str, path: &str, body: &serde_json::Value) -> Result<Bytes, Failed> {
        let request = Request::builder().method(method).uri(path).header("Content-Type", "application/json");
        self.exchange_open(request, Bytes::from(body.to_string()))
    }

    /// Signs in with a code someone made for this device.
    pub fn redeem(&mut self, code: &str, tv: bool) -> Redeemed {
        let body = InviteCode {
            code: code.to_owned(),
            device: device::name().to_owned(),
            platform: device::platform(tv).to_owned(),
        };
        // The code is only for this: no sign-in from before goes along.
        self.token = None;
        match self.attempt(async |client| client.redeem_invite(&body).await) {
            Ok(signed_in) => {
                self.keep(signed_in);
                Redeemed::SignedIn
            }
            Err(failed) => redeem_failed(&failed),
        }
    }

    /// Makes a code that signs another device in as this account.
    pub fn make_code(&self) -> Result<String, Answered> {
        let made = self.attempt(async |client| client.invite_device(&NewDeviceInvite { account_id: None }).await);
        made.map(|invite| invite.code).map_err(|failed| refused(&failed))
    }

    /// Which device is showing a code, before approving it.
    pub fn find_code(&self, code: &str) -> Result<PairingRequest, String> {
        let body = PairingCode { code: code.to_owned() };
        self.call(async |client| client.find_pairing(&body).await)
    }

    /// Approves the device that showed a code, which signs it in as this account, or refuses it.
    pub fn answer_code(&self, request: &str, code: &str, pin: Option<String>, approve: bool) -> Answered {
        let body = PairingAnswer { code: code.to_owned(), pin, approve, account_id: None };
        match self.attempt(async |client| client.answer_pairing(request, &body).await) {
            Ok(()) => Answered::Done,
            Err(failed) => refused(&failed),
        }
    }

    /// The server's logo, when it has changed from the version `have`: `GET /api/v2/server/logo`, which answers the
    /// picture with an `ETag`, 304 for a version that is still current, and 404 when there is none.
    pub fn logo(&self, have: Option<&str>) -> Result<Logo, String> {
        let mut request = self.agent.get(self.url("/api/v2/server/logo"));
        if let Some(have) = have {
            request = request.header("If-None-Match", have);
        }
        let mut answer =
            request.config().timeout_global(Some(PROBE)).build().call().map_err(|error| error.to_string())?;
        match answer.status().as_u16() {
            304 => Ok(Logo::Same),
            404 => Ok(Logo::None),
            200 => {
                let tag = answer.headers().get("ETag").and_then(|tag| tag.to_str().ok()).unwrap_or_default().to_owned();
                let mut bytes = Vec::new();
                answer
                    .body_mut()
                    .as_reader()
                    .take(LARGEST)
                    .read_to_end(&mut bytes)
                    .map_err(|error| error.to_string())?;
                Ok(Logo::New(bytes, tag))
            }
            other => Err(format!("The server's logo answered {other}.")),
        }
    }

    /// The code someone typed can only be used once, and a sign-in only means something to this server: this one
    /// carries no token.
    fn exchange_open(&self, request: ureq::http::request::Builder, body: Bytes) -> Result<Bytes, Failed> {
        let held = Self { token: None::<Secret>, ..self.clone() };
        held.exchange_raw(request, body)
    }
}

fn redeem_failed(failed: &Failed) -> Redeemed {
    match failed.status {
        404 => Redeemed::Wrong,
        429 => Redeemed::Slow,
        _ => Redeemed::Said(failed.words.clone()),
    }
}

/// Why another device wasn't let in.
fn refused(failed: &Failed) -> Answered {
    if failed.status == 403 && failed.code == "confirm_needed" {
        Answered::Confirm
    } else {
        Answered::Said(failed.words.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(status: i32, code: &str) -> Failed {
        Failed { words: "words".into(), status, code: code.into(), field: None, current: None }
    }

    #[test]
    fn a_codes_trouble_is_told_apart() {
        assert_eq!(redeem_failed(&failed(404, "not_found")), Redeemed::Wrong);
        assert_eq!(redeem_failed(&failed(429, "too_many_tries")), Redeemed::Slow);
        assert_eq!(redeem_failed(&failed(500, "other")), Redeemed::Said("words".into()));
        assert_eq!(refused(&failed(403, "confirm_needed")), Answered::Confirm);
        assert_eq!(refused(&failed(400, "invalid")), Answered::Said("words".into()));
    }
}
