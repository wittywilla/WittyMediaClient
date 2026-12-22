//! `GET /module-routes` (listModuleRoutes), by hand until the pinned contract has it.

use std::time::Duration;

use bytes::Bytes;
use ureq::http::Request;

use super::{Api, FormFactor, Http, Transport, device, encode};
use crate::modroutes::Routes;

/// What the server said of the routes.
pub enum ModuleRoutes {
    /// Another list than the one that was had.
    New(Box<Routes>),
    /// The one that was had still holds.
    Same,
    /// This person has no list here: none of them is opened.
    None,
    /// No answer that says anything.
    Unknown,
}

impl Api {
    pub fn module_routes(&self, form: FormFactor, etag: &str) -> ModuleRoutes {
        let platform = device::platform(form == FormFactor::Tv);
        let form = serde_json::to_value(form).ok().and_then(|form| form.as_str().map(str::to_owned));
        let path = format!(
            "/api/v2/module-routes?platform={}&formFactor={}",
            encode(platform),
            encode(&form.unwrap_or_default())
        );
        let mut request = Request::get(path).header("Accept", "application/json");
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {}", token.expose()));
        }
        if !etag.is_empty() {
            request = request.header("If-None-Match", etag);
        }
        let Ok(request) = request.body(Bytes::new()) else { return ModuleRoutes::Unknown };
        let limit = Some(Duration::from_secs(20));
        let http = Http { agent: self.agent.clone(), server: self.server.clone(), limit };
        let answer = match pollster::block_on(http.send(request)) {
            Ok(answer) => answer,
            Err(error) => {
                log::warn!("The modules' routes weren't had: {error}");
                return ModuleRoutes::Unknown;
            }
        };
        match answer.status().as_u16() {
            304 => ModuleRoutes::Same,
            200 => {
                let tag = answer.headers().get("etag").and_then(|tag| tag.to_str().ok()).unwrap_or_default().to_owned();
                match serde_json::from_slice::<Routes>(answer.body()) {
                    Ok(routes) => ModuleRoutes::New(Box::new(Routes { etag: tag, ..routes })),
                    Err(error) => {
                        log::warn!("The modules' routes can't be read: {error}");
                        ModuleRoutes::None
                    }
                }
            }
            status @ (401 | 403 | 404) => {
                if status == 401 {
                    self.ended.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                ModuleRoutes::None
            }
            status => {
                log::warn!("The modules' routes weren't had: {status}");
                ModuleRoutes::Unknown
            }
        }
    }
}
