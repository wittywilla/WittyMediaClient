//! The calls of connecting: asking a server what it is (and why it can't be used yet when it can't), proving its identity,
//! signing in with a code that was typed, approving another device, and its logo. Hand-written where the contract has no
//! call yet; each such call names the route the server needs.

use std::io::Read;
use std::time::Duration;

use bytes::Bytes;
use serde::Deserialize;
use ureq::http::Request;
use witty_client_api::Secret;
use witty_client_api::types::{
    Account, DeviceInvite, InviteCode, InviteProof, InviteQuestion, NewDeviceInvite, PairingAnswer, PairingCode,
    PairingRequest, Role,
};

use super::{Api, Failed, LARGEST};
use crate::connect::prove::{Keys, Nonce};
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
    /// Not a code of this server: wrong, used, or older than ten minutes.
    Wrong,
    /// The server made this code, and it was used or ended before this device could.
    Used,
    /// The server says it made this code and couldn't prove it. Nothing was given to it.
    Lies,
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
    /// Asks the server at an address what it is, without signing in, and says why not when it can't be used. A server
    /// that answers plain HTTP with the same place over HTTPS is asked there, once: what comes back is for the address
    /// that everything after this is sent to.
    pub fn reach(server: String) -> (Self, Result<Seen, Trouble>) {
        let api = Self::new(server);
        match api.probe() {
            Err(Trouble::Moved(secure)) => {
                log::info!("{} is at {secure}", api.server());
                let api = Self::new(secure);
                let seen = api.probe();
                (api, seen)
            }
            seen => (api, seen),
        }
    }

    fn probe(&self) -> Result<Seen, Trouble> {
        const ASKED: &str = "/api/v2/server";
        let request = self.agent.get(self.url(ASKED)).header("Accept", "application/json");
        let request = request.config().timeout_global(Some(PROBE)).build();
        let mut answer = request.call().map_err(|error| reach::unanswered(&error))?;
        let status = answer.status().as_u16();
        let location = answer.headers().get("Location").and_then(|to| to.to_str().ok()).map(str::to_owned);
        if let Some(trouble) = location.and_then(|to| reach::sent_on(&self.url(ASKED), status, &to)) {
            return Err(trouble);
        }
        let mut body = Vec::new();
        let read = answer.body_mut().as_reader().take(LARGEST).read_to_end(&mut body);
        read.map_err(|error| reach::unanswered(&error.into()))?;
        reach::judge(status, &body)
    }

    /// Notes who the server said it is, for the list of servers used before.
    pub fn known(&self, id: &str, name: &str) {
        let _ = self.identity.set((id.to_owned(), name.to_owned()));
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

    /// Whether this server made a code, which it has to prove. It isn't told the code, nor anything that proves that this
    /// device knows it.
    pub fn made(&self, keys: &Keys, id: &str) -> Result<(), Redeemed> {
        self.asked_of(keys, id).map(drop)
    }

    /// The server's random bytes, once it proved that it made the code, and the ones it was asked with.
    fn asked_of(&self, keys: &Keys, id: &str) -> Result<(Nonce, String), Redeemed> {
        let nonce = Nonce::new().ok_or_else(|| Redeemed::Said("This device can't make a safe question.".into()))?;
        let body = InviteQuestion { find: keys.find(), nonce: nonce.hex() };
        // Nothing of a sign-in from before goes along.
        let open = Self { token: None, ..self.clone() };
        let answer = open.attempt(async |client| client.challenge_invite(&body).await);
        let answer = answer.map_err(|failed| redeem_failed(&failed))?;
        if answer.server_id != id || !keys.server_proves(&nonce, &answer.nonce, id, &answer.proof) {
            log::warn!("{} said it made a code and couldn't prove it", self.server());
            return Err(Redeemed::Lies);
        }
        Ok((nonce, answer.nonce))
    }

    /// Signs in by proving to the server that this device knows a code it made. The server proves it first, and the code
    /// itself isn't sent.
    pub fn prove(&mut self, code: &str, tv: bool) -> Redeemed {
        // Who the server is was checked just before: without that nothing is proved to it.
        let Some(id) = self.identity().map(|(id, _)| id.clone()).filter(|id| !id.is_empty()) else {
            return Redeemed::Lies;
        };
        let Some(keys) = Keys::of(code) else { return Redeemed::Wrong };
        let (nonce, server_nonce) = match self.asked_of(&keys, &id) {
            Ok(asked) => asked,
            Err(why) => return why,
        };
        let Some(proof) = keys.device_proof(&nonce, &server_nonce, &id) else { return Redeemed::Lies };
        let body = InviteProof {
            find: keys.find(),
            nonce: nonce.hex(),
            server_nonce,
            proof,
            device: device::name().to_owned(),
            platform: device::platform(tv).to_owned(),
        };
        self.token = None;
        match self.attempt(async |client| client.answer_invite(&body).await) {
            Ok(signed_in) => {
                self.keep(signed_in);
                Redeemed::SignedIn
            }
            // It knew the code a moment ago.
            Err(failed) => match redeem_failed(&failed) {
                Redeemed::Wrong => Redeemed::Used,
                other => other,
            },
        }
    }

    /// The accounts another device can be signed in as from here: this person's own, and the kids' and guest accounts they
    /// look after. The server answers with only those, and with everyone to an administrator, who still can't let a
    /// device in as another adult.
    pub fn looks_after(&self) -> Result<Vec<Account>, String> {
        let mut list = self.call(async |client| client.list_accounts().await)?.accounts;
        list.retain(|account| {
            self.account.as_deref() == Some(account.id.as_str()) || matches!(account.role, Role::Kids | Role::Guest)
        });
        // One's own is first, and the others stay in the server's order.
        list.sort_by_key(|account| self.account.as_deref() != Some(account.id.as_str()));
        Ok(list)
    }

    /// Makes a code that signs another device in as this account, or as `whom` it looks after.
    pub fn make_code(&self, whom: Option<String>) -> Result<DeviceInvite, Answered> {
        let made = self.attempt(async |client| client.invite_device(&NewDeviceInvite { account_id: whom }).await);
        made.map_err(|failed| refused(&failed))
    }

    /// Which device a code made here signed in, once one did. `Err(true)` when the code is over with no device.
    pub fn code_used(&self, invite: &str) -> Result<Option<String>, bool> {
        let state = self.attempt(async |client| client.get_device_invite(invite).await);
        state.map(|state| state.used_by).map_err(|failed| failed.status == 404)
    }

    /// Takes a code made here back, so that nobody can use it any more.
    pub fn cancel_code(&self, invite: &str) {
        if let Err(why) = self.call(async |client| client.cancel_device_invite(invite).await) {
            log::info!("A code wasn't taken back, and ends by itself: {why}");
        }
    }

    /// Which device is showing a code, before approving it.
    pub fn find_code(&self, code: &str) -> Result<PairingRequest, String> {
        let body = PairingCode { code: code.to_owned() };
        self.call(async |client| client.find_pairing(&body).await)
    }

    /// Approves the device that showed a code, or refuses it. Approved, it is signed in as this account, or as `whom` it
    /// looks after.
    pub fn answer_code(
        &self,
        request: &str,
        code: &str,
        pin: Option<String>,
        approve: bool,
        whom: Option<String>,
    ) -> Answered {
        let body = PairingAnswer { code: code.to_owned(), pin, approve, account_id: whom };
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
                    .take(LARGEST_LOGO + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|error| error.to_string())?;
                if bytes.len() as u64 > LARGEST_LOGO {
                    return Err("The server's logo is larger than 256 KB.".to_owned());
                }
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
