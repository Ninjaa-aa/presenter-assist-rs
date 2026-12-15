//! Capture on Windows and macOS: the primary monitor through xcap.

use pa_core::{Jpeg, MAX_CAPTURE_WIDTH, ScreenCapture};
use xcap::Monitor;

use crate::encode::{FrameRef, PixelFormat, encode_frame};
use crate::{CaptureError, capture_with};

#[derive(Debug)]
pub struct NativeCapture;

impl ScreenCapture for NativeCapture {
    fn capture(&mut self) -> Result<Jpeg, pa_core::CoreError> {
        capture_with(grab)
    }
}

fn grab() -> Result<Jpeg, CaptureError> {
    let err = |e: xcap::XCapError| CaptureError::Backend(e.to_string());
    let monitors = Monitor::all().map_err(err)?;
    let monitor = monitors
        .iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .or_else(|| monitors.first())
        .ok_or(CaptureError::NoFrame)?;
    let image = monitor.capture_image().map_err(|e| {
        if cfg!(target_os = "macos") {
            CaptureError::Permission
        } else {
            err(e)
        }
    })?;
    let frame = FrameRef {
        width: image.width(),
        height: image.height(),
        stride: image.width() as usize * 4,
        format: PixelFormat::Rgbx,
        data: image.as_raw(),
    };
    encode_frame(frame, MAX_CAPTURE_WIDTH)
}
