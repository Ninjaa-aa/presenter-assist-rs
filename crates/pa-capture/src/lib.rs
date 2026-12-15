//! Screen capture for Presenter Assist.
//!
//! - Wayland: the ScreenCast portal with a saved screen choice, so after one
//!   pick no dialog shows ([`portal`]).
//! - X11: the root window, cropped to the primary monitor.
//! - Windows and macOS: the primary monitor through xcap.
//!
//! Every backend hands its frame to [`encode::encode_frame`].

pub mod encode;
#[cfg(any(windows, target_os = "macos"))]
mod native;
#[cfg(target_os = "linux")]
mod pipewire;
#[cfg(target_os = "linux")]
pub mod portal;
#[cfg(target_os = "linux")]
mod x11;

use pa_core::{CoreError, Jpeg, ScreenCapture};
use pa_store::Store;
use thiserror::Error;

pub use encode::{FrameRef, PixelFormat, encode_frame};

const SETUP_HINT: &str = "run Presenter Assist once with --setup-capture";

/// Why a capture failed, worded for the presenter.
#[derive(Debug, Error)]
pub enum CaptureError {
    #[error("Screen capture is not set up. Before you share your screen, {SETUP_HINT}.")]
    NotSetUp,
    #[error(
        "GNOME asked to pick the screen again, so the capture was stopped. Before you share your screen, {SETUP_HINT}."
    )]
    PickerShown,
    #[error("The screen pick was cancelled.")]
    Cancelled,
    #[error("No picture came from the screen. Try again.")]
    NoFrame,
    #[error("The screen picture was malformed.")]
    BadFrame,
    #[error("Could not encode the screen picture: {0}")]
    Encode(String),
    #[error("Screen capture failed: {0}")]
    Backend(String),
    #[error("Allow Screen Recording for this app in System Settings, then restart it.")]
    Permission,
    #[error("Screen capture failed: {0}")]
    Store(#[from] std::io::Error),
}

impl From<CaptureError> for CoreError {
    fn from(e: CaptureError) -> Self {
        CoreError::Capture(e.to_string())
    }
}

/// The capture backend for this session. `wayland` says whether the
/// session is Wayland (Linux only; ignored elsewhere).
pub fn for_session(store: Store, wayland: bool) -> Box<dyn ScreenCapture> {
    #[cfg(target_os = "linux")]
    {
        if wayland {
            Box::new(portal::PortalCapture::new(store))
        } else {
            drop(store);
            Box::new(x11::X11Capture)
        }
    }
    #[cfg(any(windows, target_os = "macos"))]
    {
        let _ = (store, wayland);
        Box::new(native::NativeCapture)
    }
}

/// Adapts a backend function to [`ScreenCapture`].
pub(crate) fn capture_with(
    f: impl FnOnce() -> Result<Jpeg, CaptureError>,
) -> Result<Jpeg, CoreError> {
    f().map_err(CoreError::from)
}
