use pa_core::config::{DEFAULT_OPENAI_BASE_URL, validate_base_url};
use pa_core::{Config, CoreError, ProviderKind, RawConfig, Secret};

fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    move |name| {
        pairs
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| (*v).to_owned())
    }
}

#[test]
fn defaults_to_anthropic_with_its_model() {
    let (config, notes) = Config::resolve(RawConfig::default(), env(&[]));
    assert_eq!(config.provider, ProviderKind::Anthropic);
    assert_eq!(config.model, "claude-haiku-5-5");
    assert_eq!(config.base_url, DEFAULT_OPENAI_BASE_URL);
    // Hide whenever the platform can; on Linux that needs the GNOME extension.
    assert!(config.hidden_from_capture);
    assert!(notes.is_empty());
}

#[test]
fn falls_back_to_gemini_when_only_a_gemini_key_exists() {
    let (config, _) = Config::resolve(RawConfig::default(), env(&[("GEMINI_API_KEY", "g")]));
    assert_eq!(config.provider, ProviderKind::Gemini);
    assert_eq!(config.model, "gemini-2.5-flash");
    assert_eq!(config.api_key, Some(Secret::new("g")));
}

#[test]
fn keeps_anthropic_when_its_key_exists_anywhere() {
    let raw = RawConfig {
        api_key: Some("file".into()),
        ..RawConfig::default()
    };
    let (config, _) = Config::resolve(raw, env(&[("GEMINI_API_KEY", "g")]));
    assert_eq!(config.provider, ProviderKind::Anthropic);
    let (config, _) = Config::resolve(
        RawConfig::default(),
        env(&[("ANTHROPIC_API_KEY", "a"), ("GEMINI_API_KEY", "g")]),
    );
    assert_eq!(config.provider, ProviderKind::Anthropic);
    assert_eq!(config.api_key, Some(Secret::new("a")));
}

#[test]
fn file_key_wins_over_environment() {
    let raw = RawConfig {
        provider: Some("gemini".into()),
        api_key: Some("file".into()),
        ..RawConfig::default()
    };
    let (config, _) = Config::resolve(raw, env(&[("GEMINI_API_KEY", "env")]));
    assert_eq!(config.api_key, Some(Secret::new("file")));
}

#[test]
fn unknown_provider_gives_a_note_and_the_default() {
    let raw = RawConfig {
        provider: Some("cohere".into()),
        ..RawConfig::default()
    };
    let (config, notes) = Config::resolve(raw, env(&[]));
    assert_eq!(config.provider, ProviderKind::Anthropic);
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("cohere"));
}

#[test]
fn blank_values_count_as_missing() {
    let raw = RawConfig {
        provider: Some(" ".into()),
        model: Some(String::new()),
        api_key: Some("  ".into()),
        ..RawConfig::default()
    };
    let (config, notes) = Config::resolve(raw, env(&[]));
    assert_eq!(config.model, "claude-haiku-5-5");
    assert!(config.api_key.is_none());
    assert!(notes.is_empty());
}

#[test]
fn missing_key_names_the_variable() {
    let (config, _) = Config::resolve(RawConfig::default(), env(&[]));
    let err = config.require_key().unwrap_err();
    assert_eq!(
        err,
        CoreError::NoKey {
            env_var: Some("ANTHROPIC_API_KEY")
        }
    );
    assert_eq!(
        err.to_string(),
        "Set ANTHROPIC_API_KEY or apiKey in the config file"
    );
}

#[test]
fn secret_never_prints() {
    let secret = Secret::new("sk-live-123");
    assert_eq!(format!("{secret}"), "***");
    assert_eq!(format!("{secret:?}"), "***");
    let (config, _) = Config::resolve(
        RawConfig::default(),
        env(&[("ANTHROPIC_API_KEY", "sk-live-123")]),
    );
    assert!(!format!("{config:?}").contains("sk-live"));
}

#[test]
fn raw_config_reads_camel_case_and_ignores_unknown_keys() {
    let raw: RawConfig = serde_json::from_str(
        r#"{"provider":"openai","apiKey":"k","baseUrl":"https://x","hiddenFromCapture":true,"extra":1}"#,
    )
    .unwrap();
    assert_eq!(raw.provider.as_deref(), Some("openai"));
    assert_eq!(raw.hidden_from_capture, Some(true));
    assert_eq!(raw.base_url.as_deref(), Some("https://x"));
}

#[test]
fn base_url_rules() {
    assert_eq!(
        validate_base_url("https://openrouter.ai/api/v1/").unwrap(),
        "https://openrouter.ai/api/v1"
    );
    for ok in [
        "http://localhost:11434/v1",
        "http://127.0.0.1/v1",
        "http://[::1]:8080",
        "HTTP://LOCALHOST/v1",
    ] {
        assert!(validate_base_url(ok).is_ok(), "{ok}");
    }
    assert_eq!(
        validate_base_url("http://example.com/v1"),
        Err(CoreError::InsecureBaseUrl)
    );
    assert_eq!(
        validate_base_url("http://localhost.evil.com/v1"),
        Err(CoreError::InsecureBaseUrl)
    );
    assert_eq!(
        validate_base_url("http://user@example.com"),
        Err(CoreError::InsecureBaseUrl)
    );
    assert_eq!(
        validate_base_url("http://localhost@example.com"),
        Err(CoreError::InsecureBaseUrl)
    );
    for bad in ["localhost:11434", "ftp://x", "https://", ""] {
        assert!(validate_base_url(bad).is_err(), "{bad}");
    }
}
