//! The server, over HTTP. The calls come from `witty-client-api`; this carries them, in the background threads' time.

use std::io::Read;

use crate::range::RangeSource;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bytes::Bytes;
use ureq::http::{HeaderValue, Request, Response, Uri};
use ureq::middleware::{Middleware, MiddlewareNext};
use ureq::unversioned::transport::DefaultConnector;
use ureq::{Agent, Body, SendBody};
use witty_client_api::types::{
    CommandRequest, Credentials, FolderListing, FormFactor, GetPagePersonalQuery, GetPictureQuery, GetThemeFileQuery,
    GetThemeQuery, ItemKind, Limits, ListFolderQuery, NewPairing, NextUp, Pairing, PairingClaim, PersonalChange,
    PersonalFor, Playback, PlaybackRequest, PreviewLookQuery, Problem, Profile, ProfileSwitch, ProgressInput, Queue,
    ResetPagePersonalQuery, Role, SavePagePersonalQuery, ScreenParams, ScreenRequest, ServerInfo,
};
use witty_client_api::{Client, Error, Secret, Transport};
use witty_screens::{Document, Menu, Personal};

pub use modroutes::ModuleRoutes;
pub use views::{Operation, ViewInfo};

use crate::command::Answer;
use crate::connect::guard::AtHome;
use crate::connect::reach;
use crate::device;
use crate::looks::{Sample, Trial};
use crate::router::Target;
use crate::system::conditions::{self, Conditions as _};

pub(crate) mod away;
/// Kilobits a second asked for at most on a connection that is counted, or saves data.
const METERED_KBPS: i32 = 8000;

/// What the connection allows. Asks the system, so only from a thread of work.
fn metered_most() -> Option<i32> {
    (conditions::here().read().metered == Some(true)).then_some(METERED_KBPS)
}

mod connect;
mod drawn;
pub mod extras;
pub(crate) mod games;
mod livetv;
mod modroutes;
pub mod music;
mod notes;
mod ops;
pub mod pages;
mod party;
mod people;
mod photos;
mod playing;
mod queue;
mod streams;
mod style;
pub use streams::PlayAsk;
mod filters;
mod reading;
mod remote;
mod search;
mod sharing;
mod sheets;
mod tasks;
mod television;
mod views;

pub use drawn::filter_of;

pub use connect::{Answered, Logo, Redeemed};
pub use livetv::Set;
pub use reading::{Closed, level};
pub use search::Kinds;
pub use sharing::What;
pub use sheets::Loaded;

/// Answers are small, and so are pictures at the sizes asked for. This stops a broken server from filling the memory.
const LARGEST: u64 = 24 * 1024 * 1024;

/// The device's time zone, for the server alone, so it can say times as they are where the person is. The app knows no
/// 12 or 24 hour setting of the device, so `X-Witty-Clock` is left out.
struct Here(Option<Uri>);

impl Here {
    fn new(server: &str) -> Self {
        Self(server.parse().ok())
    }

    fn is_server(&self, asked: &Uri) -> bool {
        self.0
            .as_ref()
            .is_some_and(|server| server.scheme() == asked.scheme() && server.authority() == asked.authority())
    }
}

impl Middleware for Here {
    fn handle(&self, mut request: Request<SendBody>, next: MiddlewareNext) -> Result<Response<Body>, ureq::Error> {
        if self.is_server(request.uri())
            && let Some(zone) = jiff::tz::TimeZone::system().iana_name()
            && let Ok(zone) = HeaderValue::from_str(zone)
        {
            request.headers_mut().insert("x-witty-time-zone", zone);
        }
        next.handle(request)
    }
}

/// Carries requests to one server, and to no other.
pub(crate) struct Http {
    agent: Agent,
    server: Arc<str>,
    /// How long a call may take, when it isn't as long as any other.
    limit: Option<Duration>,
}

impl Transport for Http {
    type Error = ureq::Error;

    async fn send(&self, request: Request<Bytes>) -> Result<Response<Bytes>, ureq::Error> {
        let (mut parts, body) = request.into_parts();
        parts.uri = format!("{}{}", self.server, parts.uri).parse().map_err(ureq::http::Error::from)?;
        let mut request = Request::from_parts(parts, &body[..]);
        if let Some(limit) = self.limit {
            request = self.agent.configure_request(request).timeout_global(Some(limit)).build();
        }
        let answer = self.agent.run(request)?;
        let (parts, body) = answer.into_parts();
        let mut bytes = Vec::new();
        body.into_reader().take(LARGEST).read_to_end(&mut bytes)?;
        Ok(Response::from_parts(parts, bytes.into()))
    }
}

#[derive(Clone)]
pub struct Api {
    agent: Agent,
    /// For the live stream: it's quiet for long, and no call's time limit fits it.
    stream: Agent,
    server: Arc<str>,
    token: Option<Secret>,
    /// The account's name, once it's known.
    name: Option<String>,
    /// The account's id, once it's known.
    account: Option<String>,
    /// Whether the account runs the server, once that's known.
    /// What the account is; nothing until the server has said it.
    role: Option<Role>,
    /// Set when the server says the sign-in is over, by any call of this or a copy of it.
    ended: Arc<AtomicBool>,
    /// What the server said it is when it was checked: its identity and its name.
    identity: Arc<std::sync::OnceLock<(String, String)>>,
    /// The code and the words of the last title the server wouldn't start.
    refusal: Arc<std::sync::Mutex<Option<(String, String)>>>,
    /// The profile's content filters, as last read.
    filters: Arc<std::sync::Mutex<crate::video::filters::Rules>>,
}

