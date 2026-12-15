//! The kinds of request the presenter can make.

use crate::{MAX_QUESTION_CHARS, prompt};

/// What the presenter asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestKind {
    /// Capture the screen and explain it.
    Explain,
    /// Capture the screen now and answer a typed question about it.
    AskAboutScreen(String),
    /// Answer a typed question about the capture held earlier.
    AskHeld(String),
    /// Capture the screen and return its text and data.
    ExtractText,
    /// Answer a typed question without any picture.
    AskOnly(String),
}

/// Where the picture for a request comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageSource {
    Fresh,
    Held,
    None,
}

impl RequestKind {
    pub fn image_source(&self) -> ImageSource {
        match self {
            Self::Explain | Self::AskAboutScreen(_) | Self::ExtractText => ImageSource::Fresh,
            Self::AskHeld(_) => ImageSource::Held,
            Self::AskOnly(_) => ImageSource::None,
        }
    }

    pub fn system_prompt(&self) -> &'static str {
        match self {
            Self::ExtractText => prompt::SYSTEM_EXTRACT,
            Self::AskOnly(_) => prompt::SYSTEM_TEXT_ONLY,
            Self::AskAboutScreen(q) | Self::AskHeld(q) if !q.trim().is_empty() => {
                prompt::SYSTEM_QUESTION
            }
            _ => prompt::SYSTEM_SCREEN,
        }
    }

    /// The question to send: trimmed and cut to [`MAX_QUESTION_CHARS`]; an
    /// empty question about the screen asks for an explanation.
    pub fn question(&self) -> String {
        match self {
            Self::Explain => prompt::DEFAULT_QUESTION.to_owned(),
            Self::ExtractText => prompt::EXTRACT_QUESTION.to_owned(),
            Self::AskAboutScreen(q) | Self::AskHeld(q) => Some(clean_question(q))
                .filter(|q| !q.is_empty())
                .unwrap_or_else(|| prompt::DEFAULT_QUESTION.to_owned()),
            Self::AskOnly(q) => clean_question(q),
        }
    }
}

/// Trims a typed question and cuts it to [`MAX_QUESTION_CHARS`] characters.
pub fn clean_question(question: &str) -> String {
    question.trim().chars().take(MAX_QUESTION_CHARS).collect()
}
