//! Calls of the games module that say more when they refuse than a problem's words: what is missing, and for which console.

use super::*;

/// The module said no, with all it said.
#[derive(Debug, Clone)]
pub(crate) struct Refused {
    /// 0 when nothing answered.
    pub status: u16,
    pub words: String,
    pub body: serde_json::Value,
}

impl Api {
    /// A call within a time of its own, with the whole answer when it is no.
    pub(crate) fn games_call(
        &self,
        limit: Duration,
        method: &str,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<Bytes, Refused> {
        let none = |words: String| Refused { status: 0, words, body: serde_json::Value::Null };
        let mut request =
            Request::builder().method(method).uri(path).header("Accept", "application/json, */*;q=0.1");
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {}", token.expose()));
        }
        if body.is_some() {
            request = request.header("Content-Type", "application/json");
        }
        let body = body.map(|body| Bytes::from(body.to_string())).unwrap_or_default();
        let request = request.body(body).map_err(|error| none(error.to_string()))?;
        let http = Http { agent: self.agent.clone(), server: self.server.clone(), limit: Some(limit) };
        let answer = pollster::block_on(http.send(request))
            .map_err(|error| none(self.failed(Error::Transport(error.into())).words))?;
        if answer.status().is_success() {
            return Ok(answer.into_body());
        }
        let status = answer.status().as_u16();
        let said: serde_json::Value = serde_json::from_slice(answer.body()).unwrap_or_default();
        // The sign-in may have ended, which the rest of the app has to hear.
        if let Ok(problem) = serde_json::from_slice::<Problem>(answer.body()) {
            _ = self.failed(Error::Problem(Box::new(problem)));
        }
        let word = |key: &str| said.get(key).and_then(serde_json::Value::as_str).filter(|words| !words.is_empty());
        let words = word("error").or_else(|| word("detail")).or_else(|| word("title")).unwrap_or_default().to_owned();
        Err(Refused { status, words, body: said })
    }

    /// Sends a file whole to the games module.
    pub(crate) fn games_put_file(&self, path: &str, file: Vec<u8>) -> Result<(), String> {
        let request = Request::builder().method("PUT").uri(path).header("Content-Type", "application/octet-stream");
        self.exchange_raw(request, Bytes::from(file)).map(drop).map_err(|failed| failed.words)
    }
}