/// What the server says when an account signs in with a code as well, and when the code isn't right.
const CODE_NEEDED: &str = "code_needed";
const CODE_WRONG: &str = "code_wrong";

/// The code of a call that ran out of its time.
pub(crate) const OUT_OF_TIME: &str = "timeout";

/// How long the live stream may be silent. The server sends a line every 30 seconds.
const SILENCE: Duration = Duration::from_secs(46);

/// What came of asking for the live stream.
pub enum Stream {
    Open(Box<dyn Read + Send>),
    /// The server says the sign-in is over.
    SignedOut,
    Failed(String),
}

/// What kind of page to ask for, and for which window.
#[derive(Clone, Copy)]
pub struct Window {
    pub form: FormFactor,
    pub size: (f32, f32),
    pub scale: f32,
    /// Whether the window can show a module's own view in a web view.
    pub views: bool,
}

impl Api {
    pub fn new(server: String) -> Self {
        #[expect(deprecated, reason = "the replacement needs CMake for every target")]
        let tls = rustls::crypto::ring::default_provider();
        // Only the first call can set it, and they'd all set the same one.
        let _ = tls.install_default();
        // Plain HTTP only goes to a server at home, which no proxy stands before: with one, the name would be looked up
        // somewhere this app can't check.
        let proxy = if server.starts_with("http://") { None } else { ureq::Proxy::try_from_env() };
        let config = || {
            Agent::config_builder()
                .proxy(proxy.clone())
                .timeout_connect(Some(Duration::from_secs(8)))
                // A redirect could take the sign-in somewhere else.
                .max_redirects(0)
                .http_status_as_error(false)
                .user_agent(crate::built::USER_AGENT)
                // Before the way there, so the address is still the server's own.
                .middleware(Here::new(&server))
                .middleware(witty_player::way::ByWay)
        };
        let agent = |config| Agent::with_parts(config, DefaultConnector::default(), AtHome::default());
        let stream = agent(config().timeout_per_read(Some(SILENCE)).build());
        let agent = agent(config().timeout_global(Some(Duration::from_secs(30))).build());
        Self {
            agent,
            stream,
            server: server.into(),
            token: None,
            name: None,
            account: None,
            role: None,
            ended: Arc::default(),
            identity: Arc::default(),
            refusal: Arc::default(),
            filters: Arc::default(),
        }
    }

    /// A server and a sign-in kept from before. Whether it still holds is for [`Api::me`] to find out.
    pub fn resume(server: String, name: String, token: Secret) -> Self {
        let mut api = Self::new(server);
        api.token = Some(token);
        api.name = Some(name);
        api
    }

    /// The same sign-in, for work that may go on after it ended: being refused then ends nobody's.
    pub fn apart(&self) -> Self {
        Self { ended: Arc::default(), ..self.clone() }
    }

    /// The same server with nobody signed in, for somebody who signs in beside this one for a moment.
    pub fn beside(&self) -> Self {
        Self { token: None, name: None, account: None, role: None, filters: Arc::default(), ..self.apart() }
    }

    pub fn server(&self) -> &str {
        &self.server
    }

