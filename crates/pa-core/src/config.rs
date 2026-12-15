//! The config model: what the file may hold, and the rules that turn it and
//! the environment into the settings the app runs with.

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// The config file as written: every key optional, unknown keys ignored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RawConfig {
    pub provider: Option<String>,
    pub model: Option<String>,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub hidden_from_capture: Option<bool>,
}

impl RawConfig {
    /// The file written on first run, with every key present so people can
    /// see what to fill in.
    pub fn template() -> Self {
        Self {
            provider: Some(ProviderKind::default().id().to_owned()),
            model: Some(String::new()),
            api_key: Some(String::new()),
            base_url: Some(String::new()),
            hidden_from_capture: Some(true),
        }
    }
}

/// The model APIs Presenter Assist can call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ProviderKind {
    #[default]
    Anthropic,
    Gemini,
    /// Any OpenAI-compatible server: Ollama, OpenRouter, OpenAI.
    OpenAi,
}

impl ProviderKind {
    pub fn parse(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "anthropic" => Some(Self::Anthropic),
            "gemini" => Some(Self::Gemini),
            "openai" => Some(Self::OpenAi),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Anthropic => "claude-haiku-5-5",
            Self::Gemini => "gemini-2.5-flash",
            Self::OpenAi => "llama3.2-vision",
        }
    }

    /// The environment variable that may hold this provider's key.
    pub fn key_env_var(self) -> Option<&'static str> {
        match self {
            Self::Anthropic => Some("ANTHROPIC_API_KEY"),
            Self::Gemini => Some("GEMINI_API_KEY"),
            Self::OpenAi => None,
        }
    }
}

/// An API key. It never appears in logs or error messages.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

impl std::fmt::Display for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

pub const DEFAULT_OPENAI_BASE_URL: &str = "http://localhost:11434/v1";

/// The settings the app runs with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub provider: ProviderKind,
    pub model: String,
    pub api_key: Option<Secret>,
    pub base_url: String,
    /// Keep the overlay out of screen shares where the platform can: always
    /// on Windows and macOS, and on GNOME when gnome-hide-from-capture runs.
    pub hidden_from_capture: bool,
}

impl Config {
    /// Applies the rules to the file and the environment. Problems that don't
    /// stop the app come back as notes for the card.
    pub fn resolve(raw: RawConfig, env: impl Fn(&str) -> Option<String>) -> (Self, Vec<String>) {
        let mut notes = Vec::new();
        let non_empty = |v: Option<String>| v.filter(|s| !s.trim().is_empty());
        let file_key = non_empty(raw.api_key);
        let env_key = |kind: ProviderKind| kind.key_env_var().and_then(|v| non_empty(env(v)));

        let mut provider = match non_empty(raw.provider) {
            None => ProviderKind::default(),
            Some(id) => ProviderKind::parse(&id).unwrap_or_else(|| {
                notes.push(format!(
                    "Unknown provider \"{id}\". Use anthropic, gemini or openai. Using anthropic."
                ));
                ProviderKind::default()
            }),
        };
        // With only a Gemini key available, use Gemini instead of failing.
        if provider == ProviderKind::Anthropic
            && file_key.is_none()
            && env_key(ProviderKind::Anthropic).is_none()
            && env_key(ProviderKind::Gemini).is_some()
        {
            provider = ProviderKind::Gemini;
        }

        let config = Self {
            provider,
            model: non_empty(raw.model).unwrap_or_else(|| provider.default_model().to_owned()),
            api_key: file_key.or_else(|| env_key(provider)).map(Secret::new),
            base_url: non_empty(raw.base_url).unwrap_or_else(|| DEFAULT_OPENAI_BASE_URL.to_owned()),
            hidden_from_capture: raw.hidden_from_capture.unwrap_or(true),
        };
        (config, notes)
    }

    /// The key for a provider that needs one.
    pub fn require_key(&self) -> Result<&Secret, CoreError> {
        self.api_key.as_ref().ok_or(CoreError::NoKey {
            env_var: self.provider.key_env_var(),
        })
    }
}

/// Checks an OpenAI-compatible base URL and returns it without trailing
/// slashes. Only https is allowed, except for this machine, because the
/// request carries a picture of the screen.
pub fn validate_base_url(url: &str) -> Result<String, CoreError> {
    let url = url.trim().trim_end_matches('/');
    let (scheme, rest) = url.split_once("://").ok_or(CoreError::BadBaseUrl)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host_of(authority).ok_or(CoreError::BadBaseUrl)?;
    match scheme.to_ascii_lowercase().as_str() {
        "https" => Ok(url.to_owned()),
        "http" if matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]") => {
            Ok(url.to_owned())
        }
        "http" => Err(CoreError::InsecureBaseUrl),
        _ => Err(CoreError::BadBaseUrl),
    }
}

/// The lower-cased host of "user@host:port", keeping IPv6 brackets.
fn host_of(authority: &str) -> Option<String> {
    let host_port = authority.rsplit('@').next()?;
    let host = if host_port.starts_with('[') {
        &host_port[..=host_port.find(']')?]
    } else {
        host_port.split(':').next()?
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}
