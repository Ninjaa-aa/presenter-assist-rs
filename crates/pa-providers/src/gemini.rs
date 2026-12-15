use pa_core::{CoreError, ModelClient, ModelRequest, Secret};
use serde_json::{Value, json};

use crate::{Http, base64};

/// The Gemini generateContent API.
#[derive(Debug)]
pub struct Gemini {
    http: Http,
    url: String,
    key: Secret,
}

impl Gemini {
    pub fn new(http: Http, base_url: &str, key: Secret, model: String) -> Self {
        let url = format!(
            "{}/v1beta/models/{}:generateContent",
            base_url.trim_end_matches('/'),
            encode_path_segment(&model)
        );
        Self { http, url, key }
    }
}

impl ModelClient for Gemini {
    fn ask(&self, request: &ModelRequest<'_>) -> Result<String, CoreError> {
        let mut parts = Vec::with_capacity(2);
        if let Some(image) = request.image {
            parts.push(
                json!({"inline_data": {"mime_type": "image/jpeg", "data": base64(image.bytes())}}),
            );
        }
        parts.push(json!({"text": request.question}));
        let body = json!({
            "systemInstruction": {"parts": [{"text": request.system}]},
            "contents": [{"parts": parts}],
        });
        // The key goes in a header, never in the URL, so it can't end up in logs.
        let headers = [("x-goog-api-key", self.key.expose())];
        parse(&self.http.post_json(&self.url, &headers, &body)?)
    }
}

fn parse(json: &Value) -> Result<String, CoreError> {
    let text: String = json
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect();
    if !text.is_empty() {
        return Ok(text);
    }
    let reason = json
        .pointer("/promptFeedback/blockReason")
        .or_else(|| {
            json.pointer("/candidates/0/finishReason")
                .filter(|r| r != &"STOP")
        })
        .and_then(Value::as_str)
        .map(str::to_owned);
    Err(CoreError::NoAnswer { reason })
}

/// Percent-encodes everything but RFC 3986 unreserved characters.
fn encode_path_segment(segment: &str) -> String {
    segment
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