    /// The identity and name the server gave when it was checked, if it was.
    pub fn identity(&self) -> Option<&(String, String)> {
        self.identity.get()
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The account's id, once it's known.
    pub fn account(&self) -> Option<&str> {
        self.account.as_deref()
    }

    pub fn token(&self) -> Option<&Secret> {
        self.token.as_ref()
    }

    /// Whether the account runs the server, which can arrange a page for everyone.
    pub fn admin(&self) -> bool {
        self.role == Some(Role::Admin)
    }

    /// Whether this is known to be a grown-up's account, which nobody keeps from signing out.
    pub fn grown_up(&self) -> bool {
        matches!(self.role, Some(Role::Admin | Role::Adult))
    }

    /// Whether the server has said that this sign-in is over.
    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Relaxed)
    }

    /// Makes a call, and puts what went wrong in words for the screen.
    pub(crate) fn call<A>(&self, work: impl AsyncFnOnce(Client<Http>) -> Result<A, Error>) -> Result<A, String> {
        self.attempt(work).map_err(|failed| failed.words)
    }

    /// Makes a call, and keeps what the server said about why it failed, for the few calls that go on by it.
    pub(crate) fn attempt<A>(&self, work: impl AsyncFnOnce(Client<Http>) -> Result<A, Error>) -> Result<A, Failed> {
        let client = Client::new(Http { agent: self.agent.clone(), server: self.server.clone(), limit: None });
        let client = match &self.token {
            Some(token) => client.with_token(token.clone()),
            None => client,
        };
        pollster::block_on(work(client)).map_err(|error| self.failed(error))
    }

    /// [`Api::attempt`] with a time limit of its own. A call that runs out of it is [`OUT_OF_TIME`].
    pub(crate) fn attempt_within<A>(
        &self,
        limit: Duration,
        work: impl AsyncFnOnce(Client<Http>) -> Result<A, Error>,
    ) -> Result<A, Failed> {
        let client = Client::new(Http { agent: self.agent.clone(), server: self.server.clone(), limit: Some(limit) });
        let client = match &self.token {
            Some(token) => client.with_token(token.clone()),
            None => client,
        };
        pollster::block_on(work(client)).map_err(|error| {
            let late = matches!(&error, Error::Transport(why)
                if matches!(why.downcast_ref::<ureq::Error>(), Some(ureq::Error::Timeout(_))));
            let mut failed = self.failed(error);
            if late {
                failed.code = OUT_OF_TIME.into();
            }
            failed
        })
    }

    fn failed(&self, error: Error) -> Failed {
        match error {
            Error::Problem(problem) => {
                // Moving to a profile that wants a code as well says so with a 401 too, and ends nothing.
                if problem.status == 401 && problem.code != CODE_NEEDED && self.token.is_some() {
                    self.ended.store(true, Ordering::Relaxed);
                }
                Failed {
                    words: says(&problem),
                    status: problem.status,
                    code: problem.code,
                    field: problem.field,
                    current: problem.current.map(Box::new),
                }
            }
            Error::Transport(error) => {
                log::warn!("No answer from the server: {error}");
                let words = match error.downcast_ref::<ureq::Error>() {
                    Some(error) => reach::silent(error, &self.server),
                    None => {
                        "The server didn't answer. Check that it's on and that you're on the same network.".to_owned()
                    }
                };
                Failed { words, status: 0, code: String::new(), field: None, current: None }
            }
            Error::Contract(error) => {
                log::warn!("An answer that can't be read: {error}");
                let words = "The server's answer can't be read. The server or this app may need an update.";
                Failed { words: words.into(), status: 0, code: String::new(), field: None, current: None }
            }
        }
    }

    /// Signs in. No password signs in with a tap, which the server allows only for a profile it lists as having none.
    /// An account with two-factor sign-in answers that a code is needed, and again with the code.
    pub fn sign_in(&mut self, name: &str, password: Option<&str>, code: Option<&str>) -> Result<SignIn, String> {
        let body = Credentials {
            name: name.to_owned(),
            password: password.map(Secret::new),
            code: code.map(str::to_owned),
            device: device::name().to_owned(),
        };
        match self.attempt(async |client| client.create_session(&body).await) {
            Ok(signed_in) => {
                self.keep(signed_in);
                Ok(SignIn::Done)
            }
            Err(Failed { status: 401, code, .. }) if code == CODE_NEEDED => Ok(SignIn::CodeNeeded),
            Err(Failed { status: 403, code, .. }) if code == CODE_WRONG => Ok(SignIn::CodeWrong),
            Err(failed) => Err(failed.words),
        }
    }

    fn keep(&mut self, signed_in: witty_client_api::types::SignedIn) {
        self.role = Some(signed_in.account.role);
        self.token = Some(signed_in.token);
        self.name = Some(signed_in.account.name);
        self.account = Some(signed_in.account.id);
    }

    /// The profiles the server offers to pick from ("Who's watching?"), and whether it shows them here at all.
    pub fn profiles(&self) -> Result<(bool, Vec<Profile>), String> {
        let list = self.call(async |client| client.list_profiles().await)?;
        Ok((list.shown, list.profiles))
    }

    /// Moves this device to another profile, which ends this sign-in. A profile that is being left may want the
    /// parents' PIN first, and one that signs in with two factors its code.
    pub fn switch(
        &mut self,
        name: &str,
        password: Option<&str>,
        pin: Option<&str>,
        code: Option<&str>,
    ) -> Result<Switch, String> {
        let body = ProfileSwitch {
            name: name.to_owned(),
            password: password.map(Secret::new),
            device: device::name().to_owned(),
            parents_pin: pin.map(Secret::new),
            code: code.map(str::to_owned),
        };
        // A wrong password or PIN leaves this device signed in as it was.
        match self.attempt(async |client| client.switch_profile(&body).await) {
            Ok(signed_in) => {
                self.keep(signed_in);
                Ok(Switch::Done)
            }
            Err(Failed { status: 403, code, .. }) if code == "parents_pin" => Ok(Switch::PinNeeded),
            Err(Failed { status: 401, code, .. }) if code == CODE_NEEDED => Ok(Switch::CodeNeeded),
            Err(Failed { status: 403, code, .. }) if code == CODE_WRONG => Ok(Switch::CodeWrong),
            Err(failed) => Err(failed.words),
        }
    }

    /// Whether the sign-in still holds: the server answers for the account it's for.
    pub fn me(&mut self) -> Result<(), String> {
        let account = self.call(async |client| client.get_me().await)?;
        self.role = Some(account.role);
        self.account = Some(account.id);
        Ok(())
    }

    /// Whether leaving this account takes the parents' PIN, so that this device offers to switch to another profile
    /// and not to sign out. Not knowing counts as yes, but for a grown-up.
    pub fn kept_on_device(&self) -> bool {
        !self.grown_up()
            && self
                .limits()
                .map_err(|failed| log::warn!("The limits of this account weren't had: {}", failed.words))
                .map_or(true, |limits| limits.kept_on_device != Some(false))
    }

    /// What this account is limited to, by what `GET /me/limits` says that it may do.
    pub(crate) fn limits(&self) -> Result<Limits, Failed> {
        self.mine().map(|mine| mine.as_limits())
    }

    /// Ends this sign-in on the server.
    pub fn sign_out(&self) -> Result<Left, String> {
        match self.attempt(async |client| client.delete_session("current").await) {
            Ok(()) => Ok(Left::Done),
            Err(Failed { status: 403, code, .. }) if code == "parents_pin" => Ok(Left::PinNeeded),
            Err(failed) => Err(failed.words),
        }
    }

    /// Asks for the live stream, from after the last event seen.
    pub fn events(&self, last: Option<&str>) -> Stream {
        match self.call(async |client| client.stream_events_path()) {
            Ok(path) => self.open_stream(&path, last),
            Err(error) => Stream::Failed(error),
        }
    }

    /// Opens a stream that is quiet for long, from after the last event seen where it can be.
    fn open_stream(&self, path: &str, last: Option<&str>) -> Stream {
        let Some(token) = &self.token else { return Stream::Failed("no sign-in".into()) };
        let mut request = self.stream.get(self.url(path)).header("Authorization", format!("Bearer {}", token.expose()));
        if let Some(last) = last {
            request = request.header("Last-Event-ID", last);
        }
        match request.call() {
            Ok(answer) if answer.status() == 401 => Stream::SignedOut,
            Ok(answer) if answer.status().is_success() => Stream::Open(Box::new(answer.into_body().into_reader())),
            Ok(answer) => Stream::Failed(answer.status().to_string()),
            Err(error) => Stream::Failed(error.to_string()),
        }
    }

    /// A file that can be read in pieces, as the visualizer follows the music: `url` is a whole address, as playback gives it.
    /// Opening it asks for the first bytes, to learn whether the server does ranges and how long the file is.
    pub fn ranged(&self, url: &str) -> Result<RangeSource, String> {
        RangeSource::open(self.stream.clone(), url.to_owned())
    }

    /// Asks for a code that signs this device in once someone approves it.
    pub fn pair(&self, tv: bool) -> Result<Pairing, String> {
        let body = NewPairing { device: device::name().to_owned(), platform: device::platform(tv).to_owned() };
        self.call(async |client| client.start_pairing(&body).await)
    }

    /// Whether the code was approved. If so, this is signed in now; if not, the PIN to show beside the code, if any.
    pub(crate) fn claim(&mut self, pairing: &Pairing) -> Result<(bool, Option<String>), Failed> {
        let body = PairingClaim { secret: pairing.secret.clone() };
        let state = self.attempt(async |client| client.claim_pairing(&pairing.id, &body).await)?;
        let signed_in = state.signed_in.filter(|_| state.approved);
        self.role = signed_in.as_ref().map(|signed_in| signed_in.account.role);
        self.name = signed_in.as_ref().map(|signed_in| signed_in.account.name.clone());
        self.account = signed_in.as_ref().map(|signed_in| signed_in.account.id.clone());
        self.token = signed_in.map(|signed_in| signed_in.token);
        Ok((self.token.is_some(), state.pin))
    }

    /// What is asked of the server for a page or the menu, in this window.
    fn asking(window: Window, params: Option<ScreenParams>) -> ScreenRequest {
        ScreenRequest {
            platform: device::platform(window.form == FormFactor::Tv).to_owned(),
            form_factor: window.form,
            width: window.size.0.round() as i32,
            height: window.size.1.round() as i32,
            scale_percent: (window.scale * 100.0).round() as i32,
            locale: "en-GB".into(),
            // The visualizer is drawn with the GPU, or as plain bars without one, so every window can show it.
            capabilities: Some(if window.views {
                vec!["visualizer".into(), "moduleViews".into()]
            } else {
                vec!["visualizer".into()]
            }),
            native_views: Some(vec![crate::app::covers::VIEW.into()]),
            params,
        }
    }

    /// A page, for this window. Home is `home`; the others are what [`crate::router`] says a route is.
    fn try_screen(&self, target: &Target, window: Window) -> Result<Bytes, Failed> {
        let mut about = params(&target.params);
        // The page's tab, filters and search.
        for (name, value) in &target.query {
            let query = about.query.get_or_insert_default();
            if query.len() < 40 {
                query.insert(name.clone(), value.chars().take(300).collect::<String>().into());
            }
        }
        let params = Some(about).filter(|found| *found != ScreenParams::default());
        let body = Self::asking(window, params);
        self.attempt(async |client| client.render_screen(&target.page, &body).await)
    }

    /// The main menu, for this window.
    pub fn menu(&self, window: Window) -> Result<Bytes, String> {
        let body = Self::asking(window, None);
        self.call(async |client| client.render_menu(&body).await)
    }

    /// The theme in force for this person on this kind of device, as its `theme.json` with the server's colours and the
    /// person's own over it. `light`: which of the automatic theme's two looks this device's system asks for.
    pub fn theme(&self, form: FormFactor, light: bool) -> Result<(String, String), String> {
        let unread = || "The theme can't be read.".to_owned();
        let query = GetThemeQuery { form_factor: Some(form) };
        let path = self.call(async |client| client.get_theme_path(&query))?;
        let worn = crate::looks::worn(&self.read(&path)?, light).ok_or_else(unread)?;
        // Its typefaces are only told of by the theme itself.
        let path = self.call(async |client| client.get_theme_tokens_path(&worn.id))?;
        let mut theme: serde_json::Value = serde_json::from_slice(&self.read(&path)?).map_err(|_| unread())?;
        theme["colors"] = worn.tokens.into();
        Ok((worn.id, theme.to_string()))
    }

    /// A file of a theme's package.
    pub fn theme_file(&self, theme: &str, name: &str) -> Result<Vec<u8>, String> {
        let query = GetThemeFileQuery { name: name.to_owned() };
        let path = self.call(async |client| client.get_theme_file_path(theme, &query))?;
        Ok(self.read(&path)?.to_vec())
    }

    /// A look and theme on a made-up Home, as the server draws it for a window of this size.
    pub fn sample(&self, trial: &Trial) -> Result<Sample, String> {
        let side = |points: f32| Some(points.round().clamp(200.0, 8000.0) as i32);
        let query = PreviewLookQuery {
            look: trial.choice.look.clone(),
            theme: trial.choice.theme.clone(),
            form_factor: Some(trial.form),
            width: side(trial.size.0),
            height: side(trial.size.1),
        };
        let bytes = self.read(&self.call(async |client| client.preview_look_path(&query))?)?;
        #[derive(serde::Deserialize)]
        struct Preview {
            document: Document,
            menu: Menu,
        }
        let unread = |what: &str, error: serde_json::Error| {
            log::warn!("{what} can't be read: {error}");
            "The preview can't be shown.".to_owned()
        };
        let Preview { document, menu } =
            serde_json::from_slice(&bytes).map_err(|error| unread("The preview", error))?;
        let theme = trial.theme.as_deref().ok_or("The server named no theme.")?;
        let theme = crate::looks::drawn(theme, trial.light);
        let theme = self.read(&self.call(async |client| client.get_theme_tokens_path(theme))?)?;
        let theme = witty_screens::scene::Theme::from_json(&String::from_utf8_lossy(&theme))
            .map_err(|error| unread("The theme", error))?;
        Ok(Sample { document, menu, theme })
    }

    /// What the server calls itself, and how its name is drawn.
    pub fn server_info(&self) -> Result<ServerInfo, String> {
        self.call(async |client| client.get_server().await)
    }

    /// How a page is arranged now, for this person or for everyone. Nothing arranged is an empty one.
    pub fn personal(&self, screen: &str, scope: PersonalFor) -> Result<Personal, String> {
        let path = self.call(async |client| {
            client.get_page_personal_path(screen, &GetPagePersonalQuery { r#for: scope, form_factor: None })
        })?;
        let bytes = self.read(&path)?;
        serde_json::from_slice(&bytes).map_err(|error| {
            log::warn!("An arrangement that can't be read: {error}");
            "The server's answer can't be read. The server or this app may need an update.".to_owned()
        })
    }

    /// Arranges a page, for this person or for everyone. What's sent replaces what was kept.
    pub fn arrange(&self, screen: &str, scope: PersonalFor, personal: &Personal) -> Result<(), String> {
        let Ok(serde_json::Value::Object(personal)) = serde_json::to_value(personal) else {
            return Err("This arrangement can't be sent.".into());
        };
        let (query, body) = (SavePagePersonalQuery { r#for: scope, form_factor: None }, PersonalChange { personal });
        self.call(async |client| client.save_page_personal(screen, &query, &body).await)
    }

    /// Puts a page back as it was.
    pub fn put_back(&self, screen: &str, scope: PersonalFor) -> Result<(), String> {
        let query = ResetPagePersonalQuery { r#for: scope, form_factor: None };
        self.call(async |client| client.reset_page_personal(screen, &query).await)
    }

    /// For long transfers of files: it has no time limit of its own, only how long it may be silent.
    pub(crate) fn transfer_agent(&self) -> Agent {
        self.stream.clone()
    }

    /// Reads an address of the contract the generated calls only name, with the sign-in.
    fn read(&self, path: &str) -> Result<Bytes, String> {
        self.exchange(Request::get(path), Bytes::new())
    }

    /// Sends a body of JSON to an address the generated calls only name, with the sign-in.
    fn send_json(&self, method: &str, path: &str, body: &serde_json::Value) -> Result<Bytes, String> {
        let request = Request::builder().method(method).uri(path).header("Content-Type", "application/json");
        self.exchange(request, Bytes::from(body.to_string()))
    }

    fn exchange(&self, request: ureq::http::request::Builder, body: Bytes) -> Result<Bytes, String> {
        self.exchange_raw(request, body).map_err(|failed| failed.words)
    }

    /// A call with a time limit of its own. One that runs out is [`OUT_OF_TIME`].
    pub(crate) fn within(
        &self,
        limit: Duration,
        method: &str,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<Bytes, Failed> {
        let mut request = Request::builder().method(method).uri(path);
        if body.is_some() {
            request = request.header("Content-Type", "application/json");
        }
        let body = body.map(|body| Bytes::from(body.to_string())).unwrap_or_default();
        self.exchange_by(Some(limit), request, body).map(|(bytes, _)| bytes)
    }

    /// [`Api::exchange`], keeping what the server said about why it failed, for the calls that go on by it.
    pub(crate) fn exchange_raw(&self, request: ureq::http::request::Builder, body: Bytes) -> Result<Bytes, Failed> {
        self.exchange_by(None, request, body).map(|(bytes, _)| bytes)
    }

    /// [`Api::exchange_raw`], with the type of what came back (empty when the server named none).
    pub(crate) fn exchange_typed(
        &self,
        request: ureq::http::request::Builder,
        body: Bytes,
    ) -> Result<(Bytes, String), Failed> {
        self.exchange_by(None, request, body)
    }

    fn exchange_by(
        &self,
        limit: Option<Duration>,
        mut request: ureq::http::request::Builder,
        body: Bytes,
    ) -> Result<(Bytes, String), Failed> {
        request = request.header("Accept", "application/json, */*;q=0.1");
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {}", token.expose()));
        }
        let request = request.body(body).map_err(|error| Failed {
            words: error.to_string(),
            status: 0,
            code: String::new(),
            field: None,
            current: None,
        })?;
        let http = Http { agent: self.agent.clone(), server: self.server.clone(), limit };
        let answer = pollster::block_on(http.send(request)).map_err(|error| {
            let late = matches!(error, ureq::Error::Timeout(_));
            let mut failed = self.failed(Error::Transport(error.into()));
            if late {
                failed.code = OUT_OF_TIME.into();
            }
            failed
        })?;
        if answer.status().is_success() {
            let kind = answer
                .headers()
                .get("content-type")
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
                .to_owned();
            return Ok((answer.into_body(), kind));
        }
        match serde_json::from_slice::<Problem>(answer.body()) {
            Ok(problem) => Err(self.failed(Error::Problem(Box::new(problem)))),
            Err(_) => {
                let mut failed = self.failed(Error::Contract(format!("status {}", answer.status())));
                failed.status = i32::from(answer.status().as_u16());
                Err(failed)
            }
        }
    }

    /// Asks to play a title. Its address comes back whole.
    ///
    /// `want` is the quality and the 3D way the viewer asked for. `at_ms` asks to start there instead, as when it is
    /// the same title again at another quality.
    pub fn play(
        &self,
        item: &str,
        resume: bool,
        want: crate::video::Request,
        at_ms: Option<i64>,
    ) -> Result<Playback, String> {
        let mut body = Self::playing(resume);
        if let Some(at) = at_ms {
            body.position_ms = Some(at.max(0));
        }
        self.wanting(&mut body, want);
        // From away, or on a counted connection, it starts small. Whoever chose a quality gets that one.
        if body.quality.is_none() && body.max_bitrate_kbps.is_none() {
            body.max_bitrate_kbps =
                [witty_player::way::most(self.server()), metered_most()].into_iter().flatten().min();
        }
        // A relay may allow no taller picture than so many lines.
        if body.quality.is_none() {
            body.quality = witty_player::way::tallest(self.server()).map(|lines| format!("h{lines}"));
        }
        let mut asked = self.attempt(async |client| client.start_playback(item, &body).await);
        // What the server can't make as it is, it is asked once to convert.
        if body.force_transcode.is_none() && asked.as_ref().is_err_and(|failed| failed.code == UNPLAYABLE_CODE) {
            body.force_transcode = Some(true);
            asked = self.attempt(async |client| client.start_playback(item, &body).await);
        }
        *self.refusal.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
            asked.as_ref().err().map(|failed| (failed.code.clone(), failed.words.clone()));
        let mut playback = asked.map_err(|failed| match failed.code.as_str() {
            UNPLAYABLE_CODE => witty_player::UNPLAYABLE.to_owned(),
            _ => failed.words,
        })?;
        if let Some(next) = playback.next.as_mut().filter(|next| next.kind == ItemKind::Episode) {
            self.untell(next);
        }
        // The app does the filtering: a title with marked parts goes by the filters as they are now.
        if playback.has_video && playback.filters.as_ref().is_some_and(|marks| !marks.is_empty()) {
            let _ = self.preferences();
        }
        Ok(self.whole(playback))
    }

    fn refused_as(&self, code: &str) -> Option<String> {
        let refusal = self.refusal.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        refusal.as_ref().filter(|(said, _)| said == code).map(|(_, words)| words.clone())
    }

    /// The server's words, when the last title wasn't started because the day's episodes are used up.
    pub fn episodes_used_up(&self) -> Option<String> {
        self.refused_as("episode_limit")
    }

    /// The server's words, when it couldn't make a stream of the last title.
    pub fn unplayable_words(&self) -> Option<String> {
        self.refused_as(UNPLAYABLE_CODE)
    }

    /// After how many episodes played by themselves the account wants to be asked whether it is still watching.
    pub fn still_watching(&self) -> Result<i32, String> {
        Ok(self.preferences()?.still_watching)
    }

    /// An episode that comes next, as the account is to be told of it: the title itself is asked for, which the server
    /// answers without what it keeps from someone who hasn't started it. When that can't be had, neither its name nor
    /// its picture is shown.
    fn untell(&self, next: &mut NextUp) {
        match self.call(async |client| client.get_item(&next.item_id).await) {
            Ok(item) => {
                next.title = item.title;
                if item.pictures.is_none() {
                    next.picture = None;
                }
            }
            Err(_) => (next.title, next.picture) = ("Next episode".to_owned(), None),
        }
    }

    /// What is asked to play a title: where this device can play, and whether to go on from the kept place.
    pub(crate) fn playing(resume: bool) -> PlaybackRequest {
        PlaybackRequest {
            device: device::plays(),
            position_ms: (!resume).then_some(0),
            max_bitrate_kbps: None,
            audio_track: None,
            subtitle_track: None,
            audio_language: None,
            subtitle_language: None,
            force_transcode: None,
            burn_subtitles: None,
            video_track: None,
            collection: None,
            measured_kbps: None,
            streaming: None,
            quality: None,
            flatten3d: None,
            keep_styling: None,
        }
    }

    /// Asks for a title as the system's own player and a television over AirPlay can play it, from `at_ms`.
    pub fn play_for_airplay(&self, item: &str, at_ms: i64) -> Result<Playback, String> {
        let mut body = Self::playing(true);
        body.device = device::for_airplay();
        body.position_ms = Some(at_ms.max(0));
        let asked = self.attempt(async |client| client.start_playback(item, &body).await);
        asked.map(|playback| self.whole(playback)).map_err(|failed| failed.words)
    }

    /// A playback whose address is whole, to open as it is.
    fn whole(&self, mut playback: Playback) -> Playback {
        playback.url = Secret::new(self.url(playback.url.expose()));
        playback
    }

    /// Where a picture of the queue's is, as an address of this server for [`Api::fetch`].
    pub fn picture_url(&self, id: &str) -> Option<String> {
        // What a module plays gives its picture as an address already.
        if id.starts_with("/api/v2/") {
            return Some(id.to_owned());
        }
        let query = GetPictureQuery { w: Some(160), h: Some(160), strict: None };
        self.call(async |client| client.get_picture_path(id, &query)).ok()
    }

    /// Where one of the server's pictures is at a width, as an address for [`Api::fetch`].
    pub fn sized_picture(&self, id: &str, width: i32) -> Option<String> {
        if id.starts_with("/api/v2/") {
            return Some(id.to_owned());
        }
        let query = GetPictureQuery { w: Some(width), h: None, strict: None };
        self.call(async |client| client.get_picture_path(id, &query)).ok()
    }

    /// What a title is called, when nothing else says.
    pub fn title(&self, item: &str) -> Option<String> {
        self.call(async |client| client.get_item(item).await).ok().map(|item| item.title)
    }

    /// The picture that stands for a title, for the system's card of what plays.
    pub fn art(&self, item: &str) -> Option<String> {
        let pictures = self.call(async |client| client.get_item(item).await).ok()?.pictures?;
        pictures.poster.or(pictures.thumbnail).or(pictures.backdrop)
    }

    /// The series an episode is of: what its season is in. Nothing for a title that is not an episode.
    pub fn series(&self, item: &str) -> Option<String> {
        let own = self.call(async |client| client.get_item(item).await).ok()?;
        if own.kind != ItemKind::Episode {
            return None;
        }
        let season = own.parent_id?;
        let above = self.call(async |client| client.get_item(&season).await).ok().and_then(|season| season.parent_id);
        Some(above.unwrap_or(season))
    }

    pub fn stop(&self, playback: &str) -> Result<(), String> {
        self.call(async |client| client.stop_playback(playback, &Default::default()).await)
    }

    /// `paused` is said by a player, so the server knows of a pause at once; anything else that only keeps a place
    /// leaves it out.
    pub fn progress(&self, item: &str, position: f64, paused: Option<bool>) -> Result<(), String> {
        let body = ProgressInput { position_ms: (position * 1000.0) as i64, watched: None, paused, made_at: None };
        self.call(async |client| client.save_progress(item, &body).await)
    }

    /// What is in a folder of the server's computer, for an administrator picking one. No path: where to start from.
    pub fn folders(&self, path: &str) -> Result<FolderListing, String> {
        let query = ListFolderQuery { path: (!path.is_empty()).then(|| path.to_owned()), hidden: None, discs: None };
        self.call(async |client| client.list_folder(&query).await)
    }

    /// Sends a button's command to the server, which knows what it is. What it answers is what to do next.
    pub fn command(&self, op: &str, request: &CommandRequest) -> Result<Box<Answer>, Refused> {
        let sent = self.attempt(async |client| client.run_command(op, request).await);
        let refused = |failed: Failed| Refused {
            words: match failed.status {
                501 => "This server can't run that yet. It may need an update.".to_owned(),
                410 => "The file is no longer waiting on the server. Choose it again.".to_owned(),
                _ => failed.words,
            },
            status: failed.status,
            code: failed.code,
            control: failed
                .field
                .as_deref()
                .and_then(|at| at.rsplit('/').find(|part| !part.is_empty()))
                .map(str::to_owned),
        };
        let bytes = sent.map_err(refused)?;
        Answer::read(&bytes).map(Box::new).map_err(|words| Refused {
            words,
            status: 0,
            code: String::new(),
            control: None,
        })
    }

    /// The same, from a page. The server runs only what it offered on the page it sent last, so where that was another
    /// one, this one is asked for once more (`again`) and the command sent again.
    pub fn command_on(
        &self,
        again: Option<&(crate::router::Target, Window)>,
        op: &str,
        request: &CommandRequest,
    ) -> Result<Box<Answer>, Refused> {
        let sent = self.command(op, request);
        match (&sent, again) {
            (Err(refused), Some((target, window)))
                if refused.code == "not_offered" && target.page == request.screen =>
            {
                match self.screen_or_kept(None, target, *window) {
                    Ok(_) => self.command(op, request),
                    Err(_) => sent,
                }
            }
            _ => sent,
        }
    }

    /// What is at an address the server's page gives: a picture, or more of the page.
    pub fn fetch(&self, path: &str) -> Result<Vec<u8>, String> {
        let mut request = self.agent.get(self.url(path));
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {}", token.expose()));
        }
        let answer = request.call().map_err(|error| error.to_string())?;
        if answer.status() == 401 {
            self.ended.store(true, Ordering::Relaxed);
        }
        if !answer.status().is_success() {
            return Err(answer.status().to_string());
        }
        let mut bytes = Vec::new();
        answer.into_body().into_reader().take(LARGEST).read_to_end(&mut bytes).map_err(|error| error.to_string())?;
        Ok(bytes)
    }

    /// Sends what went wrong in the app to the server's log: `POST /api/v2/logs/client` (reportClientErrors). It is carried
    /// by hand, as the generated call doesn't give the wait, with the body the contract describes. The status
    /// it answered with, and the wait a 429 asked for (`Retry-After`, in seconds).
    pub(crate) fn post_client_log(
        &self,
        body: &serde_json::Value,
    ) -> Result<(u16, Option<std::time::Duration>), String> {
        let token = self.token.as_ref().ok_or("no sign-in")?;
        let bytes = serde_json::to_vec(body).map_err(|error| error.to_string())?;
        let answer = self
            .agent
            .post(self.url("/api/v2/logs/client"))
            .config()
            .http_status_as_error(false)
            .build()
            .header("Authorization", format!("Bearer {}", token.expose()))
            .header("Content-Type", "application/json")
            .send(&bytes[..])
            .map_err(|error| error.to_string())?;
        let wait = answer
            .headers()
            .get("Retry-After")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<u64>().ok())
            .map(std::time::Duration::from_secs);
        Ok((answer.status().as_u16(), wait))
    }

    pub(crate) fn url(&self, path: &str) -> String {
        format!("{}/{}", self.server, path.trim_start_matches('/'))
    }
}

/// The server's name for a stream it can't make.
const UNPLAYABLE_CODE: &str = "unplayable";

/// Makes a word safe to put in an address. A slash stays, as folders' names are paths.
pub(crate) fn encode(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for byte in word.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// What a server's complaint says, in words for the screen. A call it doesn't have yet is said plainly.
fn says(problem: &Problem) -> String {
    if problem.status == 501 {
        return "This server can't do that yet.".into();
    }
    match (&problem.detail, &problem.fix) {
        (Some(detail), Some(fix)) => format!("{detail} {fix}"),
        (Some(words), None) | (None, Some(words)) => words.clone(),
        (None, None) => problem.title.clone(),
    }
}

/// What a page is about, as the contract names it. What it has no name of its own for goes in `query`, which takes up
/// to 40 texts of 300 characters.
fn params(from: &[(&'static str, String)]) -> ScreenParams {
    let mut out = ScreenParams::default();
    for (name, value) in from {
        let place = match *name {
            "item" => &mut out.item,
            "show" => &mut out.show,
            "library" => &mut out.library,
            "collection" => &mut out.collection,
            "person" => &mut out.person,
            "album" => &mut out.album,
            "artist" => &mut out.artist,
            "name" => &mut out.name,
            "of" => &mut out.of,
            "q" => &mut out.q,
            "tab" => &mut out.tab,
            other => {
                let query = out.query.get_or_insert_default();
                if query.len() < 40 {
                    query.insert(other.to_owned(), value.chars().take(300).collect::<String>().into());
                }
                continue;
            }
        };
        *place = Some(value.clone());
    }
    out
}

/// Why a call failed, in words, and what the server called it.
pub(crate) struct Failed {
    pub words: String,
    pub status: i32,
    pub code: String,
    /// The part of the request that was wrong, when the server says (a JSON Pointer).
    pub field: Option<String>,
    /// The queue as it is now, when the server refused a change to one that had moved on.
    pub current: Option<Box<Queue>>,
}

/// Why a command didn't run, as the page shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Refused {
    /// Words that can be shown as they are.
    pub words: String,
    pub status: i32,
    /// The server's own name for what was wrong.
    pub code: String,
    /// The control it names, for a 422 that does: the last part of the field.
    pub control: Option<String>,
}

/// What came of signing out.
#[derive(Debug, PartialEq, Eq)]
pub enum Left {
    Done,
    /// The account is kept on this device, and leaving it takes the parents' PIN: it's for switching.
    PinNeeded,
}

/// What came of signing in.
#[derive(Debug, PartialEq, Eq)]
pub enum SignIn {
    Done,
    /// The account wants a code from its authenticator app, or a recovery code.
    CodeNeeded,
    /// The code was wrong, or was one that had been used.
    CodeWrong,
}

/// What came of moving to another profile.
#[derive(Debug, PartialEq, Eq)]
pub enum Switch {
    Done,
    /// The profile being left takes the parents' PIN to leave.
    PinNeeded,
    /// The profile it goes to signs in with a code as well.
    CodeNeeded,
    CodeWrong,
}

#[cfg(test)]
mod here_tests {
    use super::*;

    #[test]
    fn only_the_server_is_told_the_time_zone() {
        let here = Here::new("https://home.example:8443");
        let asked = |address: &str| here.is_server(&address.parse().unwrap());
        assert!(asked("https://home.example:8443/api/v2/me"));
        assert!(!asked("https://home.example/api/v2/me"));
        assert!(!asked("http://home.example:8443/api/v2/me"));
        assert!(!asked("https://elsewhere.example:8443/"));
    }
}
