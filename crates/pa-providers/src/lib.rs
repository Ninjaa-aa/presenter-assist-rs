//! Model APIs. Each provider only builds its request body and reads its
//! response; sending, timeouts and error messages live in [`http`].

mod anthropic;
mod gemini;
mod http;
mod openai;

use std::time::Duration;

use pa_core::{Config, CoreError, ModelClient, ProviderKind};

pub use anthropic::Anthropic;
pub use gemini::Gemini;
pub use http::Http;
pub use openai::OpenAi;

/// How long a model may take to answer.
pub const TIMEOUT: Duration = Duration::from_secs(45);
/// The longest answer asked for, in tokens.
pub const MAX_TOKENS: u32 = 600;
/// Anthropic's limit also covers thinking, which current Claude models do
/// by default, so it leaves room for that before the answer. The prompts
/// keep answers short, and only the tokens used are billed.
pub const ANTHROPIC_MAX_TOKENS: u32 = 4096;

pub const ANTHROPIC_URL: &str = "https://api.anthropic.com";
pub const GEMINI_URL: &str = "https://generativelanguage.googleapis.com";

/// The client for the configured provider.
pub fn client_for(config: &Config) -> Result<Box<dyn ModelClient>, CoreError> {
    let http = Http::new(TIMEOUT);
    let model = config.model.clone();
    Ok(match config.provider {
        ProviderKind::Anthropic => Box::new(Anthropic::new(
            http,
            ANTHROPIC_URL,
            config.require_key()?.clone(),
            model,
        )),
        ProviderKind::Gemini => Box::new(Gemini::new(
            http,
            GEMINI_URL,
            config.require_key()?.clone(),
            model,
        )),
        ProviderKind::OpenAi => Box::new(OpenAi::new(
            http,
            &config.base_url,
            config.api_key.clone(),
            model,
        )?),
    })
}

/// The text the card shows when a model answers with nothing.
pub(crate) const EMPTY_REPLY: &str = "(empty reply)";

pub(crate) fn base64(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}
