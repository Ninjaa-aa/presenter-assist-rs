//! Operating-system integration for Presenter Assist. Everything here talks
//! to the desktop; the rules live in pa-core.

pub mod command;
#[cfg(target_os = "linux")]
pub mod gnome_shortcuts;
#[cfg(any(windows, target_os = "macos"))]
pub mod hotkeys;
pub mod instance;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod overlay;
#[cfg(target_os = "linux")]
pub mod prompt;
#[cfg(windows)]
pub mod windows;
#[cfg(target_os = "linux")]
pub mod x11_window;

pub use command::Command;
pub use overlay::OverlayWindow;

/// A desktop call that failed, with what was being done.
#[derive(Debug, thiserror::Error)]
#[error("{what}: {detail}")]
pub struct PlatformError {
    pub what: &'static str,
    pub detail: String,
}

impl PlatformError {
    pub fn new(what: &'static str, detail: impl std::fmt::Display) -> Self {
        Self {
            what,
            detail: detail.to_string(),
        }
    }
}
