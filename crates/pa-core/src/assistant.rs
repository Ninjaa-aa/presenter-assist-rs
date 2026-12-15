//! The request flow, behind traits for the screen and the model.

use std::sync::Arc;

use crate::error::CoreError;
use crate::request::{ImageSource, RequestKind};

/// A JPEG picture of the screen. Cloning shares the bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct Jpeg {
    bytes: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
}

impl Jpeg {
    pub fn new(bytes: Vec<u8>, width: u32, height: u32) -> Self {
        Self {
            bytes: bytes.into(),
            width,
            height,
        }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Whether `other` is this same picture (not just equal bytes).
    pub fn same_as(&self, other: &Jpeg) -> bool {
        Arc::ptr_eq(&self.bytes, &other.bytes)
    }
}

impl std::fmt::Debug for Jpeg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Jpeg({}x{}, {} bytes)",
            self.width,
            self.height,
            self.bytes.len()
        )
    }
}

/// Takes a picture of the primary screen, at most [`crate::MAX_CAPTURE_WIDTH`]
/// pixels wide, without the pointer.
pub trait ScreenCapture: Send {
    fn capture(&mut self) -> Result<Jpeg, CoreError>;
}

/// One request to a model.
#[derive(Debug, Clone, Copy)]
pub struct ModelRequest<'a> {
    pub system: &'a str,
    pub question: &'a str,
    pub image: Option<&'a Jpeg>,
}

/// A model API.
pub trait ModelClient: Send + Sync {
    fn ask(&self, request: &ModelRequest<'_>) -> Result<String, CoreError>;
}

/// Asks the model what `kind` calls for, with `image` as the picture. The
/// caller takes the picture (a fresh capture or the held one), because only
/// it knows how to step the overlay aside first.
pub fn answer(
    kind: &RequestKind,
    image: Option<&Jpeg>,
    model: &dyn ModelClient,
) -> Result<String, CoreError> {
    let image = match kind.image_source() {
        ImageSource::None => None,
        ImageSource::Fresh => {
            Some(image.ok_or_else(|| CoreError::Capture("No picture of the screen.".into()))?)
        }
        ImageSource::Held => Some(image.ok_or(CoreError::NothingHeld)?),
    };
    let question = kind.question();
    model.ask(&ModelRequest {
        system: kind.system_prompt(),
        question: &question,
        image,
    })
}
