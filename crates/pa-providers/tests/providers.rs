#![allow(clippy::unwrap_used, clippy::expect_used)] // Test code: a panic is the failure report.

mod support;

use std::time::Duration;

use pa_core::{Config, CoreError, Jpeg, ModelClient, ModelRequest, RawConfig, Secret};
use pa_providers::{Anthropic, Gemini, Http, OpenAi, client_for};
use serde_json::json;
use support::MockServer;

const SYSTEM: &str = "system prompt";

fn http() -> Http {
    Http::new(Duration::from_secs(5))
}

fn jpeg() -> Jpeg {
    Jpeg::new(vec![1, 2, 3], 2, 2) // base64 "AQID"
}

fn ask(client: &dyn ModelClient, image: Option<&Jpeg>) -> Result<String, CoreError> {
    client.ask(&ModelRequest {
        system: SYSTEM,
        question: "What is this?",
        image,
    })
}

#[test]
fn anthropic_request_and_answer() {
    let server = MockServer::ok(
        r#"{"content":[{"type":"text","text":"Two "},{"type":"text","text":"parts"}],"stop_reason":"end_turn"}"#,
    );
    let client = Anthropic::new(
        http(),
        &server.url,
        Secret::new("sk-a"),
        "claude-haiku-5-5".into(),
    );
    assert_eq!(ask(&client, Some(&jpeg())).unwrap(), "Two parts");
    let r = server.request();
    assert_eq!(r.path, "/v1/messages");
    assert_eq!(r.header("x-api-key"), Some("sk-a"));
    assert_eq!(r.header("anthropic-version"), Some("2023-06-01"));
    assert_eq!(
        r.body,
        json!({
            "model": "claude-haiku-5-5",
            "max_tokens": 4096,
            "system": SYSTEM,
            "messages": [{"role": "user", "content": [
                {"type": "image", "source": {"type": "base64", "media_type": "image/jpeg", "data": "AQID"}},
                {"type": "text", "text": "What is this?"},
            ]}],
        })
    );
}

