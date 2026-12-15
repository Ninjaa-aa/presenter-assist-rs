//! The commands a shortcut, the command line or a second instance can send.

/// One action of the overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    Explain,
    Extract,
    Capture,
    Ask,
    AskOnly,
    ToggleClick,
    ToggleCard,
    Quit,
    /// A second start with no command: show the card without focus.
    Show,
}

impl Command {
    /// Every command a shortcut can trigger, with its default binding in
    /// GNOME's notation.
    pub const SHORTCUTS: [(Command, &'static str); 8] = [
        (Command::Explain, "<Control><Alt>Return"),
        (Command::Ask, "<Control><Alt>a"),
        (Command::AskOnly, "<Control><Alt><Shift>a"),
        (Command::Capture, "<Control><Alt>c"),
        (Command::Extract, "<Control><Alt>x"),
        (Command::ToggleClick, "<Control><Alt>space"),
        (Command::ToggleCard, "<Control><Alt>h"),
        (Command::Quit, "<Control><Alt>q"),
    ];

    /// The name used on the command line and between instances.
    pub fn name(self) -> &'static str {
        match self {
            Self::Explain => "explain",
            Self::Extract => "extract",
            Self::Capture => "capture",
            Self::Ask => "ask",
            Self::AskOnly => "ask-only",
            Self::ToggleClick => "click",
            Self::ToggleCard => "card",
            Self::Quit => "quit",
            Self::Show => "show",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::SHORTCUTS
            .iter()
            .map(|(c, _)| *c)
            .chain([Self::Show])
            .find(|c| c.name() == name.trim())
    }

    /// What the shortcut does, for settings and help.
    pub fn description(self) -> &'static str {
        match self {
            Self::Explain => "explain the screen",
            Self::Extract => "pull the text and data off the screen",
            Self::Capture => "capture the screen for the next question",
            Self::Ask => "type a question about the screen",
            Self::AskOnly => "type a question without the screen",
            Self::ToggleClick => "toggle click mode",
            Self::ToggleCard => "hide or show the card",
            Self::Quit => "quit",
            Self::Show => "show the card",
        }
    }
}

/// GNOME's notation (`<Control><Alt>Return`) in the one global-hotkey reads
/// on Windows and macOS (`control+alt+Enter`).
pub fn hotkey_notation(binding: &str) -> String {
    let mut parts = Vec::new();
    let mut rest = binding;
    while let Some(after) = rest.strip_prefix('<') {
        let Some((modifier, tail)) = after.split_once('>') else {
            break;
        };
        parts.push(modifier.to_ascii_lowercase());
        rest = tail;
    }
    parts.push(match rest {
        "Return" => "Enter".to_owned(),
        "space" => "Space".to_owned(),
        key => key.to_ascii_uppercase(),
    });
    parts.join("+")
}
