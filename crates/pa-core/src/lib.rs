//! Business rules of Presenter Assist.
//!
//! This crate holds no I/O and no platform code: the app reaches the screen,
//! the network and the disk through the traits in [`assistant`], and the
//! platform's abilities arrive as plain fields in [`overlay::Platform`].

pub mod assistant;
pub mod config;
pub mod error;
pub mod overlay;
pub mod prompt;
pub mod request;

pub use assistant::{Jpeg, ModelClient, ModelRequest, ScreenCapture, answer};
pub use config::{Config, ProviderKind, RawConfig, Secret};
pub use error::CoreError;
pub use overlay::{Effect, Input, OverlayState, Platform};
pub use request::RequestKind;

/// Pictures wider than this cost more tokens without helping the model.
pub const MAX_CAPTURE_WIDTH: u32 = 1568;
/// JPEG quality of captures sent to the model.
pub const JPEG_QUALITY: u8 = 80;
/// Longest question sent to the model, in characters.
pub const MAX_QUESTION_CHARS: usize = 2000;
