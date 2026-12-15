use pa_core::overlay::{LOCKED_CLICK_NOTE, NO_PROMPT_NOTE};
use pa_core::{CoreError, Effect, Input, Jpeg, OverlayState, Platform, RequestKind};

fn linux() -> Platform {
    Platform::default()
}

fn linux_hidden(private_prompt: bool) -> Platform {
    Platform {
        hidden_by_desktop: true,
        private_prompt,
        ..Platform::default()
    }
}

fn windows() -> Platform {
    Platform {
        can_hover: true,
        protects_window: true,
        ..Platform::default()
    }
}

fn jpeg() -> Jpeg {
    Jpeg::new(vec![0xff, 0xd8, 0xff], 10, 10)
}

fn starts(effects: &[Effect]) -> Vec<(RequestKind, Option<Jpeg>, bool)> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Start {
                kind,
                image,
                step_aside,
            } => Some((kind.clone(), image.clone(), *step_aside)),
            _ => None,
        })
        .collect()
}

#[test]
fn start_modes() {
    let (s, e) = OverlayState::new(linux());
    assert!(s.is_interactive());
    assert_eq!(e, vec![Effect::SetClickThrough(false)]);

    let (s, e) = OverlayState::new(linux_hidden(true));
    assert!(!s.is_interactive() && s.is_locked());
    assert_eq!(e, vec![Effect::SetClickThrough(true)]);

    let (s, e) = OverlayState::new(windows());
    assert!(!s.is_interactive());
    assert_eq!(e, vec![Effect::SetClickThrough(true)]);
}

#[test]
fn explain_steps_aside_only_when_the_overlay_shows_in_captures() {
    let (mut s, _) = OverlayState::new(linux());
    let e = s.on(Input::Request(RequestKind::Explain));
    assert_eq!(starts(&e), vec![(RequestKind::Explain, None, true)]);

    for platform in [linux_hidden(false), windows()] {
        let (mut s, _) = OverlayState::new(platform);
        let e = s.on(Input::Request(RequestKind::Explain));
        assert_eq!(starts(&e), vec![(RequestKind::Explain, None, false)]);
    }
}

#[test]
fn a_hidden_window_needs_no_step_aside() {
    let (mut s, _) = OverlayState::new(linux());
    assert_eq!(s.on(Input::ToggleCard), vec![Effect::HideWindow]);
    let e = s.on(Input::Request(RequestKind::ExtractText));
    assert_eq!(starts(&e), vec![(RequestKind::ExtractText, None, false)]);
}

#[test]
fn only_one_request_at_a_time() {
    let (mut s, _) = OverlayState::new(linux());
    assert_eq!(starts(&s.on(Input::Request(RequestKind::Explain))).len(), 1);
    assert!(s.on(Input::Request(RequestKind::Explain)).is_empty());
    assert!(s.on(Input::HoldCapture).is_empty());
    assert!(s.is_busy());
    let e = s.on(Input::Answered(Ok("answer".into())));
    assert_eq!(e, vec![Effect::Status("answer".into())]);
    assert!(!s.is_busy());
    let e = s.on(Input::Answered(Err(CoreError::Timeout(45))));
    assert_eq!(
        e,
        vec![Effect::Status(
            "Error: The model did not answer within 45 seconds. Try again.".into()
        )]
    );
}

#[test]
fn locked_overlay_never_takes_clicks_or_remaps_the_window() {
    let (mut s, _) = OverlayState::new(linux_hidden(true));
    assert_eq!(
        s.on(Input::ToggleClick),
        vec![Effect::Status(LOCKED_CLICK_NOTE.into())]
    );
    assert!(!s.is_interactive());
    assert_eq!(s.on(Input::ToggleCard), vec![Effect::ShowCard(false)]);
    assert_eq!(s.on(Input::ToggleCard), vec![Effect::ShowCard(true)]);
    assert!(s.on(Input::Hover(true)).is_empty());
}

#[test]
fn locked_typing_uses_the_private_prompt_and_never_the_window() {
    let (mut s, _) = OverlayState::new(linux_hidden(true));
    let e = s.on(Input::OpenTyping { about_screen: true });
    assert_eq!(e, vec![Effect::PrivatePrompt]);
    let e = s.on(Input::Typed("What is this chart?".into()));
    assert!(!e.iter().any(|e| matches!(
        e,
        Effect::OpenTypingBox | Effect::CloseTypingBox | Effect::SetClickThrough(_)
    )));
    assert_eq!(
        starts(&e),
        vec![(
            RequestKind::AskAboutScreen("What is this chart?".into()),
            None,
            false
        )]
    );
}

#[test]
fn locked_typing_without_the_extension_explains_why() {
    let (mut s, _) = OverlayState::new(linux_hidden(false));
    assert_eq!(
        s.on(Input::OpenTyping { about_screen: true }),
        vec![Effect::Status(NO_PROMPT_NOTE.into())]
    );
    assert!(!s.is_typing());
}

