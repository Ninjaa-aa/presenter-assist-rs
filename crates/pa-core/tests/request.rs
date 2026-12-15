use std::sync::Mutex;

use pa_core::prompt::{
    DEFAULT_QUESTION, SYSTEM_EXTRACT, SYSTEM_QUESTION, SYSTEM_SCREEN, SYSTEM_TEXT_ONLY,
};
use pa_core::{
    CoreError, Jpeg, MAX_QUESTION_CHARS, ModelClient, ModelRequest, RequestKind, answer,
};

#[derive(Default)]
struct Recorder(Mutex<Vec<(String, String, bool)>>);

impl ModelClient for Recorder {
    fn ask(&self, r: &ModelRequest<'_>) -> Result<String, CoreError> {
        let mut calls = self.0.lock().map_err(|e| CoreError::Http(e.to_string()))?;
        calls.push((
            r.system.to_owned(),
            r.question.to_owned(),
            r.image.is_some(),
        ));
        Ok("ok".into())
    }
}

fn jpeg() -> Jpeg {
    Jpeg::new(vec![1, 2, 3], 1, 1)
}

#[test]
fn each_kind_sends_its_prompt_and_picture() {
    let model = Recorder::default();
    let img = jpeg();
    answer(&RequestKind::Explain, Some(&img), &model).unwrap();
    answer(&RequestKind::ExtractText, Some(&img), &model).unwrap();
    answer(
        &RequestKind::AskAboutScreen("Why?".into()),
        Some(&img),
        &model,
    )
    .unwrap();
    answer(&RequestKind::AskHeld(String::new()), Some(&img), &model).unwrap();
    answer(
        &RequestKind::AskOnly("Define SLA".into()),
        Some(&img),
        &model,
    )
    .unwrap();
    let calls = model.0.into_inner().unwrap();
    assert_eq!(
        calls[0],
        (SYSTEM_SCREEN.into(), DEFAULT_QUESTION.into(), true)
    );
    assert_eq!(calls[1].0, SYSTEM_EXTRACT);
    assert_eq!(
        calls[2],
        (SYSTEM_QUESTION.into(), "Why?".into(), true),
        "a typed question gets a direct answer, not the talking points"
    );
    assert_eq!(
        calls[3],
        (SYSTEM_SCREEN.into(), DEFAULT_QUESTION.into(), true)
    );
    assert_eq!(
        calls[4],
        (SYSTEM_TEXT_ONLY.into(), "Define SLA".into(), false),
        "ask-only never sends a picture"
    );
}

#[test]
fn a_kind_that_needs_a_picture_fails_without_one() {
    let model = Recorder::default();
    assert_eq!(
        answer(&RequestKind::AskHeld("x".into()), None, &model),
        Err(CoreError::NothingHeld)
    );
    assert!(answer(&RequestKind::Explain, None, &model).is_err());
    assert!(model.0.into_inner().unwrap().is_empty());
}

#[test]
fn questions_are_trimmed_and_cut() {
    let long = "é".repeat(MAX_QUESTION_CHARS + 50);
    let q = RequestKind::AskOnly(format!("  {long}  ")).question();
    assert_eq!(q.chars().count(), MAX_QUESTION_CHARS);
}

#[test]
fn system_prompt_matches_the_electron_version() {
    assert!(
        SYSTEM_SCREEN.starts_with("You are a private assistant for someone who is presenting.")
    );
    assert!(
        SYSTEM_SCREEN.ends_with("up to 4 short talking points they can say out loud. No preamble.")
    );
}
