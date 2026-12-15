//! The one place requests are sent: JSON in, JSON out, one timeout, and error
//! messages taken from the response body when the server gives one.

use std::time::{Duration, Instant};

use pa_core::CoreError;
use serde_json::Value;
use ureq::Agent;

/// Statuses that mean the model is busy for the moment: Gemini and most
/// servers send 503, Anthropic sends 529 ("overloaded").
const BUSY: [u16; 2] = [503, 529];
/// How long to wait before asking a busy model once more.
const BUSY_RETRY: Duration = Duration::from_secs(1);

/// Sends JSON requests with a fixed timeout.
#[derive(Debug, Clone)]
pub struct Http {
    agent: Agent,
    timeout: Duration,
}

impl Http {
    pub fn new(timeout: Duration) -> Self {
        let agent = Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            // A redirect would carry the key header to another address.
            .max_redirects(0)
            .user_agent(concat!("presenter-assist/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        Self { agent, timeout }
    }

    /// POSTs `body` to `url` with `headers` and returns the JSON response.
    /// A model that is busy for the moment (503, or Anthropic's 529) is
    /// asked once more after a second, within the same overall timeout.
    pub fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &Value,
    ) -> Result<Value, CoreError> {
        let start = Instant::now();
        let body = body.to_string();
        let (mut status, mut text) = self.send(url, headers, &body, self.timeout)?;
        if BUSY.contains(&status.as_u16())
            && let Some(left) = self.timeout.checked_sub(start.elapsed() + BUSY_RETRY)
        {
            std::thread::sleep(BUSY_RETRY);
            (status, text) = self.send(url, headers, &body, left)?;
        }
        let json: Option<Value> = serde_json::from_str(&text).ok();
        if !status.is_success() {
            let message = json.as_ref().and_then(error_message).unwrap_or_else(|| {
                format!(
                    "{} {}",
                    status.as_u16(),
                    status.canonical_reason().unwrap_or_default()
                )
                .trim_end()
                .to_owned()
            });
            return Err(CoreError::Http(message));
        }
        json.ok_or_else(|| {
            CoreError::Http(format!(
                "The server sent a reply that is not JSON ({status})."
            ))
        })
    }

    fn send(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &str,
        timeout: Duration,
    ) -> Result<(ureq::http::StatusCode, String), CoreError> {
        let mut request = self
            .agent
            .post(url)
            .config()
            .timeout_global(Some(timeout))
            .build()
            .header("content-type", "application/json");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut response = request.send(body).map_err(|e| self.error(e))?;
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| self.error(e))?;
        Ok((response.status(), text))
    }

    fn error(&self, e: ureq::Error) -> CoreError {
        match e {
            ureq::Error::Timeout(_) => CoreError::Timeout(self.timeout.as_secs()),
            other => CoreError::Http(other.to_string()),
        }
    }
}

/// `{"error": {"message": …}}` or `{"error": "…"}`, as the providers send.
fn error_message(json: &Value) -> Option<String> {
    let error = json.get("error")?;
    error
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| error.as_str())
        .filter(|m| !m.is_empty())
        .map(str::to_owned)
}
