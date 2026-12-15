//! The overlay's state machine: what each shortcut, click and result does.
//! The app turns [`Effect`]s into window and worker actions.

use crate::assistant::Jpeg;
use crate::error::CoreError;
use crate::request::{ImageSource, RequestKind, clean_question};

/// What the platform can do, decided by the app at start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Platform {
    /// The window is left out of captures by the system (Windows, macOS).
    pub protects_window: bool,
    /// Linux: the overlay is hidden by gnome-hide-from-capture, so it must
    /// never take clicks or focus.
    pub hidden_by_desktop: bool,
    /// GNOME: the extension's private prompt can take typed text without
    /// moving window focus.
    pub private_prompt: bool,
}

/// Input from shortcuts, the card and the worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    ToggleClick,
    ToggleCard,
    /// A request that needs no typing: explain or extract.
    Request(RequestKind),
    /// Capture the screen now and hold it for the next typed question.
    HoldCapture,
    /// Open typing. `about_screen` asks about the screen (or the held
    /// capture); otherwise the question goes without a picture.
    OpenTyping {
        about_screen: bool,
    },
    /// Text typed into the card or the private prompt.
    Typed(String),
    /// Typing closed without sending (Esc); also drops a held capture.
    CancelTyping,
    Captured(Result<Jpeg, CoreError>),
    Answered(Result<String, CoreError>),
    Quit,
}

/// What the app must do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Let clicks pass through the window (`true`) or let it take them.
    SetClickThrough(bool),
    HideWindow,
    /// Show the window again without giving it focus.
    ShowWindowInactive,
    /// Run a request on the worker. `image` is the held capture, if used.
    Start {
        kind: RequestKind,
        image: Option<Jpeg>,
        step_aside: bool,
    },
    /// Capture on the worker and report [`Input::Captured`].
    Capture {
        step_aside: bool,
    },
    /// Ask the GNOME extension's private prompt for text.
    PrivatePrompt,
    /// Open the card's text box and give the window keyboard focus.
    OpenTypingBox,
    /// Close the text box and give focus back.
    CloseTypingBox,
    Status(String),
    Exit,
}

/// Typing in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Typing {
    about_screen: bool,
}

#[derive(Debug, Clone)]
pub struct OverlayState {
    platform: Platform,
    interactive: bool,
    card_visible: bool,
    window_visible: bool,
    busy: bool,
    typing: Option<Typing>,
    held: Option<Jpeg>,
}

pub const LOCKED_CLICK_NOTE: &str =
    "Click mode stays off while the overlay is hidden from capture. Use the shortcuts.";
pub const BUSY_NOTE: &str = "Still working on the last request. Ask again when its answer shows.";
pub const NO_PROMPT_NOTE: &str = "Typing while hidden from capture needs the GNOME extension's private prompt. Update gnome-hide-from-capture, or turn hiddenFromCapture off.";

impl OverlayState {
    /// The starting state and the effects that set the window up.
    pub fn new(platform: Platform) -> (Self, Vec<Effect>) {
        // The card starts clickable so its buttons work; a hidden overlay
        // never takes clicks.
        let interactive = !platform.hidden_by_desktop;
        let state = Self {
            platform,
            interactive,
            card_visible: true,
            window_visible: true,
            busy: false,
            typing: None,
            held: None,
        };
        (state, vec![Effect::SetClickThrough(!interactive)])
    }

    pub fn is_locked(&self) -> bool {
        self.platform.hidden_by_desktop
    }

    pub fn is_interactive(&self) -> bool {
        self.interactive
    }

    pub fn is_busy(&self) -> bool {
        self.busy
    }

    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    pub fn card_visible(&self) -> bool {
        self.card_visible
    }

    /// Whether the card can be seen: the window is shown and so is the card.
    pub fn shown(&self) -> bool {
        self.card_visible && self.window_visible
    }

    pub fn held(&self) -> Option<&Jpeg> {
        self.held.as_ref()
    }

