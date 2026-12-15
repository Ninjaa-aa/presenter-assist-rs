use pa_core::{CoreError, ModelClient, ModelRequest, Secret};
use serde_json::{Value, json};

use crate::{ANTHROPIC_MAX_TOKENS, EMPTY_REPLY, Http, base64};

/// The Anthropic Messages API.
#[derive(Debug)]
pub struct Anthropic {
    http: Http,
    url: String,
    key: Secret,
    model: String,
}

impl Anthropic {
    pub fn new(http: Http, base_url: &str, key: Secret, model: String) -> Self {
        Self {
            http,
            url: format!("{}/v1/messages", base_url.trim_end_matches('/')),
            key,
            model,
        }
    }
}

impl ModelClient for Anthropic {
    fn ask(&self, request: &ModelRequest<'_>) -> Result<String, CoreError> {
        let mut content = Vec::with_capacity(2);
        if let Some(image) = request.image {
            content.push(json!({
                "type": "image",
                "source": {"type": "base64", "media_type": "image/jpeg", "data": base64(image.bytes())},
            }));
        }
        content.push(json!({"type": "text", "text": request.question}));
        let body = json!({
            "model": self.model,
            "max_tokens": ANTHROPIC_MAX_TOKENS,
            "system": request.system,
            "messages": [{"role": "user", "content": content}],
        });
        let headers = [
            ("x-api-key", self.key.expose()),
            ("anthropic-version", "2023-06-01"),
        ];
        parse(&self.http.post_json(&self.url, &headers, &body)?)
    }
}

fn parse(json: &Value) -> Result<String, CoreError> {
    if json.get("stop_reason").and_then(Value::as_str) == Some("refusal") {
        return Err(CoreError::NoAnswer {
            reason: Some("refusal".into()),
        });
    }
    let text: String = json
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect();
    Ok(if text.is_empty() {
        EMPTY_REPLY.into()
    } else {
        text
    })
}
