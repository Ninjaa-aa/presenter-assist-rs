//! Sends one request to a real model, the way the overlay does, and prints
//! the answer. For checking a provider and key without the desktop app.
//!
//! Usage: ask <explain|extract|ask|ask-only> [question] [--image picture.jpg]
//!
//! The provider and model come from PA_PROVIDER and PA_MODEL (default: the
//! app's defaults), the key from that provider's usual variable, for example
//! GEMINI_API_KEY.

use std::process::ExitCode;

use pa_core::{Config, Jpeg, RawConfig, RequestKind, answer};

#[allow(clippy::print_stdout)] // The answer is this tool's output.
fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ask: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(mut args: Vec<String>) -> Result<String, String> {
    let image = match args.iter().position(|a| a == "--image") {
        Some(i) if i + 1 < args.len() => {
            let path = args.remove(i + 1);
            args.remove(i);
            Some(Jpeg::new(
                std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?,
                0,
                0,
            ))
        }
        Some(_) => return Err("--image needs a file".into()),
        None => None,
    };
    let question = || args.get(1).cloned().ok_or("this mode needs a question");
    let kind = match args.first().map(String::as_str) {
        Some("explain") => RequestKind::Explain,
        Some("extract") => RequestKind::ExtractText,
        Some("ask") => RequestKind::AskAboutScreen(question()?),
        Some("ask-only") => RequestKind::AskOnly(question()?),
        _ => {
            return Err(
                "usage: ask <explain|extract|ask|ask-only> [question] [--image picture.jpg]".into(),
            );
        }
    };
    if !matches!(kind, RequestKind::AskOnly(_)) && image.is_none() {
        return Err("this mode needs --image".into());
    }
    let raw = RawConfig {
        provider: std::env::var("PA_PROVIDER").ok(),
        model: std::env::var("PA_MODEL").ok(),
        ..RawConfig::default()
    };
    let (config, notes) = Config::resolve(raw, |name| std::env::var(name).ok());
    for note in notes {
        eprintln!("ask: {note}");
    }
    let client = pa_providers::client_for(&config).map_err(|e| e.to_string())?;
    answer(&kind, image.as_ref(), client.as_ref()).map_err(|e| e.to_string())
}