    /// The line under the answer that says how the overlay behaves now.
    pub fn mode_text(&self) -> &'static str {
        if self.is_locked() {
            "Hidden from capture: shortcuts only (Ctrl+Alt+Enter explains, Ctrl+Alt+A types)"
        } else if self.typing.is_some() {
            "Typing: Enter sends, Esc closes"
        } else if self.interactive {
            "Interactive: the overlay takes clicks (Ctrl+Alt+Space to release)"
        } else {
            "Passive: clicks go to your screen"
        }
    }

    fn hidden(&self) -> bool {
        self.platform.protects_window || self.platform.hidden_by_desktop
    }

    /// An overlay that shows in captures steps aside while the screen is read.
    fn step_aside(&self) -> bool {
        !self.hidden() && self.window_visible
    }

    pub fn on(&mut self, input: Input) -> Vec<Effect> {
        match input {
            Input::ToggleClick => self.toggle_click(),
            Input::ToggleCard => self.toggle_card(),
            Input::Request(kind) => self.start(kind),
            Input::HoldCapture => {
                // A repeated press during a request is ignored.
                if self.busy {
                    return vec![];
                }
                let mut effects = self.close_card_typing();
                self.busy = true;
                effects.extend([
                    Effect::Status("Capturing the screen...".into()),
                    Effect::Capture {
                        step_aside: self.step_aside(),
                    },
                ]);
                effects
            }
            Input::OpenTyping { about_screen } => self.open_typing(about_screen),
            Input::Typed(text) => self.typed(&text),
            Input::CancelTyping => {
                let mut effects = self.close_typing();
                if self.held.take().is_some() {
                    effects.push(Effect::Status("Held capture dropped.".into()));
                }
                effects
            }
            Input::Captured(result) => {
                self.busy = false;
                match result {
                    Ok(jpeg) => {
                        self.held = Some(jpeg);
                        vec![Effect::Status(
                            "Screen captured. Press Ctrl+Alt+A and type your question about it."
                                .into(),
                        )]
                    }
                    Err(e) => vec![Effect::Status(format!("Error: {e}"))],
                }
            }
            Input::Answered(result) => {
                self.busy = false;
                vec![Effect::Status(match result {
                    Ok(text) => text,
                    Err(e) => format!("Error: {e}"),
                })]
            }
            Input::Quit => vec![Effect::Exit],
        }
    }

    fn toggle_click(&mut self) -> Vec<Effect> {
        if self.is_locked() {
            return vec![Effect::Status(LOCKED_CLICK_NOTE.into())];
        }
        self.interactive = !self.interactive;
        if self.typing.is_some() {
            return vec![];
        }
        vec![Effect::SetClickThrough(!self.interactive)]
    }

    fn toggle_card(&mut self) -> Vec<Effect> {
        // A locked overlay only hides its card: mapping the window again could
        // give it focus, which would make the presented app look inactive.
        if self.is_locked() {
            self.card_visible = !self.card_visible;
            return vec![];
        }
        self.window_visible = !self.window_visible;
        if self.window_visible {
            return vec![Effect::ShowWindowInactive];
        }
        let mut effects = self.close_card_typing();
        effects.push(Effect::HideWindow);
        effects
    }

    /// Starts a request. A repeated press during a request is ignored.
    fn start(&mut self, kind: RequestKind) -> Vec<Effect> {
        if self.busy {
            return vec![];
        }
        let image = match kind {
            RequestKind::AskHeld(_) => match self.held.take() {
                Some(jpeg) => Some(jpeg),
                None => return vec![Effect::Status(format!("Error: {}", CoreError::NothingHeld))],
            },
            _ => None,
        };
        let mut effects = self.close_card_typing();
        self.busy = true;
        let fresh = kind.image_source() == ImageSource::Fresh;
        let status = if fresh {
            "Reading screen..."
        } else {
            "Thinking..."
        };
        let step_aside = fresh && self.step_aside();
        effects.extend([
            Effect::Status(status.into()),
            Effect::Start {
                kind,
                image,
                step_aside,
            },
        ]);
        effects
    }

    fn open_typing(&mut self, about_screen: bool) -> Vec<Effect> {
        if self.typing.is_some() {
            return vec![];
        }
        if self.busy {
            return vec![Effect::Status(BUSY_NOTE.into())];
        }
        if self.is_locked() && !self.platform.private_prompt {
            return vec![Effect::Status(NO_PROMPT_NOTE.into())];
        }
        self.typing = Some(Typing { about_screen });
        self.card_visible = true;
        let mut effects = Vec::new();
        if self.is_locked() {
            effects.push(Effect::PrivatePrompt);
        } else {
            if !self.window_visible {
                self.window_visible = true;
                effects.push(Effect::ShowWindowInactive);
            }
            effects.extend([Effect::SetClickThrough(false), Effect::OpenTypingBox]);
        }
        effects
    }

    /// Closes the card's text box before the window hides: shown again, the
    /// window couldn't take the keyboard back. The private prompt is
    /// GNOME Shell's and stays open.
    fn close_card_typing(&mut self) -> Vec<Effect> {
        if self.is_locked() {
            return vec![];
        }
        self.close_typing()
    }

    fn close_typing(&mut self) -> Vec<Effect> {
        if self.typing.take().is_none() || self.is_locked() {
            return vec![];
        }
        vec![
            Effect::CloseTypingBox,
            Effect::SetClickThrough(!self.interactive),
        ]
    }

    fn typed(&mut self, text: &str) -> Vec<Effect> {
        let Some(typing) = self.typing else {
            return vec![];
        };
        let mut effects = self.close_typing();
        let question = clean_question(text);
        if question.is_empty() {
            return effects;
        }
        if self.busy {
            effects.push(Effect::Status(BUSY_NOTE.into()));
            return effects;
        }
        let kind = match (typing.about_screen, self.held.is_some()) {
            (true, true) => RequestKind::AskHeld(question),
            (true, false) => RequestKind::AskAboutScreen(question),
            (false, _) => RequestKind::AskOnly(question),
        };
        effects.extend(self.start(kind));
        effects
    }
}
