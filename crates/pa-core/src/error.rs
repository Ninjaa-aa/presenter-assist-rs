use thiserror::Error;

/// Errors the presenter sees on the card. Each message says what to do next.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    #[error("Set {}apiKey in the config file", .env_var.map(|v| format!("{v} or ")).unwrap_or_default())]
    NoKey { env_var: Option<&'static str> },
    #[error(
        "baseUrl must be https unless it points to localhost (your screen would be sent unencrypted)"
    )]
    InsecureBaseUrl,
    #[error("baseUrl is not a valid http or https URL")]
    BadBaseUrl,
    #[error("No answer{}", .reason.as_ref().map(|r| format!(" (blocked: {r})")).unwrap_or_default())]
    NoAnswer { reason: Option<String> },
    #[error("{0}")]
    Http(String),
    #[error("The model did not answer within {0} seconds. Try again.")]
    Timeout(u64),
    #[error("{0}")]
    Capture(String),
    #[error("Capture the screen first (Ctrl+Alt+C), then ask about it.")]
    NothingHeld,
}
