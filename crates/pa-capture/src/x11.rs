//! Capture on X11 sessions: the root window, cropped to the primary monitor.

use pa_core::{Jpeg, MAX_CAPTURE_WIDTH, ScreenCapture};
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat};

use crate::encode::{FrameRef, PixelFormat, encode_frame};
use crate::{CaptureError, capture_with};

#[derive(Debug)]
pub struct X11Capture;

impl ScreenCapture for X11Capture {
    fn capture(&mut self) -> Result<Jpeg, pa_core::CoreError> {
        capture_with(grab)
    }
}

fn grab() -> Result<Jpeg, CaptureError> {
    let err = |e: &dyn std::fmt::Display| CaptureError::Backend(format!("X11: {e}"));
    let (conn, screen_num) = x11rb::connect(None).map_err(|e| err(&e))?;
    let screen = &conn.setup().roots[screen_num];
    let (x, y, width, height) = primary_area(&conn, screen.root).unwrap_or((
        0,
        0,
        screen.width_in_pixels,
        screen.height_in_pixels,
    ));
    if screen.root_depth < 24 {
        return Err(CaptureError::Backend(format!(
            "X11: unsupported depth {}",
            screen.root_depth
        )));
    }
    let image = conn
        .get_image(ImageFormat::Z_PIXMAP, screen.root, x, y, width, height, !0)
        .map_err(|e| err(&e))?
        .reply()
        .map_err(|e| err(&e))?;
    // 24- and 32-bit ZPixmaps on little-endian servers are B, G, R, pad.
    let frame = FrameRef {
        width: u32::from(width),
        height: u32::from(height),
        stride: usize::from(width) * 4,
        format: PixelFormat::Bgrx,
        data: &image.data,
    };
    encode_frame(frame, MAX_CAPTURE_WIDTH)
}

/// The primary monitor's area, from RandR.
fn primary_area(conn: &impl Connection, root: u32) -> Option<(i16, i16, u16, u16)> {
    let output = conn
        .randr_get_output_primary(root)
        .ok()?
        .reply()
        .ok()?
        .output;
    let info = conn.randr_get_output_info(output, 0).ok()?.reply().ok()?;
    let crtc = conn.randr_get_crtc_info(info.crtc, 0).ok()?.reply().ok()?;
    (crtc.width > 0).then_some((crtc.x, crtc.y, crtc.width, crtc.height))
}