#[test]
fn anthropic_text_only_and_refusal() {
    let server = MockServer::ok(r#"{"content":[],"stop_reason":"refusal"}"#);
    let client = Anthropic::new(http(), &server.url, Secret::new("k"), "m".into());
    assert_eq!(
        ask(&client, None),
        Err(CoreError::NoAnswer {
            reason: Some("refusal".into())
        })
    );
    assert_eq!(
        server.request().body["messages"][0]["content"],
        json!([{"type": "text", "text": "What is this?"}])
    );

    let server = MockServer::ok(r#"{"content":[]}"#);
    let client = Anthropic::new(http(), &server.url, Secret::new("k"), "m".into());
    assert_eq!(ask(&client, None).unwrap(), "(empty reply)");
}

#[test]
fn gemini_request_and_answer() {
    let server = MockServer::ok(
        r#"{"candidates":[{"content":{"parts":[{"text":"Hi "},{"text":"there"}]},"finishReason":"STOP"}]}"#,
    );
    let client = Gemini::new(
        http(),
        &server.url,
        Secret::new("g-key"),
        "my model/1".into(),
    );
    assert_eq!(ask(&client, Some(&jpeg())).unwrap(), "Hi there");
    let r = server.request();
    assert_eq!(r.path, "/v1beta/models/my%20model%2F1:generateContent");
    assert!(!r.path.contains("g-key"), "the key must not be in the URL");
    assert_eq!(r.header("x-goog-api-key"), Some("g-key"));
    assert_eq!(
        r.body,
        json!({
            "systemInstruction": {"parts": [{"text": SYSTEM}]},
            "contents": [{"parts": [
                {"inline_data": {"mime_type": "image/jpeg", "data": "AQID"}},
                {"text": "What is this?"},
            ]}],
        })
    );
}

#[test]
fn gemini_blocked_answers_say_why() {
    let server = MockServer::ok(r#"{"promptFeedback":{"blockReason":"SAFETY"}}"#);
    let client = Gemini::new(http(), &server.url, Secret::new("k"), "m".into());
    let err = ask(&client, None).unwrap_err();
    assert_eq!(err.to_string(), "No answer (blocked: SAFETY)");

    let server = MockServer::ok(r#"{"candidates":[{"finishReason":"RECITATION"}]}"#);
    let client = Gemini::new(http(), &server.url, Secret::new("k"), "m".into());
    assert_eq!(
        ask(&client, None).unwrap_err().to_string(),
        "No answer (blocked: RECITATION)"
    );

    let server = MockServer::ok(r#"{"candidates":[]}"#);
    let client = Gemini::new(http(), &server.url, Secret::new("k"), "m".into());
    assert_eq!(ask(&client, None).unwrap_err().to_string(), "No answer");
}

#[test]
fn openai_request_and_answer() {
    let server = MockServer::ok(r#"{"choices":[{"message":{"content":"Local answer"}}]}"#);
    let base = format!("{}/v1/", server.url.replace("127.0.0.1", "localhost"));
    let client = OpenAi::new(http(), &base, None, "llava".into()).unwrap();
    assert_eq!(ask(&client, Some(&jpeg())).unwrap(), "Local answer");
    let r = server.request();
    assert_eq!(r.path, "/v1/chat/completions");
    assert_eq!(r.header("authorization"), Some("Bearer none"));
    assert_eq!(
        r.body,
        json!({
            "model": "llava",
            "max_tokens": 600,
            "messages": [
                {"role": "system", "content": SYSTEM},
                {"role": "user", "content": [
                    {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64,AQID"}},
                    {"type": "text", "text": "What is this?"},
                ]},
            ],
        })
    );
}

#[test]
fn openai_refuses_plain_http_to_other_machines() {
    let err = OpenAi::new(
        http(),
        "http://example.com/v1",
        Some(Secret::new("k")),
        "m".into(),
    )
    .unwrap_err();
    assert_eq!(err, CoreError::InsecureBaseUrl);
}

#[test]
fn error_bodies_become_messages() {
    let server = MockServer::start(
        401,
        r#"{"error":{"type":"authentication_error","message":"invalid x-api-key"}}"#,
        Duration::ZERO,
    );
    let client = Anthropic::new(http(), &server.url, Secret::new("bad"), "m".into());
    assert_eq!(
        ask(&client, None),
        Err(CoreError::Http("invalid x-api-key".into()))
    );

    let server = MockServer::start(400, r#"{"error":"model not found"}"#, Duration::ZERO);
    let client = Gemini::new(http(), &server.url, Secret::new("k"), "m".into());
    assert_eq!(
        ask(&client, None),
        Err(CoreError::Http("model not found".into()))
    );

    let server = MockServer::start(500, "<html>oops</html>", Duration::ZERO);
    let client = Gemini::new(http(), &server.url, Secret::new("k"), "m".into());
    assert_eq!(
        ask(&client, None),
        Err(CoreError::Http("500 Internal Server Error".into()))
    );

    let server = MockServer::ok("not json");
    let client = Gemini::new(http(), &server.url, Secret::new("k"), "m".into());
    assert!(matches!(ask(&client, None), Err(CoreError::Http(m)) if m.contains("not JSON")));
}

#[test]
fn redirects_are_not_followed() {
    // Following one would send the key header to wherever it points.
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let elsewhere = format!("http://{}/", closed.local_addr().unwrap());
    drop(closed);
    let server = MockServer::redirect(&elsewhere);
    let client = Gemini::new(http(), &server.url, Secret::new("k"), "m".into());
    assert_eq!(
        ask(&client, None),
        Err(CoreError::Http("301 Moved Permanently".into()))
    );
}

const BUSY: &str = r#"{"error":{"code":503,"message":"This model is currently experiencing high demand.","status":"UNAVAILABLE"}}"#;

#[test]
fn a_busy_model_is_asked_once_more() {
    let server = MockServer::sequence(&[
        (503, BUSY),
        (
            200,
            r#"{"candidates":[{"content":{"parts":[{"text":"ok"}]}}]}"#,
        ),
    ]);
    let client = Gemini::new(http(), &server.url, Secret::new("k"), "m".into());
    assert_eq!(ask(&client, None).unwrap(), "ok");
    let (first, second) = (server.request(), server.request());
    assert_eq!(first.path, second.path);
    assert_eq!(first.body, second.body);
    assert_eq!(second.header("x-goog-api-key"), Some("k"));

    // Anthropic says "overloaded" with 529.
    let server = MockServer::sequence(&[
        (
            529,
            r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
        ),
        (
            200,
            r#"{"content":[{"type":"text","text":"ok"}],"stop_reason":"end_turn"}"#,
        ),
    ]);
    let client = Anthropic::new(http(), &server.url, Secret::new("k"), "m".into());
    assert_eq!(ask(&client, None).unwrap(), "ok");
}

#[test]
fn a_model_that_stays_busy_says_so() {
    let server = MockServer::sequence(&[(503, BUSY), (503, BUSY)]);
    let client = Gemini::new(http(), &server.url, Secret::new("k"), "m".into());
    assert_eq!(
        ask(&client, None),
        Err(CoreError::Http(
            "This model is currently experiencing high demand.".into()
        ))
    );
}

#[test]
fn a_retry_never_runs_past_the_timeout() {
    // The busy answer takes 1.5 s of a 2 s limit: a retry after the 1 s
    // pause would end after the limit, so the error shows instead. The
    // server answers once; a retry would find nothing listening.
    let server = MockServer::start(503, BUSY, Duration::from_millis(1500));
    let client = Gemini::new(
        Http::new(Duration::from_secs(2)),
        &server.url,
        Secret::new("k"),
        "m".into(),
    );
    assert_eq!(
        ask(&client, None),
        Err(CoreError::Http(
            "This model is currently experiencing high demand.".into()
        ))
    );
}

#[test]
fn other_errors_are_not_retried() {
    // The server answers once; a retry would find nothing listening.
    let server = MockServer::start(400, r#"{"error":"bad request"}"#, Duration::ZERO);
    let client = Gemini::new(http(), &server.url, Secret::new("k"), "m".into());
    assert_eq!(
        ask(&client, None),
        Err(CoreError::Http("bad request".into()))
    );
}

#[test]
fn a_slow_server_times_out() {
    let server = MockServer::start(200, "{}", Duration::from_secs(4));
    let client = Gemini::new(
        Http::new(Duration::from_secs(1)),
        &server.url,
        Secret::new("k"),
        "m".into(),
    );
    assert_eq!(ask(&client, None), Err(CoreError::Timeout(1)));
}

#[test]
fn client_for_checks_the_key_and_url() {
    let config = |raw: RawConfig| Config::resolve(raw, |_| None).0;
    let err = client_for(&config(RawConfig::default())).err().unwrap();
    assert_eq!(
        err.to_string(),
        "Set ANTHROPIC_API_KEY or apiKey in the config file"
    );
    let raw = RawConfig {
        provider: Some("openai".into()),
        base_url: Some("http://10.0.0.5:11434/v1".into()),
        ..RawConfig::default()
    };
    assert_eq!(
        client_for(&config(raw)).err().unwrap(),
        CoreError::InsecureBaseUrl
    );
    let raw = RawConfig {
        provider: Some("openai".into()),
        ..RawConfig::default()
    };
    assert!(
        client_for(&config(raw)).is_ok(),
        "Ollama on localhost needs no key"
    );
}

#[test]
fn clients_never_print_their_keys() {
    let a = Anthropic::new(http(), "https://x", Secret::new("sk-secret"), "m".into());
    let o = OpenAi::new(
        http(),
        "https://x",
        Some(Secret::new("sk-secret")),
        "m".into(),
    )
    .unwrap();
    assert!(!format!("{a:?}{o:?}").contains("sk-secret"));
}
