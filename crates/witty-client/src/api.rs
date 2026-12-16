//! The few calls the first slice needs. `witty-client-api`, generated from the server's OpenAPI, replaces this.

use std::io::Read;
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use ureq::Agent;
use ureq::http::{Response, StatusCode};

/// Pictures are small at the sizes asked for; this stops a broken server from filling the memory.
const LARGEST: u64 = 24 * 1024 * 1024;

#[derive(Clone)]
pub struct Api {
    agent: Agent,
    server: String,
    token: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playback {
    /// Made whole by [`Api::playback`].
    pub url: String,
    #[serde(default)]
    pub start_at_sec: f64,
    /// Added to the player's time to get the time in the film.
    #[serde(default)]
    pub time_offset_sec: f64,
    pub duration_sec: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Capabilities {
    #[serde(default)]
    server: String,
    #[serde(default)]
    api_versions: Vec<u32>,
    #[serde(default)]
    setup_required: bool,
}

#[derive(Deserialize)]
struct SignedIn {
    token: String,
}

impl Api {
    pub fn new(server: String) -> Self {
        #[expect(deprecated, reason = "the replacement needs CMake for every target; witty-client-api decides this")]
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
        Self { agent, server, token: None }
    }

    /// Checks that it's a server this app works with.
    pub fn check(&self) -> Result<(), String> {
        let found: Capabilities = self.get("/api/v1/capabilities").map_err(|_| self.no_answer())?;
        if found.server != "WittyMediaServer" {
            return Err(self.no_answer());
        }
        if found.setup_required {
            return Err("That server isn't set up yet. Finish setting it up in a browser first.".into());
        }
        if !found.api_versions.contains(&1) {
            return Err("This server needs a newer version of the app.".into());
        }
        Ok(())
    }

    fn no_answer(&self) -> String {
        format!("No WittyMediaServer answered at {}. Check the address, and that the server is on.", self.server)
    }

    pub fn sign_in(&mut self, name: &str, password: &str) -> Result<(), String> {
        let body = json!({"name": name, "password": password, "device": "WittyMediaClient"});
        let answer: SignedIn = self.post("/api/v1/login", &body)?;
        self.token = Some(answer.token);
        Ok(())
    }

    pub fn home(&self, form: &str, (width, height): (f32, f32)) -> Result<String, String> {
        let platform = if form == "tv" { "androidtv" } else { "desktop" };
        let path = format!("/api/v1/sdui/pages/home?platform={platform}&formFactor={form}");
        let path = if form == "tv" { path } else { format!("{path}&viewport={width:.0}x{height:.0}") };
        let mut answer = self.send(self.agent.get(self.url(&path)))?;
        answer.body_mut().read_to_string().map_err(|error| error.to_string())
    }

    pub fn playback(&self, item: &str, resume: bool) -> Result<Playback, String> {
        let mut body = json!({"profile": "appletv"});
        if !resume {
            body["startSec"] = json!(0);
        }
        let mut playback: Playback = self.post(&format!("/api/v1/items/{}/playback", plain(item)?), &body)?;
        playback.url = self.url(&playback.url);
        Ok(playback)
    }

    pub fn progress(&self, item: &str, position: f64, duration: Option<f64>) -> Result<(), String> {
        let body = json!({"position": position, "duration": duration.unwrap_or(0.0)});
        self.post::<Value>(&format!("/api/v1/items/{}/progress", plain(item)?), &body).map(drop)
    }

    pub fn picture(&self, path: &str) -> Result<Vec<u8>, String> {
        let mut answer = self.send(self.agent.get(self.url(path)))?;
        let mut bytes = Vec::new();
        answer.body_mut().as_reader().take(LARGEST).read_to_end(&mut bytes).map_err(|error| error.to_string())?;
        Ok(bytes)
    }

    /// Only ever this server's: an address in a page can't send the sign-in anywhere else.
    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.server, path.trim_start_matches('/'))
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        read(self.send(self.agent.get(self.url(path)))?)
    }

    fn post<T: DeserializeOwned>(&self, path: &str, body: &Value) -> Result<T, String> {
        let mut request = self.agent.post(self.url(path));
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        read(judge(request.send_json(body).map_err(|error| self.explain(&error))?)?)
    }

    fn send(&self, mut request: ureq::RequestBuilder<ureq::typestate::WithoutBody>) -> Result<Answer, String> {
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        judge(request.call().map_err(|error| self.explain(&error))?)
    }

    fn explain(&self, error: &ureq::Error) -> String {
        log::warn!("No answer from the server: {error}");
        "The server didn't answer. Check that it's on and that you're on the same network.".into()
    }
}

type Answer = Response<ureq::Body>;

/// An item's ID goes into an address, so it may only be what IDs are made of.
fn plain(item: &str) -> Result<&str, String> {
    let ok = !item.is_empty() && item.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    ok.then_some(item).ok_or_else(|| "That title can't be opened.".into())
}

fn read<T: DeserializeOwned>(mut answer: Answer) -> Result<T, String> {
    answer.body_mut().read_json().map_err(|error| {
        log::warn!("An answer that can't be read: {error}");
        "The server's answer can't be read. It may need an update.".into()
    })
}

fn judge(mut answer: Answer) -> Result<Answer, String> {
    if answer.status().is_success() {
        return Ok(answer);
    }
    let said: Option<Value> = answer.body_mut().read_json().ok();
    Err(match said.as_ref().and_then(|said| said["error"].as_str()) {
        Some(words) => words.to_owned(),
        None if answer.status() == StatusCode::UNAUTHORIZED => "Sign in again.".into(),
        None => format!("The server had a problem ({}).", answer.status().as_u16()),
    })
}
