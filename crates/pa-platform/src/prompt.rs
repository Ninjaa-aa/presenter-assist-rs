//! The private prompt of the GNOME extension (gnome-hide-from-capture): a
//! text box that GNOME Shell draws above everything and keeps out of screen
//! shares. Typing into it moves no window's focus, so the shared app keeps
//! looking active. Only apps on the extension's hidden list may open it,
//! and [`PrivatePrompt::hides`] says whether this app is on it.

use zbus::blocking::{Connection, Proxy};

use crate::PlatformError;

const BUS: &str = "org.gnome.Shell";
const PATH: &str = "/io/github/ninjaa_aa/HideFromCapture";
const INTERFACE: &str = "io.github.ninjaa_aa.HideFromCapture1";
/// The interface version this client speaks.
pub const VERSION: u32 = 2;

fn err(e: zbus::Error) -> PlatformError {
    PlatformError::new("private prompt", e)
}

#[derive(Debug)]
pub struct PrivatePrompt {
    proxy: Proxy<'static>,
}

impl PrivatePrompt {
    /// Connects when the extension runs and speaks [`VERSION`].
    pub fn connect() -> Option<Self> {
        let connection = Connection::session().ok()?;
        let proxy = Proxy::new(&connection, BUS, PATH, INTERFACE).ok()?;
        let version: u32 = proxy.call("Version", &()).ok()?;
        (version >= VERSION).then_some(Self { proxy })
    }

    /// Whether the extension hides windows with this app id or WM class.
    pub fn hides(&self, id: &str) -> Result<bool, PlatformError> {
        self.proxy.call("Hides", &(id,)).map_err(err)
    }

    /// Shows the prompt and waits for the presenter. `None` when they
    /// pressed Esc.
    pub fn ask(&self, title: &str, placeholder: &str) -> Result<Option<String>, PlatformError> {
        let (answered, text): (bool, String) = self
            .proxy
            .call("Prompt", &(title, placeholder))
            .map_err(err)?;
        Ok(answered.then_some(text))
    }
}
