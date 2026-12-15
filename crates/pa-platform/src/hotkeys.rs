//! Global shortcuts on Windows and macOS, registered inside the app.

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::command::hotkey_notation;
use crate::{Command, PlatformError};

/// The registered shortcuts; dropping this unregisters them.
pub struct Hotkeys {
    _manager: GlobalHotKeyManager,
}

impl std::fmt::Debug for Hotkeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hotkeys").finish_non_exhaustive()
    }
}

impl Hotkeys {
    /// Registers [`Command::SHORTCUTS`] and calls `on` for each press. Must
    /// run on the main thread.
    pub fn register(on: impl Fn(Command) + Send + Sync + 'static) -> Result<Self, PlatformError> {
        let fail = |binding: &str, e: &dyn std::fmt::Display| {
            PlatformError::new("shortcuts", format!("{binding}: {e}"))
        };
        let manager = GlobalHotKeyManager::new().map_err(|e| PlatformError::new("shortcuts", e))?;
        let mut ids = Vec::new();
        for (command, binding) in Command::SHORTCUTS {
            let hotkey: HotKey = hotkey_notation(binding)
                .parse()
                .map_err(|e| fail(binding, &e))?;
            manager.register(hotkey).map_err(|e| fail(binding, &e))?;
            ids.push((hotkey.id(), command));
        }
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed
                && let Some((_, command)) = ids.iter().find(|(id, _)| *id == event.id)
            {
                on(*command);
            }
        }));
        Ok(Self { _manager: manager })
    }
}
