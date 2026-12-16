//! The server, over HTTP. The calls come from `witty-client-api`; this carries them, in the background threads' time.

use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use ureq::Agent;
use ureq::http::{Request, Response};
use witty_client_api::types::{
    Credentials, FormFactor, NewPairing, Pairing, PairingClaim, Playback, PlaybackRequest, ProgressInput, ScreenRequest,
};
use witty_client_api::{Client, Error, Secret, Transport};

use crate::device;

/// Answers are small, and so are pictures at the sizes asked for. This stops a broken server from filling the memory.
const LARGEST: u64 = 24 * 1024 * 1024;
const PRODUCT: &str = "WittyMediaServer";

/// Carries requests to one server, and to no other.
struct Http {
    agent: Agent,
    server: Arc<str>,
}

impl Transport for Http {
    type Error = ureq::Error;

    async fn send(&self, request: Request<Bytes>) -> Result<Response<Bytes>, ureq::Error> {
        let (mut parts, body) = request.into_parts();
        parts.uri = format!("{}{}", self.server, parts.uri).parse().map_err(ureq::http::Error::from)?;
        let answer = self.agent.run(Request::from_parts(parts, &body[..]))?;
        let (parts, body) = answer.into_parts();
        let mut bytes = Vec::new();
        body.into_reader().take(LARGEST).read_to_end(&mut bytes)?;
        Ok(Response::from_parts(parts, bytes.into()))
    }
}

#[derive(Clone)]
pub struct Api {
    agent: Agent,
    server: Arc<str>,
    token: Option<Secret>,
}

/// What kind of page to ask for, and for which window.
#[derive(Clone, Copy)]
pub struct Window {
    pub form: FormFactor,
    pub size: (f32, f32),
    pub scale: f32,
}

impl Api {
    pub fn new(server: String) -> Self {
        #[expect(deprecated, reason = "the replacement needs CMake for every target")]
        let tls = rustls::crypto::ring::default_provider();
        // Only the first call can set it, and they'd all set the same one.
        let _ = tls.install_default();
        let agent = Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(8)))
            .timeout_global(Some(Duration::from_secs(30)))
            // A redirect could take the sign-in somewhere else.
            .max_redirects(0)
            .http_status_as_error(false)
            .user_agent(concat!("WittyMediaClient/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        Self { agent, server: server.into(), token: None }
    }

    /// Makes a call, and puts what went wrong in words for the screen.
    fn call<A>(&self, work: impl AsyncFnOnce(Client<Http>) -> Result<A, Error>) -> Result<A, String> {
        let client = Client::new(Http { agent: self.agent.clone(), server: self.server.clone() });
        let client = match &self.token {
            Some(token) => client.with_token(token.clone()),
            None => client,
        };
        pollster::block_on(work(client)).map_err(|error| match error {
            Error::Problem(problem) => match (problem.detail, problem.fix) {
                (Some(detail), Some(fix)) => format!("{detail} {fix}"),
                (Some(words), None) | (None, Some(words)) => words,
                (None, None) => problem.title,
            },
            Error::Transport(error) => {
                log::warn!("No answer from the server: {error}");
                "The server didn't answer. Check that it's on and that you're on the same network.".into()
            }
            Error::Contract(error) => {
                log::warn!("An answer that can't be read: {error}");
                "The server's answer can't be read. The server or this app may need an update.".into()
            }
        })
    }

    /// Checks that it's a server this app works with, and is ready.
    pub fn check(&self) -> Result<(), String> {
        let found = self.call(async |client| client.get_server().await).ok().filter(|found| found.product == PRODUCT);
        match found {
            Some(found) if found.setup_required => {
                Err("That server isn't set up yet. Finish setting it up in a browser first.".into())
            }
            Some(_) => Ok(()),
            None => Err(format!(
                "No {PRODUCT} this app works with answered at {}. Check the address, and that the server is on and up to \
                 date.",
                self.server
            )),
        }
    }

    pub fn sign_in(&mut self, name: &str, password: &str) -> Result<(), String> {
        let body =
            Credentials { name: name.to_owned(), password: Secret::new(password), device: device::name().to_owned() };
        self.token = Some(self.call(async |client| client.create_session(&body).await)?.token);
        Ok(())
    }

    /// Asks for a code that signs this device in once someone approves it.
    pub fn pair(&self, tv: bool) -> Result<Pairing, String> {
        let body = NewPairing { device: device::name().to_owned(), platform: device::platform(tv).to_owned() };
        self.call(async |client| client.start_pairing(&body).await)
    }

    /// Whether the code was approved. If so, this is signed in now.
    pub fn claim(&mut self, pairing: &Pairing) -> Result<bool, String> {
        let body = PairingClaim { secret: pairing.secret.clone() };
        let state = self.call(async |client| client.claim_pairing(&pairing.id, &body).await)?;
        self.token = state.signed_in.filter(|_| state.approved).map(|signed_in| signed_in.token);
        Ok(self.token.is_some())
    }

    pub fn home(&self, window: Window) -> Result<Bytes, String> {
        let body = ScreenRequest {
            platform: device::platform(window.form == FormFactor::Tv).to_owned(),
            form_factor: window.form,
            width: window.size.0.round() as i32,
            height: window.size.1.round() as i32,
            scale_percent: (window.scale * 100.0).round() as i32,
            locale: "en-GB".into(),
            capabilities: None,
            native_views: None,
        };
        self.call(async |client| client.render_screen("home", &body).await)
    }

    /// Asks to play a title. Its address comes back whole.
    pub fn play(&self, item: &str, resume: bool) -> Result<Playback, String> {
        let body = PlaybackRequest {
            device: device::plays(),
            position_ms: (!resume).then_some(0),
            max_bitrate_kbps: None,
            audio_track: None,
            subtitle_track: None,
        };
        let mut playback = self.call(async |client| client.start_playback(item, &body).await)?;
        playback.url = Secret::new(self.url(playback.url.expose()));
        Ok(playback)
    }

    pub fn stop(&self, playback: &str) -> Result<(), String> {
        self.call(async |client| client.stop_playback(playback).await)
    }

    pub fn progress(&self, item: &str, position: f64) -> Result<(), String> {
        let body = ProgressInput { position_ms: (position * 1000.0) as i64, watched: None };
        self.call(async |client| client.save_progress(item, &body).await)
    }

    /// What is at an address the server's page gives: a picture, or more of the page.
    pub fn fetch(&self, path: &str) -> Result<Vec<u8>, String> {
        let mut request = self.agent.get(self.url(path));
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {}", token.expose()));
        }
        let answer = request.call().map_err(|error| error.to_string())?;
        if !answer.status().is_success() {
            return Err(answer.status().to_string());
        }
        let mut bytes = Vec::new();
        answer.into_body().into_reader().take(LARGEST).read_to_end(&mut bytes).map_err(|error| error.to_string())?;
        Ok(bytes)
    }

    /// Only ever this server's: an address in a page can't send the sign-in anywhere else.
    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.server, path.trim_start_matches('/'))
    }
}
