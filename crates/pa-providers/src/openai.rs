use pa_core::config::validate_base_url;
use pa_core::{CoreError, ModelClient, ModelRequest, Secret};
use serde_json::{Value, json};

use crate::{EMPTY_REPLY, Http, MAX_TOKENS, base64};

/// Any OpenAI-compatible chat completions API: Ollama, OpenRouter, OpenAI.
#[derive(Debug)]
pub struct OpenAi {
    http: Http,
    url: String,
    key: Option<Secret>,
    model: String,
}

impl OpenAi {
    /// Fails if `base_url` would send the screen unencrypted to another machine.
    pub fn new(
        http: Http,
        base_url: &str,
        key: Option<Secret>,
        model: String,
    ) -> Result<Self, CoreError> {
        let url = format!("{}/chat/completions", validate_base_url(base_url)?);
        Ok(Self {
            http,
            url,
            key,
            model,
        })
    }
}

impl ModelClient for OpenAi {
    fn ask(&self, request: &ModelRequest<'_>) -> Result<String, CoreError> {
        let mut content = Vec::with_capacity(2);
        if let Some(image) = request.image {
            let url = format!("data:image/jpeg;base64,{}", base64(image.bytes()));
            content.push(json!({"type": "image_url", "image_url": {"url": url}}));
        }
        content.push(json!({"type": "text", "text": request.question}));
        let body = json!({
            "model": self.model,
            "max_tokens": MAX_TOKENS,
            "messages": [
                {"role": "system", "content": request.system},
                {"role": "user", "content": content},
            ],
        });
        // Ollama ignores the key; other servers need one.
        let authorization = format!(
            "Bearer {}",
            self.key.as_ref().map_or("none", Secret::expose)
        );
        let json = self
            .http
            .post_json(&self.url, &[("authorization", &authorization)], &body)?;
        Ok(json
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .unwrap_or(EMPTY_REPLY)
            .to_owned())
    }
}