#[test]
fn card_typing_takes_clicks_then_gives_them_back() {
    let (mut s, _) = OverlayState::new(windows());
    let e = s.on(Input::OpenTyping {
        about_screen: false,
    });
    assert_eq!(
        e,
        vec![Effect::SetClickThrough(false), Effect::OpenTypingBox]
    );
    assert!(
        s.on(Input::Hover(false)).is_empty(),
        "hover must not drop clicks while typing"
    );
    let e = s.on(Input::Typed("  hello  ".into()));
    assert_eq!(
        e[..2],
        [Effect::CloseTypingBox, Effect::SetClickThrough(true)]
    );
    assert_eq!(
        starts(&e),
        vec![(RequestKind::AskOnly("hello".into()), None, false)]
    );
}

#[test]
fn empty_typed_text_only_closes() {
    let (mut s, _) = OverlayState::new(linux());
    s.on(Input::OpenTyping { about_screen: true });
    let e = s.on(Input::Typed("   ".into()));
    assert_eq!(
        e,
        vec![Effect::CloseTypingBox, Effect::SetClickThrough(false)]
    );
    assert!(!s.is_busy());
}

#[test]
fn typing_reopens_a_hidden_window_and_card() {
    let (mut s, _) = OverlayState::new(linux());
    s.on(Input::ToggleCard);
    let e = s.on(Input::OpenTyping { about_screen: true });
    assert_eq!(
        e,
        vec![
            Effect::ShowWindowInactive,
            Effect::SetClickThrough(false),
            Effect::OpenTypingBox
        ]
    );
}

#[test]
fn hold_then_ask_uses_the_held_capture_once() {
    let (mut s, _) = OverlayState::new(linux_hidden(true));
    let e = s.on(Input::HoldCapture);
    assert!(e.contains(&Effect::Capture { step_aside: false }));
    s.on(Input::Captured(Ok(jpeg())));
    assert!(s.held().is_some());
    s.on(Input::OpenTyping { about_screen: true });
    let e = s.on(Input::Typed("Summarise this".into()));
    assert_eq!(
        starts(&e),
        vec![(
            RequestKind::AskHeld("Summarise this".into()),
            Some(jpeg()),
            false
        )]
    );
    assert!(s.held().is_none());
    s.on(Input::Answered(Ok("ok".into())));
    s.on(Input::OpenTyping { about_screen: true });
    let e = s.on(Input::Typed("Again".into()));
    assert_eq!(starts(&e)[0].0, RequestKind::AskAboutScreen("Again".into()));
}

#[test]
fn escape_drops_a_held_capture() {
    let (mut s, _) = OverlayState::new(linux());
    s.on(Input::HoldCapture);
    s.on(Input::Captured(Ok(jpeg())));
    s.on(Input::OpenTyping { about_screen: true });
    let e = s.on(Input::CancelTyping);
    assert!(e.contains(&Effect::Status("Held capture dropped.".into())));
    assert!(s.held().is_none());
}

#[test]
fn ask_without_screen_keeps_a_held_capture() {
    let (mut s, _) = OverlayState::new(linux());
    s.on(Input::HoldCapture);
    s.on(Input::Captured(Ok(jpeg())));
    s.on(Input::OpenTyping {
        about_screen: false,
    });
    let e = s.on(Input::Typed("Define latency".into()));
    assert_eq!(
        starts(&e),
        vec![(RequestKind::AskOnly("Define latency".into()), None, false)]
    );
    assert!(s.held().is_some());
}

#[test]
fn failed_capture_reports_and_frees_the_overlay() {
    let (mut s, _) = OverlayState::new(linux());
    s.on(Input::HoldCapture);
    let e = s.on(Input::Captured(Err(CoreError::Capture(
        "No picture came from the screen. Try again.".into(),
    ))));
    assert_eq!(
        e,
        vec![Effect::Status(
            "Error: No picture came from the screen. Try again.".into()
        )]
    );
    assert!(!s.is_busy() && s.held().is_none());
}

#[test]
fn hover_toggles_click_through_only_where_supported() {
    let (mut s, _) = OverlayState::new(windows());
    assert_eq!(
        s.on(Input::Hover(true)),
        vec![Effect::SetClickThrough(false)]
    );
    assert_eq!(
        s.on(Input::Hover(false)),
        vec![Effect::SetClickThrough(true)]
    );
    let (mut s, _) = OverlayState::new(linux());
    assert!(s.on(Input::Hover(true)).is_empty());
}

#[test]
fn quit_exits() {
    let (mut s, _) = OverlayState::new(linux());
    assert_eq!(s.on(Input::Quit), vec![Effect::Exit]);
}
